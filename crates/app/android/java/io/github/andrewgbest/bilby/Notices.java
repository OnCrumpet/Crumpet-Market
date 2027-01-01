// Crumpet Market's notifications: what it is downloading or installing while the person
// is elsewhere (the foreground service's, see Working.java), and Android's question
// about an install that came while Crumpet Market was not on screen.
//
// Built into android/installer.dex with the rest (scripts/android-dex.sh).
// [Run on the Lab's Android TV and phone images; not on a real device.]
package io.github.andrewgbest.bilby;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;

public class Notices {
    /** The channel for work under way: quiet, as a download's is. */
    static final String WORK = "work";
    /** The channel for what waits for the person: it may make a sound. */
    static final String ASK = "ask";
    /** The channel for what plays (Playing.java): as quiet. */
    static final String PLAY = "play";
    /** The notification of work under way (one at a time). */
    static final int WORKING = 1;
    /** The notification of what plays. */
    static final int PLAYING = 2;
    /** The words of the channels, in the person's language (set by Rust; English until then). */
    static String workName = "Downloads and installs";
    static String askName = "Installs waiting for you";
    static String playName = "Radio and podcasts";
    static String askTitle = "Confirm the install";
    static String askText = "Android asks whether to install it. Tap to answer.";

    /** Words for the channels and the question, in the person's language. */
    public static void words(String work, String ask, String title, String text) {
        workName = work;
        askName = ask;
        askTitle = title;
        askText = text;
    }

    /** The channel of what plays, in the person's language. */
    public static void playWord(String play) {
        playName = play;
    }

    static NotificationManager manager(Context context) {
        NotificationManager manager = (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (Build.VERSION.SDK_INT >= 26 && manager != null) {
            manager.createNotificationChannel(new NotificationChannel(WORK, workName, NotificationManager.IMPORTANCE_LOW));
            manager.createNotificationChannel(new NotificationChannel(ASK, askName, NotificationManager.IMPORTANCE_HIGH));
            manager.createNotificationChannel(new NotificationChannel(PLAY, playName, NotificationManager.IMPORTANCE_LOW));
        }
        return manager;
    }

    @SuppressWarnings("deprecation")
    static Notification.Builder builder(Context context, String channel) {
        return Build.VERSION.SDK_INT >= 26 ? new Notification.Builder(context, channel) : new Notification.Builder(context);
    }

    /**
     * Since Android 13 a notification needs the person's leave. Asked once, from the
     * activity, the first time there is something to show; a "no" is kept by Android.
     */
    public static void askLeave(Activity activity) {
        if (Build.VERSION.SDK_INT >= 33
                && activity.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 7);
        }
    }

    /** Crumpet Market itself, brought back to the front by a tap. */
    static PendingIntent backToMarket(Context context) {
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (open == null) {
            return null;
        }
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    /** What is under way, for the foreground service's notification. */
    static Notification working(Context context, String title, String text, int percent) {
        manager(context);
        Notification.Builder builder = builder(context, WORK)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(title)
                .setContentText(text)
                .setOngoing(true)
                .setOnlyAlertOnce(true);
        if (percent >= 0) {
            builder.setProgress(100, percent, false);
        } else {
            builder.setProgress(0, 0, true);
        }
        PendingIntent back = backToMarket(context);
        if (back != null) {
            builder.setContentIntent(back);
        }
        return builder.build();
    }

    /**
     * Android's question about an install, waiting: a tap opens it (a tap on a
     * notification is the person's own doing, which Android lets open a window).
     */
    static void confirm(Context context, int id, Intent question) {
        NotificationManager manager = manager(context);
        if (manager == null) {
            return;
        }
        PendingIntent tap = PendingIntent.getActivity(context, id, question,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Notification notice = builder(context, ASK)
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle(askTitle)
                .setContentText(askText)
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build();
        manager.notify(100 + (id & 0xffff), notice);
    }

    /** The question for this session is answered, or no longer asked. */
    static void done(Context context, int id) {
        NotificationManager manager = (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (manager != null) {
            manager.cancel(100 + (id & 0xffff));
        }
    }
}
