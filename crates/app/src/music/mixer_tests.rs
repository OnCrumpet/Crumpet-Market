//! What was agreed by ear, held to by measuring: in the soundtrack used here each layer is a
//! tone of its own, so how loud each one is can be read off what was mixed.

use super::*;
use std::path::PathBuf;

// (The players are heard 4.5 dB under the level they were made at, the bells and chimes at it.)
pub(in crate::music) const PADS: f32 = 200.0;
const DRONE: f32 = 300.0;
const TEXTURE: f32 = 1100.0;
pub(in crate::music) const MELODY: f32 = 500.0;
pub(in crate::music) const BEATS: f32 = 1300.0;
const BETWEEN: f32 = 1700.0;
pub(in crate::music) const OCTAVE: f32 = 1900.0;
pub(in crate::music) const FINISHED: f32 = 2300.0;
const FAILED: f32 = 2900.0;
const STARTED: f32 = 3100.0;
/// One beat of it, in samples.
const BEAT: u64 = 12_000;

struct Heard {
    mixer: Mixer,
    all: Vec<f32>,
    folder: PathBuf,
}

impl Drop for Heard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(in crate::music) fn tones() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let own = format!("crumpet-tones-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
    let folder = std::env::temp_dir().join(own);
    std::fs::create_dir_all(&folder).unwrap();
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/music/tones.tar");
    crate::music::track::unpack(&pack, &folder).unwrap();
    folder
}

impl Heard {
    /// Playing, and past its fade in.
    fn playing() -> Heard {
        let folder = tones();
        let mut heard = Heard { mixer: Mixer::open(&folder).unwrap(), all: Vec::new(), folder };
        heard.mixer.want(true);
        heard.go(5.0);
        heard
    }

    fn go(&mut self, seconds: f32) {
        let mut block = vec![0.0; 1024];
        let until = self.mixer.now + samples(seconds);
        while self.mixer.now < until {
            self.mixer.fill(&mut block).unwrap();
            self.all.extend_from_slice(&block);
        }
    }

    /// Nothing asked for in between: the clock alone goes on.
    fn pass(&mut self, seconds: f32) {
        self.mixer.now += samples(seconds) / STEP as u64 * STEP as u64;
        self.all.resize(self.mixer.now as usize * 2, 0.0);
    }

    /// How loud a tone is from that sample on, over a twentieth of a second.
    fn level(&self, at: u64, tone: f32) -> f32 {
        loudness_of(&self.all[at as usize * 2..][..4800], tone)
    }

    fn now(&self, tone: f32) -> f32 {
        self.level(self.mixer.now - 2400, tone)
    }

    /// When a tone is first heard at or after `from`, to a hundredth of a second.
    fn first(&self, from: u64, tone: f32) -> Option<u64> {
        (from..self.mixer.now - 2400).step_by(480).find(|at| self.level(*at, tone) > -20.0)
    }
}

/// How loud a tone is in this stretch, left and right in turn, in decibels against the level
/// every one of them was made at.
pub(in crate::music) fn loudness_of(heard: &[f32], tone: f32) -> f32 {
    let (mut sine, mut cosine) = (0.0, 0.0);
    let span = heard.len() / 2;
    for n in 0..span {
        let turn = std::f32::consts::TAU * ((tone as usize * n) % RATE as usize) as f32 / RATE as f32;
        sine += heard[n * 2] * turn.sin();
        cosine += heard[n * 2] * turn.cos();
    }
    let amplitude = 2.0 * (sine * sine + cosine * cosine).sqrt() / span as f32;
    20.0 * (amplitude / 0.1).max(1e-5).log10()
}

fn near(level: f32, wanted: f32) -> bool {
    (level - wanted).abs() < 0.5
}

#[test]
fn it_goes_round_without_a_seam() {
    let mut heard = Heard::playing();
    heard.go(6.0);
    let from = samples(5.0) as usize;
    let left: Vec<f32> = heard.all.iter().step_by(2).skip(from).copied().collect();
    // Two seconds later it is the same again, and no sample is far from the one before.
    let loops = left.iter().zip(&left[96_000..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(loops < 1e-4, "{loops}");
    // (The steepest a sum of these five tones can be.)
    let steepest = [200.0, 300.0, 500.0, 700.0, 1100.0].iter().map(|f| 0.1 * std::f32::consts::TAU * f / 48_000.0);
    let jump = left.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max);
    assert!(jump < steepest.sum::<f32>() * 1.05, "{jump}");
    assert!(near(heard.now(PADS), -4.5) && near(heard.now(MELODY), -4.5) && heard.now(BEATS) < -60.0);
}

#[test]
fn an_install_brings_its_bells_and_the_octave_follows_how_far_it_is() {
    let mut heard = Heard::playing();
    let from = heard.mixer.now;
    heard.mixer.install_started();
    heard.go(4.1);
    assert!(heard.first(from, STARTED).is_some_and(|at| at <= from + BEAT), "it is said to begin");
    assert!(near(heard.now(BEATS), 9.5) && near(heard.now(BETWEEN), 9.5), "{}", heard.now(BEATS));
    assert!(near(heard.now(PADS), -9.5) && near(heard.now(MELODY), -15.5));
    heard.mixer.install_at(0.6);
    heard.go(3.0);
    assert!(heard.now(OCTAVE) < -60.0, "not before its last third");
    // A jump is followed, not jumped with.
    heard.mixer.install_at(1.0);
    heard.go(0.3);
    assert!(heard.now(OCTAVE) < -10.0, "{}", heard.now(OCTAVE));
    heard.go(3.0);
    assert!(near(heard.now(OCTAVE), 7.5), "{}", heard.now(OCTAVE));
}

#[test]
fn an_install_ends_on_the_beat_with_the_chime_for_how_it_went() {
    for (end, chime, other) in [(End::Finished, FINISHED, FAILED), (End::Failed, FAILED, FINISHED)] {
        let mut heard = Heard::playing();
        heard.mixer.install_started();
        heard.go(6.03);
        let ended = heard.mixer.now;
        heard.mixer.install_ended(end);
        heard.go(5.0);
        let last_note = ended.div_ceil(BEAT) * BEAT;
        let at = heard.first(ended, chime).unwrap();
        // (Heard a little into the stretch it was looked for in.)
        assert!((at as i64 - (last_note + BEAT) as i64).abs() < 2400, "{at} for {}", last_note + BEAT);
        // The last note is whole, and nothing of the bells is under the chime.
        assert!(heard.level(last_note + 2400, BEATS) > 8.0);
        // (The other bells are ringing out just then, and are heard a little in this measure.)
        assert!(heard.level(last_note + BEAT / 2, BETWEEN) < -20.0);
        // (Not measured across the chime's own start, which is heard a little at every pitch.)
        for clear in [last_note + BEAT - 2400, last_note + BEAT + 1200] {
            assert!(heard.level(clear, BEATS) < -50.0, "{}", heard.level(clear, BEATS));
        }
        assert!(heard.first(ended, other).is_none());
        // And the music is back.
        assert!(near(heard.now(PADS), -4.5) && near(heard.now(MELODY), -4.5));
    }
}

#[test]
fn one_that_was_stopped_ends_with_no_chime() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.go(5.0);
    let ended = heard.mixer.now;
    heard.mixer.install_ended(End::Stopped);
    heard.go(5.0);
    assert!(heard.first(ended, FINISHED).is_none() && heard.first(ended, FAILED).is_none());
    assert!(heard.level(ended + samples(0.4), BEATS) < -50.0 && near(heard.now(PADS), -4.5));
}

#[test]
fn one_over_before_its_first_note_still_has_its_chime() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.mixer.install_ended(End::Finished);
    let ended = heard.mixer.now;
    heard.go(5.0);
    assert!(heard.first(ended, FINISHED).is_some_and(|at| at < ended + 3 * BEAT));
    // Its bells were hardly there.
    let loudest = (ended..ended + 2 * BEAT).step_by(1200).map(|at| heard.level(at, BEATS)).fold(-99.0, f32::max);
    assert!(loudest < -8.0 && near(heard.now(PADS), -4.5), "{loudest}");
}

#[test]
fn the_next_install_waits_for_the_chime_of_the_last() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.go(5.0);
    heard.mixer.install_ended(End::Finished);
    heard.mixer.install_started();
    let from = heard.mixer.now;
    heard.go(9.0);
    let chime = heard.first(from, FINISHED).unwrap();
    let quiet = chime + samples(1.8);
    assert!(heard.level(chime, BEATS) < -50.0 && heard.level(quiet, BEATS) < -50.0);
    assert!(near(heard.now(BEATS), 9.5) && near(heard.now(PADS), -9.5));
    // One over while it still waited: its chime, and never its bells.
    heard.mixer.install_ended(End::Failed);
    heard.mixer.install_started();
    heard.mixer.install_ended(End::Finished);
    let from = heard.mixer.now;
    heard.go(9.0);
    let failed = heard.first(from, FAILED).unwrap();
    assert!(heard.first(failed, FINISHED).is_some_and(|at| at >= failed + samples(1.8)));
    assert!(heard.level(failed + samples(4.0), BEATS) < -50.0 && near(heard.now(PADS), -4.5));
}

#[test]
fn under_a_video_it_is_silent_and_then_goes_on_from_there() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.go(5.0);
    heard.mixer.want(false);
    assert!(!heard.mixer.resting(), "it fades, and does not stop dead");
    heard.go(1.1);
    assert!(heard.mixer.resting());
    let silent = heard.mixer.now;
    // What ended meanwhile is not told of afterwards.
    heard.mixer.install_ended(End::Finished);
    heard.go(0.5);
    assert!(heard.all[silent as usize * 2..].iter().all(|sample| *sample == 0.0));
    heard.mixer.want(true);
    heard.go(5.0);
    assert!(near(heard.now(PADS), -4.5) && heard.now(BEATS) < -50.0);
    assert!(heard.first(silent, FINISHED).is_none());
}

#[test]
fn with_nobody_there_the_tune_goes_and_later_all_of_it() {
    let mut heard = Heard::playing();
    heard.pass(56.0);
    heard.go(9.0);
    assert!(heard.now(MELODY) < -50.0 && near(heard.now(PADS), -7.0));
    heard.mixer.touched();
    heard.go(4.5);
    assert!(near(heard.now(MELODY), -4.5) && near(heard.now(PADS), -4.5));

    // The chords stay until five minutes have gone by, and then there is no music: at no
    // moment on the way is the ambience brought up by itself.
    let silent = |heard: &Heard| [PADS, DRONE, TEXTURE, MELODY].iter().all(|tone| heard.now(*tone) < -50.0);
    heard.pass(280.0);
    heard.go(10.0);
    assert!(near(heard.now(PADS), -7.0) && near(heard.now(TEXTURE), -4.5), "{}", heard.now(TEXTURE));
    heard.go(9.0);
    assert!(heard.now(PADS) > -40.0 && heard.now(PADS) < -8.0, "it fades, and does not stop dead");
    assert!(heard.now(TEXTURE) < -4.5, "{}", heard.now(TEXTURE));
    heard.go(6.0);
    assert!(silent(&heard));
    // Not with a long text left open either.
    heard.mixer.busy(true);
    heard.go(5.0);
    assert!(silent(&heard));
    heard.mixer.busy(false);

    // An install that begins now has its bells and its chime, and brings no music back.
    heard.mixer.install_started();
    heard.go(5.0);
    assert!(near(heard.now(BEATS), 9.5) && silent(&heard));
    let ended = heard.mixer.now;
    heard.mixer.install_ended(End::Finished);
    heard.go(9.0);
    assert!(heard.first(ended, FINISHED).is_some() && silent(&heard));

    // After ten minutes there is nothing at all.
    heard.pass(5.0 * 60.0);
    heard.go(9.0);
    assert!(heard.mixer.resting());
    heard.mixer.touched();
    assert!(!heard.mixer.resting());
    heard.go(5.0);
    assert!(near(heard.now(PADS), -4.5));
    // But not while something is being installed: its end is to be heard.
    heard.mixer.install_started();
    heard.pass(20.0 * 60.0);
    heard.go(9.0);
    assert!(near(heard.now(BEATS), 9.5) && silent(&heard), "its bells, and none of the music");
}

#[test]
fn whoever_types_or_reads_is_left_with_the_ambience() {
    let mut heard = Heard::playing();
    // (Quiet enough that a made-up tone, as loud as the real one is faint, is not cut off.)
    heard.mixer.loudness(-20.0);
    heard.mixer.busy(true);
    heard.go(1.0);
    assert!(heard.now(MELODY) > -40.0, "it fades, and does not stop dead");
    heard.go(3.2);
    assert!(heard.now(MELODY) < -50.0 && heard.now(PADS) < -50.0 && near(heard.now(DRONE), -23.5));
    assert!(near(heard.now(TEXTURE), 2.5));
    // Pressing something while it is open changes nothing; an install has its bells.
    heard.mixer.touched();
    heard.mixer.install_started();
    heard.go(4.2);
    assert!(heard.now(MELODY) < -50.0 && near(heard.now(BEATS), -10.5));
    heard.mixer.install_ended(End::Stopped);
    heard.mixer.busy(false);
    heard.go(9.0);
    assert!(near(heard.now(PADS), -24.5) && near(heard.now(MELODY), -24.5) && near(heard.now(TEXTURE), -24.5));

    // Letters, one now and then: the players wait until some seconds after the last.
    for _ in 0..3 {
        heard.mixer.typed();
        heard.go(5.0);
    }
    assert!(heard.now(MELODY) < -50.0);
    heard.go(6.0);
    assert!(near(heard.now(PADS), -24.5) && near(heard.now(MELODY), -24.5));
}

#[test]
fn louder_is_louder_for_all_of_it_and_never_too_much() {
    let mut heard = Heard::playing();
    heard.mixer.loudness(5.0);
    heard.go(1.0);
    assert!(near(heard.now(PADS), 0.5));
    assert!((heard.mixer.press_level() - gain(5.0)).abs() < 0.01);
    heard.mixer.loudness(60.0);
    heard.go(1.0);
    assert!(heard.all.iter().all(|sample| sample.abs() <= 1.0));
}

/// Its octave rings out with the last one's bells, and does not drop when the next begins.
#[test]
fn the_next_install_leaves_the_last_ones_octave_alone() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.mixer.install_at(1.0);
    heard.go(9.0);
    let before = heard.now(OCTAVE);
    heard.mixer.install_ended(End::Finished);
    heard.mixer.install_started();
    heard.mixer.install_at(0.1);
    let from = heard.mixer.now;
    heard.go(9.0);
    assert!(near(heard.level(from + STEP as u64, OCTAVE), before), "{}", heard.level(from + STEP as u64, OCTAVE));
    assert!(near(heard.now(BEATS), 9.5) && heard.now(OCTAVE) < -50.0, "and the next has its own");
}

/// A television switched off takes the sound device with it: time goes on without one.
#[test]
fn what_nobody_could_hear_is_not_played_later() {
    let mut heard = Heard::playing();
    heard.mixer.install_started();
    heard.go(5.0);
    heard.mixer.install_ended(End::Finished);
    heard.mixer.unheard(10.0);
    let from = heard.mixer.now;
    heard.all.resize(from as usize * 2, 0.0);
    heard.go(5.0);
    assert_eq!(heard.first(from, FINISHED), None, "its chime is long over");
    assert!(heard.level(from, PADS) < -20.0 && near(heard.now(PADS), -4.5), "it comes in anew");
    // Switched off meanwhile, it is at rest at once: there is no fade to play.
    heard.mixer.want(false);
    assert!(!heard.mixer.resting());
    heard.mixer.unheard(0.01);
    assert!(heard.mixer.resting());
}

/// Whatever was silent comes back where the others are by then, not where it had stopped.
#[test]
fn what_was_silent_is_in_time_again_when_it_comes_back() {
    let (mut heard, mut other) = (Heard::playing(), Heard::playing());
    heard.mixer.want(false);
    heard.go(3.1);
    assert!(heard.mixer.resting() && heard.mixer.parts.iter().all(|part| !part.awake));
    heard.mixer.want(true);
    heard.go(5.0);
    other.go((heard.mixer.now - other.mixer.now) as f32 / RATE as f32);
    let ends = heard.all.len().min(other.all.len());
    let apart = |at: usize| (heard.all[at] - other.all[at]).abs();
    assert!((ends - 4800..ends).all(|at| apart(at) < 0.001), "it is out of step");
}
