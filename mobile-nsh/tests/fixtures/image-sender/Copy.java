package io.github.pixeval.tests.imagesender;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.os.Bundle;
import android.widget.Button;

public final class Copy extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Button copy = new Button(this);
        copy.setAllCaps(false);
        copy.setText("Copy test clip");
        copy.setOnClickListener(v -> {
            ClipboardManager clipboard = getSystemService(ClipboardManager.class);
            if (getIntent().getBooleanExtra("grant", false)) {
                grantUriPermission("io.github.pixeval.nativeshell", Image.URI, Intent.FLAG_GRANT_READ_URI_PERMISSION);
            }
            ClipData data = getIntent().getBooleanExtra("text", false)
                ? ClipData.newPlainText("fixture", "Pixeval clipboard test")
                : ClipData.newUri(getContentResolver(), "fixture.png", Image.URI);
            clipboard.setPrimaryClip(data);
            finish();
        });
        setContentView(copy);
    }
}
