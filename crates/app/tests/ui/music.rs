//! What the music is told, and when. (What it then sounds like is measured in
//! `src/music/mixer_tests.rs`; that anything comes out of a speaker, no test hears.)

use super::*;
use crumpet_market::music::{End, Say};

const TIDEWAVE: &str = "github:tidewave/tidewave";

impl Session {
    /// The window is open, as it is once the store runs: the music may begin.
    fn with_music(self) -> Session {
        self.app.start_music(&self.ui);
        self
    }

    /// The whole of a long page is in view: only that can be found.
    pub(crate) fn tall(self) -> Session {
        let width = if self.ui.get_effective() == Shell::Mobile { 412.0 } else { 1280.0 };
        self.ui.window().set_size(slint::LogicalSize::new(width, 6000.0));
        self
    }

    /// What the music was told since this was last asked, without how far an install
    /// came and that somebody is there: they are asked after where they matter.
    fn told(&self) -> Vec<Say> {
        let mut told = std::mem::take(&mut *self.told.lock().unwrap());
        told.retain(|say| !matches!(say, Say::Progress(_) | Say::Touched | Say::Typed | Say::Busy(_) | Say::Level(_)));
        told
    }

    /// Whether it was last told that somebody types on the screen's keyboard, or reads.
    fn busy(&self) -> Option<bool> {
        self.told.lock().unwrap().iter().rev().find_map(|say| match say {
            Say::Busy(busy) => Some(*busy),
            _ => None,
        })
    }

    /// How loud it was last told to be.
    fn loudness(&self) -> Option<u8> {
        self.told.lock().unwrap().iter().rev().find_map(|say| match say {
            Say::Level(level) => Some(*level),
            _ => None,
        })
    }
}

/// Andrew's rule: quiet music on a TV from the start; none on a desk and a phone until the
/// person switches it on. Their choice is kept.
#[test]
fn music_starts_on_only_on_a_tv_and_a_choice_is_kept() {
    for (preset, shell, level) in
        [("linux-tv", Shell::Tv, 1), ("linux-x64-arch", Shell::Desktop, 0), ("android-arm64", Shell::Mobile, 0)]
    {
        let s = start(preset, shell).with_music();
        assert_eq!((s.loudness(), s.store().get_music()), (Some(level), level.into()), "{shell:?}");
        assert_eq!(s.saved().settings.music, None, "{shell:?}: nobody has chosen yet");
        s.store().invoke_set_music(2);
        assert_eq!((s.loudness(), s.store().get_music()), (Some(2), 2), "{shell:?}");
        assert_eq!(s.saved().settings.music, Some(2), "{shell:?}");
        s.store().invoke_set_music(0);
        assert_eq!((s.loudness(), s.saved().settings.music), (Some(0), Some(0)), "{shell:?}");
    }
}

/// Whoever switched the sounds off before there was music is not met with music.
#[test]
fn a_tv_whose_sounds_are_off_stays_quiet() {
    let seed = r#"{"settings":{"welcomed":true,"sounds":false}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed)).with_music();
    assert_eq!((s.loudness(), s.store().get_music()), (Some(0), 0));
    // Asked for by itself, it plays.
    s.store().invoke_set_music(1);
    assert_eq!(s.loudness(), Some(1));
}

/// With the remote alone: the row is reached, says where it stands, and OK is the next step.
#[test]
fn a_remote_steps_through_how_loud_the_music_is() {
    let s = start("linux-tv", Shell::Tv).with_music();
    s.store().set_page(3);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.press(Key::DownArrow);
    s.tv_down_to("Music");
    for level in [2, 3, 0, 1] {
        s.press(Key::Return);
        assert_eq!((s.loudness(), s.store().get_music()), (Some(level), level.into()));
        assert!(s.tv_on("Music"), "and the highlight stays where it is");
    }
}

/// On a desk and a phone, each step is a button of its own with a name.
#[test]
fn the_steps_are_buttons_on_a_desk_and_a_phone() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start(preset, shell).with_music().tall();
        s.store().set_page(3);
        for (name, level) in [("Music: Low", 1), ("Music: High", 3), ("Music: Medium", 2), ("Music: Off", 0)] {
            s.click(name);
            assert_eq!(s.store().get_music(), level, "{shell:?}: {name}");
        }
    }
}

/// An install brings its bells, they are told how far it is, and it ends once, with the
/// chime for how it went.
#[test]
fn an_install_is_told_from_its_start_to_how_it_ended() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell).with_music();
        s.app.open(&s.ui, TIDEWAVE);
        s.told();
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 2, "{shell:?}: {}", s.store().get_install_message());
        let far: Vec<f32> = s
            .told
            .lock()
            .unwrap()
            .iter()
            .filter_map(|say| match say {
                Say::Progress(far) => Some(*far),
                _ => None,
            })
            .collect();
        assert!(far.is_sorted() && far.last() == Some(&1.0), "{shell:?}: {far:?}");
        assert_eq!(s.told(), [Say::Started, Say::Ended(End::Finished)], "{shell:?}");
    }
}

/// Paused is not finished and has not failed: its bells go, and nothing marks it.
#[test]
fn a_paused_install_ends_with_no_chime() {
    let s = start("linux-x64-arch", Shell::Tv).with_music();
    s.app.open(&s.ui, TIDEWAVE);
    s.told();
    s.app.pause_the_next_download();
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 4);
    assert_eq!(s.told(), [Say::Started, Say::Ended(End::Stopped)]);
}

#[test]
#[cfg(unix)]
fn an_install_that_failed_has_the_other_chime() {
    use std::os::unix::fs::PermissionsExt;
    let s = start("linux-x64-arch", Shell::Tv).with_music();
    std::fs::write(&s.dirs.elevate, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
    s.app.open(&s.ui, "pacman:swiftkernel");
    s.told();
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 3);
    assert_eq!(s.told(), [Say::Started, Say::Ended(End::Failed)]);
}

/// A key press says that somebody is there, whether or not the sounds are on.
#[test]
fn a_press_is_heard_of_with_the_sounds_off() {
    let s = start("linux-tv", Shell::Tv).with_music();
    s.store().invoke_set_sounds(false);
    s.store().invoke_set_music(1);
    s.told.lock().unwrap().clear();
    // (It is told of once a second at most, and the presses so far were just now.)
    std::thread::sleep(std::time::Duration::from_millis(1050));
    s.press(Key::RightArrow);
    assert_eq!(*s.told.lock().unwrap(), [Say::Touched]);
}

/// Its page in Privacy says what leaves the device for it, on every layout.
#[test]
fn privacy_says_where_the_music_comes_from() {
    let says = "GitHub, once, the first time the music is on: that this device fetched it";
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell).tall();
        s.store().set_page(3);
        assert!(s.has(says), "{shell:?}");
    }
    let s = start("linux-tv", Shell::Tv);
    s.store().set_page(3);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.press(Key::DownArrow);
    s.tv_down_to("What leaves this device");
    s.press(Key::RightArrow);
    s.tv_down_to(&format!("Having the music on: {says}"));
}

/// On a TV, the keyboard on the screen and a long text leave only the ambience.
#[test]
fn a_tv_says_when_somebody_types_or_reads() {
    let s = start("linux-tv", Shell::Tv).with_music();
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    settle();
    assert_ne!(s.busy(), Some(true));
    s.press(Key::UpArrow);
    s.press(Key::Return);
    settle();
    assert_eq!(s.busy(), Some(true), "the search's keyboard is up");
    s.press(Key::Escape);
    settle();
    assert_eq!(s.busy(), Some(false));
    s.store().set_system_log_open(true);
    settle();
    assert_eq!(s.busy(), Some(true));
}

/// On a desk and a phone, each letter of a search says so, and a long text as on a TV. A
/// search that is put away with its page is nobody typing.
#[test]
fn a_letter_typed_in_the_search_is_told_of() {
    for (preset, shell, page) in [("linux-x64-arch", Shell::Desktop, 0), ("android-arm64", Shell::Mobile, 1)] {
        let s = start(preset, shell).with_music();
        let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
        let typed = || std::mem::take(&mut *s.told.lock().unwrap()).contains(&Say::Typed);
        s.store().set_page(page);
        settle();
        typed();
        s.store().set_query("cal".into());
        s.store().set_query("".into());
        settle();
        assert!(!typed(), "{shell:?}: nobody pressed a letter");
        // (On a phone the button of that page is called Search as well.)
        for _ in 0..30 {
            s.press(Key::Tab);
            if s.focused().as_deref() == Some("Search") {
                typed();
                s.press("c");
                if s.store().get_query() == "c" {
                    break;
                }
            }
        }
        settle();
        assert_eq!(s.store().get_query(), "c", "{shell:?}: the keyboard never came to the field");
        assert!(typed(), "{shell:?}");
        s.store().set_system_log_open(true);
        settle();
        assert_eq!(s.busy(), Some(true), "{shell:?}");
        s.store().set_system_log_open(false);
        settle();
        assert_eq!(s.busy(), Some(false), "{shell:?}");
    }
}

/// Handed to a torrent client nothing is installed yet: its bells go, with no chime.
#[test]
fn a_torrent_handed_on_has_no_chime() {
    let s = start("linux-x64-arch", Shell::Desktop).with_music();
    let hash = "c12fe1c06bba254a9dc9f519b335aa7c1367a88a";
    s.store().invoke_set_torrent_client(1);
    s.store().invoke_search(format!("magnet:?xt=urn:btih:{hash}&dn=Example+Image").into());
    s.told();
    s.store().invoke_install(0);
    // (The first time, a word on what torrents are.)
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_install_message(), "Your torrent client is taking it from here.");
    assert_eq!(s.told(), [Say::Started, Say::Ended(End::Stopped)]);
}

/// A video that opens silences the music, and one that is put away brings it back.
#[test]
fn a_video_that_opens_or_closes_is_told_of() {
    let s = start("linux-tv", Shell::Tv).with_music();
    s.app.open(&s.ui, "steam:4100010");
    s.told();
    // (A clip in a post of the makers', which plays here.)
    let clip = s.store().get_news().iter().position(|post| post.watch_here).expect("a clip");
    s.app.watch_news(&s.ui, clip as i32);
    assert_eq!(s.told(), [Say::Video(true)]);
    s.app.stop_video(&s.ui);
    assert_eq!(s.told(), [Say::Video(false)]);
    s.app.stop_video(&s.ui);
    assert_eq!(s.told(), [], "none was open");
}

/// What cannot be fetched is said, is no longer being fetched, and is tried again when the
/// music is next switched on. (The demo's network has no soundtrack to give.)
#[test]
fn a_soundtrack_that_does_not_come_is_said_and_tried_again() {
    let s = start("linux-tv", Shell::Tv);
    s.store().set_demo(false);
    let s = s.with_music();
    assert!(s.store().get_music_failed());
    assert_eq!(s.store().get_music_fetching(), -1);
    s.store().invoke_set_music(0);
    assert!(!s.store().get_music_failed(), "nothing is missing while it is off");
    // Here by now, and switched on again:
    let folder = s.dirs.cache.join("music/c4-1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("track.json"), "{}").unwrap();
    s.store().invoke_set_music(1);
    assert!(!s.store().get_music_failed());
}

/// Closed into the tray it is silent, also where the system says nothing of the window.
#[test]
fn closed_into_the_tray_it_is_silent() {
    let s = start("linux-x64-arch", Shell::Desktop).with_music();
    s.told();
    s.app.window_closed_to_tray();
    assert_eq!(s.told(), [Say::Away(true)]);
    s.app.window_opened(&s.ui);
    assert_eq!(s.told(), [Say::Away(false)]);
    // Started a second time while it is open, it may still be behind another window.
    s.app.window_opened(&s.ui);
    assert_eq!(s.told(), []);
}
