package io.github.pixeval.mobile;

import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.UriPermission;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.webkit.MimeTypeMap;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/** Keeps each profile's chosen tree in private storage; Android owns the grants. */
public final class PixevalFolder {
    private static final int ACCESS = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
    private static SharedPreferences settings(Context context) {
        return context.getSharedPreferences("pixeval-export-trees", Context.MODE_PRIVATE);
    }
    public static Intent picker() {
        return new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(ACCESS |
            Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION | Intent.FLAG_GRANT_PREFIX_URI_PERMISSION);
    }
    private static Uri root(Uri tree) {
        return DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
    }
    static String name(ContentResolver resolver, Uri document) throws IOException {
        try (Cursor c = resolver.query(document, new String[]{Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (c == null || !c.moveToFirst()) throw new IOException("Folder not available");
            return c.getString(0);
        }
    }
    private static boolean granted(ContentResolver resolver, Uri tree) {
        for (UriPermission p : resolver.getPersistedUriPermissions())
            if (p.getUri().equals(tree) && p.isReadPermission() && p.isWritePermission()) return true;
        return false;
    }
    private static void releaseUnused(Context context, String uri) {
        if (uri == null || settings(context).getAll().containsValue(uri)) return;
        try { context.getContentResolver().releasePersistableUriPermission(Uri.parse(uri), ACCESS); }
        catch (SecurityException ignored) { /* Already revoked by the provider. */ }
    }
    public static synchronized void select(Context context, String profile, Intent result) throws IOException {
        Uri tree = result.getData();
        if (tree == null || !DocumentsContract.isTreeUri(tree) || (result.getFlags() & ACCESS) != ACCESS)
            throw new IOException("Read/write tree grant missing");
        ContentResolver resolver = context.getContentResolver();
        resolver.takePersistableUriPermission(tree, ACCESS);
        try {
            String title = name(resolver, root(tree));
            SharedPreferences prefs = settings(context);
            String old = prefs.getString(profile, null);
            SharedPreferences.Editor update = prefs.edit().putString(profile, tree.toString()).putString(profile + "-name", title);
            if (!tree.toString().equals(old)) update.remove(profile + "-auto");
            if (!update.commit())
                throw new IOException("Cannot save folder");
            releaseUnused(context, old);
        } finally { releaseUnused(context, tree.toString()); }
    }
    public static synchronized void forget(Context context, String profile) throws IOException {
        SharedPreferences prefs = settings(context);
        String old = prefs.getString(profile, null);
        if (!prefs.edit().remove(profile).remove(profile + "-name").remove(profile + "-auto").commit()) throw new IOException("Cannot forget folder");
        releaseUnused(context, old);
    }
    public static synchronized String automaticTree(Context context, String profile) {
        SharedPreferences prefs = settings(context);
        return prefs.getBoolean(profile + "-auto", false) ? prefs.getString(profile, "") : "";
    }

    public static synchronized void setAutomatic(Context context, String profile, boolean enabled) throws IOException {
        if (enabled && !status(context, profile).startsWith("+")) throw new IOException("Directory is unavailable");
        if (!settings(context).edit().putBoolean(profile + "-auto", enabled).commit())
            throw new IOException("Cannot update automatic saving");
    }

    public static synchronized String status(Context context, String profile) {
        SharedPreferences prefs = settings(context);
        String value = prefs.getString(profile, null);
        if (value == null) return "";
        Uri tree = Uri.parse(value);
        ContentResolver resolver = context.getContentResolver();
        if (granted(resolver, tree)) {
            try { return "+" + name(resolver, root(tree)); }
            catch (Exception ignored) { /* Removed, offline, or no longer authorized. */ }
        }
        return "-" + prefs.getString(profile + "-name", "");
    }
    private static Uri directory(ContentResolver resolver, Uri tree, Uri parent, String segment) throws IOException {
        String parentId = DocumentsContract.getDocumentId(parent);
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        String[] columns = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE};
        try (Cursor c = resolver.query(children, columns, null, null, null)) {
            if (c == null) throw new IOException("Cannot list destination folder");
            while (c.moveToNext()) {
                if (!segment.equals(c.getString(1))) continue;
                if (!Document.MIME_TYPE_DIR.equals(c.getString(2))) throw new IOException("A file occupies the folder name");
                return DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(0));
            }
        }
        Uri created = DocumentsContract.createDocument(resolver, parent, Document.MIME_TYPE_DIR, segment);
        if (created == null || !segment.equals(name(resolver, created))) throw new IOException("Cannot create the requested folder");
        return created;
    }

    private static Uri parent(Context context, String profile, String relative) throws IOException {
        String value = settings(context).getString(profile, null);
        if (value == null) throw new IOException("Folder not selected");
        Uri tree = Uri.parse(value);
        ContentResolver resolver = context.getContentResolver();
        if (!granted(resolver, tree)) throw new IOException("Folder grant expired");
        String[] parts = relative.split("/", -1);
        for (String part : parts) {
            if (part.isEmpty() || part.equals(".") || part.equals("..") || part.indexOf('\\') >= 0)
                throw new IOException("Invalid relative path");
        }
        Uri parent = root(tree);
        for (int index = 0; index < parts.length - 1; index++) parent = directory(resolver, tree, parent, parts[index]);
        return parent;
    }
    private static String mime(String filename) {
        int dot = filename.lastIndexOf('.');
        String ext = dot > 0 ? filename.substring(dot + 1).toLowerCase(Locale.ROOT) : "";
        String known = "md".equals(ext) ? "text/markdown" : MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return known == null ? "application/octet-stream" : known;
    }
    public static synchronized boolean publish(Context context, String profile, int fd, String relative, boolean overwrite) throws IOException {
        Uri parent = parent(context, profile, relative);
        String title = relative.substring(relative.lastIndexOf('/') + 1);
        TreePublication writer = new TreePublication(context.getContentResolver(),
            context.getSharedPreferences("pixeval-tree-recovery", Context.MODE_PRIVATE), parent, title);
        return writer.save(fd, mime(title), overwrite);
    }
    /** Adds a new child. A provider must never redirect this write onto an existing document. */
    public static synchronized String append(Context context, String profile, int fd, String relative) throws IOException {
        Uri parent = parent(context, profile, relative);
        String filename = relative.substring(relative.lastIndexOf('/') + 1);
        ContentResolver resolver = context.getContentResolver();
        String folder = DocumentsContract.getDocumentId(parent);
        Set<String> names = new HashSet<>(), ids = new HashSet<>();
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(parent, folder);
        try (Cursor c = resolver.query(children, new String[]{Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (c == null) throw new IOException("Cannot list destination");
            while (c.moveToNext()) { ids.add(c.getString(0)); names.add(c.getString(1).toLowerCase(Locale.ROOT)); }
        }
        int dot = filename.lastIndexOf('.');
        String base = dot > 0 ? filename.substring(0,dot) : filename, ext = dot > 0 ? filename.substring(dot) : "";
        String title = filename;
        for (int i=2; names.contains(title.toLowerCase(Locale.ROOT)); ++i) title = base + " (" + i + ")" + ext;
        Uri child = DocumentsContract.createDocument(resolver, parent, mime(filename), title);
        if (child == null || ids.contains(DocumentsContract.getDocumentId(child))) throw new IOException("Provider did not create a new file");
        boolean complete = false;
        try {
            String actual = name(resolver, child);
            try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(ParcelFileDescriptor.fromFd(fd));
                 OutputStream out = resolver.openOutputStream(child, "w")) {
                if (out == null) throw new IOException("Cannot open destination");
                byte[] buffer = new byte[64 * 1024];
                int count;
                while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
            }
            complete=true;
            return relative.substring(0, relative.length() - filename.length()) + actual;
        } finally {
            if (!complete) {
                try { DocumentsContract.deleteDocument(resolver, child); } catch (Exception ignored) {}
            }
        }
    }
}
