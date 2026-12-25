// A foreground service, there while Crumpet Market downloads or installs something, with
// its notification. Without one, Android 14 and newer freeze an app about ten seconds
// after it leaves the screen, and a download stopped as soon as the person pressed
// Home. The work itself is done by Crumpet Market's own threads; this only says it is
// going on, which keeps Android from freezing them.
//
// Declared in the manifest by scripts/android-finish.py; built into android/installer.dex
// with the rest (scripts/android-dex.sh), which that script puts in the package as its code.
// [Run on the Lab's Android 14-16 and Google TV images; not on a real device.]
package io.github.andrewgbest.bilby;

import android.app.Activity;
import android.app.Notification;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

public class Working extends Service {
    static String title = "";
    static String text = "";
    static int percent = -1;
    /** Started, and not yet stopped. */
    static volatile boolean running;

    /**
     * Something is under way, or its progress moved: the service starts (from the
     * activity, while it is on screen, as Android asks) or its notification is
     * brought up to date. False where it could not start (a package built without the
     * service, say): the work goes on, but may stop when the person leaves.
     */
    public static boolean show(Activity activity, String what, String detail, int done) {
        title = what;
        text = detail;
        percent = done;
        // Already there: only its notification changes. (Starting it again from the
        // background, as each step would, is refused since Android 12.)
        if (running) {
            android.app.NotificationManager manager = Notices.manager(activity);
            if (manager != null) {
                manager.notify(Notices.WORKING, Notices.working(activity, title, text, percent));
            }
            return true;
        }
        try {
            Intent intent = new Intent(activity, Working.class);
            if (Build.VERSION.SDK_INT >= 26) {
                activity.startForegroundService(intent);
            } else {
                activity.startService(intent);
            }
            return true;
        } catch (RuntimeException e) {
            // Not declared, or Android refused it (away from the screen): the
            // notification is not there, and nothing else changes.
            return false;
        }
    }

    /** Nothing is under way any more: the notification goes with the service. */
    public static void stop(Activity activity) {
        try {
            activity.stopService(new Intent(activity, Working.class));
        } catch (RuntimeException e) {
            // Never started.
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        Notification notice = Notices.working(this, title, text, percent);
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(Notices.WORKING, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(Notices.WORKING, notice);
        }
        running = true;
        // Not started again by Android if it is ever stopped: the work is the app's.
        return START_NOT_STICKY;
    }

    /**
     * Android's limit for such a service is up (six hours in a day, for an app built for
     * Android 15 or newer): it must stop within seconds, or Android ends the app. The
     * work goes on while Crumpet Market is on screen. [Not run into.]
     */
    @Override
    public void onTimeout(int startId, int type) {
        stopSelf();
    }

    @Override
    public void onDestroy() {
        running = false;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
