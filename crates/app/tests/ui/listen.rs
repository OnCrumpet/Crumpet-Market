//! Radio and podcasts: the tab Music, the bar of what plays, and a TV's page of them. The
//! stations and shows are the demo's; the player is a stand-in, told of here and answered for.

use super::*;
use crumpet_fetch::listen::kept::Kept;
use crumpet_fetch::listen::{PODCASTS, RADIO};
use crumpet_fetch_listen::{Do, Is, Now, Reading};
use crumpet_market::{Air, SoundCard};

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
        Do::Play(item) if item.from.may_be_plain() => "play live, over http too".to_string(),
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

fn tabs(s: &Session) -> Vec<String> {
    s.store().get_home_tabs().iter().map(|tab| tab.name.to_string()).collect()
}

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
}

fn saved_in(folder: &std::path::Path) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).find_map(|path| match path.is_dir() {
        true => saved_in(&path),
        false => path.to_string_lossy().ends_with("listening.json").then_some(path),
    })
}

/// Where the first episode of the show that is open would be gone on with, as written down.
fn place(s: &Session) -> f64 {
    let kept = Kept::read(&saved_in(s.dirs.config.parent().unwrap()).expect("something is written down"));
    kept.place(&air(s).get_show().id, "12")
}

/// Open the demo's first show, and play its first episode.
fn play_first(s: &Session) -> slint::SharedString {
    let shows = air(s).get_shows();
    air(s).invoke_pick(shows.iter().find(|show| show.name == "The Long Kettle").expect("it is among the shows"));
    let first = air(s).get_episodes().row_data(0).unwrap().id;
    air(s).invoke_play_episode(first.clone());
    first
}

/// The real player's part: it finds where the sound of what was put on last is.
fn finds(s: &Session) -> String {
    let sound = s.sound.lock().unwrap();
    let put_on = sound.iter().rev().find_map(|what| match what {
        Do::Play(item) => Some(item),
        _ => None,
    });
    let from = &put_on.expect("something was put on").from;
    assert!(Reading::open(from, true).is_ok());
    from.found().unwrap().address
}

/// The address another player was handed.
fn handed(s: &Session) -> Option<String> {
    let file = s.opened.lock().unwrap().pop()?;
    std::fs::read_to_string(file).ok()?.lines().last().map(str::to_string)
}

/// To the page of them on a TV.
fn open_on_a_tv(s: &Session) {
    s.tv_tab("Categories");
    wait(900);
    s.click("Radio and podcasts");
    wait(900);
    assert!(air(s).get_tv(), "its page is open");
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
        // (What it says comes in paragraphs. More than one would be drawn over the next episode.)
        assert!(first.about.contains("Made up for the demo") && !first.about.contains('\n'), "{}", first.about);
        air(&s).invoke_play_episode(first.id.clone());
        assert_eq!(asked(&s), ["play from 0"], "{shell:?}");
        hears(&s, playing(1, 400.0, Some(1800.0)));
        // (An answer about what was on before is passed over.)
        hears(&s, playing(0, 9.0, None));
        open_the_bar(&s, shell);
        s.click("Forward 30 seconds");
        s.click("Back 15 seconds");
        assert_eq!(asked(&s), ["seek 430", "seek 415"], "{shell:?}");
        hears(&s, playing(1, 699.0, Some(1800.0)));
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
    assert_eq!(asked(&s), ["play live, over http too"]);
    hears(&s, playing(2, 1.0, None));
    assert!(s.has("Now playing: Sunday Vinyl") && s.store().get_gate() == 0);
    // Nor is it asked the next time.
    s.click("Stop");
    s.click("Sunday Vinyl");
    assert_eq!(asked(&s), ["stop", "play live, over http too"]);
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

/// What is typed with a remote is looked for, as what is typed on a keyboard is.
#[test]
fn a_remote_looks_for_a_station_by_its_name() {
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    s.tv_up_to("Search");
    s.press(Key::Return);
    assert_eq!(s.store().get_osk_target(), 5, "OK brings up the keyboard");
    for letter in ["k", "e", "t", "t", "l", "e"] {
        s.press(letter);
    }
    s.press(Key::Menu);
    wait(900);
    assert_eq!(names(air(&s).get_stations()), ["Kettle FM"]);
}

/// Another player is no way round that question, and is given the safe address where there is one.
#[test]
fn another_player_is_not_handed_what_was_not_agreed_to() {
    use crumpet_fetch::Error;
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
    s.click("Kettle FM");
    finds(&s);
    hears(&s, playing(1, 1.0, None));
    s.click("Open in another player");
    assert!(handed(&s).is_some_and(|address| address.starts_with("https://")));
    // It could not be fetched here, so nobody knows what is behind its address.
    s.click("Harbour Classics");
    hears(&s, Now { is: Is::Failed, of: 2, ..Now::default() });
    s.click("Open in another player");
    assert_eq!(handed(&s), None, "it is asked first");
    assert!(s.store().get_gate_text().contains("could not be checked"), "{}", s.store().get_gate_text());
    s.click("Listen anyway");
    assert!(handed(&s).is_some());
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

/// Among the plugins each has a page as the others have, with what it is sent and its website;
/// and on a TV a switch, in a section of their own.
#[test]
fn each_is_a_plugin() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        for (id, name, site) in
            [(RADIO, "Radio", "https://www.radio-browser.info/"), (PODCASTS, "Podcasts", "https://podcastindex.org/")]
        {
            s.click("Plugins");
            s.open_plugin(id);
            let host = site.trim_start_matches("https://").trim_start_matches("www.").trim_end_matches('/');
            assert_eq!((s.store().get_plugin_site().as_str(), s.store().get_plugin_by().as_str()), (site, host));
            assert!(s.has("What it is sent") && s.has("Open its website  ↗"), "{shell:?}: {name}");
            assert!(!s.has("How safe is it?") && !s.has("Open on GitHub  ↗"), "{shell:?}: {name} is no store");
            s.click_further_down(&format!("Use {name}"));
            assert!(!s.store().get_plugin().on, "{shell:?}: {name}");
        }
        assert!(tabs(&s).iter().all(|tab| tab != "Music"), "{shell:?}: both are off: {:?}", tabs(&s));
    }

    let tv = start("linux-tv", Shell::Tv);
    tv.tv_tab("Plugins");
    tv.tv_down_to("Radio");
    tv.press(Key::Return);
    let is_on = |at| air(&tv).get_plugins().row_data(at).unwrap().on;
    assert!(!is_on(0) && is_on(1));
    tv.press(Key::DownArrow);
    assert!(tv.tv_on("Podcasts"), "on {:?}", tv.focused());
    // Along the sections: this one is where it should be, and those after it still lead to what
    // they are named for.
    tv.press(Key::LeftArrow);
    for name in ["Radio and podcasts", "Other stores", "Community", "Information about apps"] {
        assert!(tv.tv_on(name), "not {name}: on {:?}", tv.focused());
        tv.press(Key::DownArrow);
    }
    tv.press(Key::UpArrow);
    tv.press(Key::RightArrow);
    assert!(tv.tv_on("Wikidata"), "on {:?}", tv.focused());
    tv.press(Key::LeftArrow);
    (0..3).for_each(|_| tv.press(Key::UpArrow));
    tv.press(Key::RightArrow);
    assert!(tv.tv_on("Radio"), "on {:?}", tv.focused());
}

/// The stations of another country come first once the person has chosen it.
#[test]
fn another_country_has_other_stations_first() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    let first = || air(&s).get_stations().row_data(0).unwrap();
    s.store().invoke_set_country("CA".into());
    assert!(first().line.contains("Canada"), "{}", first().line);
    s.store().invoke_set_country("GB".into());
    assert!(first().line.contains("United Kingdom"), "{}", first().line);
}

/// What another Crumpet app switches while this one is open is so here; and what is off is off
/// from the first after a restart, on the page of plugins too.
#[test]
fn a_switch_holds_for_every_crumpet_app_and_after_a_restart() {
    let shown = |s: &Session| [0, 1].map(|at| air(s).get_plugins().row_data(at).unwrap().on);
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    play_first(&s);
    // (The one off and on again, so that there is a file of what is kept.)
    [false, true].into_iter().for_each(|on| s.store().invoke_switch_plugin(RADIO.into(), on));
    asked(&s);
    assert_eq!(shown(&s), [true, true]);
    let file = saved_in(s.dirs.config.parent().unwrap()).expect("what was switched is in a file");
    Kept::change(&file, |kept| kept.switch(PODCASTS, false)).unwrap();
    s.app.look_at_library(&s.ui);
    assert_eq!(shown(&s), [true, false]);
    assert_eq!(asked(&s), ["stop"], "what plays is of the one switched off");

    let again = start_as_store_in(s.dirs.clone(), "linux-x64-arch", "", r#"{"settings":{"welcomed":true}}"#);
    assert_eq!(shown(&again), [true, false], "as Crumpet Market opens");
}

/// What was saved is not lost without a word when its file is broken.
#[test]
fn what_cannot_be_read_any_more_is_said_to_be_kept_aside() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Kettle FM");
    s.click("Save it");
    let file = saved_in(s.dirs.config.parent().unwrap()).expect("what was saved is in a file");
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

/// On a TV the mark that something plays leads back to the page: also once Family mode was
/// switched on meanwhile, nothing it hides is there.
#[test]
fn the_mark_of_what_plays_leads_to_nothing_family_mode_hides() {
    let explicit = "Unfiltered at Midnight".to_string();
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    assert!(names(air(&s).get_shows()).contains(&explicit));
    s.click("Night Train Jazz");
    hears(&s, playing(1, 1.0, None));
    wait(900);
    s.press(Key::Escape);
    wait(900);
    assert!(!air(&s).get_tv(), "the page is left");
    s.store().invoke_set_family_mode(true);
    assert!(!names(air(&s).get_shows()).contains(&explicit), "nothing of it is kept for later");
    air(&s).invoke_tv_open(true);
    wait(900);
    assert_eq!(air(&s).get_on().name, "Night Train Jazz", "what plays goes on");
    let shows = names(air(&s).get_shows());
    assert!(!shows.is_empty() && !shows.contains(&explicit), "{shows:?}");
    let lines = air(&s).get_tv_lines();
    assert!(!lines.iter().flat_map(|line| names(line.cards)).any(|name| name == explicit));
}

/// Switched off while the tab is open, what the person follows is gone with the rest; switched
/// on again, all of it is back without leaving the tab.
#[test]
fn a_switch_lays_the_open_tab_out_anew() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("The Long Kettle");
    s.click("Follow");
    s.click("Discover");
    s.click("Music");
    assert_eq!(names(air(&s).get_followed()), ["The Long Kettle"]);
    s.store().invoke_switch_plugin(PODCASTS.into(), false);
    assert_eq!((air(&s).get_followed().row_count(), air(&s).get_shows().row_count()), (0, 0));
    assert!(air(&s).get_stations().row_count() > 0, "the other one stays");
    s.store().invoke_switch_plugin(PODCASTS.into(), true);
    assert_eq!(names(air(&s).get_followed()), ["The Long Kettle"]);
    assert!(air(&s).get_shows().row_count() > 0);
}

/// The mark leads back to the page as it was left, with the show that was open: only what had
/// to be put away is made anew. And a layout chosen meanwhile does not leave the tab empty.
#[test]
fn what_was_put_away_is_laid_out_again_wherever_it_is_seen_next() {
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    s.click("The Long Kettle");
    wait(900);
    let episodes = air(&s).get_episodes();
    assert!(episodes.row_count() > 0);
    air(&s).invoke_play_episode(episodes.row_data(0).unwrap().id);
    hears(&s, playing(1, 1.0, Some(600.0)));
    air(&s).invoke_tv_open(true);
    assert!(air(&s).get_episodes() == episodes, "the same list, not fetched again");
    // Put away with the page closed, nothing of the show comes back with the player's news.
    air(&s).set_tv(false);
    s.store().invoke_set_country("GB".into());
    hears(&s, playing(1, 9.0, Some(600.0)));
    assert_eq!((air(&s).get_episodes().row_count(), air(&s).get_stations().row_count()), (0, 0));
    // The page comes back from under another, without being opened anew.
    air(&s).set_tv(true);
    air(&s).invoke_tv_measured();
    assert!(air(&s).get_stations().row_count() > 0 && air(&s).get_shows().row_count() > 0);

    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.store().set_shell(Shell::Tv);
    s.store().invoke_set_family_mode(true);
    assert_eq!(air(&s).get_stations().row_count(), 0);
    s.store().invoke_set_interface(1);
    assert!(s.store().get_shell() != Shell::Tv);
    assert!(air(&s).get_stations().row_count() > 0, "the tab is open again, and has its rows");
}

/// A remote steps through the countries one by one: nobody is asked for the stations of each
/// while the page of them is not open.
#[test]
fn a_tv_asks_for_no_stations_while_the_country_is_chosen() {
    let s = start("linux-tv", Shell::Tv);
    // (As in a window that was a computer's before, and is a TV's now.)
    s.store().set_home_tab(4);
    for country in ["CA", "GB"] {
        s.store().invoke_set_country(country.into());
        assert_eq!(air(&s).get_stations().row_count(), 0, "{country}");
    }
    open_on_a_tv(&s);
    let first = air(&s).get_stations().row_data(0).unwrap();
    assert!(first.line.contains("United Kingdom"), "{}", first.line);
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

/// While it is still being fetched nobody knows whether the person has to be asked, nor where
/// the sound is: the other player gets it as soon as that is known.
#[test]
fn another_player_is_handed_what_is_still_on_its_way_once_it_is_found() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Kettle FM");
    s.click("Open in another player");
    assert_eq!(handed(&s), None, "it is not known yet");
    assert!(s.store().get_toast().contains("Kettle FM"), "and it is said that it is being opened");
    // Paused instead, it begins nowhere.
    s.click("Pause");
    hears(&s, Now { is: Is::Paused, ..playing(1, 0.0, None) });
    assert_eq!(handed(&s), None, "it was paused");
    // Asked for then, it is looked for first as well.
    s.click("Open in another player");
    assert_eq!(handed(&s), None, "it is not known yet");
    let found = finds(&s);
    hears(&s, playing(1, 0.0, None));
    assert_eq!(handed(&s), Some(found));
    assert_eq!(asked(&s), ["play live", "pause", "go on", "stop"], "it is not played here as well");
}

fn paused(of: u64, at: f64) -> Now {
    Now { is: Is::Paused, ..playing(of, at, Some(1800.0)) }
}

/// Gone on with and lost before anything was heard: where it was left is not lost with it.
#[test]
fn an_episode_that_does_not_come_keeps_its_place() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    let first = play_first(&s);
    hears(&s, playing(1, 700.0, Some(1800.0)));
    hears(&s, paused(1, 700.0));
    s.click("Stop");
    assert_eq!(place(&s), 700.0);
    air(&s).invoke_play_episode(first);
    hears(&s, Now { is: Is::Failed, ..playing(2, 0.0, None) });
    assert_eq!(place(&s), 700.0);
}

/// Gone to another place in it, and stopped before it was heard there: it is that place.
#[test]
fn where_the_person_went_to_counts_before_it_is_heard() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    let first = play_first(&s);
    hears(&s, playing(1, 700.0, Some(1800.0)));
    s.click("Forward 30 seconds");
    // (The player still says where it was.)
    hears(&s, Now { is: Is::Coming, ..playing(1, 700.0, Some(1800.0)) });
    s.click("Stop");
    assert_eq!(place(&s), 730.0);
    // While it is on its way it can be paused, and is not let go of.
    asked(&s);
    air(&s).invoke_play_episode(first);
    s.click("Pause");
    assert_eq!(asked(&s), ["play from 730", "pause"]);
}

/// Marked as heard, it stays so while it plays on; not once the person goes on with it.
#[test]
fn an_episode_marked_as_heard_while_it_plays_stays_so() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    let first = play_first(&s);
    hears(&s, playing(1, 740.0, Some(1800.0)));
    air(&s).invoke_mark_episode(first, true);
    hears(&s, paused(1, 750.0));
    assert!(air(&s).get_episodes().row_data(0).unwrap().heard);
    s.click("Back 15 seconds");
    hears(&s, playing(1, 735.0, Some(1800.0)));
    hears(&s, paused(1, 736.0));
    assert_eq!(place(&s), 736.0);
}

/// Heard to its end, or stopped by the person or a fault in its last minute, and marked as
/// not heard: stopping it does not take that back.
#[test]
fn an_episode_marked_as_not_heard_after_its_end_stays_so() {
    for is in [Is::Ended, Is::Paused, Is::Failed] {
        let s = start("linux-x64-arch", Shell::Desktop);
        s.click("Music");
        let first = play_first(&s);
        hears(&s, playing(1, 1790.0, Some(1800.0)));
        hears(&s, Now { is, ..playing(1, 1795.0, Some(1800.0)) });
        let heard = || air(&s).get_episodes().row_data(0).unwrap().heard;
        assert!(heard(), "{is:?}");
        air(&s).invoke_mark_episode(first, false);
        s.click("Stop");
        assert!(!heard(), "{is:?}");
    }
}

/// Marked as heard by mistake in the middle of it, and that taken back: the place it was at is
/// kept.
#[test]
fn a_heard_mark_taken_back_leaves_the_place() {
    for is in [Is::Paused, Is::Failed] {
        let s = start("linux-x64-arch", Shell::Desktop);
        s.click("Music");
        let first = play_first(&s);
        hears(&s, playing(1, 740.0, Some(1800.0)));
        hears(&s, Now { is, ..playing(1, 750.0, Some(1800.0)) });
        air(&s).invoke_mark_episode(first.clone(), true);
        air(&s).invoke_mark_episode(first, false);
        assert_eq!(place(&s), 750.0, "{is:?}: at once, as the app may be closed next");
        s.click("Stop");
        assert_eq!(place(&s), 750.0, "{is:?}");
        assert!(!air(&s).get_episodes().row_data(0).unwrap().heard, "{is:?}");
    }
}

/// On a TV, what is told of a show stays above what plays, however long its words are.
#[test]
fn a_tv_tells_of_a_show_above_what_plays() {
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    play_first(&s);
    hears(&s, playing(1, 20.0, Some(1800.0)));
    let long = |word: &str| format!("{word} ").repeat(60);
    // (A station has no words about it, and its line may take their room.)
    for (about, words) in [(long("About"), &["Kettle", "Maker", "About"][..]), (String::new(), &["Kettle", "Maker"])] {
        let mut seen = air(&s).get_tv_seen();
        (seen.name, seen.line) = (long("Kettle").into(), long("Maker").into());
        air(&s).set_tv_seen(seen);
        air(&s).set_tv_about(about.into());
        wait(900);
        let on = s.labelled(&format!("Now playing: {}", air(&s).get_on().name));
        let top = on.first().expect("what plays is told of").absolute_position().y;
        for word in words {
            let told = s.labelled(&long(word));
            let told = told.first().unwrap_or_else(|| panic!("{word} is shown"));
            let end = told.absolute_position().y + told.size().height;
            assert!(end <= top, "{word} ends at {end}, what plays begins at {top}");
        }
    }
}

/// Stations that are left out (for adults, or not to be played) do not count: the next page is
/// the next page.
#[test]
fn show_more_goes_on_to_the_page_after_the_last() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Music");
    s.click("Radio: Show all");
    let answers = || std::fs::read_dir(s.dirs.cache.join("listen")).unwrap().count();
    let before = answers();
    for page in 1..=2 {
        air(&s).invoke_see_more();
        assert_eq!(answers(), before + page, "one that was not asked for before");
    }
}

/// From a show whose episodes did not come: tried again, or left without its trouble.
#[test]
fn a_show_that_did_not_come_is_tried_again_and_left() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start(if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" }, shell);
        match shell {
            Shell::Tv => open_on_a_tv(&s),
            _ => s.click("Music"),
        }
        air(&s).invoke_go(2);
        let gone = SoundCard { id: "https://gone.example/feed".into(), kind: 1, ..SoundCard::default() };
        air(&s).invoke_pick(gone.clone());
        air(&s).invoke_back();
        assert!(air(&s).get_trouble().is_empty(), "{shell:?}: it was the show's");
        // (Now it is opened before the list has come.)
        air(&s).set_found(slint::ModelRc::default());
        air(&s).invoke_pick(gone);
        assert!(!air(&s).get_trouble().is_empty(), "{shell:?}");
        assert!(s.has("Try again"), "{shell:?}");
        s.click("Try again");
        assert!(air(&s).get_view() == 3 && !air(&s).get_trouble().is_empty(), "{shell:?}");
        air(&s).invoke_back();
        assert!(air(&s).get_found().row_count() > 0, "{shell:?}: the list is there");
    }
}

/// The bar leads to the episode's show in every layout, and only a station has the star.
#[test]
fn the_bar_leads_to_the_show() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start(if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" }, shell);
        match shell {
            Shell::Tv => open_on_a_tv(&s),
            _ => s.click("Music"),
        }
        play_first(&s);
        hears(&s, playing(1, 20.0, Some(1800.0)));
        air(&s).invoke_back();
        assert_eq!(air(&s).get_view(), 0, "{shell:?}");
        open_the_bar(&s, shell);
        assert!(!s.has("Save it"), "{shell:?}: a show is followed on its page");
        match shell {
            Shell::Desktop => air(&s).invoke_show_it(),
            _ => s.click("All episodes"),
        }
        assert_eq!((air(&s).get_view(), air(&s).get_show().name.as_str()), (3, "The Long Kettle"), "{shell:?}");
    }
}

/// What is said stands over the bar of what plays, whose buttons stay to be pressed.
#[test]
fn what_is_said_does_not_cover_the_bar() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.click("Music");
        s.click("Kettle FM");
        hears(&s, playing(1, 1.0, None));
        s.store().set_toast("Something is said".into());
        wait(900);
        let said = &s.labelled("Something is said")[0];
        let bar = &s.labelled("Now playing: Kettle FM")[0];
        let end = said.absolute_position().y + said.size().height;
        assert!(end <= bar.absolute_position().y, "{shell:?}: {end} {}", bar.absolute_position().y);
    }
}

/// A tile of what was begun, pressed on a TV after a show was looked at.
#[test]
fn a_tv_goes_on_with_an_episode_from_its_tile() {
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    play_first(&s);
    hears(&s, playing(1, 700.0, Some(1800.0)));
    air(&s).invoke_stop();
    asked(&s);
    air(&s).invoke_tv_key(5);
    wait(900);
    let begun = air(&s).get_begun().row_data(0).expect("it can be gone on with").name;
    for _ in 0..6 {
        if s.focused().as_deref() == Some(begun.as_str()) {
            break;
        }
        s.press(Key::UpArrow);
    }
    for _ in 0..6 {
        if s.focused().as_deref() == Some(begun.as_str()) {
            break;
        }
        s.press(Key::DownArrow);
    }
    assert_eq!(s.focused().as_deref(), Some(begun.as_str()));
    s.press(Key::Return);
    assert_eq!(asked(&s), ["play from 700"]);
}

/// What the remote is on may go by itself: the second of two quick presses is not for what
/// came in its place.
#[test]
fn a_tv_takes_no_press_for_what_only_just_came_under_the_remote() {
    let s = start("linux-tv", Shell::Tv);
    open_on_a_tv(&s);
    s.click("Kettle FM");
    hears(&s, playing(1, 1.0, None));
    asked(&s);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    assert_eq!(s.focused().as_deref(), Some("Stop"));
    s.press(Key::Return);
    assert_eq!(asked(&s), ["stop"]);
    assert_eq!(s.focused().as_deref(), Some("All podcasts"));
    s.press(Key::Return);
    assert_eq!(air(&s).get_view(), 0, "all podcasts were not asked for");
    wait(900);
    s.press(Key::Return);
    assert_eq!(air(&s).get_view(), 2, "a moment later they are");
}

/// Switched off on a TV, no row of them is left on its page; and Family mode asks nobody for
/// a page that is not open.
#[test]
fn a_tv_shows_nothing_of_what_is_switched_off() {
    let s = start("linux-tv", Shell::Tv);
    s.store().invoke_set_family_mode(true);
    assert_eq!(air(&s).get_stations().row_count(), 0, "the page was never opened");
    open_on_a_tv(&s);
    assert!(s.has("Kettle FM") && s.has("The Long Kettle"));
    let from = || s.store().invoke_category_facts(air(&s).get_tile()).row_data(1).unwrap();
    assert_eq!(from(), "Radio Browser, Podcast Index");
    s.store().invoke_switch_plugin(RADIO.into(), false);
    assert_eq!(from(), "Podcast Index");
    air(&s).invoke_tv_open(false);
    assert!(!s.has("Kettle FM") && !s.has("All stations") && s.has("The Long Kettle"));
}
