//! Soft music while the person looks about, as a games console's menus have: it steps back
//! for the bells of an install, ends them with a chime, and is silent under a video or behind
//! another window. On a TV it is on, quietly, from the start; on a desk and a phone it waits
//! to be switched on (Andrew's rule, 2026-12-14).
//!
//! The music is Crumpet's own, made as code from sounds in the public domain, and is not in
//! the program: 8 MB, fetched once, the first time it is on. `scripts/music-pack.py` packs it.
//!
//! - `track.rs` reads a soundtrack, `line.rs` moves a level, and `mixer.rs` puts the two
//!   together by what happens.
//! - `player.rs` is the thread it runs on and `speakers.rs` the sound device.
//! - Here is what the store tells it, and when.

mod line;
mod mixer;
mod player;
mod speakers;
mod track;

pub use mixer::End;
pub use player::Say;

use crate::{App, AppWindow, Store};
use crumpet_fetch::error::{Error, Result};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The soundtrack this version plays: its address, its size, and the SHA-256 of what must
/// arrive. One that is not exactly this is not used.
struct Pack {
    /// Its folder, so that a newer one does not mix with it.
    name: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

/// (Crumpet Market 0.12.0 fetches the same file from the repository `Crumpet-Music`, where
/// it was first kept. That commit has to stay there for as long as anybody uses 0.12.0.)
const PACK: Pack = Pack {
    name: "c4-1", // (not shown)
    url: "https://raw.githubusercontent.com/OnCrumpet/Crumpet-BGM/0149f10d5e5aac1d97da1e8162fd73269815fcf7/crumpet-music-c4-1.tar",
    size: 8_448_000,
    sha256: "a4a3e25c36601940c435ecceb36bdb8531d765d2e5fbdff6a4dc366bde615e47",
};

/// How long after the window opened the music is fetched, where it is on from the start:
/// the first page comes first.
const FIRST_PAGE_FIRST: Duration = Duration::from_secs(10);

/// Whoever is told instead of the speakers. For tests.
pub type Tune = Arc<dyn Fn(Say) + Send + Sync>;

/// What of the music belongs to the open store.
#[derive(Default)]
pub(crate) struct Music {
    player: Mutex<Option<player::Player>>,
    /// Told in place of the player, in a test.
    tune: Option<Tune>,
    /// The window is open: before that nothing is fetched or played.
    ready: AtomicBool,
    fetching: AtomicBool,
    /// It could not be fetched, or not be played: said in Settings, and tried again when it is next switched
    /// on or the store is next opened.
    failed: AtomicBool,
    /// How far the fetching is, in hundredths.
    fetched: AtomicU64,
    /// When the player last heard that somebody is there, in milliseconds.
    touched: AtomicU64,
    /// The same for a letter that was typed.
    typed: AtomicU64,
    /// A long text, or the keyboard on the screen, is open.
    busy: AtomicBool,
    /// Another window is in front, or none of the store's is open. (On Android the
    /// player hears it from there.)
    away: AtomicBool,
    /// The install whose bells are playing, by its id.
    install: Mutex<Option<String>>,
}

impl Music {
    /// (`tune` is for tests: whoever is told in place of the player.)
    pub(crate) fn told_to(tune: Option<Tune>) -> Music {
        Music { tune, ..Default::default() }
    }

    fn say(&self, what: Say) {
        match (&self.tune, &*self.player.lock().unwrap()) {
            (Some(tune), _) => tune(what),
            (None, Some(player)) => player.say(what),
            _ => {}
        }
    }

    /// What a player that begins only now is told: its soundtrack, which may have been coming
    /// for minutes, and what it missed meanwhile.
    fn so_far(&self, folder: PathBuf, video: bool) -> Vec<Say> {
        let mut told = vec![Say::Here(folder), Say::Video(video), Say::Busy(self.busy.load(Ordering::SeqCst))];
        if cfg!(not(target_os = "android")) {
            told.push(Say::Away(self.away.load(Ordering::SeqCst)));
        }
        // An install that is under way already.
        if self.install.lock().unwrap().is_some() {
            told.push(Say::Started);
        }
        told
    }

    /// An install ended, or (`Stopped`) was let go of with nothing to say. One that has
    /// been said to have ended already is not ended twice, and one that was never announced
    /// has its chime only where it does not cut off another's bells.
    fn ended(&self, id: &str, end: End) {
        let mut playing = self.install.lock().unwrap();
        let ours = playing.take_if(|playing| playing.eq_ignore_ascii_case(id)).is_some();
        let heard = ours || (playing.is_none() && end != End::Stopped);
        drop(playing);
        if heard {
            self.say(Say::Ended(end));
        }
    }

    /// The player could not go on. What is kept in `ours` is damaged, then, and goes, to be
    /// fetched again when the music is next switched on or the store is next opened.
    fn broke(&self, playing: &Path, ours: &Path) {
        *self.player.lock().unwrap() = None;
        if playing == ours {
            let _ = std::fs::remove_dir_all(ours);
        }
        self.failed.store(true, Ordering::SeqCst);
    }
}

/// The soundtrack to play in place of the store's own, to hear music that is still being
/// made: see docs/DEVELOPMENT.md.
fn named() -> Option<PathBuf> {
    std::env::var_os("CRUMPET_MUSIC").map(PathBuf::from) // (not shown)
}

/// Where soundtracks are kept: with what can be fetched again.
fn folder(cache: &Path) -> PathBuf {
    cache.join("music").join(PACK.name)
}

/// Fetch the soundtrack and unpack it, whole or not at all.
fn fetch(http: &dyn crumpet_fetch::http::Http, pack: &Pack, into: &Path, progress: &mut dyn FnMut(u64)) -> Result<()> {
    let coming = into.with_extension("coming");
    let _ = std::fs::remove_dir_all(&coming);
    std::fs::create_dir_all(&coming)?;
    let done = (|| {
        let packed = coming.join("pack.tar");
        let sum = http.download(pack.url, &packed, &mut |so_far, _| {
            progress(so_far);
            // (More than there is of it is not it, and is not fetched to its end.)
            so_far <= pack.size
        })?;
        if sum != pack.sha256 {
            let why = "The music did not arrive as it should be."; // (not shown)
            return Err(Error::Unsupported(why.to_string()));
        }
        track::unpack(&packed, &coming)?;
        std::fs::remove_file(&packed)?;
        let _ = std::fs::remove_dir_all(into);
        std::fs::rename(&coming, into)?;
        Ok(())
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&coming);
    }
    done
}

impl App {
    /// The window is open. Not for a run that takes a picture and leaves, or a test.
    pub fn start_music(self: &Arc<Self>, ui: &AppWindow) {
        if self.silent && self.music.tune.is_none() {
            return;
        }
        let (app, weak) = (self.clone(), ui.as_weak());
        let open = move || {
            app.music.ready.store(true, Ordering::SeqCst);
            if let Some(ui) = weak.upgrade() {
                app.tune_music(&ui);
            }
        };
        // (Already here, it need not wait.)
        match self.inline || self.soundtrack().is_some() {
            true => open(),
            false => slint::Timer::single_shot(FIRST_PAGE_FIRST, open),
        }
    }

    /// The soundtrack's folder, where it is on this device.
    fn soundtrack(&self) -> Option<PathBuf> {
        named().or_else(|| Some(folder(&self.dirs.cache))).filter(|folder| folder.join("track.json").is_file())
    }

    /// How loud the music is, from 0, off, to 3.
    fn music_level(&self) -> u8 {
        self.state.lock().unwrap().settings.music_level(self.shell_now())
    }

    /// The setting, the layout or the soundtrack is not what it was: the player follows.
    pub(crate) fn tune_music(self: &Arc<Self>, ui: &AppWindow) {
        let level = self.music_level();
        let music = &self.music;
        if music.ready.load(Ordering::SeqCst) {
            match self.soundtrack() {
                Some(folder) if level > 0 && music.tune.is_none() && !music.failed.load(Ordering::SeqCst) => {
                    self.start_player(ui, folder)
                }
                // One that was named and is not there: fetching the store's own would not
                // bring it.
                None if level > 0 && named().is_some() => music.failed.store(true, Ordering::SeqCst),
                // (The demo fetches nothing from the network.)
                None if level > 0 && !music.failed.load(Ordering::SeqCst) && !ui.global::<Store>().get_demo() => {
                    self.fetch_music(ui)
                }
                _ => {}
            }
            music.say(Say::Level(level));
        }
        self.show_music(ui);
    }

    /// Have the player begin, where there is none yet.
    fn start_player(self: &Arc<Self>, ui: &AppWindow, folder: PathBuf) {
        let mut playing = self.music.player.lock().unwrap();
        if playing.is_some() {
            return;
        }
        // (Not holding on to the store: the store holds on to the player.)
        let (app, weak, plays) = (Arc::downgrade(self), ui.as_weak(), folder.clone());
        let player = player::Player::start(move || {
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if let Some(app) = app.upgrade() {
                    app.music.broke(&plays, &self::folder(&app.dirs.cache));
                    app.show_music(&ui);
                }
            });
        });
        #[cfg(target_os = "android")]
        crate::android::tell_music(player.sender());
        let so_far = self.music.so_far(folder, ui.global::<Store>().get_video_open());
        so_far.into_iter().for_each(|say| player.say(say));
        *playing = Some(player);
    }

    fn fetch_music(self: &Arc<Self>, ui: &AppWindow) {
        if self.music.fetching.swap(true, Ordering::SeqCst) {
            return;
        }
        self.music.fetched.store(0, Ordering::SeqCst);
        let weak = ui.as_weak();
        self.job(
            move |app| {
                let mut last = 0;
                let http = app.catalog().http();
                fetch(http.as_ref(), &PACK, &folder(&app.dirs.cache), &mut |so_far| {
                    let percent = (so_far * 100 / PACK.size).min(100);
                    if percent != last {
                        last = percent;
                        app.music.fetched.store(percent, Ordering::SeqCst);
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.global::<Store>().set_music_fetching(percent as i32);
                        });
                    }
                })
            },
            |app, ui, fetched| {
                app.music.fetching.store(false, Ordering::SeqCst);
                // Said in Settings and nowhere else: nobody asked for it on a TV.
                app.music.failed.store(fetched.is_err(), Ordering::SeqCst);
                app.tune_music(ui);
            },
        );
    }

    /// What Settings says of it.
    fn show_music(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_music(self.music_level().into());
        store.set_music_fetching(match self.music.fetching.load(Ordering::SeqCst) {
            true => self.music.fetched.load(Ordering::SeqCst) as i32,
            false => -1,
        });
        store.set_music_failed(self.music.failed.load(Ordering::SeqCst) && self.music_level() > 0);
    }

    /// The person chose how loud, or off.
    pub(crate) fn set_music(self: &Arc<Self>, ui: &AppWindow, level: i32) {
        let level = level.clamp(0, 3) as u8;
        self.update_state(ui, |state| state.settings.music = Some(level));
        self.music.failed.store(false, Ordering::SeqCst);
        self.music.ready.store(!self.silent || self.music.tune.is_some(), Ordering::SeqCst);
        self.tune_music(ui);
    }

    /// The person pressed or moved something. Said once a second at most.
    pub(crate) fn music_touched(&self) {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |since| since.as_millis() as u64);
        if now.abs_diff(self.music.touched.load(Ordering::Relaxed)) >= 1000 {
            self.music.touched.store(now, Ordering::Relaxed);
            self.music.say(Say::Touched);
        }
    }

    /// The person typed a letter. Said once a second at most.
    pub(crate) fn music_typed(&self) {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |since| since.as_millis() as u64);
        if now.abs_diff(self.music.typed.load(Ordering::Relaxed)) >= 1000 {
            self.music.typed.store(now, Ordering::Relaxed);
            self.music.say(Say::Typed);
        }
    }

    /// A long text, or the keyboard on the screen, was opened or closed.
    pub(crate) fn music_busy(&self, busy: bool) {
        self.music.busy.store(busy, Ordering::SeqCst);
        self.music.say(Say::Busy(busy));
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn music_video(&self, open: bool) {
        self.music.say(Say::Video(open));
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn music_away(&self, away: bool) {
        self.music.away.store(away, Ordering::SeqCst);
        self.music.say(Say::Away(away));
    }

    pub(crate) fn music_install_started(&self, id: &str) {
        *self.music.install.lock().unwrap() = Some(id.to_string());
        self.music.say(Say::Started);
    }

    /// An install ended (see [`Music::ended`]).
    pub(crate) fn music_install_ended(&self, id: &str, end: End) {
        self.music.ended(id, end);
    }

    pub(crate) fn music_install_at(&self, progress: f32) {
        if self.music.install.lock().unwrap().is_some() {
            self.music.say(Say::Progress(progress));
        }
    }

    /// Have the music make this sound of moving about, in its own key. `false` where there
    /// is none playing, and Crumpet Kit's own is to be heard.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn music_press(&self, sound: crate::sound::Sound) -> bool {
        let player = self.music.player.lock().unwrap();
        player.as_ref().filter(|player| player.is_playing()).inspect(|player| player.say(Say::Press(sound))).is_some()
    }
}

#[cfg(test)]
mod tests;
