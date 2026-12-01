package io.github.pixeval.tests.imagesender;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;

public final class Image extends ContentProvider {
    static final Uri URI = Uri.parse("content://io.github.pixeval.tests.imagesender.image/fixture.png");
    static String target(Intent intent) {
        String selected = intent.getStringExtra("target");
        if (selected == null) return "io.github.pixeval.nativeshell";
        if ("io.github.pixeval.tests.uicandidate".equals(selected) || "io.github.pixeval.nativeshell".equals(selected)) return selected;
        throw new IllegalArgumentException("Unsupported fixture recipient");
    }
    @Override public boolean onCreate() { return true; }
    @Override public String getType(Uri uri) { return URI.equals(uri) ? "image/png" : null; }
    @Override public Cursor query(Uri uri, String[] cols, String where, String[] args, String order) { return null; }
    @Override public Uri insert(Uri uri, ContentValues values) { throw new UnsupportedOperationException(); }
    @Override public int delete(Uri uri, String where, String[] args) { throw new UnsupportedOperationException(); }
    @Override public int update(Uri uri, ContentValues values, String where, String[] args) { throw new UnsupportedOperationException(); }
    @Override public synchronized ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!URI.equals(uri) || !"r".equals(mode)) throw new FileNotFoundException();
        File page = new File(getContext().getCacheDir(), "fixture.png");
        if (!page.exists()) {
            Bitmap bitmap = Bitmap.createBitmap(40, 24, Bitmap.Config.ARGB_8888);
            bitmap.eraseColor(0xffdc1e0a);
            try (FileOutputStream out = new FileOutputStream(page)) {
                if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) throw new IOException("PNG failed");
            } catch (IOException e) { throw new FileNotFoundException(e.toString()); }
            finally { bitmap.recycle(); }
        }
        return ParcelFileDescriptor.open(page, ParcelFileDescriptor.MODE_READ_ONLY);
    }
}
