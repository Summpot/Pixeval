package io.github.pixeval.mobile;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Random;

public final class CheckQuota extends Instrumentation {
    @Override public void onCreate(Bundle args) { super.onCreate(args); start(); }

    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    private static boolean save(TreePublication publication, File source) throws IOException {
        try (ParcelFileDescriptor fd = ParcelFileDescriptor.open(source, ParcelFileDescriptor.MODE_READ_ONLY)) {
            return publication.save(fd.getFd(), "application/octet-stream", true);
        }
    }
    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context context = getTargetContext();
            File folder = context.getDir("quota", 0);
            File prior = new File(folder, "art.bin"), sibling = new File(folder, "keep.bin");
            File source = new File(context.getCacheDir(), "replacement.bin");
            byte[] replacement = new byte[192 * 1024], original = {23, 42}, untouched = {17, 8};
            new Random(901).nextBytes(replacement);
            Files.write(source.toPath(), replacement);
            Files.write(prior.toPath(), original);
            Files.write(sibling.toPath(), untouched);
            Uri tree = DocumentsContract.buildTreeDocumentUri(QuotaProvider.AUTHORITY, "root");
            Uri parent = DocumentsContract.buildDocumentUriUsingTree(tree, "root");
            SharedPreferences journal = context.getSharedPreferences("test-journal", 0);
            TreePublication publication = new TreePublication(context.getContentResolver(), journal, parent, prior.getName());
            QuotaProvider.full = true;
            try {
                save(publication, source);
                throw new AssertionError("The failed write was reported as saved");
            } catch (IOException expected) {
                require(QuotaProvider.refusedWrites > 0, "The provider did not reach ENOSPC: " + expected);
            }
            require(Arrays.equals(Files.readAllBytes(prior.toPath()), original), "Prior output changed");
            require(folder.list().length == 2 && journal.getAll().isEmpty(), "Abandoned stage or journal");
            QuotaProvider.full = false;
            QuotaProvider.discardWrites = true;
            try {
                save(publication, source);
                throw new AssertionError("The provider discarded writes but replaced the original");
            } catch (IOException expected) {
                require(Arrays.equals(Files.readAllBytes(prior.toPath()), original), "Original lost after short write");
            }
            require(folder.list().length == 2 && journal.getAll().isEmpty(), "Discarded write left temporary state");
            QuotaProvider.discardWrites = false;
            require(save(publication, source), "Retry skipped");
            require(Arrays.equals(Files.readAllBytes(prior.toPath()), replacement), "Retry bytes differ");
            require(Arrays.equals(Files.readAllBytes(sibling.toPath()), untouched), "Sibling changed");
            require(folder.list().length == 2 && journal.getAll().isEmpty(), "Retry left temporary state");
            result.putString("verification", "ENOSPC retained prior bytes; retry replaced only the selected file");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable failure) {
            result.putString("error", failure.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
