// The quiet sounds of moving about, played on Android (src/sound.rs makes them).
//
// Each sound is a few hundredths of a second, made once and kept in a track of its own
// that is played again from the start each time. Android's own player for short
// sounds, on every version Crumpet Market runs on (the native one, AAudio, begins
// only at Android 8). Played as interface sounds: they follow the device's volume
// and its mute, and stop for nothing else.
//
// Built into android/installer.dex with the rest (scripts/android-dex.sh).
// [Run on the Lab's Google TV and Android TV images; heard by nobody yet.]
package io.github.andrewgbest.bilby;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.os.Build;

public class Sounds {
    static final AudioTrack[] TRACKS = new AudioTrack[8];

    /**
     * Play sound number `which`; `pcm` is the sound itself (mono, 16 bits, at `rate`),
     * used the first time it is played. False where Android would not play it.
     */
    @SuppressWarnings("deprecation")
    public static synchronized boolean play(int which, short[] pcm, int rate) {
        if (which < 0 || which >= TRACKS.length || pcm.length == 0) {
            return false;
        }
        try {
            AudioTrack track = TRACKS[which];
            if (track == null) {
                int bytes = pcm.length * 2;
                if (Build.VERSION.SDK_INT >= 23) {
                    track = new AudioTrack.Builder()
                            .setAudioAttributes(new AudioAttributes.Builder()
                                    .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                                    .build())
                            .setAudioFormat(new AudioFormat.Builder()
                                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                                    .setSampleRate(rate)
                                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                                    .build())
                            .setBufferSizeInBytes(bytes)
                            .setTransferMode(AudioTrack.MODE_STATIC)
                            .build();
                } else {
                    track = new AudioTrack(android.media.AudioManager.STREAM_SYSTEM, rate, AudioFormat.CHANNEL_OUT_MONO,
                            AudioFormat.ENCODING_PCM_16BIT, bytes, AudioTrack.MODE_STATIC);
                }
                if (track.write(pcm, 0, pcm.length) != pcm.length) {
                    track.release();
                    return false;
                }
                TRACKS[which] = track;
            } else {
                // From the start again, cutting off the last one if it is still going.
                track.stop();
                track.reloadStaticData();
            }
            track.play();
            return true;
        } catch (RuntimeException e) {
            // No sound device, or one that is busy: no sound, and nothing else changes.
            return false;
        }
    }
}
