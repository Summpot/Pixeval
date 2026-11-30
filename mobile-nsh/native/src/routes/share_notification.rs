use core_foundation_sys::{dictionary::CFDictionaryRef, notification_center::*, string::*};
use nsh_core::prelude::*;
use std::{
    ffi::c_void,
    ptr,
    sync::{Once, OnceLock},
};
use tokio::sync::watch;

static UPDATES: OnceLock<watch::Sender<()>> = OnceLock::new();
static REGISTER: Once = Once::new();

extern "C" fn received(
    _: CFNotificationCenterRef,
    _: *mut c_void,
    _: CFNotificationName,
    _: *const c_void,
    _: CFDictionaryRef,
) {
    if let Some(updates) = UPDATES.get() {
        updates.send_replace(());
    }
}

pub(super) fn observe(listener: Callback<bool>, cx: CallCx<'_>) -> Stop {
    let changes = UPDATES.get_or_init(|| watch::channel(()).0);
    let mut updates = changes.subscribe();
    REGISTER.call_once(|| unsafe {
        // This process-wide observer and its name live until the containing app exits.
        let name = CFStringCreateWithCString(
            ptr::null(),
            c"io.github.pixeval.nativeshell.share-ready".as_ptr(),
            kCFStringEncodingUTF8,
        );
        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDarwinNotifyCenter(),
            (changes as *const watch::Sender<()>).cast(),
            received,
            name,
            ptr::null(),
            CFNotificationSuspensionBehaviorDeliverImmediately,
        );
    });
    let (stop, mut stopped) = watch::channel(false);
    cx.start(async move {
        loop {
            tokio::select! {
                _ = stopped.changed() => break,
                ready = updates.changed() => {
                    if ready.is_err() { break }
                    listener.post(true);
                }
            }
        }
    });
    Stop::new(move || {
        let _ = stop.send(true);
    })
}
