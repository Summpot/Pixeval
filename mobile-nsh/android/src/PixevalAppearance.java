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
        // The order is shared with the palette mapping in system-theme.ts.
        String[] palette = {
            "accent1_0", "accent1_100", "accent1_200", "accent1_600", "accent1_800", "accent1_900",
            "neutral1_0", "neutral1_50", "neutral1_100", "neutral1_800", "neutral1_900", "neutral1_1000",
            "neutral2_100", "neutral2_200", "neutral2_400", "neutral2_500", "neutral2_600", "neutral2_800"
        };
        ids = new int[Build.VERSION.SDK_INT >= 31 ? palette.length : 0];
        for (int i = 0; i < ids.length; ++i)
            ids[i] = app.getResources().getIdentifier("system_" + palette[i], "color", "android");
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
