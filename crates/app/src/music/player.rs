//! The thread the music is mixed on. It is told what happens ([`Say`]), keeps the sound
//! device while there is something to hear or may soon be, and otherwise sleeps until it is told more.

use super::mixer::{End, Mixer};
use super::speakers::{Listens, Speakers, Took};
use crumpet_kit::sound::Sound;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the music is told.
#[derive(Debug, Clone, PartialEq)]
pub enum Say {
    /// The soundtrack is here, unpacked in this folder.
    Here(PathBuf),
    /// How loud, from 1 to 3; 0 is off.
    Level(u8),
    /// Another window is in front, or none of Crumpet Market's is open.
    Away(bool),
    /// A video is open.
    Video(bool),
    /// The person pressed or moved something.
    Touched,
    /// The person typed a letter.
    Typed,
    /// A long text, or the keyboard on the screen, is open.
    Busy(bool),
    Started,
    /// How far the install is, from 0 to 1.
    Progress(f32),
    Ended(End),
    /// One of the sounds of moving about, in the music's key.
    Press(Sound),
}

/// Samples mixed at a time, each side: about a twenty-fifth of a second.
pub(super) const BLOCK: usize = 2048;

/// This much silence follows the end of a fade before the sound device is let go of: more
/// than waits to be heard, or the fade would be cut off before its end.
const LAST: usize = super::speakers::AHEAD + 3;

/// After a sound device could not be had, or went away (a television switched off takes its
/// own with it), it is asked for again this much later.
const TRIED_AGAIN: Duration = Duration::from_secs(10);

/// Each step up in Settings, in decibels over the level the music was made for.
fn decibels(level: u8) -> f32 {
    match level {
        0 | 1 => 0.0,
        2 => 5.0,
        _ => 10.0,
    }
}

/// What it has been told, for as long as it matters.
struct Told {
    level: u8,
    away: bool,
    video: bool,
    busy: bool,
}

impl Told {
    fn wanted(&self) -> bool {
        self.level > 0 && !self.away && !self.video
    }
}

pub struct Player {
    say: Sender<Say>,
    /// It is playing: the sounds of moving about are then its own.
    playing: Arc<AtomicBool>,
}

impl Player {
    /// (`broke` is told, on the player's own thread, when the soundtrack cannot be read.)
    pub fn start(broke: impl FnOnce() + Send + 'static) -> Player {
        let (say, told) = std::sync::mpsc::channel();
        let playing = Arc::new(AtomicBool::new(false));
        let plays = playing.clone();
        let _ = std::thread::Builder::new().name("music".into()).spawn(move || {
            if let Err(why) = run(&told, &plays, Speakers::open, TRIED_AGAIN) {
                eprintln!("crumpet-market: the music stopped: {why}");
                plays.store(false, Ordering::SeqCst);
                broke();
            }
        });
        Player { say, playing }
    }

    pub fn say(&self, what: Say) {
        let _ = self.say.send(what);
    }

    #[cfg(target_os = "android")]
    pub fn sender(&self) -> Sender<Say> {
        self.say.clone()
    }

    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::SeqCst)
    }
}

/// (`open` gives the sound device, and is asked again `later` where there is none.)
fn run<Device: Listens>(
    told: &Receiver<Say>,
    playing: &AtomicBool,
    mut open: impl FnMut() -> Option<Device>,
    later: Duration,
) -> Result<(), String> {
    // Nothing to play until the soundtrack is here; what is told meanwhile is kept.
    let mut now = Told { level: 0, away: false, video: false, busy: false };
    let mut installing = None;
    let folder = loop {
        match told.recv() {
            Ok(Say::Here(folder)) => break folder,
            Ok(Say::Started) => installing = Some(0.0),
            Ok(Say::Progress(progress)) => installing = installing.map(|_| progress),
            Ok(Say::Ended(_)) => installing = None,
            Ok(other) => keep(&mut now, &other),
            Err(_) => return Ok(()),
        }
    };
    let mut mixer = Mixer::open(&folder)?;
    let presses = Presses::read(&folder)?;
    mixer.loudness(decibels(now.level));
    mixer.busy(now.busy);
    mixer.want(now.wanted());
    if let Some(progress) = installing {
        mixer.install_started();
        mixer.install_at(progress);
    }

    let mut speakers: Option<Device> = None;
    let mut failed: Option<Instant> = None;
    let mut block = vec![0.0; BLOCK * 2];
    // The block is mixed, and there was no room for it yet.
    let mut waiting = false;
    let mut turn = 0;
    // Blocks of silence still to play after a fade: the end of the fade waits before them.
    let mut last = 0;
    // Since when there has been no sound device to play to.
    let mut lost: Option<Instant> = None;
    loop {
        pass(&mut lost, &mut mixer);
        let resting = mixer.resting();
        if resting {
            playing.store(false, Ordering::SeqCst);
        } else {
            last = LAST;
        }
        // How long there is to listen for news before there is something else to do.
        let news = if resting && (last == 0 || speakers.is_none()) {
            (speakers, waiting) = (None, false);
            (failed, lost) = (None, None);
            told.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            told.recv_timeout(match failed {
                Some(at) => later.saturating_sub(at.elapsed()),
                // Not longer than a press can wait to be heard.
                None if waiting => Duration::from_millis(10),
                None => Duration::ZERO,
            })
        };
        match news {
            Ok(Say::Press(sound)) => {
                if let Some(speakers) = &speakers {
                    turn += 1;
                    speakers.press(presses.of(sound, turn));
                }
                continue;
            }
            Ok(what) => {
                match what {
                    Say::Touched => mixer.touched(),
                    Say::Typed => mixer.typed(),
                    Say::Started => mixer.install_started(),
                    Say::Progress(progress) => mixer.install_at(progress),
                    Say::Ended(end) => mixer.install_ended(end),
                    _ => {
                        let was = now.level;
                        keep(&mut now, &what);
                        if now.level != was && now.level > 0 {
                            mixer.loudness(decibels(now.level));
                        }
                        mixer.busy(now.busy);
                        mixer.want(now.wanted());
                    }
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if speakers.is_none() {
            // (That wait counts as well, and somebody may not want it any more after it.)
            pass(&mut lost, &mut mixer);
            if mixer.resting() {
                continue;
            }
            speakers = open();
            failed = speakers.is_none().then(Instant::now);
            match speakers {
                Some(_) => lost = None,
                None => lost = lost.or(failed),
            }
        }
        let Some(device) = &mut speakers else { continue };
        if !waiting {
            mixer.fill(&mut block)?;
        }
        match device.put(&block) {
            Took::It => {
                waiting = false;
                last = if resting { last - 1 } else { LAST };
                playing.store(!resting, Ordering::SeqCst);
            }
            Took::Full => waiting = true,
            Took::Gone => {
                (speakers, waiting, failed) = (None, false, Some(Instant::now()));
                lost = failed;
                playing.store(false, Ordering::SeqCst);
            }
        }
    }
}

/// Time goes on for the music while there is no sound device to play it to.
fn pass(lost: &mut Option<Instant>, mixer: &mut Mixer) {
    if let Some(since) = lost {
        mixer.unheard(std::mem::replace(since, Instant::now()).elapsed().as_secs_f32());
    }
}

fn keep(now: &mut Told, what: &Say) {
    match what {
        Say::Level(level) => now.level = *level,
        Say::Away(away) => now.away = *away,
        Say::Video(video) => now.video = *video,
        Say::Busy(busy) => now.busy = *busy,
        _ => {}
    }
}

/// The sounds of moving about, in the key of the music. They are always as loud as they were
/// made, which is as loud as Crumpet Kit's own, heard where no music plays: they answer the
/// person, and do not follow the music when it is turned down, fades by itself or steps back
/// (Andrew's rule, 2026-12-28).
struct Presses {
    moves: [Arc<[f32]>; 3],
    select: Arc<[f32]>,
    back: Arc<[f32]>,
}

impl Presses {
    fn read(folder: &Path) -> Result<Presses, String> {
        let track = super::track::Track::read(folder)?;
        let sound = |name: &str| Ok::<Arc<[f32]>, String>(track.sound(folder, name)?.into());
        Ok(Presses {
            moves: [sound("move-1")?, sound("move-2")?, sound("move-3")?],
            select: sound("select")?,
            back: sound("back")?,
        })
    }

    /// Moving about has three, in turn, so that a row passed quickly is not one note over
    /// and over.
    fn of(&self, sound: Sound, turn: usize) -> &Arc<[f32]> {
        match sound {
            Sound::Move => &self.moves[turn % 3],
            Sound::Select | Sound::Toggle => &self.select,
            Sound::Back => &self.back,
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
