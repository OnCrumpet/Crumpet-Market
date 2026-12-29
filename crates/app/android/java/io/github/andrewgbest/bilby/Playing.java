// A foreground service, there while Crumpet Market plays a station or an episode, with
// its notification: without one, Android 14 and newer freeze an app about ten seconds
// after it leaves the screen, and the sound with it. The sound itself is played by
// Crumpet Market's own threads.
//
// It has a media session too, so that a headset's button, the lock screen, a TV's
// remote and Android's own media controls pause it and stop it. What was pressed is kept
// here until Crumpet Market asks (`pressed`, twice a second while something is on).
//
// Declared in the manifest by scripts/android-finish.py; built into android/installer.dex
// with the rest (scripts/android-dex.sh).
package io.github.andrewgbest.bilby;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.IBinder;

public class Playing extends Service {
    private static final String STOP = "io.github.andrewgbest.bilby.STOP_PLAYING";
    private static final String TOGGLE = "io.github.andrewgbest.bilby.TOGGLE_PLAYING";
    /** What `pressed` answers. */
    private static final int NOTHING = 0, GO_ON = 1, PAUSE = 2, END = 3;

    private static String name = "";
    private static String line = "";
    private static String stopWord = "Stop";
    private static String pauseWord = "Pause";
    private static String playWord = "Play";
    private static boolean sounds;
    private static volatile int pressed = NOTHING;
    private static volatile Playing here;

    private MediaSession session;
    private AudioFocusRequest focus;
    /** Headphones were pulled out: it is not to go on through the speaker. */
    private final BroadcastReceiver unplugged = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            pressed = PAUSE;
        }
    };
    private boolean listening;

    /** The words of its buttons, in the person's language. */
    public static void words(String play, String pause, String stop) {
        playWord = play;
        pauseWord = pause;
        stopWord = stop;
    }

    /** This is on, and is heard or paused. False where the service could not start. */
    public static boolean show(Activity activity, String what, String detail, boolean heard) {
        boolean asks = heard && !sounds;
        name = what;
        line = detail;
        sounds = heard;
        Playing now = here;
        if (now != null) {
            now.tell(asks);
            return true;
        }
        try {
            Intent intent = new Intent(activity, Playing.class);
            if (Build.VERSION.SDK_INT >= 26) {
                activity.startForegroundService(intent);
            } else {
                activity.startService(intent);
            }
            return true;
        } catch (RuntimeException e) {
            // Not declared, or refused away from the screen: it plays on while Crumpet
            // Market is on screen.
            return false;
        }
    }

    /** Nothing is on any more. */
    public static void stop(Activity activity) {
        sounds = false;
        try {
            activity.stopService(new Intent(activity, Playing.class));
        } catch (RuntimeException e) {
            // Never started.
        }
    }

    /** What was pressed since it was last asked: 1 go on, 2 pause, 3 stop; 0 nothing. */
    public static int pressed() {
        int was = pressed;
        pressed = NOTHING;
        return was;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        session = new MediaSession(this, "CrumpetMarket");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                pressed = GO_ON;
            }

            @Override
            public void onPause() {
                pressed = PAUSE;
            }

            @Override
            public void onStop() {
                pressed = END;
            }
        });
        session.setActive(true);
        here = this;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (STOP.equals(action)) {
            pressed = END;
        } else if (TOGGLE.equals(action)) {
            pressed = sounds ? PAUSE : GO_ON;
        }
        // (Said each time it is started, as Android asks within seconds.)
        Notification notice = notice();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(Notices.PLAYING, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(Notices.PLAYING, notice);
        }
        if (action == null) {
            tell(sounds);
        }
        return START_NOT_STICKY;
    }

    /** The session and the notification, as things are. */
    private void tell(boolean ask) {
        session.setMetadata(new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, name)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, line)
                .build());
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
                        | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_STOP)
                .setState(sounds ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        PlaybackState.PLAYBACK_POSITION_UNKNOWN, sounds ? 1f : 0f)
                .build());
        NotificationManager manager = Notices.manager(this);
        if (manager != null) {
            manager.notify(Notices.PLAYING, notice());
        }
        if (ask) {
            askForSound();
        }
        if (sounds != listening) {
            listening = sounds;
            if (sounds) {
                IntentFilter noisy = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
                if (Build.VERSION.SDK_INT >= 33) {
                    registerReceiver(unplugged, noisy, Context.RECEIVER_NOT_EXPORTED);
                } else {
                    registerReceiver(unplugged, noisy);
                }
            } else {
                unregisterReceiver(unplugged);
            }
        }
    }

    /** Other apps pause theirs for this one; a call or another player pauses this one. */
    @SuppressWarnings("deprecation")
    private void askForSound() {
        AudioManager audio = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        // (Written out: Android's own library on its own lacks what a `->` is built with.)
        AudioManager.OnAudioFocusChangeListener changed = new AudioManager.OnAudioFocusChangeListener() {
            @Override
            public void onAudioFocusChange(int change) {
                if (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                    pressed = PAUSE;
                }
            }
        };
        if (Build.VERSION.SDK_INT >= 26) {
            letGoOfSound();
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    .setOnAudioFocusChangeListener(changed)
                    .build();
            audio.requestAudioFocus(focus);
        } else {
            audio.requestAudioFocus(changed, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN);
        }
    }

    private void letGoOfSound() {
        if (Build.VERSION.SDK_INT >= 26 && focus != null) {
            ((AudioManager) getSystemService(Context.AUDIO_SERVICE)).abandonAudioFocusRequest(focus);
            focus = null;
        }
    }

    private PendingIntent button(String action) {
        return PendingIntent.getService(this, 0, new Intent(this, Playing.class).setAction(action),
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    @SuppressWarnings("deprecation")
    private Notification notice() {
        Notices.manager(this);
        Notification.Builder builder = Notices.builder(this, Notices.PLAY)
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentTitle(name)
                .setContentText(line)
                .setOngoing(sounds)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .addAction(sounds ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                        sounds ? pauseWord : playWord, button(TOGGLE))
                .addAction(android.R.drawable.ic_menu_close_clear_cancel, stopWord, button(STOP))
                .setStyle(new Notification.MediaStyle()
                        .setMediaSession(session.getSessionToken())
                        .setShowActionsInCompactView(0, 1));
        PendingIntent back = Notices.backToMarket(this);
        if (back != null) {
            builder.setContentIntent(back);
        }
        return builder.build();
    }

    @Override
    public void onDestroy() {
        here = null;
        letGoOfSound();
        if (listening) {
            listening = false;
            unregisterReceiver(unplugged);
        }
        session.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
