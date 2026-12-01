package io.github.pixeval.tests.pendingreader;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import java.util.ArrayList;

/** Hands the received read grant to the recipient's own task without reading the stream. */
public final class ReadLater extends Activity {
    static boolean isFixture(Uri uri) {
        return uri != null && "content".equals(uri.getScheme()) &&
                "io.github.pixeval.tests.offline.files".equals(uri.getAuthority());
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        Uri pending = null;
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            pending = intent.getParcelableExtra(Intent.EXTRA_STREAM);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) {
            ArrayList<Uri> items = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            pending = items != null && items.size() == 1 ? items.get(0) : null;
        }
        if (isFixture(pending)) {
            startActivity(new Intent(this, PendingRead.class).setData(pending).addFlags(
                    Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION));
        }
        finish();
    }
}
