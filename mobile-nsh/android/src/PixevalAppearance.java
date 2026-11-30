package io.github.pixeval.mobile;

import android.content.ComponentCallbacks;
import android.content.Context;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.os.Build;

/** Observes the system configuration independently of the NSH window's applied theme. */
public final class PixevalAppearance implements ComponentCallbacks {
    private static PixevalAppearance instance;
    private final Context app;
    private final int[] ids;
    private static native void changed(boolean dark, int[] colors);

    private PixevalAppearance(Context app) {
        this.app = app;
        int[] steps = {0, 100, 200, 600, 800, 900};
        ids = new int[Build.VERSION.SDK_INT >= 31 ? steps.length : 0];
        for (int i = 0; i < ids.length; ++i) {
            ids[i] = app.getResources().getIdentifier("system_accent1_" + steps[i], "color", "android");
        }
    }

    public static synchronized void start(Context context) {
        if (instance == null) {
            Context app = context.getApplicationContext();
            instance = new PixevalAppearance(app);
            app.registerComponentCallbacks(instance);
        }
        instance.onConfigurationChanged(instance.app.getResources().getConfiguration());
    }

    @Override public void onConfigurationChanged(Configuration configuration) {
        boolean dark = (configuration.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        int[] colors = new int[ids.length];
        try {
            for (int i = 0; i < ids.length; ++i) colors[i] = app.getColor(ids[i]);
        } catch (Resources.NotFoundException missing) {
            colors = new int[0];
        }
        changed(dark, colors);
    }

    @Override public void onLowMemory() {}
}
