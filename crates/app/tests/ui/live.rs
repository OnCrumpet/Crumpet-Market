//! Who is streaming a game, on its page: there only where somebody is and a server may be
//! asked, the same on every layout, and Twitch and
//! Kick themselves are asked nothing before it is opened.

use super::*;
use crumpet_fetch::server::Choice;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A server to ask (the demo answers for any).
const SERVER: &str = "https://server.example.com";
/// In the demo: a game that is streamed, one that nobody streams, and one the server does
/// not answer for.
const HOLLOW_PEAKS: &str = "steam:4100010";
const COPPER_ROAD: &str = "steam:4100020";
const TIDEWRIGHT: &str = "steam:4100030";
const TAB: &str = "Live";
const FIRST: &str = "Watch Lantern Lena on Twitch";

/// The page of a game, for a person who gave the address of a server.
fn on_page(shell: Shell, id: &str) -> Session {
    let s = start("linux-x64-arch", shell);
    s.store().invoke_save_server(SERVER.into());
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
        let s = on_page(shell, HOLLOW_PEAKS);
        if shell == Shell::Mobile {
            // (As tall as the page: what was not scrolled to is not there to be pressed.)
            s.ui.window().set_size(slint::LogicalSize::new(390.0, 3000.0));
        }
        assert!(s.has(TAB), "{shell:?}");
        let names: Vec<_> = s.store().get_streams().iter().map(|stream| stream.name.to_string()).collect();
        assert_eq!(names, ["Lantern Lena", "Trailmix", "Slow Sunday", "Nadia Plays"], "without the one for gambling");
        assert_eq!(pictured(&s), 0, "{shell:?}: nothing comes from Twitch by opening the page");

        s.activate(TAB);
        assert!(s.has("Live now on Twitch and Kick"), "{shell:?}");
        assert_eq!(pictured(&s), 4, "{shell:?}");
        let said = |name: &str| s.labelled(name)[0].accessible_description().unwrap_or_default();
        assert_eq!(said(FIRST), "Twitch  ·  1.2k viewers. First time playing, no hints please!");
        // (On a phone she is further down.)
        assert_eq!(s.store().get_streams().row_data(3).unwrap().meta, "Twitch  ·  7 viewers  ·  Français");
        assert_fits(&s, "who streams it");

        let seen = opened(&s);
        s.activate(FIRST);
        s.activate("Watch Slow Sunday on Kick");
        assert_eq!(*seen.borrow(), ["https://www.twitch.tv/lanternlena", "https://kick.com/slowsunday"]);

        // Another page has nothing of it.
        s.app.open(&s.ui, COPPER_ROAD);
        assert_eq!(s.store().get_streams().row_count(), 0);
        assert!(!s.has(TAB), "{shell:?}: nobody streams it, so there is nothing to open");
    }
}

#[test]
fn a_remote_goes_from_stream_to_stream_and_opens_one() {
    let s = on_page(Shell::Tv, HOLLOW_PEAKS);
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

    // The page opened again, they are fetched anew. (Nothing takes time here, so it still is
    // at them.)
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
    let page = |id: &str| on_page(Shell::Desktop, id).has(TAB);
    assert!(page(HOLLOW_PEAKS));
    assert!(!page(COPPER_ROAD), "nobody streams it");
    assert!(!page(TIDEWRIGHT), "no answer");
    assert!(!page("github:kestrel-sh/kestrel"), "an app");
    // The same game, opened once each of these holds.
    let without = |why: &str, change: &dyn Fn(&Session)| {
        let s = on_page(Shell::Desktop, COPPER_ROAD);
        change(&s);
        s.app.open(&s.ui, HOLLOW_PEAKS);
        assert_eq!(s.store().get_app().id, HOLLOW_PEAKS, "{why}");
        assert!(!s.has(TAB), "{why}");
    };
    without("no server", &|s| s.store().invoke_save_server("".into()));
    without("switched off", &|s| s.store().invoke_set_server(false));
    without("Family mode", &|s| s.store().invoke_set_family_mode(true));
    without("nothing is looked up", &|s| s.store().invoke_set_look_ups(false));
}

/// Switched off while its page is open, what was found goes, and Twitch is asked nothing.
#[test]
fn switched_off_with_the_page_open_it_is_gone() {
    let s = on_page(Shell::Desktop, HOLLOW_PEAKS);
    assert!(s.has(TAB));
    s.store().invoke_set_server(false);
    assert_eq!(s.store().get_streams().row_count(), 0);
    assert!(!s.has(TAB));

    // Switched off in another Crumpet app: the choice is one file's.
    let s = on_page(Shell::Desktop, HOLLOW_PEAKS);
    let folder = s.state_file.parent().unwrap().parent().unwrap();
    let library = crumpet_market::state::Files::of(folder, "market", true).library;
    Choice::change(&library, |choice| choice.off = true).unwrap();
    s.app.look_at_library(&s.ui);
    assert_eq!(s.store().get_streams().row_count(), 0);
    assert!(!s.has(TAB));

    // Family mode, likewise, and nothing being looked up any more.
    let s = on_page(Shell::Desktop, HOLLOW_PEAKS);
    s.store().invoke_set_look_ups(false);
    assert_eq!(s.store().get_streams().row_count(), 0);
    let s = on_page(Shell::Desktop, HOLLOW_PEAKS);
    s.store().invoke_set_family_mode(true);
    assert!(s.store().get_family_mode());
    assert_eq!(s.store().get_streams().row_count(), 0);
}

/// "Not this one?": the streams of the game it was taken for go with what was said of it.
#[test]
fn another_games_streams_do_not_stay() {
    let s = on_page(Shell::Desktop, HOLLOW_PEAKS);
    assert!(s.has(TAB));
    s.store().invoke_choose_match(-1);
    assert_eq!(s.store().get_streams().row_count(), 0);
    assert!(!s.has(TAB));
}

/// They come a moment after the page. Somebody who was at them and has another source's
/// page, or has come back, is left where they are when they do.
#[test]
fn streams_that_come_later_do_not_turn_the_page() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = on_page(shell, HOLLOW_PEAKS);
        let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        settle();
        s.activate(TAB);
        settle();
        if shell == Shell::Tv {
            s.press(Key::DownArrow);
            settle();
            assert_eq!(s.focused().as_deref(), Some(FIRST));
        }
        assert!(!s.labelled(FIRST).is_empty(), "{shell:?}");
        let streams = s.store().get_streams();
        s.store().set_streams(Default::default());
        settle();
        if shell == Shell::Tv {
            assert_eq!(s.focused().as_deref(), Some("Overview"), "the remote is on something that is there");
        }
        s.store().set_streams(streams);
        settle();
        assert!(s.has(TAB) && s.labelled(FIRST).is_empty(), "{shell:?}");
        if shell == Shell::Tv {
            assert_eq!(s.focused().as_deref(), Some("Overview"));
        }
    }
}

#[test]
fn settings_say_what_opening_a_games_page_tells_whom() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_save_server(SERVER.into());
    s.click("Settings");
    assert!(s.has("Opening a game's page"));
    assert!(s.has("The server that is set, and Twitch and Kick through it, for who is streaming it: the game's number and your language. The server also learns this device's network address, as do Twitch and Kick when you open Live and the pictures are fetched."));
    s.activate("Use Crumpet's server");
    assert_eq!(s.labelled("Nothing: it is switched off").len(), 3, "for all that use it");
}
