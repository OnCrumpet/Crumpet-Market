//! What Home's suggestions go by: nothing until the person says yes, what is kept once they
//! have, and that all of it can be seen, changed and deleted, in each layout.

use super::*;
use crumpet_fetch::taste::Taste;

/// A device as it is at first.
const NEW: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
const KESTREL: &str = "github:kestrel-sh/kestrel";
const QUESTION: &str = "Suggest things you may like?";

impl Session {
    fn taste_file(&self) -> PathBuf {
        Taste::file(&self.dirs.config.join("demo-library.json"))
    }

    fn taste(&self) -> Taste {
        Taste::read(&self.dirs.config.join("demo-library.json"))
    }

    fn taste_rows(&self) -> Vec<(i32, String)> {
        self.store().get_taste_rows().iter().map(|row| (row.what, row.id.to_string())).collect()
    }

    fn look_at(&self, id: &str) {
        self.store().invoke_open(id.into());
        self.app.close_details(&self.ui);
    }

    /// Long enough for the next press not to be half of a double one, and for a TV to go by
    /// OK again after its highlight moved.
    fn in_a_while(&self) {
        std::thread::sleep(std::time::Duration::from_millis(520));
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
        }
    }
}

/// Said yes to already.
fn on(preset: &str, shell: Shell) -> Session {
    let s = start_with(preset, shell, Some(NEW));
    s.store().invoke_set_taste(true);
    s
}

#[test]
fn nothing_is_kept_before_the_person_says_yes() {
    for (preset, shell) in
        [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile), ("linux-tv", Shell::Tv)]
    {
        let s = start_with(preset, shell, Some(NEW));
        s.store().invoke_open(KESTREL.into());
        assert!(!s.store().get_taste_marks() && !s.has("Like") && !s.has("Not interested"));
        s.app.close_details(&s.ui);
        s.look_at(KESTREL);
        assert!(!s.store().get_taste_on() && !s.taste_file().exists(), "{preset}");
    }
}

/// The question is by itself on Home, in full, and both its answers are final.
#[test]
fn home_asks_once_and_says_what_becomes_of_it() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        for (answer, said) in [("Yes, suggest things", true), ("No thanks", false)] {
            let s = start_with(preset, shell, Some(NEW));
            let asked = |s: &Session| s.store().get_sections().iter().find(|row| row.look == 14 && row.marked);
            let question = asked(&s).expect("it is asked");
            assert_eq!(question.apps.row_count(), 1, "nothing else is beside it");
            let told = question.apps.row_data(0).unwrap().summary;
            assert!(told.contains("none of it is ever sent to us") && told.contains("no money from your data"));
            s.click(&format!("{answer}: {QUESTION}"));
            assert_eq!((s.taste().on, s.store().get_taste_on()), (Some(said), said));
            assert!(asked(&s).is_none() && !s.store().get_tips().iter().any(|tip| tip.id == "taste"));
            // Nor is it asked when those put away are had back.
            s.in_a_while();
            s.store().invoke_bring_tips_back();
            assert!(asked(&s).is_none());
        }
    }
}

#[test]
fn make_crumpet_better_asks_it_first_and_takes_no() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(NEW));
    s.app.open_tips(&s.ui);
    assert_eq!(s.store().get_tips().row_data(0).unwrap().id, "taste");
    s.click(&format!("No thanks: {QUESTION}"));
    assert_eq!(s.taste().on, Some(false));
    assert!(s.store().get_tips().iter().all(|tip| tip.id != "taste"));
}

#[test]
fn a_tv_asks_it_where_both_answers_are() {
    let s = start_with("linux-tv", Shell::Tv, Some(NEW));
    s.store().invoke_open("tip:taste".into());
    assert_eq!((s.store().get_page(), s.taste().on), (5, None), "the tile answers nothing by itself");
    s.in_a_while();
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.taste().on, Some(false));
}

#[test]
fn like_and_not_interested_can_be_said_and_taken_back() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = on(preset, shell);
        s.store().invoke_open(KESTREL.into());
        s.click("Like");
        assert!(s.store().get_is_liked());
        assert_eq!(s.taste().liked[0].id, KESTREL);
        // One takes the place of the other.
        s.click("Not interested");
        assert!(s.store().get_is_hidden() && !s.store().get_is_liked());
        assert!(s.taste().liked.is_empty());
        s.click("Not interested");
        assert!(!s.store().get_is_hidden() && s.taste().hidden.is_empty());
    }
}

#[test]
fn a_tv_says_like_with_the_arrows_and_ok() {
    let s = on("linux-tv", Shell::Tv);
    s.store().invoke_open(KESTREL.into());
    s.in_a_while();
    for _ in 0..8 {
        if s.focused().as_deref() == Some("Overview") {
            break;
        }
        s.press(Key::DownArrow);
    }
    for _ in 0..12 {
        if s.tv_on("Like") {
            break;
        }
        s.press(Key::RightArrow);
    }
    assert!(s.tv_on("Like"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert!(s.store().get_is_liked());
    s.press(Key::RightArrow);
    assert!(s.tv_on("Not interested"));
    // It is the last; and back past the favourite to the tabs.
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.store().get_is_hidden() && !s.store().get_is_liked());
    for on in ["Like", "Favourite"] {
        s.press(Key::LeftArrow);
        assert!(s.tv_on(on), "on {:?}", s.focused());
    }
}

/// A page counts once a visit, however often it is drawn; and not at all while somebody else
/// has the device, in Family mode, or with it switched off.
#[test]
fn pages_are_noted_only_while_it_is_on() {
    let s = on("linux-x64-arch", Shell::Desktop);
    let times = || s.taste().looked.first().map_or(0, |looked| looked.times);
    s.store().invoke_open(KESTREL.into());
    s.app.open(&s.ui, KESTREL);
    s.app.close_details(&s.ui);
    assert_eq!(times(), 1);
    s.look_at(KESTREL);
    assert_eq!(times(), 2);
    s.store().invoke_set_taste_paused(true);
    s.look_at(KESTREL);
    s.store().invoke_set_taste_paused(false);
    s.store().invoke_set_taste(false);
    s.look_at(KESTREL);
    assert_eq!(times(), 2);
    s.store().invoke_set_taste(true);
    s.store().invoke_set_family_mode(true);
    s.look_at(KESTREL);
    assert_eq!(times(), 2);
    assert!(!s.store().get_taste_on() && s.taste_rows().is_empty(), "nor is any of it shown then");
}

/// Settings has every line of it, and each can be changed, forgotten or shown again.
#[test]
fn all_of_it_can_be_seen_changed_and_deleted() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = on(preset, shell);
        s.store().invoke_open(KESTREL.into());
        s.store().invoke_toggle_like();
        s.app.close_details(&s.ui);
        s.store().set_settings_section(3);
        s.store().set_page(3);
        assert!(s.taste_rows().contains(&(1, KESTREL.into())) && s.taste_rows().contains(&(3, KESTREL.into())));
        let kind = s.store().get_taste_rows().iter().find(|row| row.what == 0).expect("its kind is known");
        s.click_further_down(&format!("{}: Never", kind.name));
        assert_eq!(s.taste().kinds.get(kind.id.as_str()), Some(&-2));
        s.click_further_down("Forget: Kestrel");
        assert!(s.taste().liked.is_empty() && s.taste().looked.is_empty());
        // Off, what was remembered stays until the person deletes it.
        s.click_further_down("Suggest things from what I use");
        assert!(!s.store().get_taste_on() && s.store().get_taste_kept());
        s.click_further_down("Delete everything");
        s.click("Confirm deleting everything your suggestions go by");
        assert_eq!(s.taste(), Taste { on: Some(false), ..Default::default() });
        assert!(s.taste_rows().is_empty() && !s.store().get_taste_kept());
    }
}

#[test]
fn a_tv_changes_and_deletes_it_with_the_arrows_and_ok() {
    let s = on("linux-tv", Shell::Tv);
    s.store().invoke_open(KESTREL.into());
    s.store().invoke_toggle_hide();
    s.app.close_details(&s.ui);
    s.store().set_tv_settings_at(3);
    s.store().set_page(3);
    s.in_a_while();
    s.tv_down_to("Someone else is using this");
    s.press(Key::Return);
    assert!(s.taste().paused);
    s.press(Key::Return);
    let kind = s.store().get_taste_rows().iter().find(|row| row.what == 0).expect("its kind is known");
    s.tv_down_to(&kind.name);
    s.press(Key::Return);
    assert_eq!(s.taste().kinds.get(kind.id.as_str()), Some(&1), "from Normal to More");
    // Both the one hidden and the page opened are called Kestrel: the first is the hidden one.
    s.tv_down_to("Kestrel");
    s.press(Key::Return);
    assert!(s.taste().hidden.is_empty() && !s.taste().looked.is_empty());
    // What took its place is not pressed by the second half of a double OK.
    s.press(Key::Return);
    assert!(!s.taste().looked.is_empty());
    s.in_a_while();
    s.tv_down_to("Delete everything");
    s.press(Key::Return);
    assert!(s.store().get_taste_kept(), "asked first");
    s.press(Key::Return);
    assert!(!s.store().get_taste_kept() && s.taste().looked.is_empty());
    // And the remote is on something there.
    assert!(s.focused().is_some());
}

/// A long list shows its first few, and the rest when asked.
#[test]
fn a_long_list_is_shown_in_full_when_asked() {
    let s = on("linux-x64-arch", Shell::Desktop);
    Taste::change(&s.dirs.config.join("demo-library.json"), |taste| {
        for n in 0..20 {
            let id = format!("flathub:org.example.App{n}");
            taste.hidden.push(crumpet_fetch::taste::Known { id, name: format!("App {n}"), kind: String::new(), at: 0 });
        }
    })
    .unwrap();
    // (As another Crumpet app wrote it.)
    s.app.look_at_library(&s.ui);
    assert_eq!(s.taste_rows().len(), 6);
    let more = s.store().get_taste_rows().iter().last().unwrap();
    assert_eq!((more.what, more.name.as_str()), (5, "15 more"));
    s.store().invoke_change_taste_row(more, 0);
    assert_eq!(s.taste_rows().len(), 20);
}

/// One of the day's picks says it is there by something the person liked, and a pick they
/// are not interested in goes at once.
#[test]
fn the_picks_go_by_it_and_say_so() {
    let s = on("linux-x64-arch", Shell::Desktop);
    let picks = || -> Vec<(String, String)> {
        s.store().get_picks().iter().map(|pick| (pick.id.to_string(), pick.picked_for.to_string())).collect()
    };
    let first = picks()[0].0.clone();
    s.store().invoke_not_interested(first.as_str().into());
    assert!(picks().iter().all(|(id, _)| *id != first), "{:?}", picks());
    assert!(s.taste().hides(&crumpet_fetch::model::AppId::parse(&first).unwrap()));
    // Liked, something else of its kind comes up because of it.
    let listed: Vec<AppCard> =
        s.store().get_sections().iter().flat_map(|row| row.apps.iter().collect::<Vec<_>>()).collect();
    let because = listed.iter().any(|card| {
        s.store().invoke_open(card.id.clone());
        if !s.store().get_taste_marks() {
            return false;
        }
        s.store().invoke_toggle_like();
        s.app.close_details(&s.ui);
        s.app.refresh(&s.ui);
        picks().iter().any(|(_, why)| why.starts_with("Because you liked "))
    });
    assert!(because, "{:?}", picks());
}

/// None of it may be put into a request: only what shows it knows of it. (Crumpet Fetch sees
/// to its own half.)
#[test]
fn only_what_shows_it_knows_of_it() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut knows: Vec<String> = std::fs::read_dir(src)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            ["crumpet_fetch::taste", ".taste.lock()", "taste.json"].iter().any(|word| text.contains(word))
        })
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    knows.sort();
    // (`lib.rs` keeps it and `wiring.rs` reads it at the start; neither does more.)
    assert_eq!(knows, ["lib.rs", "taste.rs", "wiring.rs"]);
}
