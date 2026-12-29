//! What is heard, worked out a stretch at a time: the layers of the music, each at the level
//! that what is happening asks for, and the chimes on the beat. It knows nothing of speakers,
//! windows or clocks on the wall: time here is samples, and passes only as it is asked for
//! more. So all of it can be tried without a sound device.
//!
//! How it behaves was settled by ear before it was built, from recordings mixed by hand
//! (Andrew, December 2026):
//!
//! - **An install** brings its bells in over four seconds, and the music steps back for
//!   them. Their higher octave follows how far the install has come, over its last third.
//! - **When it ends** the bells play one more note, on the next beat, and it rings out; on
//!   the beat after comes the chime, one for an install that worked and one for one that did
//!   not, and the music returns.
//! - **Nobody there**: after a minute the tune fades and the chords stay, a little lower;
//!   after five there is silence, but for the bells and the chime of an install. One
//!   that begins after ten is not heard; one under way by then is, to its end.
//! - **A video, or another window in front**: silence, and then it goes on from there.

use super::line::Line;
use super::track::{gain, Layer, Track, LAYERS, MUSIC, RATE};
use std::path::Path;

/// How often the levels are worked out: about eight hundred times a second, and in a
/// straight line between.
const STEP: usize = 64;

const FADE_IN: f32 = 4.0;
/// The bells, once the last note has sounded: left alone this long, and gone this long
/// before the chime.
const RING: f32 = 0.15;
const CLEAR: f32 = 0.06;
/// The bells between the beats: this long to go, and gone this long before the next would sound.
const BETWEEN_FADE: f32 = 0.35;
const BETWEEN_CLEAR: f32 = 0.015;
const MUSIC_BACK: f32 = 4.0;
/// A chime's notes: another install's bells wait for them.
const CHIME_NOTES: f32 = 2.0;
const IDLE_AFTER: f32 = 60.0;
const IDLE_FADE: f32 = 8.0;
/// The music, over the level it was made at, in decibels: Crumpet OS's home screen plays
/// softer, and going from there into Crumpet Market must not get suddenly louder. The bells,
/// the chimes and the sounds of moving about stay as they were made: too quiet, they were
/// easy to miss.
const MUSIC_DB: f32 = -4.5;
/// While somebody types or reads, the players leave and these stay, this much louder than
/// in the tune (in decibels). `texture` is nearly nothing there, and needs all of it to be
/// heard by itself.
/// [Chosen by measuring, not yet by ear on a TV.]
const AMBIENCE: [(&str, f32); 2] = [("drone", 1.0), ("texture", 27.0)];
const AMBIENCE_FADE: f32 = 4.0;
/// Whoever typed a letter is typing still, this long after it.
const TYPES_FOR: f32 = 6.0;
/// Nobody has pressed anything for this long: the music goes. The ambience by itself used
/// to play from here on, and was heard as something that had gone wrong (Andrew's choice,
/// 2026-12-29: silence, until there is new music). An install can still be heard.
const ALONE_AFTER: f32 = 5.0 * 60.0;
/// And for this long: the sound device is let go of, and no new install is heard, for a TV
/// left on is not to sound all night. One that is under way is heard to its end.
const ASLEEP_AFTER: f32 = 10.0 * 60.0;
const QUIET: f32 = 1.0;
const BACK: f32 = 4.5;
/// How long the bells' octave takes to follow a jump from nothing done to all of it.
const FOLLOWS: f32 = 3.0;

fn samples(seconds: f32) -> u64 {
    (seconds * RATE as f32) as u64
}

/// How an install ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Finished,
    Failed,
    /// The person stopped it, or it went on elsewhere: nothing to mark.
    Stopped,
}

/// Who of the players is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Players {
    All,
    /// Nobody has pressed anything for a minute: the tune is gone.
    Few,
    /// Only the ambience.
    None,
    /// Not even that: nobody has been there for five minutes.
    Gone,
}

/// The short sounds that are played on the beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cue {
    Started,
    Finished,
    Failed,
}

struct Part {
    layer: Layer,
    /// What brings it to the level it was made for.
    level: f32,
    /// By which players are there, and under an install's bells (in decibels).
    there: Line,
    duck: Line,
    /// It is being read. One that is silent is not, and is brought to the place when it is needed.
    awake: bool,
}

pub struct Mixer {
    track: Track,
    parts: Vec<Part>,
    cues: [Vec<f32>; 3],
    /// Samples mixed since the start: the place in the loop, and all timing, come from it.
    now: u64,
    /// Heard at all, and how loud (in decibels).
    present: Line,
    loudness: Line,
    wanted: bool,
    asleep: bool,
    players: Players,
    touched: u64,
    /// A long text or the keyboard is open, and until when a letter counts as typing.
    busy: bool,
    types_until: u64,
    /// The install under way: since when its bells have been coming in.
    install: Option<u64>,
    /// An earlier one's bells and chime are done by then.
    free: u64,
    bells: Line,
    beats: Line,
    between: Line,
    /// The install under way waits for the last one's chime: when it begins, and how far it is.
    begins: Option<(u64, f32)>,
    /// How far the install is, and how much of that the octave follows yet.
    progress: f32,
    followed: f32,
    coming: Vec<(u64, Cue)>,
    /// Kept from one stretch to the next only to not ask for it anew.
    read: Vec<f32>,
}

impl Mixer {
    pub fn open(folder: &Path) -> Result<Mixer, String> {
        let track = Track::read(folder)?;
        let parts = LAYERS
            .iter()
            .map(|name| {
                let (layer, level) = track.layer(folder, name)?;
                Ok(Part { layer, level, there: Line::at(1.0), duck: Line::decibels(0.0), awake: false })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let level = gain(track.rules.chime_db);
        let chime = |name: &str| {
            let mut sound = track.sound(folder, name)?;
            sound.iter_mut().for_each(|sample| *sample *= level);
            Ok::<_, String>(sound)
        };
        Ok(Mixer {
            cues: [track.sound(folder, "started")?, chime("finished")?, chime("failed")?],
            parts,
            now: 0,
            present: Line::at(0.0),
            loudness: Line::decibels(0.0),
            wanted: false,
            asleep: false,
            players: Players::All,
            touched: 0,
            busy: false,
            types_until: 0,
            install: None,
            free: 0,
            bells: Line::at(0.0),
            beats: Line::at(1.0),
            between: Line::at(1.0),
            begins: None,
            progress: 0.0,
            followed: 0.0,
            coming: Vec::new(),
            read: Vec::new(),
            track,
        })
    }

    /// Whether it is to be heard: switched on, its window in front, no video playing.
    pub fn want(&mut self, wanted: bool) {
        if wanted == self.wanted {
            return;
        }
        self.wanted = wanted;
        self.present_or_not(QUIET);
    }

    fn present_or_not(&mut self, out: f32) {
        if self.wanted && !self.asleep {
            self.present.go(self.now, samples(BACK), 1.0);
        } else {
            self.present.go(self.now, samples(out), 0.0);
            // A chime that was coming would come long after what it is about.
            self.coming.retain(|(at, _)| *at <= self.now);
        }
    }

    /// Louder or quieter than it was made to be, in decibels.
    pub fn loudness(&mut self, decibels: f32) {
        self.loudness.go(self.now, samples(0.5), decibels);
    }

    /// The person pressed something.
    pub fn touched(&mut self) {
        self.touched = self.now;
        self.call_players();
        if self.asleep {
            self.asleep = false;
            self.present_or_not(QUIET);
        }
    }

    /// The person typed a letter.
    pub fn typed(&mut self) {
        self.types_until = self.now + samples(TYPES_FOR);
        self.touched();
    }

    /// A long text or the keyboard is open, or no longer.
    pub fn busy(&mut self, busy: bool) {
        self.busy = busy;
        self.call_players();
    }

    /// The first beat at or after `from`.
    fn beat_from(&self, from: u64) -> u64 {
        ((from as f64 / self.track.beat).ceil() * self.track.beat).round() as u64
    }

    pub fn install_started(&mut self) {
        if self.install.is_some() {
            return;
        }
        let start = self.now.max(self.free);
        self.bells.jump(start, 0.0);
        self.bells.go(start, samples(FADE_IN), 1.0);
        self.beats.jump(start, 1.0);
        self.between.jump(start, 1.0);
        for (name, part) in LAYERS.iter().zip(&mut self.parts).take(MUSIC) {
            let down = self.track.rules.duck_db.get(*name).copied().unwrap_or(0.0);
            part.duck.go(start, samples(FADE_IN), down);
        }
        // (The last one's bells may still be ringing, with their octave.)
        self.begins = Some((start, 0.0));
        if self.is_wanted() {
            self.coming.push((self.beat_from(start), Cue::Started));
        }
        self.install = Some(start);
    }

    /// How far it is, from 0 to 1.
    pub fn install_at(&mut self, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        match &mut self.begins {
            Some((_, far)) => *far = progress,
            None => self.progress = progress,
        }
    }

    pub fn install_ended(&mut self, end: End) {
        // Where nobody hears it there is nothing to say.
        let cue = match end {
            _ if !self.is_wanted() => None,
            End::Finished => Some(Cue::Finished),
            End::Failed => Some(Cue::Failed),
            End::Stopped => None,
        };
        let now = self.now;
        self.coming.retain(|(at, cue)| *at <= now || *cue != Cue::Started);
        // When the chime comes, and the music with it.
        let chime = match self.install.take() {
            // It was not announced, or its bells were still waiting for the last chime.
            None => self.beat_from(now.max(self.free)),
            Some(start) if start > now => {
                for line in [&mut self.bells, &mut self.beats, &mut self.between] {
                    line.forget_after(start);
                }
                self.parts.iter_mut().for_each(|part| part.duck.forget_after(start));
                self.begins = None;
                self.beat_from(start)
            }
            // Stopped, or over before its first note: the bells just go.
            Some(start) if cue.is_none() || now <= self.beat_from(start) => {
                let gone = now + samples(BETWEEN_FADE);
                self.beats.go(now, gone - now, 0.0);
                self.between.go(now, gone - now, 0.0);
                self.free = gone;
                let back = if cue.is_some() { self.beat_from(gone) } else { now };
                self.music_back(back);
                back
            }
            Some(_) => {
                let last = self.beat_from(now);
                let chime = self.beat_from(last + 1);
                let between_gone = last + (chime - last) / 2 - samples(BETWEEN_CLEAR);
                let from = now.max(between_gone.saturating_sub(samples(BETWEEN_FADE)));
                self.between.go(from, between_gone.saturating_sub(from), 0.0);
                let ring = last + samples(RING);
                self.beats.go(ring, chime - samples(CLEAR) - ring, 0.0);
                self.music_back(chime);
                chime
            }
        };
        if let Some(cue) = cue {
            self.coming.push((chime, cue));
            self.free = chime + samples(CHIME_NOTES);
        }
    }

    fn music_back(&mut self, from: u64) {
        for part in self.parts.iter_mut().take(MUSIC) {
            part.duck.go(from, samples(MUSIC_BACK), 0.0);
        }
    }

    fn is_wanted(&self) -> bool {
        self.wanted && !self.asleep
    }

    /// Silent, and nothing is coming: no more need be asked for until something changes.
    pub fn resting(&self) -> bool {
        !self.is_wanted() && self.present.is_over(self.now)
    }

    /// How loud one of the sounds of moving about is just now: with the music, down
    /// into its breaths too, except while the bells play.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn press_level(&self) -> f32 {
        let breath = self.track.breath(self.now % self.track.round);
        let bells = self.bells.value(self.now) * self.beats.value(self.now);
        (1.0 - (1.0 - breath) * (1.0 - bells)) * gain(self.loudness.value(self.now))
    }

    /// How loud a layer is at a moment, before its own level.
    fn level(&self, which: usize, at: u64, octave: f32) -> f32 {
        let part = &self.parts[which];
        if which < MUSIC {
            return part.there.value(at) * gain(part.duck.value(at) + MUSIC_DB);
        }
        let rules = &self.track.rules;
        self.bells.value(at)
            * gain(rules.bells_db)
            * match which - MUSIC {
                0 => self.beats.value(at),
                1 => self.between.value(at),
                _ => self.beats.value(at) * gain(rules.octave_db) * octave,
            }
    }

    /// The bells' octave, for an install this far along.
    fn octave(&self, progress: f32) -> f32 {
        let (from, to) = self.track.rules.octave_from_to;
        let along = ((progress - from) / (to - from).max(0.01)).clamp(0.0, 1.0);
        0.5 - 0.5 * (along * std::f32::consts::PI).cos()
    }

    /// Time went by with nothing to play to (a television switched off takes its sound
    /// device with it). What would have been heard is over, and it comes in anew.
    pub fn unheard(&mut self, seconds: f32) {
        self.now += samples(seconds) / STEP as u64 * STEP as u64;
        self.present.jump(self.now, 0.0);
        self.call_players();
        self.fall_asleep();
        self.present_or_not(0.0);
        self.coming.retain(|(at, _)| *at > self.now);
        self.parts.iter_mut().for_each(|part| part.awake = false);
        self.tidy();
    }

    /// The next stretch, left and right in turn. Its length is a whole number of [`STEP`]s.
    pub fn fill(&mut self, out: &mut [f32]) -> Result<(), String> {
        out.fill(0.0);
        let frames = out.len() / 2;
        let (now, ends) = (self.now, self.now + frames as u64);
        self.call_players();
        self.fall_asleep();
        if let Some((_, far)) = self.begins.take_if(|(start, _)| *start < ends) {
            (self.progress, self.followed) = (far, 0.0);
        }

        let most = frames as f32 / (FOLLOWS * RATE as f32);
        let before = self.octave(self.followed);
        self.followed += (self.progress - self.followed).clamp(-most, most);
        let after = self.octave(self.followed);
        let octave = |frame: usize| before + (after - before) * frame as f32 / frames as f32;

        // Of everything: heard at all, and how loud.
        let over: Vec<f32> = (0..=frames / STEP)
            .map(|step| now + (step * STEP) as u64)
            .map(|at| self.present.value(at) * gain(self.loudness.value(at)))
            .collect();
        let place = now % self.track.round;
        let mut read = std::mem::take(&mut self.read);
        read.resize(out.len(), 0.0);
        for which in 0..self.parts.len() {
            let levels: Vec<f32> = over
                .iter()
                .enumerate()
                .map(|(step, over)| over * self.level(which, now + (step * STEP) as u64, octave(step * STEP)))
                .collect();
            let part = &mut self.parts[which];
            if levels.iter().all(|level| *level < 1e-5) {
                part.awake = false;
                continue;
            }
            if !part.awake && part.layer.place() != place {
                part.layer.go_to(place)?;
            }
            part.awake = true;
            part.layer.read(&mut read)?;
            let (stretches, _) = out.as_chunks_mut::<{ STEP * 2 }>();
            let (heard, _) = read.as_chunks::<{ STEP * 2 }>();
            let steps = stretches.iter_mut().zip(heard).zip(levels.windows(2));
            for ((out, read), ends) in steps {
                let (mut level, rise) = (ends[0] * part.level, (ends[1] - ends[0]) * part.level / STEP as f32);
                for (out, read) in out.as_chunks_mut::<2>().0.iter_mut().zip(read.as_chunks::<2>().0) {
                    out[0] += read[0] * level;
                    out[1] += read[1] * level;
                    level += rise;
                }
            }
        }
        self.read = read;

        for (at, cue) in &self.coming {
            let sound = &self.cues[*cue as usize];
            // Where in the sound, and where in this stretch, the two meet.
            let (first, from) = ((now.saturating_sub(*at)) as usize, (at.saturating_sub(now)) as usize);
            for (frame, heard) in (from..frames).zip(sound.as_chunks::<2>().0.iter().skip(first)) {
                let level = over[frame / STEP];
                out[frame * 2] += heard[0] * level;
                out[frame * 2 + 1] += heard[1] * level;
            }
        }
        out.iter_mut().for_each(|sample| *sample = sample.clamp(-1.0, 1.0));

        self.now = ends;
        let cues = &self.cues;
        self.coming.retain(|(at, cue)| at + (cues[*cue as usize].len() / 2) as u64 > ends);
        self.tidy();
        Ok(())
    }

    /// The players come and go by what the person does, or that nobody is there.
    fn call_players(&mut self) {
        let since = self.now - self.touched;
        let players = if since >= samples(ALONE_AFTER) {
            Players::Gone
        } else if self.busy || self.now < self.types_until {
            Players::None
        } else if since >= samples(IDLE_AFTER) {
            Players::Few
        } else {
            Players::All
        };
        if players == self.players {
            return;
        }
        self.players = players;
        let rules = &self.track.rules;
        for (name, part) in LAYERS.iter().zip(&mut self.parts).take(MUSIC) {
            let (seconds, to) = match players {
                Players::All => (rules.idle_back_s.get(*name).copied().unwrap_or(FADE_IN), 1.0),
                Players::Few => {
                    let to = rules.idle_db.get(*name).copied().unwrap_or(Some(0.0));
                    (IDLE_FADE, to.map_or(0.0, gain))
                }
                Players::None => {
                    let stays = AMBIENCE.iter().find(|(stays, _)| stays == name);
                    (AMBIENCE_FADE, stays.map_or(0.0, |(_, louder)| gain(*louder)))
                }
                Players::Gone => (IDLE_FADE, 0.0),
            };
            part.there.go(self.now, samples(seconds), to);
        }
    }

    fn fall_asleep(&mut self) {
        let since = self.now - self.touched;
        // (Not while something is being installed: its end is worth hearing from the sofa.)
        if !self.asleep && since >= samples(ASLEEP_AFTER) && self.install.is_none() && self.now >= self.free {
            self.asleep = true;
            self.present_or_not(IDLE_FADE);
        }
    }

    fn tidy(&mut self) {
        let now = self.now;
        for line in [&mut self.present, &mut self.loudness, &mut self.bells, &mut self.beats, &mut self.between] {
            line.tidy(now);
        }
        self.parts.iter_mut().for_each(|part| {
            part.there.tidy(now);
            part.duck.tidy(now);
        });
    }
}

#[cfg(test)]
#[path = "mixer_tests.rs"]
pub(super) mod tests;
