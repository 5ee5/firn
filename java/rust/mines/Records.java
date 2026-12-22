package TARGET_PACKAGE_NAME;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.os.Process;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;

/**
 * Hands this app's records to the new Firn, `rust.firn`, which asks for them when it starts.
 *
 * Any app can ask, so it answers only one signed with the same key. (A permission would do the
 * same, but only if this app was installed before the one asking.) Nothing can be changed
 * through it. android/Dockerfile puts it in the manifest.
 */
public class Records extends ContentProvider {
    @Override
    public boolean onCreate() {
        return true;
    }

    /** Each file of the records, by its name. */
    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        int signed = getContext()
                .getPackageManager()
                .checkSignatures(Binder.getCallingUid(), Process.myUid());
        if (signed != PackageManager.SIGNATURE_MATCH) {
            throw new SecurityException("Only for Firn");
        }
        if (!"records".equals(method)) {
            return null;
        }
        Bundle out = new Bundle();
        File[] files = getContext().getFilesDir().listFiles();
        if (files == null) {
            return out;
        }
        for (File file : files) {
            String name = file.getName();
            if (name.equals("progress") || name.equals("gallery") || name.startsWith("replay-")) {
                try {
                    out.putString(name, read(file));
                } catch (IOException e) {
                    // The others are still worth having.
                }
            }
        }
        return out;
    }

    private static String read(File file) throws IOException {
        byte[] bytes = new byte[(int) file.length()];
        DataInputStream in = new DataInputStream(new FileInputStream(file));
        try {
            in.readFully(bytes);
        } finally {
            in.close();
        }
        return new String(bytes, "UTF-8");
    }

    // The rest of what a provider must have. There's nothing to it.

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] args, String order) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String where, String[] args) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] args) {
        return 0;
    }
}
