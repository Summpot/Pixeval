package io.github.pixeval.tests.imagesender;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.os.Bundle;

public final class Send extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent send = new Intent(Intent.ACTION_SEND)
            .setClassName("io.github.pixeval.nativeshell", "io.github.pixeval.mobile.PixevalImageShare")
            .setType("image/png").putExtra(Intent.EXTRA_STREAM, Image.URI)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        send.setClipData(ClipData.newRawUri("fixture.png", Image.URI));
        startActivity(send);
        finish();
    }
}
