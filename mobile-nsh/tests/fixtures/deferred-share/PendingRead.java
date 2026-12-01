package io.github.pixeval.tests.pendingreader;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.widget.Button;
import android.widget.TextView;
import java.io.InputStream;
import java.security.MessageDigest;

/** Owns the granted URI in a task independent of the sharing application. */
public final class PendingRead extends Activity {
    private Uri pending;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        pending = getIntent().getData();
        display();
    }

    @Override public void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (ReadLater.isFixture(intent.getData())) {
            setIntent(intent);
            pending = intent.getData();
        }
        display();
    }

    private void display() {
        if (!ReadLater.isFixture(pending)) {
            report("No offline fixture URI");
            return;
        }
        Button read = new Button(this);
        read.setText("Read pending fixture");
        read.setContentDescription("Read pending fixture");
        read.setOnClickListener(v -> readPending());
        setContentView(read);
    }
    private void readPending() {
        try (InputStream stream = getContentResolver().openInputStream(pending)) {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] block = new byte[4096];
            int bytes = 0;
            for (int n; (n = stream.read(block)) != -1;) {
                if ((bytes += n) > 65536) throw new IllegalArgumentException("Oversized fixture");
                digest.update(block, 0, n);
            }
            StringBuilder result = new StringBuilder();
            for (byte octet : digest.digest()) result.append(String.format("%02x", octet & 255));
            report(result.toString());
        } catch (Exception ex) {
            report("Read failed: " + ex.getClass().getSimpleName());
        }
    }
    private void report(String text) {
        TextView result = new TextView(this);
        result.setText(text);
        setContentView(result);
    }
}
