package io.github.pixeval.mobile;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.os.PersistableBundle;
import java.io.File;
import java.util.concurrent.atomic.AtomicBoolean;

/** System-scheduled discovery for the profile that opted into syncing. */
public final class PixevalSubscriptionJob extends JobService {
    private static final int JOB = 2802;
    private static boolean hostReady;
    private final Handler main = new Handler(Looper.getMainLooper());
    private AtomicBoolean stopped;

    private static native boolean sync(String appRoot, long uid, AtomicBoolean stopped);

    public static synchronized boolean configure(Context context, long uid, long seconds) {
        hostReady = true;
        JobScheduler jobs = context.getSystemService(JobScheduler.class);
        JobInfo prior = jobs.getPendingJob(JOB);
        if (uid <= 0 || seconds == 0) {
            if (prior != null) jobs.cancel(JOB);
            return true;
        }
        long period = Math.max(JobInfo.getMinPeriodMillis(), seconds * 1000L);
        if (prior != null && prior.getIntervalMillis() == period && prior.getExtras().getLong("uid") == uid)
            return true;
        PersistableBundle extras = new PersistableBundle();
        extras.putLong("uid", uid);
        JobInfo job = new JobInfo.Builder(JOB, new ComponentName(context, PixevalSubscriptionJob.class))
            .setExtras(extras).setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPeriodic(period).setPersisted(true).build();
        return jobs.schedule(job) == JobScheduler.RESULT_SUCCESS;
    }

    private static synchronized void initHost(Context context) throws ReflectiveOperationException {
        if (hostReady) return;
        // An empty NSH host initializes the process context used by the keystore
        // and network stack without opening an activity or loading the app bundle.
        Class<?> type = Class.forName("com.longbridge.nsh.NshView");
        Object view = type.getConstructor(Context.class).newInstance(context);
        type.getMethod("destroy").invoke(view);
        hostReady = true;
    }

    @Override public boolean onStartJob(JobParameters params) {
        AtomicBoolean stop = new AtomicBoolean();
        stopped = stop;
        main.post(() -> {
            if (stop.get()) return;
            try { initHost(getApplicationContext()); }
            catch (ReflectiveOperationException | LinkageError failure) { finish(params, stop, true); return; }
            String root = new File(new File(getFilesDir(), "nsh"), getPackageName()).getPath();
            long uid = params.getExtras().getLong("uid");
            new Thread(() -> {
                boolean retry = true;
                try { retry = sync(root, uid, stop); }
                catch (LinkageError unavailable) { android.util.Log.e("Pixeval", "Subscription worker unavailable", unavailable); }
                final boolean shouldRetry = retry;
                main.post(() -> finish(params, stop, shouldRetry));
            }, "Pixeval periodic subscriptions").start();
        });
        return true;
    }

    private void finish(JobParameters params, AtomicBoolean stop, boolean retry) {
        if (stopped == stop && !stop.get()) {
            stopped = null;
            jobFinished(params, retry);
        }
    }

    @Override public boolean onStopJob(JobParameters params) {
        if (stopped != null) stopped.set(true);
        stopped = null;
        return true;
    }
}
