//! What Crumpet's own testers found, on the tiles, on an app's page and in Settings.
//!
//! The list in use is one for the whole program, and the other tests run beside these: so
//! they are of two devices no other test is on, a small computer with Debian and a TV with
//! Fedora. (An app that worked here may still say "Tested on Linux" on the other TVs of the
//! tests, so none of them may count on what stands beside these three.)

use super::*;

const DESK: (&str, &str) = ("linux-arm64-debian", "Debian 13");
const TV: (&str, &str) = ("linux-tv-fedora", "Fedora Linux 43");
const WORKED: &str = "github:kestrel-sh/kestrel";
const FAILED: &str = "github:driftnotes/drift";
const ELSEWHERE: &str = "github:tidewave/tidewave";

/// A network that must not be asked.
struct Nobody;

impl crumpet_fetch::http::Http for Nobody {
    fn get(&self, url: &str) -> crumpet_fetch::error::Result<String> {
        panic!("{url} was asked for")
    }
    fn download(
        &self,
        url: &str,
        _: &std::path::Path,
        _: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::error::Result<String> {
        panic!("{url} was asked for")
    }
}

/// Put a made-up list where the last one fetched is kept, and have it read.
fn know(s: &Session) {
    let day = crumpet_fetch::model::date_from_unix(crumpet_fetch::library::now_unix() as i64);
    let test = |app: &str, device: &str, system: &str, result: &str, version: &str, notes: &str| {
        serde_json::json!({
            "format": 1, "id": crumpet_fetch::tested::Test::id_for(&day, app, device), "app": app,
            "name": "Made up", "version": version, "device": device, "system": system,
            "machine": "virtual", "by": "ai", "date": day, "result": result, "notes": notes,
        })
    };
    let mut tests = vec![test(ELSEWHERE, "windows-x64", "Windows 11", "works", "1.0", "")];
    for (device, system) in [DESK, TV] {
        tests.push(test(WORKED, device, system, "works", "1.0", ""));
        tests.push(test(FAILED, device, system, "fails", "2.2.0", "It closed as it started."));
    }
    let list = serde_json::json!({ "format": 2, "tests": tests });
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(s.dirs.cache.join("tested.json"), list.to_string()).unwrap();
    // (Kept a moment ago: nothing is fetched. It answers whether the list is another.)
    crumpet_fetch::tested::load(&Nobody, &s.dirs.cache);
}

fn page(s: &Session, id: &str) -> Vec<crumpet_market::Check> {
    s.app.open(&s.ui, id);
    s.store().get_glance_all().iter().collect()
}

fn tile(s: &Session, id: &str) -> crumpet_market::AppCard {
    s.app.search(&s.ui, id.rsplit('/').next().unwrap());
    let found = s.store().get_results().iter().find(|card| card.id == id);
    found.unwrap_or_else(|| panic!("{id} is found"))
}

/// Does something on screen say this, to the eye or to a screen reader?
fn said(s: &Session, words: &str) -> bool {
    let root = s.ui.root_element();
    let found = root.query_descendants().find_all();
    found.iter().any(|e| e.accessible_label().is_some_and(|label| label.contains(words)))
}

#[test]
fn a_test_is_told_on_the_tile_and_in_full_on_the_page() {
    for (shell, (device, system)) in [(Shell::Desktop, DESK), (Shell::Mobile, DESK), (Shell::Tv, TV)] {
        let on = format!("Tested on {}", system.rsplit_once(' ').unwrap().0);
        let s = start(device, shell);
        know(&s);
        let card = tile(&s, WORKED);
        assert_eq!((card.tested.as_str(), card.tested_bad), (on.as_str(), false), "{shell:?}");
        assert_eq!(card.tested_short, "Tested", "{shell:?}: where there is room for one word");
        assert!(said(&s, &on), "{shell:?}: on screen");
        let card = tile(&s, FAILED);
        assert_eq!((card.tested.as_str(), card.tested_bad), ("Did not work in our test", true), "{shell:?}");
        assert_eq!(card.tested_short, "Failed a test", "{shell:?}");
        assert!(said(&s, "Did not work in our test"), "{shell:?}: on screen");
        assert_eq!(tile(&s, ELSEWHERE).tested, "", "a test on Windows says nothing on a tile here");

        let known = page(&s, WORKED);
        let told = known.iter().find(|row| row.title == on).expect("on the page");
        assert_eq!((told.mark, told.note.as_str()), (0, "Tried by an AI tester"));
        assert!(told.more.contains(&format!("on a virtual machine with {system}")), "{}", told.more);
        assert!(told.more.contains("Your own device was not part of the test."), "{}", told.more);

        let known = page(&s, FAILED);
        let told = known.iter().find(|row| row.title == "Did not work in our test").expect("on the page");
        assert_eq!(told.mark, 2);
        assert!(told.more.contains("The tester wrote: “It closed as it started.”"), "{}", told.more);
        // Beside the button, not only in the list: nothing else is in the way of it.
        assert!(s.store().get_glance().iter().any(|row| row.title == told.title), "{shell:?}");

        let known = page(&s, ELSEWHERE);
        let told = known.iter().find(|row| row.title == "Crumpet's own tests").expect("in the list");
        assert_eq!((told.mark, told.note.as_str()), (1, "It worked on Windows 11"));
    }
}

#[test]
fn the_tests_can_be_switched_off() {
    let s = start(DESK.0, Shell::Desktop);
    know(&s);
    assert!(!s.saved().settings.hide_own_tests, "on to begin with");
    assert_ne!(tile(&s, WORKED).tested, "");
    let first = || {
        s.app.search(&s.ui, "notes");
        s.store().get_results().row_data(0).unwrap().id
    };
    assert_ne!(first(), FAILED, "what failed is not the first offered");
    s.store().invoke_switch_plugin("info:tests".into(), false);
    assert_eq!(first(), FAILED, "nor are they counted in a search");
    assert!(s.saved().settings.hide_own_tests);
    assert_eq!(tile(&s, WORKED).tested, "");
    assert!(page(&s, FAILED).iter().all(|row| !row.title.contains("test")));
    s.store().invoke_switch_plugin("info:tests".into(), true);
    assert_ne!(tile(&s, WORKED).tested, "");
    // The switch itself, as a person presses it.
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start(DESK.0, shell);
        // (Of a height that has the whole list in sight: at the end of a phone's, the bar at the
        // bottom may lie over the switch, where a person would scroll on.)
        super::plugin_pages::tall(&s);
        s.click("Plugins");
        for off in [true, false] {
            s.click_further_down("Use Crumpet's own tests");
            assert_eq!(s.saved().settings.hide_own_tests, off, "{shell:?}");
        }
    }
    // On a TV it is a row in Plugins.
    let tv = start_with(TV.0, Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    tv.tv_tab("Plugins");
    tv.tv_down_to("Crumpet's own tests");
    tv.press(Key::Return);
    assert!(tv.saved().settings.hide_own_tests, "OK on the row switches it off");
}

#[test]
fn a_test_on_another_kind_of_linux_does_not_pass_for_one_here() {
    let s = start("linux-tv", Shell::Tv);
    know(&s);
    let card = tile(&s, WORKED);
    assert_eq!((card.tested.as_str(), card.tested_short.as_str()), ("Tested on Linux", ""));
    assert_eq!(tile(&s, FAILED).tested, "", "a failure there is no warning here");
    let known = page(&s, FAILED);
    let told = known.iter().find(|row| row.title == "Crumpet's own tests").expect("in the list");
    assert_eq!((told.mark, told.note.as_str()), (1, "It did not work on Fedora Linux 43"));
}

/// The marks drawn on screen with these words, by their width.
fn marks(s: &Session, words: &str) -> Vec<f32> {
    let found = s.ui.root_element().query_descendants().find_all();
    found.iter().filter(|e| e.accessible_label().as_deref() == Some(words)).map(|e| e.size().width).collect()
}

#[test]
fn a_failed_test_is_shown_before_a_new_version_on_a_phone() {
    let s = start(DESK.0, Shell::Mobile);
    know(&s);
    for (id, words, shown) in [(FAILED, "Did not work in our test", 1), (WORKED, "Tested on Debian", 0)] {
        let card = crumpet_market::AppCard { has_update: true, installed: true, ..tile(&s, id) };
        s.store().set_results(slint::ModelRc::new(slint::VecModel::from(vec![card])));
        assert_eq!(marks(&s, words).len(), shown, "{id}");
        assert_eq!(marks(&s, "Update available").len(), 1 - shown, "{id}: only one of the two");
    }
}

#[test]
fn a_mark_is_short_in_a_narrow_window() {
    let s = start(DESK.0, Shell::Desktop);
    know(&s);
    let width = |wide: f32| {
        s.ui.window().set_size(slint::LogicalSize::new(wide, 900.0));
        tile(&s, FAILED);
        *marks(&s, "Did not work in our test").first().expect("on the row")
    };
    let (narrow, wide) = (width(740.0), width(1400.0));
    assert!(narrow > 0.0 && narrow < wide * 0.75, "{narrow} of {wide}");
}
