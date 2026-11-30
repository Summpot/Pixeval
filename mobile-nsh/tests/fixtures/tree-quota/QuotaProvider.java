package io.github.pixeval.mobile;

import android.database.Cursor;
import android.database.MatrixCursor;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.ParcelFileDescriptor;
import android.os.ProxyFileDescriptorCallback;
import android.os.storage.StorageManager;
import android.provider.DocumentsProvider;
import android.provider.DocumentsContract.Document;
import android.system.ErrnoException;
import android.system.OsConstants;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

public final class QuotaProvider extends DocumentsProvider {
    static final String AUTHORITY = "io.github.pixeval.tests.treequota.docs";
    static volatile boolean full;
    static volatile boolean discardWrites;
    static volatile int refusedWrites;
    private File root;
    private Handler handler;

    @Override public boolean onCreate() {
        root = getContext().getDir("quota", 0);
        HandlerThread thread = new HandlerThread("Fixture storage");
        thread.start();
        handler = new Handler(thread.getLooper());
        return true;
    }

    private File child(String name) throws FileNotFoundException {
        if (name == null || name.equals(".") || name.equals("..") || name.contains("/") || name.isEmpty() || name.equals("root"))
            throw new FileNotFoundException("Invalid child");
        return new File(root, name);
    }

    private void row(MatrixCursor cursor, File file) {
        MatrixCursor.RowBuilder row = cursor.newRow();
        for (String key : cursor.getColumnNames()) {
            switch (key) {
                case Document.COLUMN_DOCUMENT_ID: row.add(file.equals(root) ? "root" : file.getName()); break;
                case Document.COLUMN_DISPLAY_NAME: row.add(file.getName()); break;
                case Document.COLUMN_MIME_TYPE: row.add(file.equals(root) ? Document.MIME_TYPE_DIR : "application/octet-stream"); break;
                default: row.add(null);
            }
        }
    }

    @Override public Cursor queryRoots(String[] columns) { return new MatrixCursor(columns); }
    @Override public Cursor queryDocument(String id, String[] columns) throws FileNotFoundException {
        MatrixCursor result = new MatrixCursor(columns);
        File file = id.equals("root") ? root : child(id);
        if (!file.exists()) throw new FileNotFoundException(id);
        row(result, file);
        return result;
    }
    @Override public boolean isChildDocument(String parent, String id) { return parent.equals("root") && !id.equals("root"); }
    @Override public Cursor queryChildDocuments(String parent, String[] columns, String sort) throws FileNotFoundException {
        if (!parent.equals("root")) throw new FileNotFoundException(parent);
        MatrixCursor result = new MatrixCursor(columns);
        File[] files = root.listFiles();
        if (files == null) throw new FileNotFoundException(parent);
        for (File file : files) row(result, file);
        return result;
    }
    @Override public String createDocument(String parent, String mime, String name) throws FileNotFoundException {
        try {
            if (parent.equals("root") && child(name).createNewFile()) return name;
        } catch (IOException e) { throw new FileNotFoundException(e.toString()); }
        throw new FileNotFoundException(name);
    }
    @Override public String renameDocument(String id, String name) throws FileNotFoundException {
        File to = child(name);
        if (to.exists() || !child(id).renameTo(to)) throw new FileNotFoundException(name);
        return name;
    }
    @Override public void deleteDocument(String id) throws FileNotFoundException {
        if (!child(id).delete()) throw new FileNotFoundException(id);
    }
    @Override public ParcelFileDescriptor openDocument(String id, String mode, CancellationSignal cancel) throws FileNotFoundException {
        File target = child(id);
        if (!target.isFile()) throw new FileNotFoundException(id);
        int flags = ParcelFileDescriptor.parseMode(mode);
        if ((full || discardWrites) && mode.contains("w")) {
            try {
                return getContext().getSystemService(StorageManager.class).openProxyFileDescriptor(flags, new ProxyFileDescriptorCallback() {
                    @Override public long onGetSize() { return 0; }
                    @Override public int onWrite(long offset, int size, byte[] data) throws ErrnoException {
                        if (discardWrites) return size;
                        ++refusedWrites;
                        throw new ErrnoException("write", OsConstants.ENOSPC);
                    }
                    @Override public void onRelease() {}
                }, handler);
            } catch (IOException e) { throw new FileNotFoundException(e.toString()); }
        }
        return ParcelFileDescriptor.open(target, flags);
    }
}
