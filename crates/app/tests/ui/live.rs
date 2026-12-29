//! Who is streaming a game, on its page: there only where somebody is and a server may be
//! asked, the same on every layout, and Twitch itself is asked nothing before it is opened.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A person who gave the address of a server (the demo answers for any).
const WITH_SERVER: &str = r#"{"settings":{"welcomed":true,"own_server":"https://server.example.com"}}"#;
/// In the demo: a game that is streamed, one that nobody streams, and one the server does
/// not answer for.
const HOLLOW_PEAKS: &str = "steam:4100010";
const COPPER_ROAD: &str = "steam:4100020";
const TIDEWRIGHT: &str = "steam:4100030";
const TAB: &str = "Live";
const FIRST: &str = "Watch Lantern Lena on Twitch";

fn on_page(shell: Shell, seed: &str, id: &str) -> Session {
    let s = start_with("linux-x64-arch", shell, Some(seed));
    s.app.open(&s.ui, id);
    assert_eq!(s.store().get_app().id, id);
    s
}

/// What pressing a stream opened, instead of a browser.
fn opened(s: &Session) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let note = seen.clone();
    s.store().on_open_url(move |url| note.borrow_mut().push(url.to_string()));
    seen
}

fn pictured(s: &Session) -> usize {
    s.store().get_streams().iter().filter(|stream| stream.pictured).count()
}

#[test]
fn a_games_page_lists_who_streams_it_and_opens_one_at_twitch() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = on_page(shell, WITH_SERVER, HOLLOW_PEAKS);
        assert!(s.has(TAB), "{shell:?}");
        let names: Vec<_> = s.store().get_streams().iter().map(|stream| stream.name.to_string()).collect();
        assert_eq!(names, ["Lantern Lena", "Trailmix", "Slow Sunday", "Nadia Plays"], "without the one for gambling");
        assert_eq!(pictured(&s), 0, "{shell:?}: nothing comes from Twitch by opening the page");

        s.activate(TAB);
        assert!(s.has("Live now on Twitch"), "{shell:?}");
        assert_eq!(pictured(&s), 4, "{shell:?}");
        let said = |name: &str| s.labelled(name)[0].accessible_description().unwrap_or_default();
        assert_eq!(said(FIRST), "1.2k viewers. First time playing, no hints please!");
        assert_eq!(said("Watch Nadia Plays on Twitch"), "7 viewers  ·  Français");
        assert_fits(&s, "who streams it");

        let seen = opened(&s);
        s.activate(FIRST);
        assert_eq!(*seen.borrow(), ["https://www.twitch.tv/lanternlena"]);

        // Another page has nothing of it.
        s.app.open(&s.ui, COPPER_ROAD);
        assert_eq!(s.store().get_streams().row_count(), 0);
        assert!(!s.has(TAB), "{shell:?}: nobody streams it, so there is nothing to open");
    }
}

#[test]
fn a_remote_goes_from_stream_to_stream_and_opens_one() {
    let s = on_page(Shell::Tv, WITH_SERVER, HOLLOW_PEAKS);
    let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    s.press(Key::DownArrow);
    for _ in 0..12 {
        if s.focused().as_deref() == Some(TAB) {
            break;
        }
        s.press(Key::RightArrow);
        settle();
    }
    assert_eq!(s.focused().as_deref(), Some(TAB));
    assert_eq!(pictured(&s), 0, "passed by, Twitch is asked nothing");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(pictured(&s), 4);

    s.press(Key::DownArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some(FIRST));
    // Two to a row: right, then down.
    s.press(Key::RightArrow);
    s.press(Key::DownArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Watch Nadia Plays on Twitch"));
    let seen = opened(&s);
    s.press(Key::Return);
    assert_eq!(*seen.borrow(), ["https://www.twitch.tv/nadiaplays"]);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some(TAB));

    // The tabs on either side are still reached past it.
    s.press(Key::RightArrow);
    settle();
    let next = s.focused().unwrap();
    assert!(next != TAB, "{next}");
    s.press(Key::LeftArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some(TAB));

    // Opened again later, the page is where it was left, and they are fetched anew.
    s.app.open(&s.ui, COPPER_ROAD);
    s.app.open(&s.ui, HOLLOW_PEAKS);
    assert_eq!(pictured(&s), 0);
    settle();
    assert_eq!((s.focused().as_deref(), pictured(&s)), (Some(TAB), 0));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(pictured(&s), 4);
}

/// Without a server nobody is asked; nor with one that is switched off or does not answer,
/// in Family mode, where other places are asked nothing of an app, or for what is no game.
#[test]
fn it_is_there_only_where_it_may_be_asked_for_and_somebody_answers() {
    let page = |seed: &str, id: &str| on_page(Shell::Desktop, seed, id).has(TAB);
    let seed =
        |more: &str| format!(r#"{{"settings":{{"welcomed":true,"own_server":"https://server.example.com"{more}}}}}"#);
    assert!(page(&seed(""), HOLLOW_PEAKS));
    assert!(!page(r#"{"settings":{"welcomed":true}}"#, HOLLOW_PEAKS), "no server");
    assert!(!page(&seed(r#","no_server":true"#), HOLLOW_PEAKS), "switched off");
    assert!(!page(&seed(r#","family_mode":true"#), HOLLOW_PEAKS), "Family mode");
    assert!(!page(&seed(r#","no_look_ups":true"#), HOLLOW_PEAKS), "nothing is looked up");
    assert!(!page(&seed(""), COPPER_ROAD), "nobody streams it");
    assert!(!page(&seed(""), TIDEWRIGHT), "no answer");
    assert!(!page(&seed(""), "github:kestrel-sh/kestrel"), "an app");
}

/// Switched off while its page is open, what was found goes, and Twitch is asked nothing.
#[test]
fn switched_off_with_the_page_open_it_is_gone() {
    let s = on_page(Shell::Desktop, WITH_SERVER, HOLLOW_PEAKS);
    assert!(s.has(TAB));
    s.store().invoke_set_server(false);
    assert_eq!(s.store().get_streams().row_count(), 0);
    assert!(!s.has(TAB));
    s.store().invoke_look_at_streams();
    assert_eq!(pictured(&s), 0);
}

#[test]
fn settings_say_what_opening_a_games_page_tells_whom() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(WITH_SERVER));
    s.click("Settings");
    assert!(s.has("Opening a game's page"));
    assert!(s.has("Crumpet's server, and Twitch through it, for who is streaming it: the game's number and your language. Twitch also learns this device's network address when you open Live, as the pictures come from there."));
    s.activate("Use Crumpet's server");
    assert_eq!(s.labelled("Nothing: it is switched off").len(), 2, "for both that use it");
}
