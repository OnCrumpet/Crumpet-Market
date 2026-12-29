//! Physical copies of a game for sale, on its page: offered only where a server is there to
//! ask, asked only when that part of the page is opened, and the same on every layout.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A person who gave the address of a listings server (the demo answers for any).
const WITH_SERVER: &str = r#"{"settings":{"welcomed":true,"own_server":"https://copies.example.com"}}"#;
/// In the demo: a game shops have, one they have none of, and one asked about while the
/// server has too much to do.
const HOLLOW_PEAKS: &str = "steam:4100010";
const STARFALL: &str = "gog:1207658924";
const LANTERNLIGHT: &str = "gog:1495134320";
const TAB: &str = "Physical copies";

fn on_page(shell: Shell, seed: &str, id: &str) -> Session {
    let s = start_with("linux-x64-arch", shell, Some(seed));
    s.app.open(&s.ui, id);
    assert_eq!(s.store().get_app().id, id);
    s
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
        let s = on_page(shell, WITH_SERVER, HOLLOW_PEAKS);
        assert!(s.has(TAB), "{shell:?}");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(5));
        assert_eq!(s.store().get_copies_state(), 0, "{shell:?}: nothing is asked by opening the page");

        s.activate(TAB);
        assert_eq!(s.store().get_copies_state(), 2);
        let copies: Vec<_> = s.store().get_copies().iter().collect();
        let headings: Vec<_> = copies.iter().map(|copy| copy.heading.to_string()).collect();
        assert_eq!(headings, ["PlayStation 5", "", "", "Nintendo Switch", ""], "each said once, above its own");
        assert!(copies[0].used && !copies[1].used);
        assert!(s.has("PlayStation 5") && s.has("Nintendo Switch"), "{shell:?}");
        // A sale says all of it: the price now, the usual one and how much is off.
        let sale = "Hollow Peaks - Nintendo Switch, $34.99, was $49.99, 30% off";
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
        s.app.open(&s.ui, STARFALL);
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (0, 0));
    }
}

#[test]
fn a_tv_asks_once_the_remote_stops_at_the_tab_and_opens_a_copy_with_a_code() {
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
    assert_eq!(s.focused().as_deref(), Some("Hollow Peaks - Nintendo Switch, $34.99, was $49.99, 30% off"));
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
        let s = on_page(shell, WITH_SERVER, STARFALL);
        s.activate(TAB);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (2, 0));
        let said = s.store().get_copies_said();
        assert!(said.starts_with("No copy that can be sent to ") && !said.contains("{}"), "{said}");
        assert!(s.has(&said), "{shell:?}");
        assert!(!s.has("Try again"));

        s.app.open(&s.ui, LANTERNLIGHT);
        s.activate(TAB);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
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
    let page = |seed: &str, id: &str| on_page(Shell::Desktop, seed, id).has(TAB);
    let seed =
        |more: &str| format!(r#"{{"settings":{{"welcomed":true,"own_server":"https://copies.example.com"{more}}}}}"#);
    assert!(page(&seed(""), HOLLOW_PEAKS));
    assert!(!page(r#"{"settings":{"welcomed":true}}"#, HOLLOW_PEAKS), "no server");
    assert!(!page(&seed(r#","no_server":true"#), HOLLOW_PEAKS), "switched off");
    assert!(!page(&seed(r#","family_mode":true"#), HOLLOW_PEAKS), "Family mode");
    assert!(!page(&seed(""), "github:kestrel-sh/kestrel"), "an app");
}

/// Switched off while its page is open, it is not asked for any more.
#[test]
fn switched_off_with_the_page_open_it_asks_nothing() {
    let s = on_page(Shell::Desktop, WITH_SERVER, HOLLOW_PEAKS);
    s.store().invoke_set_server(false);
    assert!(s.saved().settings.no_server);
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
    assert_eq!(s.saved().settings.own_server, "", "what is sent there is not for others to read");
    assert!(s.store().get_server_said().starts_with("That is no address"));
    s.store().invoke_save_server(" 192.168.1.20:8787/ ".into());
    assert_eq!(s.saved().settings.own_server, "http://192.168.1.20:8787");
    assert_eq!(s.store().get_server_said(), "Saved");
    s.activate("Use Crumpet's server");
    assert!(!s.store().get_server_on() && s.saved().settings.no_server);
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
    assert_eq!(tv.saved().settings.own_server, "http://192.168.1.20:8787");
    tv.tv_up_to("Use Crumpet's server");
    tv.press(Key::Return);
    assert!(tv.saved().settings.no_server);
}

/// Privacy says Crumpet Market has no server of its own, in Settings and in `PRIVACY.md`.
/// The day Crumpet Fetch names one for everybody, both must say what it learns first.
#[test]
fn the_words_on_privacy_hold_while_crumpet_has_no_server() {
    assert_eq!(crumpet_fetch::server::ADDRESS, "", "change what Privacy and PRIVACY.md say, then this test");
}
