//! Physical copies of a game for sale, on its page: offered only where a server is there to
//! ask, asked only when that part of the page is opened, and the same on every layout.

use super::*;
use crumpet_fetch::server::Choice;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A server to ask (the demo answers for any).
const SERVER: &str = "https://copies.example.com";
/// In the demo: a game shops have, one they have none of, and one asked about while the
/// server has too much to do.
const HOLLOW_PEAKS: &str = "steam:4100010";
const SMALL_ORCHARD: &str = "steam:4100040";
const KILN_AND_KETTLE: &str = "steam:4100050";
const TAB: &str = "Physical copies";

/// The page of a game, for a person who gave the address of a server (or none).
fn on_page(shell: Shell, server: &str, id: &str) -> Session {
    let s = start("linux-x64-arch", shell);
    // (All of the page at once: on a phone the line of tabs is swiped along.)
    if shell != Shell::Tv {
        let wide = if shell == Shell::Mobile { 760.0 } else { 1280.0 };
        s.ui.window().set_size(slint::LogicalSize::new(wide, 2400.0));
    }
    s.store().invoke_save_server(server.into());
    s.app.open(&s.ui, id);
    assert_eq!(s.store().get_app().id, id);
    s
}

fn library(s: &Session) -> PathBuf {
    let folder = s.state_file.parent().unwrap().parent().unwrap();
    crumpet_market::state::Files::of(folder, "market", true).library
}

fn choice(s: &Session) -> Choice {
    Choice::read(&library(s))
}

/// To the tab, and long enough on it for a TV to ask.
fn open_tab(s: &Session) {
    s.activate(TAB);
    // (What a tab shows is made when it is looked at.)
    assert!(s.has(TAB));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
}

/// What pressing a copy opened, instead of a browser.
fn opened(s: &Session) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let note = seen.clone();
    s.store().on_open_url(move |url| note.borrow_mut().push(url.to_string()));
    seen
}

#[test]
fn shops_are_asked_only_when_their_part_of_the_page_is_opened() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = on_page(shell, SERVER, HOLLOW_PEAKS);
        assert!(s.has(TAB), "{shell:?}");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(5));
        assert_eq!(s.store().get_copies_state(), 0, "{shell:?}: nothing is asked by opening the page");

        open_tab(&s);
        assert_eq!(s.store().get_copies_state(), 2, "{shell:?}");
        let copies: Vec<_> = s.store().get_copies().iter().collect();
        let headings: Vec<_> = copies.iter().map(|copy| copy.heading.to_string()).collect();
        assert_eq!(headings, ["PlayStation 5", "", "", "Nintendo Switch", ""], "each said once, above its own");
        assert!(copies[0].used && !copies[1].used);
        assert!(s.has("PlayStation 5") && s.has("Nintendo Switch"), "{shell:?}");
        // A sale says all of it: the price now, the usual one and how much is off.
        let sale = "Hollow Peaks - Nintendo Switch, $34.99 (−30%), Usually $49.99";
        let row = s.labelled(sale).into_iter().next().unwrap_or_else(|| panic!("{shell:?}: no {sale:?}"));
        let said = row.accessible_description().unwrap_or_default();
        assert!(said.contains("New, Corner Cartridges, + $5.99 shipping"), "{said}");
        assert!(s.has("Found through Shopify. The shop's own page has the last word on the price."));

        // Pressed, the shop's page exactly as the shops' catalog gave it.
        let seen = opened(&s);
        s.activate(sale);
        assert_eq!(*seen.borrow(), [copies[3].link.to_string()]);
        assert_fits(&s, "physical copies");

        // Another page has nothing of it.
        s.app.open(&s.ui, SMALL_ORCHARD);
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (0, 0));
    }
}

#[test]
fn a_tv_asks_once_the_remote_stops_at_the_tab_and_opens_a_copy_with_a_code() {
    let s = on_page(Shell::Tv, SERVER, HOLLOW_PEAKS);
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
    assert_eq!(s.store().get_copies_state(), 0, "passed by, it asks nothing");
    // On to the next tab and away: still nothing.
    s.press(Key::RightArrow);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(3));
    assert_eq!(s.store().get_copies_state(), 0);
    s.press(Key::LeftArrow);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(s.store().get_copies_state(), 2);

    // Two to a row: right, then down to the one on sale, and open it.
    s.press(Key::DownArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Hollow Peaks - PlayStation 5, $24.99"));
    s.press(Key::RightArrow);
    s.press(Key::DownArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Hollow Peaks - Nintendo Switch, $34.99 (−30%), Usually $49.99"));
    s.press(Key::Return);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Open the shop's page"));
    assert!(s.store().get_copy_code().size().width > 0, "a code for a phone");
    assert!(s.has("QR code to scan with your phone's camera"));
    assert!(s.has("+ $5.99 shipping"));
    let seen = opened(&s);
    s.press(Key::Return);
    assert_eq!(*seen.borrow(), [s.store().get_copies().row_data(3).unwrap().link.to_string()]);

    // Back: to the copy it was, then to the tabs, then off the page.
    s.press(Key::Escape);
    settle();
    assert!(s.focused().unwrap().starts_with("Hollow Peaks - Nintendo Switch"));
    s.press(Key::Escape);
    settle();
    assert_eq!(s.focused().as_deref(), Some(TAB));
    assert!(s.store().get_details_open());
}

#[test]
fn where_there_is_none_or_it_fails_the_page_says_so() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = on_page(shell, SERVER, SMALL_ORCHARD);
        open_tab(&s);
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (2, 0), "{shell:?}");
        let said = s.store().get_copies_said();
        assert!(said.starts_with("No copy that can be sent to ") && !said.contains("{}"), "{said}");
        assert!(s.has(&said), "{shell:?}");
        assert!(!s.has("Try again"));

        s.app.open(&s.ui, KILN_AND_KETTLE);
        open_tab(&s);
        assert_eq!(s.store().get_copies_state(), 3, "{shell:?}");
        assert!(s.has("Many people are looking for copies right now. Try again in a minute."), "{shell:?}");
        // On a TV the remote goes down to "Try again"; pressed, the shops are asked again.
        if shell == Shell::Tv {
            s.press(Key::DownArrow);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
            assert_eq!(s.focused().as_deref(), Some("Try again"));
        }
        s.store().set_copies_said("".into());
        s.activate("Try again");
        assert!(s.has("Many people are looking for copies right now. Try again in a minute."), "{shell:?}: again");
    }
}

/// Without a server nothing is offered: as with one of the person's own that is switched
/// off, in Family mode, and for what is no game a shop would have.
#[test]
fn it_is_offered_only_where_it_may_be_asked_for() {
    let page = |server: &str, id: &str| on_page(Shell::Desktop, server, id).has(TAB);
    assert!(page(SERVER, HOLLOW_PEAKS));
    assert!(!page("", HOLLOW_PEAKS), "no server");
    assert!(!page(SERVER, "github:kestrel-sh/kestrel"), "an app");
    let s = on_page(Shell::Desktop, SERVER, SMALL_ORCHARD);
    s.store().invoke_set_family_mode(true);
    s.app.open(&s.ui, HOLLOW_PEAKS);
    assert!(!s.has(TAB), "Family mode");
    // Switched off, in this app or in another Crumpet app: the choice is one file's.
    let s = on_page(Shell::Desktop, SERVER, SMALL_ORCHARD);
    Choice::change(&library(&s), |choice| choice.off = true).unwrap();
    s.app.open(&s.ui, HOLLOW_PEAKS);
    assert!(!s.has(TAB), "switched off");
}

/// Switched off while its page is open, it is not asked for any more.
#[test]
fn switched_off_with_the_page_open_it_asks_nothing() {
    let s = on_page(Shell::Desktop, SERVER, HOLLOW_PEAKS);
    s.store().invoke_set_server(false);
    assert!(choice(&s).off);
    s.store().invoke_look_for_copies();
    assert_eq!(s.store().get_copies_state(), 0);
    assert!(!s.has(TAB));
}

#[test]
fn settings_take_the_address_of_a_server() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Settings");
    assert!(s.has("Address of your own server"));
    assert!(!s.has("Use Crumpet's server"), "no server, nothing to switch");
    s.store().invoke_save_server("http://shops.example.com".into());
    assert_eq!(choice(&s).own, "", "what is sent there is not for others to read");
    assert!(s.store().get_server_said().starts_with("That is no address"));
    s.store().invoke_save_server(" 192.168.1.20:8787/ ".into());
    assert_eq!(choice(&s).own, "http://192.168.1.20:8787");
    assert_eq!(s.store().get_server_said(), "Saved");
    s.activate("Use Crumpet's server");
    assert!(!s.store().get_server_on() && choice(&s).off);
    assert!(s.has("Nothing: it is switched off"));
    s.store().invoke_save_server("".into());
    assert!(!s.store().get_server_possible());
    assert!(s.has("Nothing: no server is set"));

    // On a TV both are rows of the list, the address typed on its keyboard.
    let tv = start("linux-x64-arch", Shell::Tv);
    tv.store().set_page(3);
    tv.tv_down_to("Address of your own server");
    tv.press(Key::Return);
    assert!(tv.store().get_osk_target() == 5 && tv.has("Address of your own server"));
    tv.app.typed_on_phone(&tv.ui, "192.168.1.20:8787");
    let go = tv.store().get_osk_keys().iter().position(|key| key.go).unwrap();
    tv.store().set_osk_at(go as i32);
    tv.press(Key::Return);
    assert_eq!(choice(&tv).own, "http://192.168.1.20:8787");
    tv.tv_up_to("Use Crumpet's server");
    tv.press(Key::Return);
    assert!(choice(&tv).off);
}

/// Privacy says Crumpet Market has no server of its own, in Settings and in `PRIVACY.md`.
/// The day Crumpet Fetch names one for everybody, both must say what it learns first.
#[test]
fn the_words_on_privacy_hold_while_crumpet_has_no_server() {
    assert_eq!(crumpet_fetch::server::ADDRESS, "", "change what Privacy and PRIVACY.md say, then this test");
}
