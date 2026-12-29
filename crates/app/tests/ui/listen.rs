//! Radio and podcasts: the tab Music, the bar of what plays, and a TV's page of them. The
//! stations and shows are the demo's; the player is a stand-in, told of here and answered for.

use super::*;
use crumpet_fetch::listen::{PODCASTS, RADIO};
use crumpet_fetch_listen::{Do, Is, Now};
use crumpet_market::Air;

/// The player's answers, given by the test.
fn hears(s: &Session, now: Now) {
    s.app.heard_of(&s.ui, now);
}

fn playing(of: u64, at: f64, seconds: Option<f64>) -> Now {
    Now { is: Is::Playing, at, seconds, of, ..Now::default() }
}

/// What the player was asked for since the last time this was asked, in a word each.
fn asked(s: &Session) -> Vec<String> {
    let word = |what: &Do| match what {
        Do::Play(item) if item.live => "play live".to_string(),
        Do::Play(item) => format!("play from {}", item.at),
        Do::Pause => "pause".into(),
        Do::GoOn => "go on".into(),
        Do::Seek(to) => format!("seek {to}"),
        Do::Stop => "stop".into(),
    };
    s.sound.lock().unwrap().drain(..).map(|what| word(&what)).collect()
}

fn air(s: &Session) -> Air<'_> {
    s.ui.global::<Air>()
}

fn names(cards: slint::ModelRc<crumpet_market::SoundCard>) -> Vec<String> {
    cards.iter().map(|card| card.name.to_string()).collect()
}

/// The buttons that do not fit a phone's bar are under it, once it is pressed.
fn open_the_bar(s: &Session, shell: Shell) {
    if shell == Shell::Mobile {
        s.click("More buttons");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    }
}

#[test]
fn a_station_is_played_from_the_tab_music_and_goes_on_over_every_page() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        assert!(!s.has("Kettle FM"), "{shell:?}: it is not among the apps");
        s.click("Music");
        assert!(s.has("Kettle FM") && s.has("The Long Kettle"), "{shell:?}");
        assert!(!s.has(&view_first_pick(&s)), "{shell:?}: no apps are on it");
        assert_fits(&s, "the tab Music");
        s.click("Kettle FM");
        assert_eq!(asked(&s), ["play live"], "{shell:?}");
        assert!(s.has("Now playing: Kettle FM"), "{shell:?}");
        hears(&s, playing(1, 3.0, None));
        s.click("Pause");
        assert_eq!(asked(&s), ["pause"], "{shell:?}");
        hears(&s, Now { is: Is::Paused, ..playing(1, 3.0, None) });
        s.click("Play");
        assert_eq!(asked(&s), ["go on"], "{shell:?}");
        // A station has no place to go to in it.
        assert!(!s.has("Back 15 seconds") && !s.has("Forward 30 seconds"), "{shell:?}");
        open_the_bar(&s, shell);
        s.click("Save it");
        assert_fits(&s, "the bar with its buttons");
        for page in 1..=6 {
            s.store().set_page(page);
            assert!(s.has("Now playing: Kettle FM"), "{shell:?}: page {page}");
        }
        s.click("Discover");
        s.click("Stop");
        assert_eq!(asked(&s), ["stop"], "{shell:?}");
        assert!(!s.has("Now playing: Kettle FM"), "{shell:?}");
        // The one that was kept leads the page, and is there the next time.
        s.click("Music");
        assert_eq!(names(air(&s).get_kept_stations()), ["Kettle FM"], "{shell:?}");
        assert!(s.has("Your stations"), "{shell:?}");
    }
}

#[test]
fn an_episode_goes_on_where_it_was_left() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.click("Music");
        s.click("The Long Kettle");
        assert!(s.has("12. The Long Kettle"), "{shell:?}");
        assert_fits(&s, "a show");
        s.click("Follow");
        let first = air(&s).get_episodes().row_data(0).unwrap();
        air(&s).invoke_play_episode(first.id.clone());
        assert_eq!(asked(&s), ["play from 0"], "{shell:?}");
        hears(&s, playing(1, 400.0, Some(1800.0)));
        // (An answer about what was on before is passed over.)
        hears(&s, playing(0, 9.0, None));
        open_the_bar(&s, shell);
        s.click("Forward 30 seconds");
        s.click("Back 15 seconds");
        assert_eq!(asked(&s), ["seek 430", "seek 415"], "{shell:?}");
        hears(&s, Now { is: Is::Paused, ..playing(1, 700.0, Some(1800.0)) });
        s.click("Stop");
        s.click("Back");
        assert_eq!(names(air(&s).get_followed()), ["The Long Kettle"], "{shell:?}");
        assert!(s.has("Go on listening"), "{shell:?}");
        // From its tile, on from there.
        let begun = air(&s).get_begun().row_data(0).unwrap();
        assert_eq!(asked(&s), ["stop"], "{shell:?}");
        air(&s).invoke_pick(begun);
        assert_eq!(asked(&s), ["play from 700"], "{shell:?}");
        // Heard to its end, it is no more to be gone on with.
        hears(&s, Now { is: Is::Ended, ..playing(2, 1800.0, Some(1800.0)) });
        s.click("Stop");
        assert_eq!(air(&s).get_begun().row_count(), 0, "{shell:?}");
    }
}

#[test]
fn what_is_only_sent_over_plain_http_is_asked_about_once() {
    use crumpet_fetch::Error;
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Sunday Vinyl");
    assert_eq!(asked(&s), ["play live"]);
    let why = Error::PlainHttp { url: "http://vinyl.example/live".into(), host: "vinyl.example".into() };
    let failed = |of| Now { is: Is::Failed, why: Some(Arc::new(why)), of, ..Now::default() };
    hears(&s, failed(1));
    assert!(s.store().get_gate_text().contains("vinyl.example"), "{}", s.store().get_gate_text());
    assert_eq!(asked(&s), [""; 0], "nothing is played before they agree");
    s.click("Listen anyway");
    assert_eq!(asked(&s), ["play live"]);
    hears(&s, playing(2, 1.0, None));
    assert!(s.has("Now playing: Sunday Vinyl") && s.store().get_gate() == 0);
}

#[test]
fn stations_and_podcasts_are_looked_for_by_name_and_kind() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.click("Music");
        air(&s).set_words("kettle".into());
        air(&s).invoke_look();
        assert_eq!(names(air(&s).get_stations()), ["Kettle FM"], "{shell:?}");
        assert_eq!(names(air(&s).get_shows()), ["The Long Kettle"], "{shell:?}");
        air(&s).set_words("no such thing".into());
        air(&s).invoke_look();
        assert!(s.has("No station of that name") && s.has("No podcast of that name"), "{shell:?}");
        air(&s).set_words("".into());
        air(&s).invoke_look();
        s.click("Radio: Show all");
        assert_fits(&s, "all stations");
        s.click("Every country");
        // (Along the row, where a phone does not show it yet.)
        let jazz = air(&s).get_kinds().iter().position(|kind| kind == "Jazz").expect("it is one of the kinds");
        air(&s).set_kind(jazz as i32);
        air(&s).invoke_look();
        assert_eq!(names(air(&s).get_found()), ["Night Train Jazz"], "{shell:?}");
        s.click("Back");
        s.click("Podcasts: Show all");
        assert!(names(air(&s).get_found()).iter().all(|name| name != "Der Kiosk um die Ecke"), "{shell:?}");
        s.click("Every language");
        assert!(names(air(&s).get_found()).contains(&"Der Kiosk um die Ecke".to_string()), "{shell:?}");
    }
}

/// Another player is no way round that question, and is given the safe address where there is one.
#[test]
fn another_player_is_not_handed_what_was_not_agreed_to() {
    use crumpet_fetch::Error;
    let handed = |s: &Session| {
        let file = s.opened.lock().unwrap().pop()?;
        std::fs::read_to_string(file).ok()?.lines().last().map(str::to_string)
    };
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Sunday Vinyl");
    let why = Error::PlainHttp { url: "http://vinyl.example/live".into(), host: "vinyl.example".into() };
    hears(&s, Now { is: Is::Failed, why: Some(Arc::new(why)), of: 1, ..Now::default() });
    s.click("Cancel");
    s.click("Open in another player");
    assert_eq!(handed(&s), None, "it is asked first");
    s.click("Listen anyway");
    assert!(handed(&s).is_some_and(|address| address.starts_with("http://")));
    assert_eq!(asked(&s), ["play live", "stop"], "it is not played here as well");
    // Heard here without a question, it came over https.
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Sunday Vinyl");
    hears(&s, playing(1, 1.0, None));
    s.click("Open in another player");
    assert!(handed(&s).is_some_and(|address| address.starts_with("https://")));
}

/// The tile among the kinds of app, beside the search, is a way there too.
#[test]
fn the_tile_beside_the_search_leads_to_the_tab() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.store().set_page(1);
        s.activate("Browse Radio and podcasts");
        assert_eq!((s.store().get_page(), s.store().get_home_tab()), (0, 4), "{shell:?}");
        assert!(s.has("Kettle FM"), "{shell:?}");
    }
}

#[test]
fn switched_off_they_are_nowhere() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let tabs = |s: &Session| s.store().get_home_tabs().iter().map(|tab| tab.name.to_string()).collect::<Vec<_>>();
    s.click("Music");
    s.click("Kettle FM");
    hears(&s, playing(1, 1.0, None));
    asked(&s);
    s.store().invoke_switch_plugin(RADIO.into(), false);
    assert_eq!(asked(&s), ["stop"], "the station that is on is one of them");
    assert!(!s.has("Kettle FM") && s.has("The Long Kettle"));
    assert!(tabs(&s).contains(&"Music".to_string()));
    s.store().invoke_switch_plugin(PODCASTS.into(), false);
    assert!(!tabs(&s).contains(&"Music".to_string()), "{:?}", tabs(&s));
    s.store().set_page(1);
    assert!(!s.has("Browse Radio and podcasts"));
    s.store().invoke_switch_plugin(PODCASTS.into(), true);
    assert!(tabs(&s).contains(&"Music".to_string()));
}

/// What was saved is not lost without a word when its file is broken.
#[test]
fn what_cannot_be_read_any_more_is_said_to_be_kept_aside() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Kettle FM");
    s.click("Save it");
    fn find(folder: &std::path::Path) -> Option<PathBuf> {
        std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).find_map(|path| match path.is_dir() {
            true => find(&path),
            false => path.to_string_lossy().ends_with("listening.json").then_some(path),
        })
    }
    let file = find(s.dirs.config.parent().unwrap()).expect("what was saved is in a file");
    std::fs::write(&file, "{").unwrap();
    s.click("Discover");
    s.click("Music");
    let said = s.store().get_toast();
    assert!(said.starts_with("What you saved of radio and podcasts could not be read"), "{said}");
    let aside = PathBuf::from(said.split("kept as ").nth(1).unwrap().trim_end_matches('.'));
    assert_eq!(std::fs::read_to_string(aside).unwrap(), "{");
    assert_eq!(air(&s).get_kept_stations().row_count(), 0);
}

#[test]
fn family_mode_leaves_out_what_calls_itself_explicit() {
    let seed = r#"{"settings":{"welcomed":true}}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
    s.click("Music");
    assert!(names(air(&s).get_shows()).contains(&"Unfiltered at Midnight".to_string()));
    s.store().invoke_set_family_mode(true);
    assert!(!names(air(&s).get_shows()).contains(&"Unfiltered at Midnight".to_string()));
}

/// A TV has it among its categories: what can be pressed is on the left.
#[test]
fn a_tv_plays_a_station_and_goes_back_the_way_it_came() {
    let s = start("linux-tv", Shell::Tv);
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    settle();
    s.tv_tab("Categories");
    settle();
    let at = s.store().get_tv_categories().iter().position(|kind| kind.name == "Radio and podcasts");
    assert!(at.is_some(), "it is among the categories");
    s.click("Radio and podcasts");
    settle();
    assert!(air(&s).get_tv(), "its page is open");
    assert_eq!(s.focused().as_deref(), Some("Search"));
    s.press(Key::DownArrow);
    assert_eq!(s.focused().as_deref(), Some("Night Train Jazz"));
    s.press(Key::Return);
    assert_eq!(asked(&s), ["play live"]);
    hears(&s, playing(1, 1.0, None));
    settle();
    // The player's buttons are above now, and the remote is still on the station.
    assert_eq!(s.focused().as_deref(), Some("Night Train Jazz"));
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    assert_eq!(s.focused().as_deref(), Some("Pause"));
    s.press(Key::Return);
    assert_eq!(asked(&s), ["pause"]);
    let window = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    for name in ["Pause", "Search", "All stations", "Night Train Jazz"] {
        let button = &s.labelled(name)[0];
        assert!(button.absolute_position().x < window * 0.7, "{name} is on the left");
    }
    // Back leaves the page, and what plays goes on, with a mark in the corner that says so.
    hears(&s, playing(1, 2.0, None));
    s.press(Key::Escape);
    settle();
    assert!(!air(&s).get_tv());
    assert_eq!(asked(&s), [""; 0]);
    assert!(s.has("Now playing: Night Train Jazz"));
}
