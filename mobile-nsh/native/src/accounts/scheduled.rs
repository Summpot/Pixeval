use super::*;
use nsh::jni::{
    JNIEnv,
    objects::{JClass, JObject, JString, JValue},
    sys::{jboolean, jlong},
};
use std::sync::{Mutex, Weak, atomic::AtomicBool};

#[derive(Default)]
struct Process {
    session: Weak<MobileRuntime>,
    uid: Option<NonZeroU64>,
    binding: Weak<Binding>,
    job: Option<Arc<AtomicBool>>,
    switching: bool,
    visible: bool,
}
static PROCESS: std::sync::LazyLock<Mutex<Process>> = std::sync::LazyLock::new(Default::default);

impl Process {
    fn remember(&mut self, session: &Arc<MobileRuntime>, active: &Active) {
        self.session = Arc::downgrade(session);
        self.uid = active.uid;
        self.binding = active
            .binding
            .as_ref()
            .map(Arc::downgrade)
            .unwrap_or_default();
    }
    fn load(&mut self, root: &Path, restore_downloads: bool) -> Result<Loaded, String> {
        if let Some(session) = self.session.upgrade() {
            if restore_downloads {
                session.restore_downloads();
            }
            return Ok((
                session,
                Active {
                    uid: self.uid,
                    binding: self.binding.upgrade(),
                },
            ));
        }
        let loaded = super::restore_profile(root, Arc::new(PlatformVault), restore_downloads)?;
        self.remember(&loaded.0, &loaded.1);
        Ok(loaded)
    }
}

pub(super) fn restore_ui(root: &Path) -> Result<Loaded, String> {
    let mut process = PROCESS.lock().unwrap();
    let loaded = process.load(root, true)?;
    process.visible = true;
    Ok(loaded)
}

pub(super) fn install(session: &Arc<MobileRuntime>, active: &Active) {
    PROCESS.lock().unwrap().remember(session, active);
    let _ = configure(session);
}

pub(crate) fn visible(value: bool) {
    PROCESS.lock().unwrap().visible = value;
}

pub(super) struct Switching;
pub(super) fn switching() -> Switching {
    let mut process = PROCESS.lock().unwrap();
    process.switching = true;
    if let Some(job) = &process.job {
        job.store(true, Ordering::Release);
    }
    Switching
}
impl Drop for Switching {
    fn drop(&mut self) {
        PROCESS.lock().unwrap().switching = false;
    }
}

pub(crate) fn configure(rt: &MobileRuntime) -> Result<(), String> {
    let prefs = rt.preferences();
    let seconds = if prefs.subscription_sync_in_background {
        prefs
            .subscription_interval_seconds
            .min((i64::MAX / 1000) as u64) as i64
    } else {
        0
    };
    let uid = rt.subscription_owner_id().unwrap_or_default();
    nsh::with_env(|env| {
        let class =
            crate::android_host::app_class(env, "io.github.pixeval.mobile.PixevalSubscriptionJob")?;
        let context = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        env.call_static_method(
            class,
            "configure",
            "(Landroid/content/Context;JJ)Z",
            &[
                JValue::Object(&context),
                JValue::Long(uid),
                JValue::Long(seconds),
            ],
        )?
        .z()
    })
    .ok()
    .filter(|ok| *ok)
    .map(|_| ())
    .ok_or_else(|| "Android 无法安排周期同步，请重试".into())
}

struct JobLease;
impl Drop for JobLease {
    fn drop(&mut self) {
        PROCESS.lock().unwrap().job = None;
    }
}

fn run(root: &Path, uid: NonZeroU64, mut stopped: impl FnMut() -> bool) -> Result<(), String> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let (rt, _lease) = {
        let mut process = PROCESS.lock().unwrap();
        if process.visible || process.switching || process.job.is_some() || stopped() {
            return Ok(());
        }
        // An obsolete JobInfo must not reopen a logged-out or different account.
        if Accounts::read(root)?.active != Some(uid) {
            return Ok(());
        }
        let (rt, active) = process.load(root, false)?;
        if active.uid != Some(uid)
            || rt.subscription_owner_id().is_none()
            || !rt.preferences().subscription_sync_in_background
        {
            return Ok(());
        }
        process.job = Some(cancelled.clone());
        (rt, JobLease)
    };
    let engine = rt.subscriptions();
    if engine.is_sync_in_progress() || engine.get_pending_count() > 0 {
        return Ok(());
    }
    let before: std::collections::HashSet<_> = rt
        .downloads()
        .ongoing_subscription_keys()
        .into_iter()
        .collect();
    let sources = rt
        .storage()
        .get_all_subscriptions()
        .map_err(|err| err.to_string())?
        .into_iter()
        .map(|source| source.history_entry_id)
        .collect::<Vec<_>>();
    if sources.is_empty() || !engine.queue_sync_all() {
        return Ok(());
    }
    loop {
        let switching = cancelled.load(Ordering::Acquire);
        // The visible Activity now owns this exact runtime and its queue.
        if !switching && PROCESS.lock().unwrap().visible {
            return Ok(());
        }
        let owned = || {
            rt.downloads()
                .ongoing_subscription_keys()
                .into_iter()
                .filter(|key| !before.contains(key))
                .collect::<Vec<_>>()
        };
        if switching || stopped() {
            engine.cancel_all();
            for key in owned() {
                rt.downloads().pause_work(key);
            }
            return Ok(());
        }
        if !engine.is_sync_in_progress() && engine.get_pending_count() == 0 && owned().is_empty() {
            if engine.has_failed_sources(&sources) {
                return Err("订阅同步失败，交由系统重试".into());
            }
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

// Android can launch this service in a fresh process before any NSH module
// has been registered. Resolve this entry point by its JNI symbol name.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_pixeval_mobile_PixevalSubscriptionJob_sync(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    root: JString<'_>,
    uid: jlong,
    stop: JObject<'_>,
) -> jboolean {
    let Some(owner) = u64::try_from(uid).ok().and_then(NonZeroU64::new) else {
        return 0;
    };
    let Ok(path) = env.get_string(&root).map(String::from) else {
        return 1;
    };
    let stopped = || {
        env.call_method(&stop, "get", "()Z", &[])
            .and_then(|x| x.z())
            .unwrap_or(true)
    };
    run(Path::new(&path), owner, stopped).is_err().into()
}
