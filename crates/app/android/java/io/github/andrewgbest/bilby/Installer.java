// Installing an APK through Android's own installer (a PackageInstaller session), for
// the native app, which cannot receive the broadcast Android answers with.
//
// Built into android/installer.dex by scripts/android-dex.sh, which
// scripts/android-finish.py puts in the package as its code. [Run in an Android 14 emulator.]
package io.github.andrewgbest.bilby;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.view.WindowManager;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

public class Installer extends BroadcastReceiver {
    static final String ACTION = "io.github.andrewgbest.bilby.INSTALL_STATUS";
    /** The name of the word an answer must carry, and the word: made anew at each start. */
    static final String WORD = "io.github.andrewgbest.bilby.WORD";
    static final String SECRET = new java.math.BigInteger(128, new java.security.SecureRandom()).toString(16);
    /** Not answered yet. */
    public static final int WAITING = -999;
    /** Android is asking the person; the answer follows. */
    public static final int ASKING = -1;
    /**
     * Android wants to ask the person, but Crumpet Market was not on screen, where Android
     * lets no app open a window: its question waits in a notification, and is shown
     * when Crumpet Market is back (see `nudge`).
     */
    public static final int ASK_LATER = -2;
    /** Sessions for removing an app are numbered apart from installs, from here down. */
    static int removals = -1000;

    static final Map<Integer, Intent> CONFIRM = new ConcurrentHashMap<>();

    static final Map<Integer, Integer> STATUS = new ConcurrentHashMap<>();
    static final Map<Integer, String> MESSAGE = new ConcurrentHashMap<>();
    static boolean listening;

    /** May this app install others? If not, and `open`, Android's setting for it is opened. */
    public static boolean allowed(Activity activity, boolean open) {
        if (Build.VERSION.SDK_INT < 26 || activity.getPackageManager().canRequestPackageInstalls()) {
            return true;
        }
        if (!open) {
            return false;
        }
        Intent setting = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + activity.getPackageName()));
        setting.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        activity.startActivity(setting);
        return false;
    }

    /** Write the APK at `path` into a session and commit it. Returns the session. */
    public static int install(Activity activity, String path) throws IOException {
        Context app = activity.getApplicationContext();
        listen(app);
        PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        File file = new File(path);
        params.setSize(file.length());
        int id = installer.createSession(params);
        PackageInstaller.Session session = installer.openSession(id);
        try {
            InputStream in = new FileInputStream(file);
            OutputStream out = session.openWrite("base.apk", 0, file.length());
            try {
                byte[] buffer = new byte[65536];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
                session.fsync(out);
            } finally {
                out.close();
                in.close();
            }
            // Only this app hears the answer, and it carries a word only this run of
            // Crumpet Market knows: before Android 13 any app may send this receiver something,
            // and what it sends must not be taken for Android's answer.
            Intent answer = new Intent(ACTION).setPackage(app.getPackageName()).putExtra(WORD, SECRET);
            int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            PendingIntent pending = PendingIntent.getBroadcast(app, id, answer, flags);
            STATUS.put(id, WAITING);
            session.commit(pending.getIntentSender());
        } catch (IOException | RuntimeException e) {
            session.abandon();
            throw e;
        } finally {
            session.close();
        }
        return id;
    }

    /** PackageInstaller's status for the session (0 installed), ASKING, or WAITING. */
    public static int status(int id) {
        Integer status = STATUS.get(id);
        return status == null ? WAITING : status;
    }

    /** What Android said, when it said anything. */
    public static String message(int id) {
        String message = MESSAGE.get(id);
        return message == null ? "" : message;
    }

    /** Is Crumpet Market on screen? Only then may it open Android's question itself. */
    public static boolean foreground() {
        ActivityManager.RunningAppProcessInfo info = new ActivityManager.RunningAppProcessInfo();
        ActivityManager.getMyMemoryState(info);
        return info.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND;
    }

    /**
     * Called while the answer is awaited. A question that waited for Crumpet Market to be
     * on screen is shown now that it is. Returns the status, as `status` does.
     */
    public static int nudge(Activity activity, int id) {
        // On screen and with the window's focus: Android's question, a window over
        // Crumpet Market's, takes the focus while it is up (being in front is not
        // enough to tell: a process under a question still counts as in front).
        boolean front = foreground() && activity.hasWindowFocus();
        if (status(id) == ASK_LATER && front) {
            showAgain(activity, id);
        } else if (status(id) == ASKING && front && !answered(activity, id)) {
            // Android's question is up, yet Crumpet Market is in front of it: the person
            // came back to it (its icon, Recents) and the question went behind. After a
            // moment (the question takes one to come up) it is shown again.
            long now = android.os.SystemClock.uptimeMillis();
            if (frontSince == 0) {
                frontSince = now;
            } else if (now - frontSince > 2500) {
                frontSince = 0;
                showAgain(activity, id);
            }
        } else {
            frontSince = 0;
        }
        return status(id);
    }

    /**
     * Has the person said yes already? Android then works on the install, and tells
     * Crumpet Market only a few seconds later: asked again in between, they were asked
     * to update the app they had just installed. Android's own record of the session
     * says it sooner: it moves on once they have agreed, and is gone when all is done.
     * (Removing an app has no such record.) [Seen on the Lab's Android 17 phone.]
     */
    static boolean answered(Activity activity, int id) {
        Float asked = ASKED_AT.get(id);
        if (id < 0 || asked == null) {
            return false;
        }
        PackageInstaller.SessionInfo session = activity.getPackageManager().getPackageInstaller().getSessionInfo(id);
        return session == null || session.getProgress() > asked;
    }

    /** How far Android was with each session when it asked. */
    static final Map<Integer, Float> ASKED_AT = new ConcurrentHashMap<>();

    /** Since when Crumpet Market has been in front of a question that is up (0: it is not). */
    static long frontSince;

    /** Show Android's question for this session again (the person put it away). */
    public static boolean showAgain(Activity activity, int id) {
        Intent confirm = CONFIRM.get(id);
        if (confirm == null) {
            return false;
        }
        Notices.done(activity, id);
        STATUS.put(id, ASKING);
        activity.startActivity(confirm);
        return true;
    }

    /** The person gave up waiting: the session is thrown away and counts as turned down. */
    public static void cancel(Activity activity, int id) {
        Notices.done(activity, id);
        CONFIRM.remove(id);
        STATUS.put(id, PackageInstaller.STATUS_FAILURE_ABORTED);
        if (id >= 0) {
            try {
                activity.getPackageManager().getPackageInstaller().abandonSession(id);
            } catch (RuntimeException e) {
                // Already over, or never begun: nothing is left to throw away.
            }
        }
    }

    /** The package an APK file holds ("org.example.app"), or "" where it cannot be read. */
    public static String packageOf(Activity activity, String path) {
        PackageInfo info = activity.getPackageManager().getPackageArchiveInfo(path, 0);
        return info == null || info.packageName == null ? "" : info.packageName;
    }

    /**
     * Ask Android to remove an app; the person is asked first (Android's own question).
     * Returns the number to ask `status` with.
     */
    public static int uninstall(Activity activity, String name) {
        Context app = activity.getApplicationContext();
        listen(app);
        int id;
        synchronized (Installer.class) {
            id = removals--;
        }
        Intent answer = new Intent(ACTION).setPackage(app.getPackageName()).putExtra(WORD, SECRET).putExtra(PackageInstaller.EXTRA_SESSION_ID, id);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        PendingIntent pending = PendingIntent.getBroadcast(app, id, answer, flags);
        STATUS.put(id, WAITING);
        activity.getPackageManager().getPackageInstaller().uninstall(name, pending.getIntentSender());
        return id;
    }

    /**
     * Start an installed app: a TV's own way in first on a TV (its leanback entry), else
     * the launcher's. False where it has neither (a service, a keyboard).
     */
    public static boolean launch(Activity activity, String name, boolean start) {
        PackageManager manager = activity.getPackageManager();
        Intent intent = null;
        if (manager.hasSystemFeature("android.software.leanback")) {
            intent = manager.getLeanbackLaunchIntentForPackage(name);
        }
        if (intent == null) {
            intent = manager.getLaunchIntentForPackage(name);
        }
        if (intent == null) {
            return false;
        }
        if (start) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            activity.startActivity(intent);
        }
        return true;
    }

    /**
     * Keep Android's own keyboard away from Crumpet Market's window (on a TV, which has a
     * keyboard of its own for the remote), or let it come again. A real keyboard still
     * types: its keys reach the window as before.
     */
    public static void systemKeyboard(final Activity activity, final boolean allowed) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (allowed) {
                    activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
                } else {
                    activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
                }
            }
        });
    }

    /** The device's features, one per line ("android.software.leanback"). */
    public static String features(Activity activity) {
        StringBuilder all = new StringBuilder();
        for (android.content.pm.FeatureInfo feature : activity.getPackageManager().getSystemAvailableFeatures()) {
            if (feature.name != null) {
                all.append(feature.name).append('\n');
            }
        }
        return all.toString();
    }

    /** Is this app installed and switched on (Google Play, say, which a device may lack)? */
    public static boolean enabled(Activity activity, String name) {
        try {
            return activity.getPackageManager().getApplicationInfo(name, 0).enabled;
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    static synchronized void listen(Context app) {
        if (!listening) {
            IntentFilter filter = new IntentFilter(ACTION);
            if (Build.VERSION.SDK_INT >= 33) {
                app.registerReceiver(new Installer(), filter, Context.RECEIVER_NOT_EXPORTED);
            } else {
                app.registerReceiver(new Installer(), filter);
            }
            listening = true;
        }
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        int id = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1);
        // Not Android answering about an install Crumpet Market began: not acted on.
        if (!SECRET.equals(intent.getStringExtra(WORD)) || !STATUS.containsKey(id)) {
            return;
        }
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            // Android's own screen asking the person: shown now, where Crumpet Market
            // is on screen. Away from it Android would quietly refuse to open it
            // ("background activity launch blocked") and the install would wait for
            // ever: a notification asks instead, and it is shown on coming back.
            Intent confirm = (Intent) intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm == null) {
                STATUS.put(id, ASKING);
                return;
            }
            confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            CONFIRM.put(id, confirm);
            PackageInstaller.SessionInfo session = id < 0 ? null : context.getPackageManager().getPackageInstaller().getSessionInfo(id);
            if (session != null) {
                ASKED_AT.put(id, session.getProgress());
            }
            if (foreground()) {
                STATUS.put(id, ASKING);
                context.startActivity(confirm);
            } else {
                STATUS.put(id, ASK_LATER);
                Notices.confirm(context, id, confirm);
            }
            return;
        }
        Notices.done(context, id);
        CONFIRM.remove(id);
        String message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
        if (message != null) {
            MESSAGE.put(id, message);
        }
        STATUS.put(id, status);
    }
}
