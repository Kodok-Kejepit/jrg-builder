package jrg.ide.kunci;

// JRG IDE++ — kunci pelayan 127.0.0.1: rahasia per pemasangan di folder privat aplikasi, dibaca pelayan dari
// HOME/jrg-ide-kunci dan diberikan ke halaman sebagai cookie sebelum WebView memuatnya, jadi aplikasi lain ditolak.
// Selalu ikut lewat bangun_apk.sh (ide/README.md, "Kunci pelayan").

import android.app.Activity;
import android.app.Application;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import android.webkit.CookieManager;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.security.SecureRandom;

public class Kunci extends ContentProvider {
    static final String BERKAS = "jrg-ide-kunci";

    static String baca(File f) throws IOException {
        byte[] b = new byte[64];
        int n = 0;
        try (FileInputStream m = new FileInputStream(f)) {
            int k;
            while (n < 64 && (k = m.read(b, n, 64 - n)) > 0) n += k;
        }
        String s = new String(b, 0, n, "US-ASCII");
        return s.matches("[0-9a-f]{64}") ? s : null;
    }

    static String kunci(Context c) throws IOException {
        File f = new File(c.getFilesDir(), BERKAS);
        String ada = f.isFile() ? baca(f) : null;
        if (ada != null) return ada;
        byte[] acak = new byte[32];
        new SecureRandom().nextBytes(acak);
        StringBuilder s = new StringBuilder();
        for (byte x : acak) s.append(String.format("%02x", x & 0xff));
        // Lewat berkas sementara: pelayan tidak pernah membaca kunci yang baru separuh tertulis.
        File t = new File(c.getFilesDir(), BERKAS + ".baru");
        try (FileOutputStream k = new FileOutputStream(t)) { k.write(s.toString().getBytes("US-ASCII")); }
        if (!t.renameTo(f)) throw new IOException("tidak bisa menulis " + f);
        return s.toString();
    }

    static int port(Context c) throws PackageManager.NameNotFoundException {
        ApplicationInfo ai = c.getPackageManager().getApplicationInfo(c.getPackageName(), PackageManager.GET_META_DATA);
        return Integer.parseInt(String.valueOf(ai.metaData.get("jrg.port")));
    }

    static void pasang(Activity a) {
        try {
            CookieManager m = CookieManager.getInstance();
            m.setAcceptCookie(true);
            m.setCookie("http://127.0.0.1:" + port(a) + "/", "jrgkunci=" + kunci(a) + "; Path=/; HttpOnly; SameSite=Strict");
            m.flush();
        } catch (Exception e) { Log.e("jrg-ide", "kunci pelayan tidak terpasang", e); }
    }

    // `onActivityCreated` dipanggil dari dalam super.onCreate, sebelum aktivitas membuat WebView dan program.
    @Override
    public boolean onCreate() {
        Application app = (Application) getContext().getApplicationContext();
        app.registerActivityLifecycleCallbacks(new Application.ActivityLifecycleCallbacks() {
            public void onActivityCreated(Activity a, Bundle b) { pasang(a); }
            public void onActivityStarted(Activity a) {}
            public void onActivityResumed(Activity a) {}
            public void onActivityPaused(Activity a) {}
            public void onActivityStopped(Activity a) {}
            public void onActivitySaveInstanceState(Activity a, Bundle b) {}
            public void onActivityDestroyed(Activity a) {}
        });
        return true;
    }

    public Cursor query(Uri u, String[] p, String s, String[] a, String o) { return null; }
    public String getType(Uri u) { return null; }
    public Uri insert(Uri u, ContentValues v) { return null; }
    public int delete(Uri u, String s, String[] a) { return 0; }
    public int update(Uri u, ContentValues v, String s, String[] a) { return 0; }
}
