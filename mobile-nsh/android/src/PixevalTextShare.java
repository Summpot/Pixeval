package io.github.pixeval.mobile;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.BadParcelableException;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Comparator;
import java.util.UUID;

/** Receives text explicitly shared to Pixeval and opens its read-only link router. */
public final class PixevalTextShare extends Activity {
    private static final int MAX_CHARS = 8192;
    private static final int MAX_PENDING = 16;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        try {
            Intent intent = getIntent();
            if (state == null && intent != null && Intent.ACTION_SEND.equals(intent.getAction())
                    && "text/plain".equalsIgnoreCase(intent.getType())) {
                CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
                String key = "unsupported";
                if (text != null && text.length() > 0 && text.length() <= MAX_CHARS) {
                    key = save(text.toString());
                }
                Intent open = new Intent(Intent.ACTION_VIEW, new Uri.Builder()
                        .scheme("pixeval").authority("shared-text").appendPath(key).build());
                open.setClassName(this, "com.longbridge.nsh.AppActivity");
                open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
                startActivity(open);
            }
        } catch (BadParcelableException | ClassCastException invalidShare) {
            // An exported activity may receive extras of an unexpected type.
        } finally {
            finish();
        }
    }

    private String save(String text) {
        File dir = new File(getFilesDir(), "nsh/" + getPackageName() + "/pending-text-shares");
        if (!dir.isDirectory() && !dir.mkdirs()) return "unsupported";
        File[] pending = dir.listFiles();
        if (pending == null) return "unsupported";
        Arrays.sort(pending, Comparator.comparingLong(File::lastModified));
        long stale = System.currentTimeMillis() - 15 * 60 * 1000L;
        for (int i = 0; i < pending.length; ++i) {
            if (i <= pending.length - MAX_PENDING || pending[i].lastModified() < stale) {
                if (!pending[i].delete() && pending[i].exists()) return "unsupported";
            }
        }
        String key = UUID.randomUUID().toString();
        File file = new File(dir, key);
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } catch (IOException failure) {
            file.delete();
            return "unsupported";
        }
        // Only the opaque key travels in the launch intent.
        return key;
    }
}
