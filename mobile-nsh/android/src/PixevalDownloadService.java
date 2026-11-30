package io.github.pixeval.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import java.util.Locale;

/** The Rust runtime owns every download. The service holds Android's execution grant. */
public final class PixevalDownloadService extends Service {
    private static final String CHANNEL = "pixeval.downloads";
    private static final int NOTIFICATION = 2801;
    private static long owner, checkpointing;
    private static int preparing;
    private static boolean requested;
    private static String language = "";
    private final Handler main = new Handler(Looper.getMainLooper());
    private long generation;
    private int lastCount = -1;
    private boolean finished;

    private static native int activeCount(long profile);
    private static native void checkpoint(long profile);

    public static synchronized boolean begin(Context context, long profile, String locale) {
        if (checkpointing == profile) return false;
        if (owner != profile) {
            owner = profile;
            preparing = 0;
            requested = false;
        }
        language = locale.isEmpty() ? Locale.getDefault().getLanguage() : Locale.forLanguageTag(locale).getLanguage();
        if (!requested) {
            try {
                context.startForegroundService(new Intent(context, PixevalDownloadService.class).putExtra("profile", profile));
            } catch (RuntimeException unavailable) {
                return false;
            }
            requested = true;
        }
        preparing++;
        return true;
    }

    public static synchronized void prepared(long profile) {
        if (owner == profile && preparing > 0) preparing--;
    }

    private static synchronized String downloads() {
        switch (language) {
            case "zh": return "下载";
            case "fr": return "Téléchargements";
            case "ru": return "Загрузки";
            default: return "Downloads";
        }
    }

    private Notification notification(int count) {
        NotificationManager manager = getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, downloads(), NotificationManager.IMPORTANCE_LOW));
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_download).setContentTitle("Pixeval")
            .setContentText(count > 0 ? downloads() + " · " + count : downloads())
            .setOnlyAlertOnce(true).setOngoing(true);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) builder.setContentIntent(PendingIntent.getActivity(this, 0, open,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        return builder.build();
    }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        generation = intent == null ? 0 : intent.getLongExtra("profile", 0);
        Notification visible = notification(0);
        if (Build.VERSION.SDK_INT >= 29) startForeground(NOTIFICATION, visible, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        else startForeground(NOTIFICATION, visible);
        main.removeCallbacks(monitor);
        finished = false;
        lastCount = -1;
        monitor.run();
        return START_NOT_STICKY;
    }

    private final Runnable monitor = new Runnable() {
        @Override public void run() {
            int count;
            synchronized (PixevalDownloadService.class) {
                // A fresh process cannot restore a native session from an old service intent.
                count = generation == owner && generation != 0 ? Math.max(preparing, activeCount(generation)) : 0;
                if (count == 0) {
                    finished = true;
                    if (owner == generation) requested = false;
                    stopSelf();
                    return;
                }
            }
            if (count != lastCount) {
                getSystemService(NotificationManager.class).notify(NOTIFICATION, notification(count));
                lastCount = count;
            }
            main.postDelayed(this, 1000);
        }
    };

    @Override public void onTimeout(int startId, int foregroundServiceType) {
        main.removeCallbacks(monitor);
        pauseTransfers();
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
    }

    private void pauseTransfers() {
        final long profile = generation;
        synchronized (PixevalDownloadService.class) {
            if (finished || profile == 0 || profile != owner) return;
            finished = true;
            requested = false;
            checkpointing = profile;
        }
        new Thread(() -> {
            try { checkpoint(profile); }
            finally { synchronized (PixevalDownloadService.class) {
                if (checkpointing == profile) checkpointing = 0;
            } }
        }, "Pixeval download checkpoint").start();
    }

    @Override public void onDestroy() {
        main.removeCallbacks(monitor);
        pauseTransfers();
        super.onDestroy();
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
