package io.github.pixeval.mobile;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.PorterDuff;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.VectorDrawable;
import android.widget.ImageView;

/** A decorative icon. NSH keeps the geometry, test ID, and enclosing button's semantics. */
public final class PixevalVectorIcon extends ImageView {
    private static final String PREFIX = "asset:/assets/icons/";

    public PixevalVectorIcon(Context context) {
        super(context);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        setFocusable(false);
        setClickable(false);
        setLongClickable(false);
        setScaleType(ScaleType.FIT_CENTER);
        setImageTintMode(PorterDuff.Mode.SRC_IN);
    }

    public void setAsset(String url) {
        if (url == null) {
            setImageDrawable(null);
            return;
        }
        if (!url.startsWith(PREFIX) || !url.endsWith(".svg"))
            throw new IllegalArgumentException("Expected canonical packaged icon " + url);
        String stem = url.substring(PREFIX.length(), url.length() - 4);
        // Only resolve this library's namespace in the current application package.
        String resource = "pixeval_icon_" + stem.replace('-', '_');
        int id = getResources().getIdentifier(resource, "drawable", getContext().getPackageName());
        if (id == 0) throw new IllegalArgumentException("Missing vector for " + url);
        Drawable drawable = getContext().getDrawable(id);
        if (!(drawable instanceof VectorDrawable))
            throw new IllegalStateException("Expected a VectorDrawable for " + url);
        setImageDrawable(drawable.mutate());
    }

    public void setInk(int argb) {
        setImageTintList(ColorStateList.valueOf(argb));
    }
}
