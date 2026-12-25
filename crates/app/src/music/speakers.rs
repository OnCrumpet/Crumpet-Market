//! Where the music goes: the sound device, on a computer through the same library as a
//! trailer's sound, on Android through Android's own player.

use std::sync::Arc;

/// How many blocks wait to be heard: a sixth of a second, which a busy computer does not
/// run out of.
pub const AHEAD: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    It,
    /// Enough is waiting to be heard already.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    Full,
    /// The device is not there any more.
    Gone,
}

/// What the player plays to: the device's speakers, or in a test something that listens.
pub trait Listens {
    fn put(&mut self, block: &[f32]) -> Took;
    /// A sound of moving about.
    fn press(&self, sound: &Arc<[f32]>, level: f32);
}

#[cfg(not(target_os = "android"))]
pub use computer::Speakers;

#[cfg(target_os = "android")]
pub use phone::Speakers;

#[cfg(not(target_os = "android"))]
mod computer {
    use super::{Listens, Took, AHEAD};
    use crate::music::track::RATE;
    use rodio::source::Source;
    use std::num::NonZero;
    use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// No room for this long: the device has stopped listening, and said nothing of it.
    const STUCK: Duration = Duration::from_secs(3);

    pub struct Speakers {
        device: rodio::MixerDeviceSink,
        blocks: SyncSender<Vec<f32>>,
        took: Instant,
    }

    impl Speakers {
        /// None where there is no sound device to be had just now.
        pub fn open() -> Option<Speakers> {
            let device = crate::sound::device()?;
            let (blocks, coming) = sync_channel(AHEAD);
            device.mixer().add(Stream { coming, block: Vec::new().into_iter() });
            Some(Speakers { device, blocks, took: Instant::now() })
        }
    }

    impl Listens for Speakers {
        fn put(&mut self, block: &[f32]) -> Took {
            match self.blocks.try_send(block.to_vec()) {
                Ok(()) => {
                    self.took = Instant::now();
                    Took::It
                }
                Err(TrySendError::Full(_)) if self.took.elapsed() < STUCK => Took::Full,
                Err(_) => Took::Gone,
            }
        }

        /// A sound of moving about: at once, beside the music and not in its queue.
        fn press(&self, sound: &Arc<[f32]>, level: f32) {
            let (Some(two), Some(rate)) = (NonZero::new(2u16), NonZero::new(RATE)) else { return };
            let heard: Vec<f32> = sound.iter().map(|sample| sample * level).collect();
            self.device.mixer().add(rodio::buffer::SamplesBuffer::new(two, rate, heard));
        }
    }

    /// The blocks as one sound without an end. Where the next is late there is silence,
    /// not a stop: a sound that ends is let go of by the device.
    struct Stream {
        coming: Receiver<Vec<f32>>,
        block: std::vec::IntoIter<f32>,
    }

    impl Iterator for Stream {
        type Item = f32;

        fn next(&mut self) -> Option<f32> {
            if let Some(sample) = self.block.next() {
                return Some(sample);
            }
            // (A whole block of silence, so that left and right stay in turn.)
            self.block = self.coming.try_recv().unwrap_or_else(|_| vec![0.0; 128]).into_iter();
            self.block.next()
        }
    }

    impl Source for Stream {
        fn current_span_len(&self) -> Option<usize> {
            None
        }

        fn channels(&self) -> rodio::ChannelCount {
            NonZero::new(2).unwrap()
        }

        fn sample_rate(&self) -> rodio::SampleRate {
            NonZero::new(RATE).unwrap()
        }

        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }
}

#[cfg(target_os = "android")]
mod phone {
    use super::{Listens, Took, AHEAD};
    use crate::music::player::BLOCK;
    use crate::music::track::RATE;
    use jni::objects::{JObject, JValue};
    use jni::refs::Global;
    use jni::{jni_sig, jni_str, Env, JavaVM};
    use std::sync::Arc;

    // What Android calls these, in AudioAttributes, AudioFormat and AudioTrack.
    const USAGE_MEDIA: i32 = 1;
    const CONTENT_TYPE_MUSIC: i32 = 2;
    const ENCODING_PCM_16BIT: i32 = 2;
    const CHANNEL_OUT_STEREO: i32 = 12;
    const MODE_STREAM: i32 = 1;
    const SESSION_OF_ITS_OWN: i32 = 0;

    /// Android's player for sound that keeps coming. It is there on every version the app
    /// runs on (the native one, AAudio, begins only at Android 8), and a write to it waits
    /// until there is room.
    pub struct Speakers {
        java: JavaVM,
        player: Global<JObject<'static>>,
    }

    impl Speakers {
        /// None where another app is playing something: that is what the person chose to
        /// hear. [Asked as the music begins, and not again while it plays.]
        pub fn open() -> Option<Speakers> {
            if crate::android::music_elsewhere() {
                return None;
            }
            let java = crate::android::java()?;
            let player = java.attach_current_thread(made).ok()??;
            Some(Speakers { java, player })
        }
    }

    impl Listens for Speakers {
        fn put(&mut self, block: &[f32]) -> Took {
            let pcm: Vec<i16> = block.iter().map(|s| (s * i16::MAX as f32) as i16).collect();
            let wrote = self.java.attach_current_thread(|env| {
                let array = env.new_short_array(pcm.len())?;
                array.set_region(env, 0, &pcm)?;
                let whole = [JValue::Object(&array), JValue::Int(0), JValue::Int(pcm.len() as i32)];
                env.call_method(&self.player, jni_str!("write"), jni_sig!("([SII)I"), &whole)?.i()
            });
            match wrote {
                Ok(wrote) if wrote == pcm.len() as i32 => Took::It,
                _ => Took::Gone,
            }
        }

        /// [Moving about has Crumpet Kit's own sounds on Android, played by themselves:
        /// what is written here is heard a moment later than a press can wait.]
        fn press(&self, _sound: &Arc<[f32]>, _level: f32) {}
    }

    impl Drop for Speakers {
        fn drop(&mut self) {
            let _ = self.java.attach_current_thread(|env| {
                env.call_method(&self.player, jni_str!("release"), jni_sig!("()V"), &[]).map(|_| ())
            });
        }
    }

    fn made(env: &mut Env) -> jni::errors::Result<Option<Global<JObject<'static>>>> {
        let builder = env.new_object(jni_str!("android/media/AudioAttributes$Builder"), jni_sig!("()V"), &[])?;
        let returns = jni_sig!("(I)Landroid/media/AudioAttributes$Builder;");
        env.call_method(&builder, jni_str!("setUsage"), &returns, &[JValue::Int(USAGE_MEDIA)])?;
        env.call_method(&builder, jni_str!("setContentType"), &returns, &[JValue::Int(CONTENT_TYPE_MUSIC)])?;
        let attributes =
            env.call_method(&builder, jni_str!("build"), jni_sig!("()Landroid/media/AudioAttributes;"), &[])?.l()?;

        let builder = env.new_object(jni_str!("android/media/AudioFormat$Builder"), jni_sig!("()V"), &[])?;
        let returns = jni_sig!("(I)Landroid/media/AudioFormat$Builder;");
        env.call_method(&builder, jni_str!("setEncoding"), &returns, &[JValue::Int(ENCODING_PCM_16BIT)])?;
        env.call_method(&builder, jni_str!("setSampleRate"), &returns, &[JValue::Int(RATE as i32)])?;
        env.call_method(&builder, jni_str!("setChannelMask"), &returns, &[JValue::Int(CHANNEL_OUT_STEREO)])?;
        let format =
            env.call_method(&builder, jni_str!("build"), jni_sig!("()Landroid/media/AudioFormat;"), &[])?.l()?;

        let form = [JValue::Int(RATE as i32), JValue::Int(CHANNEL_OUT_STEREO), JValue::Int(ENCODING_PCM_16BIT)];
        let least = env
            .call_static_method(
                jni_str!("android/media/AudioTrack"),
                jni_str!("getMinBufferSize"),
                jni_sig!("(III)I"),
                &form,
            )?
            .i()?;
        // Room for that many blocks, or what Android asks for where that is more. (In bytes.)
        let room = least.max((BLOCK * 2 * 2 * AHEAD) as i32);
        let player = env.new_object(
            jni_str!("android/media/AudioTrack"),
            jni_sig!("(Landroid/media/AudioAttributes;Landroid/media/AudioFormat;III)V"),
            &[
                JValue::Object(&attributes),
                JValue::Object(&format),
                JValue::Int(room),
                JValue::Int(MODE_STREAM),
                JValue::Int(SESSION_OF_ITS_OWN),
            ],
        )?;
        // (1 is "initialised": without a sound device it is not.)
        if env.call_method(&player, jni_str!("getState"), jni_sig!("()I"), &[])?.i()? != 1 {
            env.call_method(&player, jni_str!("release"), jni_sig!("()V"), &[])?;
            return Ok(None);
        }
        env.call_method(&player, jni_str!("play"), jni_sig!("()V"), &[])?;
        Ok(Some(env.new_global_ref(player)?))
    }
}
