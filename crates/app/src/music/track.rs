//! A soundtrack as it is fetched: one folder with `track.json`, a file for each layer of the
//! music, and the short sounds that go with it. Made by `scripts/music-pack.py`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use symphonia_codec_vorbis::VorbisDecoder;
use symphonia_core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia_core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia_core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia_core::units::Timestamp;
use symphonia_format_ogg::OggReader;

/// Samples a second, left and right, of everything in it.
pub const RATE: u32 = 48_000;

/// The layers: the first five are the music, the last three the bells of an install.
pub const LAYERS: [&str; 8] =
    ["pads", "drone", "melody", "bell-highpad", "texture", "pulse-beats", "pulse-offbeats", "pulse-high"];
/// How many of them are the music.
pub const MUSIC: usize = 5;

#[derive(Debug, Clone, Deserialize)]
pub struct Track {
    format: u32,
    /// How long it is before it starts over, in samples.
    #[serde(rename = "loop")]
    pub round: u64,
    /// How much of the other end is in each layer's file before its start and after its end.
    pub lead: u64,
    /// Samples from one beat to the next.
    pub beat: f64,
    layers: BTreeMap<String, Kept>,
    sounds: BTreeMap<String, Kept>,
    #[serde(default)]
    pub breaths: Vec<Breath>,
    pub rules: Rules,
}

#[derive(Debug, Clone, Deserialize)]
struct Kept {
    file: String,
    /// What brings it back to the level it was made for.
    gain_db: f32,
}

/// Where the track itself fades to almost nothing and comes back, as places in it.
#[derive(Debug, Clone, Deserialize)]
pub struct Breath {
    down: u64,
    low: u64,
    up: u64,
    back: u64,
    depth_db: f32,
}

/// The track's own numbers for how it follows what happens. Decibels are against the
/// layers as they were made.
#[derive(Debug, Clone, Deserialize)]
pub struct Rules {
    pub bells_db: f32,
    pub octave_db: f32,
    /// Between which shares of an install the bells' octave comes in.
    pub octave_from_to: (f32, f32),
    pub duck_db: BTreeMap<String, f32>,
    pub chime_db: f32,
    /// Where each layer goes when nobody has pressed anything for a while: nothing means silent.
    pub idle_db: BTreeMap<String, Option<f32>>,
    pub idle_back_s: BTreeMap<String, f32>,
}

/// From decibels to what a sample is multiplied by.
pub fn gain(decibels: f32) -> f32 {
    10f32.powf(decibels / 20.0)
}

impl Track {
    pub fn read(folder: &Path) -> Result<Track, String> {
        let text = std::fs::read_to_string(folder.join("track.json")).map_err(|e| e.to_string())?;
        let track: Track = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        // Everything after counts on these.
        let beats = track.round as f64 / track.beat;
        let whole = track.beat >= 1000.0 && beats >= 1.0 && (beats - beats.round()).abs() < 0.0001;
        let files = track.layers.values().chain(track.sounds.values());
        let named = files.clone().all(|kept| !kept.file.contains(['/', '\\']) && kept.file.ends_with(".ogg"));
        if track.format != 1 || !whole || !named || LAYERS.iter().any(|name| !track.layers.contains_key(*name)) {
            return Err("this soundtrack is not in a form this version reads".to_string());
        }
        Ok(track)
    }

    /// The layer's file, opened at the start of the loop, and what to multiply it by.
    pub fn layer(&self, folder: &Path, name: &str) -> Result<(Layer, f32), String> {
        let kept = self.layers.get(name).ok_or("there is no such layer")?;
        Ok((Layer::open(&folder.join(&kept.file), self.lead, self.round)?, gain(kept.gain_db)))
    }

    /// A short sound whole, left and right in turn, at the level it is played at.
    pub fn sound(&self, folder: &Path, name: &str) -> Result<Vec<f32>, String> {
        let kept = self.sounds.get(name).ok_or("there is no such sound")?;
        let mut file = Vorbis::open(&folder.join(&kept.file))?;
        let mut whole = Vec::new();
        while let Some((_, samples)) = file.next()? {
            whole.extend_from_slice(samples);
        }
        let level = gain(kept.gain_db);
        whole.iter_mut().for_each(|sample| *sample *= level);
        Ok(whole)
    }

    /// How far down one of the track's own breaths has it at this place, from 1 to nearly 0.
    pub fn breath(&self, place: u64) -> f32 {
        let after = |from: u64| (place + self.round - from) % self.round;
        let span = |from: u64, to: u64| (to + self.round - from) % self.round;
        let eased = |along: f32| 0.5 - 0.5 * (along * std::f32::consts::PI).cos();
        let down = self.breaths.iter().map(|b| {
            if after(b.down) < span(b.down, b.low) {
                b.depth_db * eased(after(b.down) as f32 / span(b.down, b.low) as f32)
            } else if after(b.low) < span(b.low, b.up) {
                b.depth_db
            } else if after(b.up) < span(b.up, b.back) {
                b.depth_db * (1.0 - eased(after(b.up) as f32 / span(b.up, b.back) as f32))
            } else {
                0.0
            }
        });
        gain(-down.fold(0.0, f32::max))
    }
}

/// An Ogg Vorbis file, read a packet at a time.
struct Vorbis {
    reader: OggReader<'static>,
    decoder: VorbisDecoder,
    id: u32,
    samples: Vec<f32>,
}

impl Vorbis {
    fn open(path: &Path) -> Result<Vorbis, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
        let reader = OggReader::try_new(stream, FormatOptions::default()).map_err(|e| e.to_string())?;
        let track = reader.first_track(TrackType::Audio).ok_or("there is no sound in it")?;
        let params = track.codec_params.as_ref().and_then(|params| params.audio()).ok_or("its sound is not known")?;
        let two = params.channels.as_ref().is_some_and(|channels| channels.count() == 2);
        if params.sample_rate != Some(RATE) || !two {
            return Err("its sound is not in the form the player mixes".to_string());
        }
        let decoder = VorbisDecoder::try_new(params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
        let id = track.id;
        Ok(Vorbis { reader, decoder, id, samples: Vec::new() })
    }

    /// The next stretch: where in the file it starts, and its samples, left and right in
    /// turn. Nothing at the end of the file.
    fn next(&mut self) -> Result<Option<(u64, &[f32])>, String> {
        let Some(packet) = self.reader.next_packet().map_err(|e| e.to_string())? else { return Ok(None) };
        let decoded = self.decoder.decode(&packet).map_err(|e| e.to_string())?;
        decoded.copy_to_vec_interleaved(&mut self.samples);
        Ok(Some((u64::try_from(packet.pts.get()).unwrap_or(0), &self.samples)))
    }

    /// Go to somewhere at or before `place`.
    fn seek(&mut self, place: u64) -> Result<(), String> {
        let to = SeekTo::Timestamp { ts: Timestamp::new(place as i64), track_id: self.id };
        self.reader.seek(SeekMode::Accurate, to).map_err(|e| e.to_string())?;
        self.decoder.reset();
        Ok(())
    }
}

/// One layer of the music, going round for as long as it is read.
pub struct Layer {
    file: Vorbis,
    lead: u64,
    round: u64,
    /// What is decoded and not yet read, and how much of it is.
    ready: Vec<f32>,
    used: usize,
    /// The place in the loop the next sample read is from.
    place: u64,
}

/// How much is decoded before a place that is jumped to: a packet's sound is put together
/// with the one before it, which has to be there.
const RUN_UP: u64 = 8192;

impl Layer {
    fn open(path: &Path, lead: u64, round: u64) -> Result<Layer, String> {
        let file = Vorbis::open(path)?;
        let mut layer = Layer { file, lead, round, ready: Vec::new(), used: 0, place: 0 };
        layer.go_to(0)?;
        Ok(layer)
    }

    pub fn place(&self) -> u64 {
        self.place
    }

    pub fn go_to(&mut self, place: u64) -> Result<(), String> {
        let wanted = self.lead + place;
        self.file.seek(wanted.saturating_sub(RUN_UP))?;
        loop {
            let (starts, samples) = self.file.next()?.ok_or("the file ends too soon")?;
            let ends = starts + (samples.len() / 2) as u64;
            if ends > wanted {
                let passed = wanted.checked_sub(starts).ok_or("the place is not in the file")?;
                self.ready.clear();
                self.ready.extend_from_slice(samples);
                self.used = passed as usize * 2;
                self.place = place;
                return Ok(());
            }
        }
    }

    /// Fill `out`, left and right in turn, starting over at the end of the loop.
    pub fn read(&mut self, out: &mut [f32]) -> Result<(), String> {
        let mut filled = 0;
        while filled < out.len() {
            if self.place == self.round {
                self.go_to(0)?;
            }
            if self.used == self.ready.len() {
                let (_, samples) = self.file.next()?.ok_or("the file ends too soon")?;
                self.ready.clear();
                self.ready.extend_from_slice(samples);
                self.used = 0;
            }
            let left = (self.round - self.place) as usize * 2;
            let some = (out.len() - filled).min(self.ready.len() - self.used).min(left);
            out[filled..filled + some].copy_from_slice(&self.ready[self.used..self.used + some]);
            self.used += some;
            self.place += some as u64 / 2;
            filled += some;
        }
        Ok(())
    }
}

/// Unpack a soundtrack's one file into `folder`: only plain files, by their own names.
pub fn unpack(pack: &Path, folder: &Path) -> std::io::Result<()> {
    let mut files = tar::Archive::new(BufReader::new(File::open(pack)?));
    for file in files.entries()? {
        let mut file = file?;
        let name = file.path()?.to_string_lossy().into_owned();
        let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.')) && !name.starts_with('.');
        if !plain || !file.header().entry_type().is_file() {
            return Err(std::io::Error::other("a soundtrack holds something other than its files"));
        }
        std::io::copy(&mut file, &mut File::create(folder.join(name))?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::mixer::tests::tones;

    #[test]
    fn a_place_that_is_jumped_to_sounds_as_it_does_when_come_to() {
        let folder = tones();
        let track = Track::read(&folder).unwrap();
        let read = |layer: &mut Layer, frames: usize| {
            let mut out = vec![0.0; frames * 2];
            layer.read(&mut out).unwrap();
            out
        };
        // (Near the start, in the middle, and across the end of the loop.)
        for place in [1usize, 700, 40_123, 95_000] {
            let (mut come_to, _) = track.layer(&folder, "melody").unwrap();
            read(&mut come_to, place);
            let (mut jumped, _) = track.layer(&folder, "melody").unwrap();
            jumped.go_to(place as u64).unwrap();
            let apart = |a: Vec<f32>, b: Vec<f32>| a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(apart(read(&mut come_to, 5000), read(&mut jumped, 5000)) < 1e-5, "{place}");
            assert_eq!(come_to.place(), jumped.place());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_breath_goes_down_and_comes_back_round_the_end_of_the_loop() {
        let folder = tones();
        let mut track = Track::read(&folder).unwrap();
        assert_eq!(track.breath(5), 1.0);
        track.breaths = vec![Breath { down: 90_000, low: 95_000, up: 1_000, back: 9_000, depth_db: 20.0 }];
        assert_eq!((track.breath(90_000), track.breath(50_000)), (1.0, 1.0));
        assert!((track.breath(95_500) - 0.1).abs() < 1e-6 && (track.breath(500) - 0.1).abs() < 1e-6);
        assert!((track.breath(5_000) - gain(-10.0)).abs() < 1e-3);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_not_a_soundtrack_is_not_read_as_one() {
        let folder = tones();
        let kept = std::fs::read_to_string(folder.join("track.json")).unwrap();
        let with = |from: &str, to: &str| {
            assert!(kept.contains(from), "{from}");
            std::fs::write(folder.join("track.json"), kept.replacen(from, to, 1)).unwrap();
            Track::read(&folder)
        };
        assert!(with("\"format\": 1", "\"format\": 1").is_ok());
        assert!(with("\"format\": 1", "\"format\": 2").is_err());
        assert!(with("\"beat\": 12000", "\"beat\": 0").is_err());
        assert!(with("\"beat\": 12000", "\"beat\": 11999").is_err());
        assert!(with("\"pads.ogg\"", "\"../pads.ogg\"").is_err());
        assert!(with("\"drone\": {", "\"drum\": {").is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_pack_puts_its_files_in_its_folder_and_nowhere_else() {
        let folder = tones();
        let inside = folder.join("inside");
        std::fs::create_dir(&inside).unwrap();
        for name in ["../out.ogg", "a/b.ogg", ".hidden"] {
            let mut tar = tar::Builder::new(Vec::new());
            let mut header = tar::Header::new_ustar();
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_size(1);
            header.set_cksum();
            tar.append(&header, &b"x"[..]).unwrap();
            let pack = folder.join("pack.tar");
            std::fs::write(&pack, tar.into_inner().unwrap()).unwrap();
            assert!(unpack(&pack, &inside).is_err(), "{name}");
        }
        assert!(!folder.join("out.ogg").exists());
        assert_eq!(std::fs::read_dir(&inside).unwrap().count(), 0);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
