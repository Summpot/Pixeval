package io.github.pixeval.mobile;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.ProviderInfo;
import android.net.Uri;
import android.os.Bundle;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Comparator;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Copies a single shared image while the sender's temporary URI grant is valid. */
public final class PixevalImageShare extends Activity {
    private static final int LIMIT = 16 * 1024 * 1024;
    private static final ExecutorService COPIES = Executors.newSingleThreadExecutor();
    private volatile boolean closed;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent request = getIntent();
        if (state != null || request == null || !Intent.ACTION_SEND.equals(request.getAction())) {
            finish();
            return;
        }
        Uri source;
        try {
            source = request.getParcelableExtra(Intent.EXTRA_STREAM);
            ClipData clip = request.getClipData();
            if (source == null && clip != null && clip.getItemCount() == 1) {
                source = clip.getItemAt(0).getUri();
            }
            String mime = request.getType();
            if (source == null || !"content".equals(source.getScheme()) || source.getAuthority() == null
                    || mime == null || !mime.startsWith("image/")
                    || (request.getFlags() & Intent.FLAG_GRANT_READ_URI_PERMISSION) == 0) {
                open("unsupported");
                return;
            }
            ProviderInfo provider = getPackageManager().resolveContentProvider(source.getAuthority(), 0);
            if (provider != null && provider.applicationInfo.uid == getApplicationInfo().uid) {
                open("unsupported");
                return;
            }
        } catch (RuntimeException invalid) {
            open("unsupported");
            return;
        }
        final Uri selected = source;
        COPIES.execute(() -> {
            String key;
            try { key = save(selected); }
            catch (IOException | RuntimeException unavailable) { key = "unsupported"; }
            final String result = key;
            runOnUiThread(() -> { if (!closed) open(result); });
        });
    }

    private void open(String key) {
        Intent open = new Intent(Intent.ACTION_VIEW, new Uri.Builder()
                .scheme("pixeval").authority("shared-image").appendPath(key).build());
        open.setClassName(this, "com.longbridge.nsh.AppActivity");
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        startActivity(open);
        finish();
    }

    private String save(Uri source) throws IOException {
        File dir = new File(getFilesDir(), "nsh/" + getPackageName() + "/pending-image-shares");
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException();
        File[] files = dir.listFiles();
        if (files == null) throw new IOException();
        Arrays.sort(files, Comparator.comparingLong(File::lastModified));
        long stale = System.currentTimeMillis() - 15 * 60 * 1000L;
        for (int i = 0; i < files.length; i++) {
            if (i <= files.length - 4 || files[i].lastModified() < stale) {
                if (!files[i].delete() && files[i].exists()) throw new IOException();
            }
        }
        String key = UUID.randomUUID().toString();
        File temp = File.createTempFile("share", ".part", dir);
        try {
            try (InputStream in = getContentResolver().openInputStream(source);
                 FileOutputStream out = new FileOutputStream(temp)) {
                if (in == null) throw new IOException();
                byte[] buf = new byte[32768];
                int total = 0, read;
                while ((read = in.read(buf)) != -1) {
                    total += read;
                    if (closed || total > LIMIT) throw new IOException();
                    out.write(buf, 0, read);
                }
                if (closed || total == 0) throw new IOException();
            }
            if (!temp.renameTo(new File(dir, key))) throw new IOException();
            return key;
        } finally { if (temp.exists()) temp.delete(); }
    }

    @Override protected void onDestroy() {
        closed = true;
        super.onDestroy();
    }
}
