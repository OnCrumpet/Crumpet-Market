//! The newest videos of whoever makes a game or an app, on its page: nothing is asked before
//! the person opens them and agreed to YouTube's terms, and they can take that back.

use super::*;
use crumpet_fetch::error::Error;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A server to ask (the demo answers for any).
const SERVER: &str = "https://server.example.com";
/// In the demo: a game with a channel of its own, one whose maker has one, one the server
/// does not answer for, and one whose channel is empty.
const HOLLOW_PEAKS: &str = "steam:4100010";
const COPPER_ROAD: &str = "steam:4100020";
const TIDEWRIGHT: &str = "steam:4100030";
const EMPTY: &str = "steam:4100050";
/// One whose maker has a channel, with nothing of this game on it.
const NOT_NAMED: &str = "steam:4100040";
const TAB: &str = "Videos";
const AGREE: &str = "Agree and show videos";
const STOP: &str = "Stop showing videos from YouTube";
const FIRST: &str = "Watch The team plays the new trail, with your questions on YouTube";
/// How far it has got, as `Store.channel-state` has it.
const NOT_ASKED: i32 = 0;
const FOUND: i32 = 2;
const TROUBLE: i32 = 3;
const TO_AGREE: i32 = 4;
const NO_USE: i32 = 5;

fn on_page(shell: Shell, id: &str) -> Session {
    let s = start("linux-x64-arch", shell);
    s.store().invoke_save_server(SERVER.into());
    s.app.open(&s.ui, id);
    assert_eq!(s.store().get_app().id, id);
    s
}

/// Of somebody who agreed on another page before.
fn agreed_on_page(shell: Shell, id: &str) -> Session {
    let s = on_page(shell, COPPER_ROAD);
    s.store().invoke_agree_to_channel();
    s.app.open(&s.ui, id);
    s
}

fn state(s: &Session) -> i32 {
    s.store().get_channel_state()
}

fn accepted(s: &Session) -> Vec<String> {
    s.store().get_accepted_agreements().iter().map(|one| one.label.to_string()).collect()
}

/// How often the server was asked for videos.
fn asked() -> usize {
    crumpet_fetch::demo::VIDEOS_ASKED.with(|asked| asked.get())
}

/// Whether the agreement is there when the app is started again.
fn kept(s: &Session) -> bool {
    crumpet_fetch::videos::agreed(&s.saved().shared.accepted)
}

/// What was opened, instead of a browser.
fn opened(s: &Session) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let note = seen.clone();
    s.store().on_open_url(move |url| note.borrow_mut().push(url.to_string()));
    seen
}

/// A window as tall as the page: a phone's own shows only what has been scrolled to.
fn whole(s: &Session, shell: Shell) {
    if shell == Shell::Mobile {
        s.ui.window().set_size(slint::LogicalSize::new(390.0, 3000.0));
        settle();
    }
}

/// Open the tab, on a TV with the remote.
fn open_tab(s: &Session, shell: Shell) {
    if shell == Shell::Tv {
        s.press(Key::DownArrow);
        to_tab(s);
    } else {
        // (How much of a phone's page fits differs with each system's letters.)
        whole(s, shell);
        s.activate(TAB);
    }
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
}

fn to_tab(s: &Session) {
    for _ in 0..14 {
        if s.focused().as_deref() == Some(TAB) {
            break;
        }
        s.press(Key::RightArrow);
        settle();
    }
    assert_eq!(s.focused().as_deref(), Some(TAB));
}

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
}

#[test]
fn nobody_is_asked_before_the_person_agreed_and_then_the_videos_are_there() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = on_page(shell, HOLLOW_PEAKS);
        whole(&s, shell);
        let before = asked();
        assert_eq!((s.has(TAB), state(&s)), (true, TO_AGREE), "{shell:?}");
        s.activate(TAB);
        settle();
        assert_eq!((state(&s), s.store().get_channel_videos().row_count()), (TO_AGREE, 0), "{shell:?}");
        assert!(accepted(&s).is_empty() && !kept(&s));
        assert_fits(&s, "before the videos");
        // Nor where the page itself were to ask too early.
        s.store().invoke_look_for_channel();
        settle();
        assert_eq!((state(&s), asked()), (TO_AGREE, before), "{shell:?}");

        // Each can be read there first.
        let seen = opened(&s);
        for words in ["YouTube's terms of service", "Google's privacy policy", "Crumpet Market's privacy policy"] {
            s.activate(words);
        }
        assert_eq!(
            *seen.borrow(),
            [
                "https://www.youtube.com/t/terms",
                "https://www.google.com/policies/privacy",
                "https://github.com/OnCrumpet/Crumpet-Market/blob/main/PRIVACY.md"
            ]
        );
        assert_eq!((state(&s), asked()), (TO_AGREE, before), "{shell:?}: reading is not agreeing");

        s.activate(AGREE);
        settle();
        assert_eq!((state(&s), asked()), (FOUND, before + 1), "{shell:?}");
        assert!(kept(&s), "{shell:?}");
        // (The other two are to be read, not agreed to.)
        let agreed = accepted(&s);
        assert!(agreed.len() == 1 && agreed[0].starts_with("YouTube's terms of service, accepted 20"), "{agreed:?}");
        let videos: Vec<_> = s.store().get_channel_videos().iter().collect();
        assert_eq!(videos.len(), 5);
        assert!(videos.iter().all(|video| video.pictured && video.video), "{shell:?}");
        // What is live comes first, and only that has the red dot.
        assert_eq!((videos[0].meta.as_str(), videos[0].still), ("860 viewers", false));
        assert!(videos[1].still && videos[1].meta.ends_with(" ago  ·  12:34"), "{}", videos[1].meta);
        assert!(s.has("From the channel Tarn Studio. Each opens on YouTube."), "{shell:?}");
        assert_fits(&s, "the videos");
        seen.borrow_mut().clear();
        s.activate(FIRST);
        assert_eq!(*seen.borrow(), ["https://www.youtube.com/watch?v=demo1000101"]);

        // Another page: there to be opened, and nothing asked for yet.
        s.app.open(&s.ui, COPPER_ROAD);
        assert_eq!((state(&s), s.store().get_channel_videos().row_count()), (NOT_ASKED, 0), "{shell:?}");
        assert_eq!(asked(), before + 1, "{shell:?}: a page that is opened asks nothing");
        // Its maker's, and only what names the game.
        s.activate(TAB);
        settle();
        let videos = s.store().get_channel_videos();
        assert_eq!(
            videos.iter().map(|v| v.name.to_string()).collect::<Vec<_>>(),
            ["Copper Road: what the new bridges do"]
        );

        // Taken back: they go, and are not asked for again, here or on the next page.
        s.activate(STOP);
        settle();
        assert_eq!((state(&s), s.store().get_channel_videos().row_count()), (TO_AGREE, 0), "{shell:?}");
        assert!(accepted(&s).is_empty() && !kept(&s));
        s.store().invoke_look_for_channel();
        s.app.open(&s.ui, HOLLOW_PEAKS);
        s.store().invoke_look_for_channel();
        settle();
        assert_eq!((state(&s), asked()), (TO_AGREE, before + 2), "{shell:?}");
    }
}

#[test]
fn the_remote_reaches_everything_there_and_passing_by_asks_nothing() {
    let s = on_page(Shell::Tv, HOLLOW_PEAKS);
    s.press(Key::DownArrow);
    to_tab(&s);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(state(&s), TO_AGREE);
    let mut stops = Vec::new();
    for _ in 0..4 {
        s.press(Key::DownArrow);
        settle();
        stops.push(s.focused().unwrap_or_default());
    }
    assert_eq!(
        stops,
        [AGREE, "YouTube's terms of service", "Google's privacy policy", "Crumpet Market's privacy policy"]
    );
    let seen = opened(&s);
    s.press(Key::Return);
    assert_eq!(seen.borrow().len(), 1);
    for _ in 0..3 {
        s.press(Key::UpArrow);
    }
    settle();
    assert_eq!(s.focused().as_deref(), Some(AGREE));
    s.press(Key::Return);
    settle();
    assert_eq!((state(&s), s.focused().as_deref()), (FOUND, Some(TAB)));

    // Five, two to a row, and below them the way to take it back.
    s.press(Key::DownArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some(FIRST));
    seen.borrow_mut().clear();
    s.press(Key::Return);
    assert_eq!(*seen.borrow(), ["https://www.youtube.com/watch?v=demo1000101"]);
    for _ in 0..3 {
        s.press(Key::DownArrow);
        settle();
    }
    assert_eq!(s.focused().as_deref(), Some(STOP));
    s.press(Key::UpArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Watch Ten small things to look for near the summit on YouTube"));
    s.press(Key::DownArrow);
    s.press(Key::Return);
    settle();
    assert_eq!((state(&s), s.focused().as_deref()), (TO_AGREE, Some(TAB)));

    // Having agreed, they are asked for where the remote stops, not where it goes past.
    s.store().invoke_agree_to_channel();
    s.app.open(&s.ui, COPPER_ROAD);
    settle();
    s.press(Key::DownArrow);
    to_tab(&s);
    assert_eq!(state(&s), NOT_ASKED);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(state(&s), FOUND);
    // The tabs on either side are still reached past it.
    s.press(Key::RightArrow);
    settle();
    assert_ne!(s.focused().as_deref(), Some(TAB));
    s.press(Key::LeftArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some(TAB));
}

#[test]
fn without_an_answer_it_can_be_tried_again_and_an_empty_channel_says_so() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = agreed_on_page(shell, TIDEWRIGHT);
        assert_eq!(state(&s), NOT_ASKED, "{shell:?}");
        open_tab(&s, shell);
        assert_eq!(state(&s), TROUBLE, "{shell:?}");
        assert!(!s.store().get_channel_said().is_empty() && s.has(STOP), "{shell:?}");
        s.activate("Try again");
        settle();
        assert_eq!(state(&s), TROUBLE, "{shell:?}");

        let s = agreed_on_page(shell, EMPTY);
        open_tab(&s, shell);
        assert_eq!(state(&s), FOUND, "{shell:?}");
        assert!(s.has("There are no videos right now."), "{shell:?}");

        // (That would be untrue of a maker with videos of other games.)
        let s = agreed_on_page(shell, NOT_NAMED);
        open_tab(&s, shell);
        assert!(state(&s) == FOUND && s.has("None of its makers' newest videos is about this game."), "{shell:?}");
    }
}

/// "Try again" is there only where it may help; to stop is always there.
#[test]
fn a_server_without_a_key_is_not_asked_again() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = agreed_on_page(shell, HOLLOW_PEAKS);
        open_tab(&s, shell);
        s.app.show_no_videos(&s.store(), &Error::Status { code: 404, url: SERVER.into() });
        settle();
        assert_eq!(state(&s), NO_USE, "{shell:?}");
        assert!(!s.store().get_channel_said().is_empty(), "{shell:?}");
        assert!(!s.has("Try again") && s.has(STOP), "{shell:?}");
        if shell == Shell::Tv {
            s.press(Key::DownArrow);
            assert_eq!(s.focused().as_deref(), Some(STOP));
            s.press(Key::Return);
        } else {
            s.activate(STOP);
        }
        settle();
        assert_eq!(state(&s), TO_AGREE, "{shell:?}");
    }
}

/// Without a server nobody is asked; nor with one that is switched off, in Family mode, or
/// where other places are asked nothing of an app. Turned while the page is open, what was
/// found goes.
#[test]
fn it_is_there_only_where_it_may_be_asked_for() {
    let turned = |why: &str, change: &dyn Fn(&Session)| {
        let s = agreed_on_page(Shell::Desktop, HOLLOW_PEAKS);
        s.activate(TAB);
        settle();
        assert_eq!(state(&s), FOUND, "{why}");
        change(&s);
        settle();
        assert!(!s.has(TAB) && s.store().get_channel_videos().row_count() == 0, "{why}, with the page open");
        s.app.open(&s.ui, COPPER_ROAD);
        assert_eq!(s.store().get_app().id, COPPER_ROAD, "{why}");
        assert!(!s.has(TAB), "{why}");
    };
    turned("no server", &|s| s.store().invoke_save_server("".into()));
    turned("switched off", &|s| s.store().invoke_set_server(false));
    turned("Family mode", &|s| s.store().invoke_set_family_mode(true));
    turned("nothing is looked up", &|s| s.store().invoke_set_look_ups(false));

    // "Not this one?": it is not whose it was taken for.
    let s = agreed_on_page(Shell::Desktop, HOLLOW_PEAKS);
    s.store().invoke_choose_match(-1);
    assert!(!s.has(TAB));
}

#[test]
fn settings_say_what_opening_the_videos_tells_whom_and_what_was_agreed_to() {
    let s = agreed_on_page(Shell::Desktop, HOLLOW_PEAKS);
    s.click("Settings");
    assert!(s.has("Opening Videos on an app's page"));
    assert!(s.has("Nothing before you agree to YouTube's terms there. Then the server that is set, and YouTube through it: whose videos they are. The server also learns this device's network address, as does YouTube when the pictures are fetched."));
    assert_eq!(accepted(&s).len(), 1);
}
