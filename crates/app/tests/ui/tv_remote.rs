//! The TV layout, driven by a remote: what one press does, and that the highlight
//! never leaves what can be seen.

use super::*;
use slint::{Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const STILL: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// The key held down: pressed once, then sent again and again, as a remote does.
fn hold(s: &Session, key: Key) {
    let text: SharedString = key.into();
    s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    for _ in 0..8 {
        s.ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
    }
    s.ui.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// Where the one with this label is drawn, top and bottom, left and right.
fn drawn(s: &Session, label: &str) -> (f32, f32, f32, f32) {
    let all = s.labelled(label);
    let one = all.first().unwrap_or_else(|| panic!("nothing on screen is labelled {label:?}"));
    let (at, size) = (one.absolute_position(), one.size());
    (at.y, at.y + size.height, at.x, at.x + size.width)
}

fn height(s: &Session) -> f32 {
    s.ui.window().size().to_logical(s.ui.window().scale_factor()).height
}

fn width(s: &Session) -> f32 {
    s.ui.window().size().to_logical(s.ui.window().scale_factor()).width
}

#[test]
fn a_held_ok_is_one_press() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    // From Home it opens the app, and does not go on to install it.
    let installs = Rc::new(Cell::new(0));
    let seen = installs.clone();
    s.store().on_install(move |_| seen.set(seen.get() + 1));
    s.press(Key::DownArrow);
    hold(&s, Key::Return);
    assert!(s.store().get_details_open());
    assert_eq!(installs.get(), 0, "a second press is asked for by pressing again");
    s.press(Key::Return);
    assert_eq!(installs.get(), 1);
    // A held arrow goes on moving.
    s.press(Key::Escape);
    s.press(Key::Escape);
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    wait(50);
    hold(&s, Key::RightArrow);
    assert!(s.tv_on("Desktop layout"), "the last of the buttons");
}

#[test]
fn ok_on_another_file_leaves_a_running_install_alone() {
    let s = start_with("linux-x64-fedora", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let stopped = Rc::new(Cell::new(0));
    let seen = stopped.clone();
    s.store().on_cancel_install(move || seen.set(seen.get() + 1));
    s.store().set_install_state(1);
    s.store().set_install_index(0);
    s.activate("Files and versions");
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(stopped.get(), 0, "the second file is not the one being installed");
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert_eq!(stopped.get(), 1, "on the file that is being installed, OK stops it");
}

#[test]
fn shift_by_itself_types_nothing() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let store = s.store();
    store.set_osk_target(1);
    store.invoke_osk_open();
    for key in [Key::Shift, Key::CapsLock, Key::Control, Key::Alt, Key::AltGr, Key::Meta, Key::F1] {
        let text: SharedString = key.into();
        assert!(!store.invoke_typable(text.clone()), "{text:?}");
        store.invoke_osk_type(text);
    }
    store.invoke_osk_type("É".into());
    store.invoke_osk_type(" ".into());
    assert_eq!(store.get_review_title(), "É ");
    // The search bar, with the highlight on it, does not begin a search with it either.
    store.set_osk_target(0);
    s.press(Key::Shift);
    assert_eq!(store.get_query(), "");
}

#[test]
fn a_search_that_finds_nothing_says_so() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.store().invoke_search("zzqqxxyy".into());
    assert!(s.has("No apps for this device"));
    assert!(!s.has("Today’s picks"), "and today's picks do not stand there as its results");
}

#[test]
fn the_last_setting_can_be_seen() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.store().set_page(3);
    wait(50);
    let selected = |s: &Session| -> Option<(f32, f32)> {
        let root = s.ui.root_element();
        root.query_descendants()
            .match_predicate(|e| e.accessible_item_selected() == Some(true))
            .find_all()
            .iter()
            .map(|e| (e.absolute_position().y, e.absolute_position().y + e.size().height))
            .next()
    };
    s.press(Key::DownArrow);
    for _ in 0..250 {
        s.press(Key::DownArrow);
    }
    wait(1000);
    let (top, bottom) = selected(&s).expect("a setting has the highlight, and is on the screen");
    assert!(top > 0.0 && bottom < height(&s), "{top} to {bottom} of {}", height(&s));
}

#[test]
fn githubs_code_is_shown_wherever_the_sign_in_was_started() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let store = s.store();
    store.set_signin_code("ABCD-1234".into());
    store.set_signin_state(2);
    wait(50);
    assert!(s.has("Sign-in code ABCD-1234"), "from Home, where nothing else shows it");
    // OK signs in on the TV, not what is under it, and Back stops the sign-in.
    let here = Rc::new(Cell::new(0));
    let pressed = here.clone();
    store.on_sign_in_here(move || pressed.set(pressed.get() + 1));
    s.press(Key::Return);
    assert_eq!(here.get(), 1);
    assert!(!store.get_details_open());
    s.press(Key::Escape);
    assert_eq!(store.get_signin_state(), 0);
    wait(50);
    assert!(!s.has("Sign-in code ABCD-1234"));
}

#[test]
fn a_long_message_stays_on_the_screen() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let long = "The settings file could not be read. ".repeat(12);
    s.store().set_toast(long.trim().into());
    wait(50);
    let (top, bottom, left, right) = drawn(&s, long.trim());
    assert!(left >= 0.0 && right <= width(&s), "{left} to {right} of {}", width(&s));
    assert!(top >= 0.0 && bottom <= height(&s), "{top} to {bottom} of {}", height(&s));
}

#[test]
fn every_waiting_update_can_be_read_on_this_tv() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    wait(50);
    let updates = s.store().get_system_updates();
    let rows: Vec<String> = updates.iter().map(|u| format!("{}   {}", u.name, u.change)).collect();
    assert!(rows.len() > 6, "{}", rows.len());
    let last = rows.last().unwrap();
    assert!(!s.has(last));
    s.press(Key::DownArrow);
    for _ in 0..rows.len() {
        s.press(Key::DownArrow);
    }
    assert!(s.has(last), "Down goes through all of them");
    // OK there starts nothing; Up returns to the buttons.
    let state = s.store().get_system_state();
    s.press(Key::Return);
    assert_eq!(s.store().get_system_state(), state);
    for _ in 0..rows.len() - 6 + 1 {
        s.press(Key::UpArrow);
    }
    assert!(s.tv_on("Update system") && s.has(&rows[0]));
}

#[test]
fn a_setting_typed_on_the_keyboard_is_kept_over_back_until_settings_is_left() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let store = s.store();
    store.set_page(3);
    wait(50);
    s.tv_down_to("Change the downloads folder");
    s.press(Key::Return);
    assert!(s.has("Downloads folder path"), "typed, not chosen in a window of the system's");
    let before = store.get_tv_typed();
    assert_eq!(before, store.get_downloads_dir());
    store.set_tv_typed("/srv/half".into());
    s.press(Key::Escape);
    s.press(Key::Return);
    assert_eq!(store.get_tv_typed(), "/srv/half");
    s.press(Key::Escape);
    store.set_page(0);
    wait(50);
    store.set_page(3);
    wait(50);
    s.tv_down_to("Change the downloads folder");
    s.press(Key::Return);
    assert_eq!(store.get_tv_typed(), before);
}

#[test]
fn todays_picks_wait_once_they_are_turned_by_hand() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true}}"#));
    let picks: Vec<String> =
        s.store().get_tv_rows().row_data(0).unwrap().apps.iter().map(|a| a.id.to_string()).collect();
    assert!(picks.len() > 2);
    // Left alone they turn; an OK in the moment after opens the one that was read about.
    wait(7050);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, picks[0]);
    s.press(Key::Escape);
    wait(50);
    s.press(Key::RightArrow);
    wait(30_000);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, picks[1], "no turning under the person's hand");
}

fn long_review() -> crumpet_market::ReviewRow {
    crumpet_market::ReviewRow {
        stars: "★★★★☆".into(),
        title: "Long".into(),
        text: "One line of what somebody wrote about it.\n".repeat(60).into(),
        meta: "Ana".into(),
        ..Default::default()
    }
}

#[test]
fn a_long_review_is_read_to_its_end_before_the_next() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.load_ratings(&s.ui);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    let mut next = long_review();
    next.title = "Second".into();
    s.store().set_reviews(ModelRc::new(VecModel::from(vec![long_review(), next])));
    s.activate("Reviews");
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.has("Review 1: Long"));
    wait(50);
    s.press(Key::DownArrow);
    assert!(s.has("Review 1: Long"), "Down reads on");
    for _ in 0..40 {
        if s.has("Review 2: Second") {
            break;
        }
        s.press(Key::DownArrow);
    }
    assert!(s.has("Review 2: Second"), "and past its end is the next");
}

#[test]
fn back_closes_what_was_opened_last() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let name = s.store().get_app().name;
    // The column beside the button, then all that is known, then one thing in full.
    for _ in 0..5 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    let list = s.store().get_glance_all().row_count();
    let list = format!("All {list} things about it");
    s.press(Key::Return);
    assert!(s.has("OK or Back to close."), "{name}: {list}");
    s.press(Key::Escape);
    assert!(!s.has("OK or Back to close.") && s.store().get_details_open());
}

#[test]
fn the_password_is_asked_for_in_front_of_the_updates_log() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let store = s.store();
    store.set_page(4);
    store.set_system_log("Reading package lists".into());
    store.set_system_log_open(true);
    wait(50);
    assert!(s.has("Update log"));
    store.set_password_ask(true);
    wait(50);
    assert!(s.has("Your password is needed") && !s.has("Update log"));
}

#[test]
fn the_links_of_a_description_stay_on_the_screen() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let links: Vec<SharedString> =
        (0..6).map(|n| format!("https://example.org/a/rather/long/address/of/page/{n}").into()).collect();
    s.store().set_about_links(ModelRc::new(VecModel::from(links.clone())));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let seen = opened.clone();
    s.store().on_open_url(move |url| seen.borrow_mut().push(url));
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    for link in &links {
        let (_, bottom, left, right) = drawn(&s, &format!("Open link {link}"));
        assert!(left >= 0.0 && right <= width(&s) && bottom < height(&s) / 2.0, "{link}: {left} to {right}");
    }
    for _ in 0..6 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert_eq!(*opened.borrow(), [links[5].clone()]);
}

/// However many places know an app: the credit the remote is on is in view, and one that
/// comes later takes nobody's place.
#[test]
fn every_credit_can_be_reached_and_stays_where_it_is() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let credit = |n: usize| crumpet_market::Credit {
        source: format!("Place {n}").into(),
        link: format!("https://example.org/{n}").into(),
        ..Default::default()
    };
    let credits: Vec<_> = (0..16).map(credit).collect();
    s.store().set_credits(ModelRc::new(VecModel::from(credits)));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let seen = opened.clone();
    s.store().on_open_url(move |url| seen.borrow_mut().push(url.to_string()));
    s.activate("About");
    wait(50);
    for _ in 0..40 {
        if s.tv_on("Credits") {
            break;
        }
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    wait(50);
    for n in 0..16 {
        wait(400);
        let (top, bottom, _, _) = drawn(&s, &format!("Place {n}"));
        assert!(top >= 0.0 && bottom <= height(&s), "Place {n}: {top} to {bottom} of {}", height(&s));
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    let list = |source: &str| crumpet_fetch::meta::Credit {
        source: source.to_string(),
        link: "https://example.org/list".to_string(),
        licence: String::new(),
        licence_link: String::new(),
        matched: crumpet_fetch::meta::Matched::Repository,
        by: String::new(),
    };
    s.app.credit_similar(&s.store(), &[list("One list"), list("Another list")]);
    s.press(Key::Return);
    assert_eq!(*opened.borrow(), ["https://example.org/15", "https://example.org/15"]);
    // Another source's lists are others: only those are credited.
    s.app.credit_similar(&s.store(), &[list("Another list")]);
    let named: Vec<String> = s.store().get_credits().iter().skip(16).map(|credit| credit.source.to_string()).collect();
    assert_eq!(named, ["Another list"]);
}

#[test]
fn what_wikipedia_says_can_be_read_to_its_end() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let words = "It is a made-up player, described here at some length. ".repeat(90);
    s.store().set_borrowed_about(words.trim().into());
    let credit =
        crumpet_market::Credit { source: "Wikipedia".into(), licence: "CC BY-SA 4.0".into(), ..Default::default() };
    s.store().set_borrowed_about_credit(credit);
    s.activate("About");
    wait(50);
    s.press(Key::DownArrow);
    assert!(s.tv_on("What it is"));
    s.press(Key::DownArrow);
    assert!(s.tv_on("From Wikipedia"));
    assert!(s.labelled(words.trim()).len() <= 1, "only its start is on the page");
    s.press(Key::Return);
    wait(50);
    assert!(s.has("Up and Down to read. OK or Back to close."), "and how to read it is said");
    for _ in 0..40 {
        s.press(Key::DownArrow);
        wait(400);
    }
    // (The card it was opened from holds the same words, and does not move.)
    let ends = s.labelled(words.trim()).into_iter().map(|text| text.absolute_position().y + text.size().height);
    let end = ends.fold(f32::MAX, f32::min);
    let (how, ..) = drawn(&s, "Up and Down to read. OK or Back to close.");
    assert!(end <= how && end > how / 2.0, "its last line is above how to read it: {end}, {how}");
    // Back is the page again, on the same words.
    s.press(Key::Escape);
    assert!(s.tv_on("From Wikipedia") && s.store().get_details_open());
}

/// A game in a launcher that only names it: Wikipedia's words and what other places know
/// are the page's Overview. Where the source has its own words, those are.
#[test]
fn what_others_say_stands_where_the_source_says_nothing() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let words = "It is a made-up game, described by others.";
    let credit = |source: &str| crumpet_market::Credit { source: source.into(), ..Default::default() };
    let known = crumpet_market::FactRow {
        name: "Genre".into(),
        value: "Strategy".into(),
        credit: credit("Wikidata"),
        ..Default::default()
    };
    s.store().set_borrowed_about(words.into());
    s.store().set_borrowed_about_credit(credit("Wikipedia"));
    s.store().set_borrowed_facts(ModelRc::new(VecModel::from(vec![known])));
    s.store().set_about("Its makers' own words.".into());
    s.activate("Overview");
    wait(50);
    let others = || s.has("From Wikipedia") || s.has("Genre: Strategy  ·  Wikidata");
    assert!(!others(), "its makers' own words come first");
    // Only its line, or only what its version brought: those are its source's words too.
    s.store().set_about("".into());
    s.store().set_about_lead("".into());
    s.store().set_install_log("".into());
    s.store().set_notes("".into());
    wait(50);
    assert!(!s.store().get_app().summary.is_empty() && !others());
    let mut told = s.store().get_app();
    told.summary = "".into();
    s.store().set_app(told);
    s.store().set_notes("It starts faster.".into());
    wait(50);
    assert!(!others());

    // Nothing: with the text at its largest and pictures above, it is below what the
    // screen shows, and seen whole once the remote is on it.
    s.store().set_notes("".into());
    s.store().set_text_size(1.3);
    assert!(s.store().get_screenshots().row_count() > 0);
    wait(50);
    s.tv_down_to("From Wikipedia");
    wait(400);
    let (_, _, left, _) = drawn(&s, "From Wikipedia");
    let (_, _, right, _) = drawn(&s, "Genre: Strategy  ·  Wikidata");
    assert!(left < width(&s) / 2.0 && right > width(&s) / 2.0, "read on the left, known on the right");
    let (_, tabs, ..) = drawn(&s, "Overview");
    let (top, bottom, ..) = drawn(&s, "From Wikipedia");
    assert!(top >= tabs && bottom <= height(&s) * 0.95 + 1.0, "seen whole: {top} to {bottom}, under {tabs}");
    s.press(Key::Return);
    wait(50);
    assert!(s.has("OK or Back to close."));
    s.press(Key::Escape);
    assert!(s.tv_on("From Wikipedia") && s.store().get_details_open());

    // Gone with the remote on it: the remote is on the tabs, not on nothing.
    s.store().set_borrowed_about("".into());
    wait(50);
    assert!(s.tv_on("Overview"), "{:?}", s.focused());

    // The same under About, where the page is loaded again after an install.
    s.store().set_borrowed_about(words.into());
    s.activate("About");
    s.tv_down_to("From Wikipedia");
    s.store().set_borrowed_about("".into());
    wait(50);
    assert!(s.tv_on("About"), "{:?}", s.focused());

    // The next app's page never opens on the last one's words, also where it cannot load.
    s.store().set_borrowed_about(words.into());
    s.app.open(&s.ui, "github:nobody/nothing");
    assert!(!s.store().get_details_error().is_empty());
    assert!(s.store().get_borrowed_about().is_empty() && s.store().get_borrowed_facts().row_count() == 0);
}

#[test]
fn an_app_being_looked_up_has_the_highlight() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().set_details_loading(true);
    wait(50);
    assert!(s.tv_on("Looking it up…"));
}

/// Every stop under Safety and About is something to press, in sight and whole when the
/// remote is on it. (Two of them were only there to be scrolled: a person had to find
/// them first, and their top went under the tabs.)
#[test]
fn every_stop_under_safety_and_about_can_be_pressed_and_is_seen_whole() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let long = "It is a made-up player, described here at some length. ".repeat(30);
    s.store().set_about(long.trim().into());
    s.store().set_borrowed_about(long.trim().into());
    s.store().on_open_url(|_| ());
    // (More of each than the page has room for, so that it has to move.)
    let links = (0..12).map(|n| crumpet_market::PageLink { label: format!("Page {n}").into(), ..Default::default() });
    s.store().set_links(ModelRc::new(VecModel::from(links.collect::<Vec<_>>())));
    let known = (0..12).map(|n| crumpet_market::Check { title: format!("Thing {n}").into(), ..Default::default() });
    s.store().set_glance_all(ModelRc::new(VecModel::from(known.collect::<Vec<_>>())));
    for tab in ["Safety", "About"] {
        s.activate(tab);
        wait(50);
        let mut stops = Vec::new();
        loop {
            s.press(Key::DownArrow);
            wait(400);
            let on = s.focused().unwrap_or_default();
            if stops.last() == Some(&on) {
                break;
            }
            // Whole between the tabs, which it is cut off under, and the end of the page.
            let (_, tabs, ..) = drawn(&s, tab);
            let (top, bottom, left, _) = drawn(&s, &on);
            assert!(top >= tabs && bottom <= height(&s) * 0.95 + 1.0, "{tab}, {on}: {top} to {bottom}, under {tabs}");
            assert!(left < width(&s) / 2.0, "{tab}, {on}: what is pressed is on the left");
            stops.push(on);
            assert!(stops.len() < 40, "{tab}: {stops:?}");
        }
        assert!(stops.len() > 12, "{tab}: {stops:?}");
    }
}

/// What the page can do comes and goes while the remote is on a row: an install ends, apps
/// like it arrive. The remote stays on its row, and OK does what that row says. (By their
/// numbers alone, OK on "Compare side by side" then kept the app at its version.)
#[test]
fn the_remote_stays_on_its_row_when_others_arrive() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let one = |name: &str| crumpet_market::AppCard { id: "github:a/b".into(), name: name.into(), ..Default::default() };
    let some = |names: &[&str]| ModelRc::new(VecModel::from(names.iter().map(|name| one(name)).collect::<Vec<_>>()));
    s.store().set_similar(ModelRc::default());
    s.activate("About");
    s.tv_down_to("Technical details");
    s.store().set_similar(some(&["Hat", "Cap", "Bonnet"]));
    wait(50);
    assert!(s.tv_on("Technical details"), "{:?}", s.focused());
    s.store().set_install_log("Done".into());
    s.store().set_in_library(true);
    s.store().set_installed_version("v1".into());
    wait(50);
    assert!(s.tv_on("Technical details"), "{:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(s.focused().as_deref(), Some("Technical details"));
    assert_eq!(s.store().get_app().id, "github:tidewave/tidewave", "and no other app is opened");
    s.press(Key::Escape);
    s.store().set_in_library(false);
    s.store().set_installed_version(Default::default());
    // The comparison, under Overview.
    let two = vec![crumpet_market::Weighed::default(), crumpet_market::Weighed::default()];
    s.store().set_weighed(ModelRc::new(VecModel::from(two)));
    let kept = Rc::new(Cell::new(0));
    let seen = kept.clone();
    s.store().on_toggle_hold(move || seen.set(seen.get() + 1));
    s.activate("Overview");
    wait(50);
    s.tv_down_to("Compare side by side");
    s.store().set_in_library(true);
    s.store().set_installed_version("v1".into());
    wait(50);
    assert!(s.tv_on("Compare side by side"), "{:?}", s.focused());
    // A row that goes hands its press to no other.
    s.store().set_weighed(ModelRc::default());
    wait(50);
    assert!(s.focused().is_some_and(|on| !on.is_empty()));
    s.press(Key::Return);
    assert_eq!(kept.get(), 0);
    assert!(s.store().get_details_open());
}

/// That the remote is on this row, and that it is whole between the tabs and the end of the page.
fn on_and_whole(s: &Session, tab: &str, label: &str, when: &str) {
    assert_eq!(s.focused().as_deref(), Some(label), "{when}");
    let (_, tabs, ..) = drawn(s, tab);
    let (top, bottom, ..) = drawn(s, label);
    assert!(top >= tabs && bottom <= height(s) * 0.95 + 1.0, "{when}: {top} to {bottom}, under {tabs}");
}

#[test]
fn similar_apps_that_come_late_leave_the_row_the_remote_is_on_in_view() {
    // (With two of them there is also a row for comparing them, further down that list.)
    for compared in [false, true] {
        let s = start_with("linux-x64-arch", Shell::Tv, Some(STILL));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().set_similar(ModelRc::default());
        s.store().set_weighed(ModelRc::default());
        s.store().set_recipe_name("Made up".into());
        let recipe = crumpet_market::RecipeRow { name: "Made up".into(), chosen: true, ..Default::default() };
        s.store().set_recipes(ModelRc::new(VecModel::from(vec![recipe])));
        wait(400);
        let row = "Set up with: Made up";
        s.tv_down_to(row);
        wait(400);
        on_and_whole(&s, "Overview", row, "before they come");
        let like = |name: &str| AppCard { name: name.into(), ..Default::default() };
        s.store().set_similar(ModelRc::new(VecModel::from(vec![like("Alpha"), like("Beta")])));
        if compared {
            let two = vec![crumpet_market::Weighed::default(), crumpet_market::Weighed::default()];
            s.store().set_weighed(ModelRc::new(VecModel::from(two)));
        }
        wait(400);
        wait(400);
        on_and_whole(&s, "Overview", row, if compared { "with a comparison" } else { "without one" });
        // They did come in above it.
        s.press(Key::UpArrow);
        wait(400);
        assert_eq!(s.focused().as_deref(), Some("Open Alpha"));
    }
}

#[test]
fn wikipedias_words_that_come_late_leave_the_row_the_remote_is_on_in_view() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().set_borrowed_about("".into());
    let links = (0..12).map(|n| crumpet_market::PageLink { label: format!("Page {n}").into(), ..Default::default() });
    s.store().set_links(ModelRc::new(VecModel::from(links.collect::<Vec<_>>())));
    s.activate("About");
    wait(400);
    // To the last row of the list, at the end of what is seen.
    let mut row = String::new();
    for _ in 0..40 {
        s.press(Key::DownArrow);
        wait(400);
        let on = s.focused().unwrap_or_default();
        if on == row {
            break;
        }
        row = on;
    }
    on_and_whole(&s, "About", &row, "before they come");
    let credit =
        crumpet_market::Credit { source: "Wikipedia".into(), licence: "CC BY-SA 4.0".into(), ..Default::default() };
    s.store().set_borrowed_about_credit(credit);
    s.store().set_borrowed_about("It is a made-up player, described here at some length. ".repeat(30).trim().into());
    wait(400);
    wait(400);
    on_and_whole(&s, "About", &row, "once they are there");
}

/// The security review, however long, is read from its first line to its last.
#[test]
fn a_long_security_review_is_read_to_its_end() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let facts: Vec<crumpet_market::CreditedNote> = (0..40)
        .map(|n| crumpet_market::CreditedNote {
            title: format!("Advisory {n}").into(),
            text: "What it is about, in a sentence.".into(),
            mark: 2,
            ..Default::default()
        })
        .collect();
    s.store().set_vulnerable("40 known vulnerabilities".into());
    s.store().set_vulnerabilities(ModelRc::new(VecModel::from(facts)));
    s.activate("Safety");
    s.press(Key::DownArrow);
    s.press(Key::Return);
    wait(50);
    let line = |n: usize| format!("Advisory {n}  —  What it is about, in a sentence.");
    // (Whole between the page's title and the line under it that says how to read.)
    let how = "Up and Down to read. OK or Back to close.";
    let seen = |n: usize| {
        let (_, from, ..) = drawn(&s, "Security review");
        let (to, ..) = drawn(&s, how);
        s.labelled(&line(n)).iter().any(|text| {
            let top = text.absolute_position().y;
            text.size().width > width(&s) / 3.0 && top >= from && top + text.size().height <= to
        })
    };
    assert_eq!(s.focused().as_deref(), Some("Security review"), "a screen reader is told what is open");
    assert!(seen(0) && s.has(how));
    let mut read = vec![false; 40];
    for _ in 0..40 {
        for (n, read) in read.iter_mut().enumerate() {
            *read |= seen(n);
        }
        s.press(Key::DownArrow);
        wait(400);
    }
    assert!(read.iter().all(|read| *read), "{read:?}");
    for _ in 0..40 {
        s.press(Key::UpArrow);
    }
    wait(400);
    assert!(seen(0), "and back up to its first line");
    // Opened again it starts at its top, wherever it was left.
    s.press(Key::DownArrow);
    s.press(Key::Escape);
    s.press(Key::Return);
    wait(400);
    assert!(seen(0));
}

/// The box that says that an app is not to be had here lies between the search bar and
/// the first row, and so does its button for the remote.
#[test]
fn the_makers_website_is_one_press_up_from_the_results() {
    let s = start_with("linux-tv", Shell::Tv, Some(STILL));
    let opened = |s: &Session| s.opened.lock().unwrap().len();
    s.store().invoke_search("davinci resolve".into());
    wait(50);
    assert!(s.has("DaVinci Resolve isn't offered for this TV. Its makers have it for: Windows, Mac, Linux."));
    assert!(!s.has("No apps for this device"));
    // The remote starts on the first app, not on what leaves the store.
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    assert_eq!(opened(&s), 0);
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert_eq!(s.opened.lock().unwrap().last().unwrap().to_string_lossy(), s.store().get_absent_link().as_str());
    // Up from it is the search bar, and Down from there comes by it again.
    s.press(Key::UpArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(opened(&s), 2);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open(), "and Down from it the apps");
    s.press(Key::Escape);
    // Back leaves the search from there too, and takes the box along.
    s.press(Key::UpArrow);
    s.press(Key::Escape);
    assert_eq!((s.store().get_page(), s.store().get_absent_title().as_str()), (0, ""));
}
