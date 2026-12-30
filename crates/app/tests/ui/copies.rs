//! Physical copies of a game for sale, on its page: offered only where a server is there to
//! ask, asked only when that part of the page is opened, and the same on every layout.

use super::*;
use crumpet_fetch::error::Error;
use crumpet_fetch::listings::{find, Asked, Found, Kind, Listing, Wanted, KEPT};
use crumpet_fetch::server::{Choice, ADDRESS};
use slint::Model;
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
    // (The country is said, for its money: the computer's own may be any.)
    let s = start_with("linux-x64-arch", shell, Some(r#"{"settings":{"welcomed":true,"country":"CA"}}"#));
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
        assert_eq!((copies[0].condition.as_str(), copies[1].condition.as_str()), ("Used", "New"));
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
    // The code for a phone is this copy's own.
    let code = |at: i32| {
        s.store().invoke_show_copy_code(at);
        let pixels = s.store().get_copy_code().to_rgba8().expect("a code for a phone");
        pixels.as_bytes().to_vec()
    };
    let shown = s.store().get_copy_code().to_rgba8().expect("a code for a phone").as_bytes().to_vec();
    assert!(shown == code(3) && shown != code(0));
    code(3);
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
        assert_eq!(said, "No copy that can be sent to Canada was found.");
        assert!(s.has(&said), "{shell:?}");
        assert!(!s.has("Try again"));

        s.app.open(&s.ui, KILN_AND_KETTLE);
        open_tab(&s);
        assert_eq!(s.store().get_copies_state(), 3, "{shell:?}");
        assert!(s.has("The server is busy. Try again in a minute."), "{shell:?}");
        // On a TV the remote goes down to "Try again"; pressed, the shops are asked again.
        if shell == Shell::Tv {
            s.press(Key::DownArrow);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
            assert_eq!(s.focused().as_deref(), Some("Try again"));
        }
        s.store().set_copies_said("".into());
        if shell == Shell::Tv {
            s.press(Key::Return);
        } else {
            s.activate("Try again");
        }
        assert!(s.has("The server is busy. Try again in a minute."), "{shell:?}: again");
    }
}

/// Without a server nothing is offered: as with one of the person's own that is switched
/// off, in Family mode, and for what is no game a shop would have.
#[test]
fn it_is_offered_only_where_it_may_be_asked_for() {
    let page = |server: &str, id: &str| on_page(Shell::Desktop, server, id).has(TAB);
    assert!(page(SERVER, HOLLOW_PEAKS));
    assert_eq!(page("", HOLLOW_PEAKS), !ADDRESS.is_empty(), "no server but Crumpet's, if there is one");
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

/// Another Crumpet app switches it off, or Family mode on, while copies are shown here: they
/// go at the next look at what the apps share, and an answer still on its way comes to nothing.
#[test]
fn switched_off_in_another_app_what_is_shown_goes() {
    use crumpet_fetch::parental::Family;
    let off = |s: &Session| Choice::change(&library(s), |choice| choice.off = true).unwrap();
    let family = |s: &Session| {
        let family = Family { family_mode: true, ..Family::default() };
        std::fs::write(Family::file(&library(s)), serde_json::to_string(&family).unwrap()).unwrap();
    };
    for switch in [&off as &dyn Fn(&Session), &family] {
        let s = on_page(Shell::Desktop, SERVER, HOLLOW_PEAKS);
        open_tab(&s);
        assert_eq!(s.store().get_copies_state(), 2);
        switch(&s);
        s.app.look_at_library(&s.ui);
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (0, 0));
        assert!(!s.has(TAB) && s.store().get_details_open());
    }
    // Before that look, an answer to what was asked is not shown any more.
    let s = on_page(Shell::Desktop, SERVER, HOLLOW_PEAKS);
    let page = s.app.page_open();
    off(&s);
    // (The pictures ask the same before each one.)
    assert!(!s.app.copies_wanted(page));
    s.app.show_copies(&s.ui, Err(Error::Network("late".into())), "CA", page);
    assert_eq!(s.store().get_copies_state(), 0);

    // On a TV the one that is open goes as well, and the remote is somewhere.
    let s = on_page(Shell::Tv, SERVER, HOLLOW_PEAKS);
    open_tab(&s);
    s.activate("Hollow Peaks - PlayStation 5, $24.99");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    assert_eq!(s.focused().as_deref(), Some("Open the shop's page"));
    off(&s);
    s.app.look_at_library(&s.ui);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    assert!(!s.has("Open the shop's page"));
    let on = s.focused();
    assert!(on.as_deref().is_some_and(|on| on != TAB && !on.is_empty()), "{on:?}");
    s.press(Key::Escape);
    assert!(!s.store().get_details_open(), "one step back leaves the page");
}

#[test]
fn an_answer_for_a_page_that_was_left_is_not_shown() {
    let s = on_page(Shell::Desktop, SERVER, SMALL_ORCHARD);
    let left = s.app.page_open();
    s.app.open(&s.ui, HOLLOW_PEAKS);
    s.app.show_copies(&s.ui, Err(Error::Network("late".into())), "CA", left);
    assert_eq!(s.store().get_copies_state(), 0);
    s.app.show_copies(&s.ui, Err(Error::Network("now".into())), "CA", s.app.page_open());
    assert_eq!(s.store().get_copies_state(), 3);
}

/// A page left open shows no prices of long ago.
#[test]
fn prices_are_taken_down_after_a_few_minutes() {
    let said = "Prices are shown for a few minutes only. Try again to see them as they are now.";
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = on_page(shell, SERVER, HOLLOW_PEAKS);
        open_tab(&s);
        assert_eq!(s.store().get_copies_state(), 2);
        i_slint_backend_testing::mock_elapsed_time(KEPT / 2);
        assert_eq!(s.store().get_copies_state(), 2, "{shell:?}: not yet");
        i_slint_backend_testing::mock_elapsed_time(KEPT);
        assert_eq!((s.store().get_copies_state(), s.store().get_copies().row_count()), (3, 0), "{shell:?}");
        assert!(s.has(said), "{shell:?}");
        s.activate("Try again");
        assert_eq!(s.store().get_copies_state(), 2, "{shell:?}");
    }
    // One found a while ago is shown for what is left of its time, on its own page only.
    let s = on_page(Shell::Desktop, SERVER, HOLLOW_PEAKS);
    open_tab(&s);
    let minute = Duration::from_secs(60);
    let state = || (s.store().get_copies_state(), s.store().get_copies().row_count());
    s.app.show_copies(&s.ui, Ok(Found { asked: Asked::before(KEPT - minute), ..found() }), "CA", s.app.page_open());
    i_slint_backend_testing::mock_elapsed_time(minute / 2);
    assert_eq!(state(), (2, 5));
    i_slint_backend_testing::mock_elapsed_time(minute);
    assert_eq!(state(), (3, 0));
    s.app.show_copies(&s.ui, Ok(Found { asked: Asked::before(KEPT - minute), ..found() }), "CA", s.app.page_open());
    s.app.open(&s.ui, KILN_AND_KETTLE);
    s.app.show_copies(&s.ui, Ok(found()), "CA", s.app.page_open());
    i_slint_backend_testing::mock_elapsed_time(minute * 2);
    assert_eq!(state(), (2, 5), "the last page's time is not this one's");
    let nothing = Found { listings: Vec::new(), asked: Asked::now() };
    s.app.show_copies(&s.ui, Ok(nothing), "CA", s.app.page_open());
    i_slint_backend_testing::mock_elapsed_time(KEPT * 2);
    assert_eq!(state(), (2, 0), "that there is none stays said");

    // A device that slept: the timer did as well, and the next look at the clock tells.
    s.app.show_copies(&s.ui, Ok(Found { asked: Asked::before(KEPT * 9), ..found() }), "CA", s.app.page_open());
    s.app.look_at_library(&s.ui);
    assert_eq!(state(), (3, 0));
    s.app.show_copies(&s.ui, Ok(found()), "CA", s.app.page_open());
    s.app.look_at_library(&s.ui);
    assert_eq!(state(), (2, 5));
}

/// What the demo's shops have, as it is found.
fn found() -> Found {
    let wanted =
        Wanted { kind: Kind::Game, title: "Hollow Peaks".into(), by: String::new(), year: None, country: "CA".into() };
    let found = find(&crumpet_fetch::demo::DemoHttp, SERVER, &wanted).unwrap();
    Found { asked: Asked::now(), ..found }
}

/// "Try again" is there only where it may help.
#[test]
fn a_server_without_a_key_is_said_to_have_none() {
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = on_page(shell, SERVER, HOLLOW_PEAKS);
        s.activate(TAB);
        assert!(s.has(TAB));
        let refused = listings_error(501);
        s.app.show_copies(&s.ui, Err(refused), "CA", s.app.page_open());
        assert!(s.has("This server has no key that works, so it cannot ask the shops."), "{shell:?}");
        assert!(!s.has("Try again"), "{shell:?}");
    }
}

/// What Fetch says when the server answers with this.
fn listings_error(code: u16) -> Error {
    struct Refusing(u16);
    impl crumpet_fetch::http::Http for Refusing {
        fn get(&self, url: &str) -> crumpet_fetch::error::Result<String> {
            Err(Error::Status { code: self.0, url: url.into() })
        }
        fn get_only_now(&self, url: &str, _: &dyn Fn(&str) -> bool, _: u64) -> crumpet_fetch::error::Result<Vec<u8>> {
            Err(Error::Status { code: self.0, url: url.into() })
        }
        fn download(
            &self,
            url: &str,
            _: &std::path::Path,
            _: &mut dyn FnMut(u64, Option<u64>) -> bool,
        ) -> crumpet_fetch::error::Result<String> {
            self.get(url)
        }
    }
    let wanted = Wanted {
        kind: Kind::Game,
        title: format!("Refused {code}"),
        by: String::new(),
        year: None,
        country: "CA".into(),
    };
    find(&Refusing(code), SERVER, &wanted).unwrap_err()
}

/// An address too long for a code leaves no empty square on a TV: only the button.
#[test]
fn a_copy_whose_address_fits_no_code_shows_none() {
    let s = on_page(Shell::Tv, SERVER, HOLLOW_PEAKS);
    open_tab(&s);
    let code = "QR code to scan with your phone's camera";
    let show = |link: String| {
        let Found { listings, asked } = found();
        let listings = listings.into_iter().take(1).map(|one| Listing { link: link.clone(), ..one }).collect();
        s.app.show_copies(&s.ui, Ok(Found { listings, asked }), "CA", s.app.page_open());
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        s.activate("Hollow Peaks - PlayStation 5, $24.99");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        assert!(s.has("Open the shop's page"));
        let shown = s.has(code) && s.has("Or scan this with your phone, to buy it there.");
        s.press(Key::Escape);
        shown
    };
    assert!(show("https://shop.example.com/short".into()));
    assert!(!show(format!("https://shop.example.com/{}", "a".repeat(4000))));
}

#[test]
fn settings_take_the_address_of_a_server() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Settings");
    assert!(s.has("Address of your own server"));
    assert_eq!(s.has("Use Crumpet's server"), !ADDRESS.is_empty(), "no server, nothing to switch");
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
    assert_eq!(s.store().get_server_possible(), !ADDRESS.is_empty());
    assert_eq!(s.has("Nothing: no server is set"), ADDRESS.is_empty());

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
