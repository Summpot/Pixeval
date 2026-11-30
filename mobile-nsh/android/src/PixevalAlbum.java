package io.github.pixeval.mobile;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.ParcelFileDescriptor;
import android.provider.MediaStore;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Adds one new image to Pictures/Pixeval and removes incomplete output on failure. */
public final class PixevalAlbum {
    private PixevalAlbum() {}

    public static void save(Context context, int fd, String name, String mime) throws IOException {
        final boolean scoped = Build.VERSION.SDK_INT >= 29;
        ContentResolver resolver = context.getContentResolver();
        ContentValues values = new ContentValues();
        values.put(MediaStore.Images.Media.DISPLAY_NAME, name);
        values.put(MediaStore.Images.Media.MIME_TYPE, mime);
        Uri collection = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
        File reserved = null;
        if (scoped) {
            collection = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY);
            values.put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/Pixeval");
            values.put(MediaStore.Images.Media.IS_PENDING, 1);
        } else {
            File dir = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), "Pixeval");
            if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("Pictures folder unavailable");
            int dot = name.lastIndexOf('.');
            String stem = dot > 0 ? name.substring(0, dot) : name;
            String suffix = dot > 0 ? name.substring(dot) : "";
            reserved = File.createTempFile(stem.substring(0,Math.min(48,stem.length())) + "-pixeval-", suffix, dir);
            values.put(MediaStore.Images.Media.DATA, reserved.getAbsolutePath());
        }
        Uri inserted = null;
        boolean complete = false;
        try {
            inserted = resolver.insert(collection, values);
            if (inserted == null) throw new IOException("No album destination");
            try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(ParcelFileDescriptor.fromFd(fd));
                 OutputStream out = resolver.openOutputStream(inserted,"w")) {
                if (out == null) throw new IOException("Unable to write album image");
                byte[] buffer = new byte[64 * 1024];
                for (int n; (n = in.read(buffer)) != -1;) out.write(buffer,0,n);
                out.flush();
            }
            if (scoped) {
                ContentValues publish = new ContentValues();
                publish.put(MediaStore.Images.Media.IS_PENDING,0);
                if (resolver.update(inserted,publish,null,null) != 1) throw new IOException("Unable to publish image");
            }
            complete = true;
        } finally {
            if (!complete) {
                try { if (inserted != null) resolver.delete(inserted,null,null); }
                finally { if (reserved != null) reserved.delete(); }
            }
        }
    }
}
