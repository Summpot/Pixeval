package io.github.pixeval.tests.sharereader;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import org.json.JSONObject;

/** A separate, permissionless APK reads the URI grant and reports what it received. */
public final class ReadReport extends Activity {
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        TextView output = new TextView(this);
        setContentView(output);
        try {
            Intent intent = getIntent();
            if (Intent.ACTION_SEND.equals(intent.getAction()) && "text/plain".equals(intent.getType())) {
                CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
                if (text == null) throw new Exception("Expected shared text");
                output.setText(text);
                return;
            }
            Uri uri;
            if (Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) {
                ArrayList<Uri> files = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
                if (files == null || files.size() != 1) throw new Exception("Expected one file");
                uri = files.get(0);
            } else {
                uri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            }
            if (uri == null || !"content".equals(uri.getScheme())) throw new Exception("Expected a content URI");
            try (InputStream stream = getContentResolver().openInputStream(uri)) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = stream.read(buffer)) != -1) {
                    if (data.size() + count > 65536) throw new Exception("Report exceeds 64 KiB");
                    data.write(buffer, 0, count);
                }
                JSONObject report = new JSONObject(new String(data.toByteArray(), StandardCharsets.UTF_8));
                output.setText(report.toString());
            }
        } catch (Exception error) {
            output.setText("Read failed: " + error.getClass().getSimpleName());
        }
    }
}
