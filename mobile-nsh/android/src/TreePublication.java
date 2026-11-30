package io.github.pixeval.mobile;

import android.content.ContentResolver;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.util.Base64;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;

/** Publishes a completed queue file in a granted tree. The caller serializes changes to that tree. */
final class TreePublication {
    private final ContentResolver resolver;
    private final SharedPreferences journal;
    private final Uri parent;
    private final String title;
    private final String key;

    TreePublication(ContentResolver resolver, SharedPreferences journal, Uri parent, String title) {
        this.resolver = resolver;
        this.journal = journal;
        this.parent = parent;
        this.title = title;
        this.key = parent.toString() + "/" + Uri.encode(title) + "/";
    }

    private Set<String> existingIds() throws IOException {
        Set<String> ids = new HashSet<>();
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(parent, DocumentsContract.getDocumentId(parent));
        try (Cursor c = resolver.query(children, new String[]{Document.COLUMN_DOCUMENT_ID}, null, null, null)) {
            if (c == null) throw new IOException("Cannot list folder");
            while (c.moveToNext()) ids.add(c.getString(0));
        }
        return ids;
    }

    private Uri find(String wanted) throws IOException {
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(parent, DocumentsContract.getDocumentId(parent));
        String[] columns = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE};
        Uri found = null;
        try (Cursor c = resolver.query(children, columns, null, null, null)) {
            if (c == null) throw new IOException("Cannot list folder");
            while (c.moveToNext()) {
                if (!wanted.equals(c.getString(1))) continue;
                if (found != null || Document.MIME_TYPE_DIR.equals(c.getString(2)))
                    throw new IOException("Ambiguous document name or folder conflict");
                found = DocumentsContract.buildDocumentUriUsingTree(parent, c.getString(0));
            }
        }
        return found;
    }

    private void rename(Uri from, String to, String journalEntry) throws IOException {
        if (find(to) != null) throw new IOException("Destination changed");
        String original = PixevalFolder.name(resolver, from);
        Set<String> existing = existingIds();
        existing.remove(DocumentsContract.getDocumentId(from));
        Uri moved = DocumentsContract.renameDocument(resolver, from, to);
        if (moved == null) throw new IOException("Provider cannot rename the document");
        if (existing.contains(DocumentsContract.getDocumentId(moved)))
            throw new IOException("Provider returned an unrelated document");
        String actual = PixevalFolder.name(resolver, moved);
        if (original.equals(actual)) throw new IOException("Provider did not rename the document");
        if (!to.equals(actual)) {
            persist(journal.edit().putString(key + journalEntry, actual));
            throw new IOException("Provider cannot preserve the requested name");
        }
    }

    private void remove(Uri doc) throws IOException {
        if (doc != null && !DocumentsContract.deleteDocument(resolver, doc)) throw new IOException("Cannot remove temporary file");
    }

    private static String transfer(InputStream in, OutputStream out) throws IOException {
        if (in == null) throw new IOException("Cannot open source");
        MessageDigest digest;
        try { digest = MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException e) { throw new AssertionError(e); }
        byte[] buffer = new byte[64 * 1024];
        for (int n; (n = in.read(buffer)) != -1;) {
            digest.update(buffer, 0, n);
            if (out != null) out.write(buffer, 0, n);
        }
        return Base64.encodeToString(digest.digest(), Base64.NO_WRAP);
    }

    private static void persist(SharedPreferences.Editor edit) throws IOException {
        if (!edit.commit()) throw new IOException("Cannot persist file recovery state");
    }

    private void clear() throws IOException {
        persist(journal.edit().remove(key+"stage").remove(key+"backup").remove(key+"digest"));
    }

    private void recover() throws IOException {
        String stage = journal.getString(key+"stage", null);
        if (stage == null) return;
        String backup = journal.getString(key+"backup", null);
        if (backup == null || backup.equals(stage) || backup.equals(title) || stage.equals(title))
            throw new IOException("Conflicting recovery names");
        Uri prior = find(backup);
        Uri fresh = find(stage);
        if (prior != null) {
            Uri destination = find(title);
            if (destination == null) {
                rename(prior, title, "backup");
            } else {
                String digest = journal.getString(key+"digest", "");
                try (InputStream in = resolver.openInputStream(destination)) {
                    if (fresh != null || !digest.equals(transfer(in, null)))
                        throw new IOException("Destination changed during recovery; previous file retained as " + backup);
                }
                remove(prior);
            }
        }
        remove(fresh);
        clear();
    }

    boolean save(int fd, String mime, boolean overwrite) throws IOException {
        recover();
        Uri previous = find(title);
        if (previous != null && !overwrite) return false;

        String suffix = title.lastIndexOf('.') > 0 ? title.substring(title.lastIndexOf('.')) : "";
        String marker = UUID.randomUUID().toString();
        String stage = "pixeval-stage-" + marker + suffix;
        String backup = "pixeval-previous-" + marker + suffix;
        if (find(stage) != null || find(backup) != null) throw new IOException("Temporary name already in use");
        Set<String> priorIds = existingIds();
        persist(journal.edit().putString(key+"stage", stage).putString(key+"backup", backup));
        try {
            Uri staged = DocumentsContract.createDocument(resolver, parent, mime, stage);
            if (staged == null || priorIds.contains(DocumentsContract.getDocumentId(staged))) throw new IOException("Cannot stage this file");
            String actual = PixevalFolder.name(resolver, staged);
            if (!stage.equals(actual)) {
                persist(journal.edit().putString(key+"stage", actual));
                throw new IOException("The provider changed the temporary file name");
            }
            String checksum;
            try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(ParcelFileDescriptor.fromFd(fd));
                 OutputStream out = resolver.openOutputStream(staged, "w")) {
                if (out == null) throw new IOException("Cannot open the staging file");
                checksum = transfer(in, out);
            }
            // Providers may acknowledge writes that never reach the document.
            // Verify the closed staging file before moving an existing copy.
            try (InputStream saved = resolver.openInputStream(staged)) {
                if (!checksum.equals(transfer(saved, null)))
                    throw new IOException("The provider did not retain the complete file");
            }
            persist(journal.edit().putString(key+"digest", checksum));
            if (previous != null) rename(previous, backup, "backup");
            rename(staged, title, "stage");
            if (previous != null) remove(find(backup));
            clear();
            return true;
        } catch (IOException | RuntimeException failure) {
            try { recover(); } catch (Exception recovery) { failure.addSuppressed(recovery); }
            throw failure;
        }
    }
}
