//! The player's thread, playing to something that listens in place of a sound device. What
//! it is told is told as the store tells it.

use super::super::mixer::tests::{loudness_of, tones, BEATS, FINISHED, MELODY, OCTAVE, PADS};
use super::super::speakers::AHEAD;
use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;

/// What became of all the devices of one player.
#[derive(Default)]
struct Room {
    /// Everything that was heard, left and right in turn.
    heard: Vec<f32>,
    /// The sounds of moving about, as they were played.
    pressed: Vec<Vec<f32>>,
    /// What waited in the last device still when it was let go of.
    left: Option<Vec<f32>>,
    /// Pulled out: it takes nothing more, and there is no other.
    gone: bool,
}

/// Holds as many blocks as a real one, and plays one whenever it is full.
struct Slow {
    waits: VecDeque<Vec<f32>>,
    room: Arc<Mutex<Room>>,
}

impl Listens for Slow {
    fn put(&mut self, block: &[f32]) -> Took {
        let mut room = self.room.lock().unwrap();
        if room.gone {
            return Took::Gone;
        }
        if self.waits.len() == AHEAD {
            room.heard.extend(self.waits.pop_front().unwrap());
            return Took::Full;
        }
        self.waits.push_back(block.to_vec());
        Took::It
    }

    fn press(&self, sound: &Arc<[f32]>) {
        self.room.lock().unwrap().pressed.push(sound.to_vec());
    }
}

impl Drop for Slow {
    fn drop(&mut self) {
        self.room.lock().unwrap().left = Some(self.waits.drain(..).flatten().collect());
    }
}

struct Playing {
    say: Option<Sender<Say>>,
    room: Arc<Mutex<Room>>,
    playing: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<(), String>>>,
    folder: PathBuf,
}

impl Playing {
    fn at(level: u8) -> Playing {
        Playing::from(tones(), level)
    }

    fn from(folder: PathBuf, level: u8) -> Playing {
        let (say, told) = std::sync::mpsc::channel();
        let (room, playing) = (Arc::<Mutex<Room>>::default(), Arc::<AtomicBool>::default());
        let (plays, there) = (playing.clone(), room.clone());
        let open = move || {
            let gone = there.lock().unwrap().gone;
            (!gone).then(|| Slow { waits: VecDeque::new(), room: there.clone() })
        };
        let thread = std::thread::spawn(move || run(&told, &plays, open, Duration::from_millis(50)));
        let playing = Playing { say: Some(say), room, playing, thread: Some(thread), folder };
        playing.say(Say::Here(playing.folder.clone()));
        playing.say(Say::Level(level));
        playing
    }

    /// Told, with a press before it: somebody is there.
    fn say(&self, what: Say) {
        let say = self.say.as_ref().unwrap();
        say.send(Say::Touched).unwrap();
        say.send(what).unwrap();
    }

    /// Until each of these is as loud as this, all at once, in what was heard last.
    fn until(&self, what: &str, tones: &[(f32, std::ops::Range<f32>)]) {
        waits_for(what, || {
            let room = self.room.lock().unwrap();
            let from = room.heard.len().checked_sub(4800)?;
            sounds(&room.heard[from..], tones).then_some(())
        });
    }

    /// Until they were so at some time in all that was heard after `from`: for what passes,
    /// which a busy machine may play to its end between two looks.
    fn passed(&self, what: &str, mut from: usize, tones: &[(f32, std::ops::Range<f32>)]) {
        waits_for(what, || {
            let room = self.room.lock().unwrap();
            while let Some(heard) = room.heard.get(from..from + 4800) {
                if sounds(heard, tones) {
                    return Some(());
                }
                from += 960;
            }
            None
        });
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.say = None;
        let ended = self.thread.take().unwrap().join();
        let _ = std::fs::remove_dir_all(&self.folder);
        if !std::thread::panicking() {
            ended.unwrap().unwrap();
        }
    }
}

fn waits_for<T>(what: &str, mut seen: impl FnMut() -> Option<T>) -> T {
    let since = Instant::now();
    loop {
        if let Some(seen) = seen() {
            return seen;
        }
        assert!(since.elapsed() < Duration::from_secs(60), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether each of these tones is as loud in it as is wanted.
fn sounds(heard: &[f32], tones: &[(f32, std::ops::Range<f32>)]) -> bool {
    tones.iter().all(|(tone, wanted)| wanted.contains(&loudness_of(heard, *tone)))
}

/// Whether the chime of a finished install is somewhere in it.
fn chimed(heard: &[f32]) -> bool {
    heard.as_chunks::<960>().0.iter().any(|heard| loudness_of(heard, FINISHED) > -20.0)
}

/// As loud as this, or half a decibel off it.
fn near(level: f32) -> std::ops::Range<f32> {
    level - 0.5..level + 0.5
}

/// (What plays on sounds a little into so short a stretch, at -43 dB in the worst place: how
/// much depends on where the stretch begins.)
const SILENT: std::ops::Range<f32> = -200.0..-40.0;

/// What the store says of itself and of an install reaches the music.
#[test]
fn what_it_is_told_is_heard() {
    let music = Playing::at(1);
    music.until("low", &[(PADS, near(-4.5)), (MELODY, near(-4.5)), (BEATS, SILENT)]);
    music.say(Say::Busy(true));
    music.until("somebody reads", &[(PADS, SILENT), (MELODY, SILENT)]);
    music.say(Say::Busy(false));
    music.until("and is done", &[(PADS, near(-4.5)), (MELODY, near(-4.5))]);
    let from = music.room.lock().unwrap().heard.len();
    music.say(Say::Typed);
    music.passed("somebody types", from, &[(PADS, SILENT), (MELODY, SILENT)]);
    music.until("and stops by itself", &[(PADS, near(-4.5)), (MELODY, near(-4.5))]);
    music.say(Say::Level(2));
    music.until("medium", &[(PADS, near(0.5))]);
    music.say(Say::Level(3));
    music.until("high", &[(PADS, near(5.5))]);
    music.say(Say::Level(1));
    music.say(Say::Started);
    music.until("an install", &[(BEATS, near(9.5)), (OCTAVE, SILENT)]);
    music.say(Say::Progress(1.0));
    music.until("almost done", &[(OCTAVE, near(7.5))]);
    let from = music.room.lock().unwrap().heard.len();
    music.say(Say::Ended(End::Finished));
    // (It passes: it is looked for in all that was heard since.)
    waits_for("its chime", || chimed(&music.room.lock().unwrap().heard[from..]).then_some(()));
    music.until("and the music again", &[(PADS, near(-4.5)), (BEATS, SILENT)]);
}

/// The sounds of moving about answer the person: they are the same, as they were made,
/// however loud the music is and whatever it does.
#[test]
fn moving_about_sounds_the_same_whatever_the_music_does() {
    // (A soundtrack says where it fades by itself: this one does so nearly all the time.)
    let folder = tones();
    let track = std::fs::read_to_string(folder.join("track.json")).unwrap();
    let fades = r#""breaths": [{"down": 0, "low": 0, "up": 95000, "back": 95999, "depth_db": 30.0}]"#;
    assert!(track.contains(r#""breaths": []"#));
    std::fs::write(folder.join("track.json"), track.replace(r#""breaths": []"#, fades)).unwrap();
    let music = Playing::from(folder, 1);
    let kept = super::super::track::Track::read(&music.folder).unwrap();
    let made = kept.sound(&music.folder, "select").unwrap();
    assert!(made.iter().any(|sample| sample.abs() > 0.01));
    let press = |when: &str| {
        music.say(Say::Press(Sound::Select));
        let heard = waits_for(when, || music.room.lock().unwrap().pressed.pop());
        assert!(heard == made, "{when}: it is not as it was made");
    };
    music.until("low", &[(PADS, near(-4.5))]);
    press("low");
    music.say(Say::Level(3));
    music.until("high", &[(PADS, near(5.5))]);
    press("high");
    music.say(Say::Level(1));
    music.say(Say::Started);
    music.until("an install", &[(PADS, near(-9.5)), (BEATS, near(9.5))]);
    press("under an install's bells");
    music.say(Say::Ended(End::Stopped));
    music.say(Say::Busy(true));
    music.until("somebody reads", &[(PADS, SILENT), (MELODY, SILENT)]);
    press("beside the ambience alone");
}

/// The sound device is let go of only once the end of the fade has been heard; and
/// afterwards the music is back.
#[test]
fn a_video_or_another_window_is_silence_after_a_whole_fade() {
    for quiet in [Say::Video, Say::Away] {
        let music = Playing::at(1);
        music.until("the music", &[(PADS, near(-4.5))]);
        assert!(music.playing.load(Ordering::SeqCst));
        music.say(quiet(true));
        let left = waits_for("the device let go of", || music.room.lock().unwrap().left.take());
        assert!(!music.playing.load(Ordering::SeqCst));
        assert!(left.iter().all(|sample| *sample == 0.0), "the fade was cut off");
        music.room.lock().unwrap().heard.clear();
        music.say(quiet(false));
        music.until("the music again", &[(PADS, near(-4.5))]);
    }
}

/// A television that is switched off takes the sound device with it. Time goes on without
/// one: the chime of what ended meanwhile is not played when it is back.
#[test]
fn without_a_sound_device_time_goes_on() {
    let music = Playing::at(1);
    music.say(Say::Started);
    music.until("an install", &[(BEATS, near(9.5))]);
    music.room.lock().unwrap().gone = true;
    waits_for("the device let go of", || music.room.lock().unwrap().left.take());
    music.say(Say::Ended(End::Finished));
    // (Its chime comes within two beats, half a second, and is half a second long:
    // here it is time itself that is waited for.)
    std::thread::sleep(Duration::from_secs(2));
    {
        let mut room = music.room.lock().unwrap();
        room.heard.clear();
        room.gone = false;
    }
    music.until("the music again", &[(PADS, near(-4.5)), (BEATS, SILENT)]);
    let chime = chimed(&music.room.lock().unwrap().heard);
    assert!(!chime, "the chime of what is long over");
}

/// A soundtrack that cannot be read is told of, and not taken for silence.
#[test]
fn a_damaged_soundtrack_is_told_of() {
    let folder = tones();
    std::fs::remove_file(folder.join("drone.ogg")).unwrap();
    let (tell, broke) = std::sync::mpsc::channel();
    let player = Player::start(move || tell.send(()).unwrap());
    player.say(Say::Here(folder.clone()));
    broke.recv_timeout(Duration::from_secs(60)).expect("told of");
    std::fs::remove_dir_all(folder).unwrap();
}
