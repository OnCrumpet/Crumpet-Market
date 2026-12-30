//! "Make Crumpet better", its "For everyone" half: what is asked, that answers wait on this
//! device until the person signs in, and what an app's page says that people say.
//!
//! The list in use is one for the whole program, and the other tests run beside these: so
//! what is said in it is of an app no other test opens on these devices, and for Home's row of
//! two that no test expects to say nothing of a controller.

use super::*;
use crumpet_market::Check;

const GLACIER: &str = "github:glacier-tools/glacier";

/// Two apps of the person's, and one from a list of their own that is nobody else's business.
const APPS: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true,"family_mode":true},"library":[
    {"id":"github:lumen-labs/lumen","name":"Lumen","version":"v1.4.0"},
    {"id":"github:glacier-tools/glacier","name":"Glacier","version":"v2.8.1"},
    {"id":"own:nas/notes","name":"Notes at home","version":"1"},
    {"id":"github:somebody/grown-up","name":"Grown up","version":"1","adult":true}]}"#;

/// A list as it is published, kept as if it was fetched a moment ago.
fn know(s: &Session) {
    let row = |device: &str, control: &str, version: &str, yes: u32, no: u32| {
        serde_json::json!({ "device": device, "control": control, "version": version, "yes": yes, "partly": 0,
            "no": no, "last": "2026-12-20" })
    };
    let said = [
        row("linux-tv", "tv-remote", "2.8.1", 14, 2),
        row("linux-tv", "gamepad", "2.6.0", 1, 9),
        row("macos-desk", "gamepad", "2.6.0", 9, 1),
    ];
    let handheld = |app: &str| serde_json::json!({ "app": app, "issue": 4, "said": [row("linux-handheld", "gamepad", "1.0", 9, 0)] });
    let apps = [
        serde_json::json!({ "app": GLACIER, "issue": 3, "said": said }),
        handheld("flathub:org.sundial.Sundial"),
        handheld("flathub:org.reelstudio.Reel"),
    ];
    let list = serde_json::json!({ "format": 1, "apps": apps });
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(s.dirs.cache.join("works-with.json"), list.to_string()).unwrap();
    crumpet_fetch::works_with::load(&crumpet_fetch::demo::DemoHttp, &s.dirs.cache);
}

/// A second press just after the first is taken for a double press; this one is not.
fn later() {
    std::thread::sleep(std::time::Duration::from_millis(520));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
}

fn asked(s: &Session) -> (String, i32) {
    (s.store().get_ask().name.to_string(), s.store().get_ask().control)
}

fn on_page(s: &Session, id: &str) -> Vec<Check> {
    s.app.open(&s.ui, id);
    s.store().get_glance_all().iter().filter(|check| check.title.contains("People say")).collect()
}

/// (its app, what was said, whether it waits, its issue), as they are on the disk.
fn kept(s: &Session) -> Vec<(String, String, bool, u64)> {
    let word = |one: &crumpet_market::people::Answered| {
        one.said.iter().map(|said| format!("{} {}", said.asked, said.word)).collect::<Vec<_>>().join(", ")
    };
    s.saved().settings.people.iter().map(|one| (one.name.clone(), word(one), one.waiting, one.issue)).collect()
}

#[test]
fn the_apps_here_are_asked_about_one_question_at_a_time() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start_with(preset, shell, Some(APPS));
        know(&s);
        s.app.open_tips(&s.ui);
        s.click("For everyone");
        // By name; not the one from their own list, nor one for adults in Family mode.
        let names: Vec<String> = s.store().get_ask_rows().iter().map(|row| row.name.to_string()).collect();
        assert_eq!(names, ["Glacier", "Lumen"], "{shell:?}");
        assert!(s.has("Can you use Glacier with a game controller?"), "{shell:?}");
        assert_eq!(s.store().get_ask_progress(), "0 of 2 apps answered");
        s.click("Yes, all of it");
        // The second half of a double press is no answer to the next question.
        s.store().invoke_answer_ask(3);
        assert_eq!(asked(&s), ("Lumen".to_string(), 1));
        assert!(s.has("Can you use Lumen with a game controller?"), "{shell:?}");
        assert!(s.has("Nobody has answered this yet. Yours would be the first."), "{shell:?}");
        later();
        s.click("Skip this app");
        assert!(s.has("That was every app here. Thank you."), "{shell:?}");
        assert_eq!(
            kept(&s),
            [
                ("Glacier".to_string(), "gamepad yes".to_string(), true, 0),
                ("Lumen".to_string(), String::new(), false, 0)
            ]
        );
        // Back, to say something else of it. What is chosen now is marked.
        later();
        s.click("Back to the app before");
        s.click("Back to the app before");
        assert_eq!((asked(&s).0.as_str(), s.store().get_ask().chosen), ("Glacier", 1));
        s.click("No");
        assert_eq!(kept(&s)[0].1, "gamepad no");
    }
}

#[test]
fn answers_wait_for_the_sign_in_and_go_out_with_it() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(APPS));
    s.app.open_tips(&s.ui);
    s.click("For everyone");
    assert!(s.has("Sign in with GitHub"));
    s.click("Partly");
    assert_eq!(kept(&s), [("Glacier".to_string(), "gamepad partly".to_string(), true, 0)]);
    assert!(s.has("Your answers wait on this device until you sign in to GitHub."));
    s.click("Sign in to send 1 answer");
    // (The made-up GitHub agrees at once, and takes it.)
    assert_eq!(s.store().get_ask_signed(), "Signed in as demo-person");
    assert_eq!(kept(&s)[0].1, "gamepad partly");
    assert!(!kept(&s)[0].2, "it was sent");
    assert_ne!(kept(&s)[0].3, 0, "and where to is known, for the next one");
    assert_eq!(s.store().get_ask_waiting(), 0);
    // It is not the sign-in that GitHub's limit goes by, nor the other way round.
    assert!(!s.store().get_has_token());
    // Signed in, the next goes by itself once the person has gone on.
    later();
    s.click("Yes, all of it");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(5));
    assert!(kept(&s).iter().all(|one| !one.2), "{:?}", kept(&s));
    s.click("Sign out");
    assert!(!s.store().get_ask_signed_in());
    assert_eq!(kept(&s).len(), 2, "what was said stays");
}

#[test]
fn one_answer_github_does_not_take_holds_up_no_other() {
    // (The made-up GitHub has something against that version.)
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(&APPS.replace("v2.8.1", "0.0.403")));
    s.app.open_tips(&s.ui);
    s.click("For everyone");
    s.click("Yes, all of it");
    later();
    s.click("No");
    s.click("Sign in to send 2 answers");
    let waits = |s: &Session| kept(s).into_iter().map(|one| (one.0, one.2)).collect::<Vec<_>>();
    assert_eq!(waits(&s), [("Glacier".to_string(), true), ("Lumen".to_string(), true)]);
    // Signed in again, GitHub is asked again at once: with the other one first.
    s.click("Sign out");
    s.click("Sign in to send 2 answers");
    assert_eq!(waits(&s), [("Glacier".to_string(), true), ("Lumen".to_string(), false)]);
    assert_eq!(s.store().get_ask_waiting(), 1);
}

#[test]
fn a_handhelds_home_has_a_row_of_what_people_say_works() {
    let s = start_with("steam-deck", Shell::Tv, Some(APPS));
    know(&s);
    let row = || {
        let rows = s.store().get_sections();
        let row = rows.iter().find(|row| row.title == "People say these work with a controller");
        row.map(|row| row.apps.iter().map(|app| app.name.to_string()).collect::<Vec<_>>())
    };
    s.store().invoke_set_show_people(true);
    assert_eq!(row().unwrap(), ["Reel", "Sundial"]);
    // One of them is for 13 and older. One alone is no row.
    s.store().invoke_set_family_age(12);
    assert_eq!(row(), None);
    s.store().invoke_set_family_age(0);
    assert!(row().is_some(), "again");
    s.store().invoke_set_show_people(false);
    assert_eq!(row(), None);
}

#[test]
fn another_layout_looks_for_its_own_row() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(APPS));
    know(&s);
    let row =
        || s.store().get_sections().iter().any(|row| row.title == "People say these work with a remote or controller");
    s.store().invoke_set_show_people(true);
    assert!(!row(), "a desk has none");
    s.app.set_interface(&s.ui, 2);
    assert!(row());
    // (A TV asks first.)
    s.app.set_interface(&s.ui, 1);
    s.store().invoke_gate_answer(true);
    assert!(!row());
}

#[test]
fn the_code_for_answers_is_not_shown_where_something_else_is_to_be_sent() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(APPS));
    s.store().invoke_search("kestrel".into());
    let first = s.store().get_results().row_data(0).unwrap();
    s.store().invoke_open(first.id.clone());
    s.click("About");
    s.store().set_same_open(true);
    s.store().invoke_same_search("kestrel".into());
    let other = s.store().get_same_found().row_data(0).unwrap();
    s.store().invoke_same_pick(other.id);
    s.store().invoke_same_send();
    // The sign-in to send answers was left with its code still waiting.
    s.store().set_signin_answers(true);
    s.store().set_signin_code("WDJB-MJHT".into());
    s.store().set_signin_state(2);
    assert!(s.has("Allow at GitHub") && !s.has("Sign-in code WDJB-MJHT"));
    // Its own code is shown.
    s.store().set_signin_answers(false);
    assert!(!s.has("Allow at GitHub") && s.has("Sign-in code WDJB-MJHT"));
}

#[test]
fn with_a_pin_only_who_knows_it_signs_in_to_post() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(APPS));
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("1234".into());
    s.store().invoke_gate_pin("1234".into());
    s.app.open_tips(&s.ui);
    s.click("For everyone");
    s.click("Yes, all of it");
    s.click("Sign in to send 1 answer");
    assert_eq!((s.store().get_gate(), s.store().get_ask_signed_in()), (2, false), "asked for the PIN first");
    assert!(kept(&s)[0].2);
    s.store().invoke_gate_pin("1234".into());
    assert!(s.store().get_ask_signed_in() && !kept(&s)[0].2);
}

#[test]
fn a_tv_asks_both_and_everything_is_reached_with_the_arrows() {
    let s = start_with("linux-tv", Shell::Tv, Some(APPS));
    s.app.go_to_page(&s.ui, 5);
    later();
    later();
    // Up to the two words, Right to the other half, Down to the first answer.
    s.press(Key::UpArrow);
    s.press(Key::RightArrow);
    assert_eq!(s.store().get_tips_tab(), 1);
    assert_eq!(asked(&s), ("Glacier".to_string(), 0));
    later();
    s.press(Key::DownArrow);
    assert!(s.tv_on("Yes, all of it"), "{:?}", s.focused());
    s.press(Key::Return);
    // The other question of the same app, on its first answer again.
    assert_eq!(asked(&s), ("Glacier".to_string(), 1));
    later();
    assert!(s.tv_on("Yes, all of it"), "{:?}", s.focused());
    s.press(Key::DownArrow);
    assert!(s.tv_on("Partly"));
    s.press(Key::Return);
    assert_eq!(asked(&s), ("Lumen".to_string(), 0));
    assert_eq!(kept(&s)[0].1, "tv-remote yes, gamepad partly");
    later();
    // Back at one all said of, a word on its first question leads on to the second: that is
    // the way to change what was said there.
    s.store().invoke_back_ask();
    assert_eq!(asked(&s), ("Glacier".to_string(), 0));
    s.store().invoke_answer_ask(1);
    assert_eq!((asked(&s), s.store().get_ask().chosen), (("Glacier".to_string(), 1), 2));
    later();
    s.store().invoke_answer_ask(2);
    assert_eq!(asked(&s), ("Lumen".to_string(), 0));
    // (Twice: nothing was pressed, so the page hears of the new question only now.)
    later();
    later();
    for next in ["Partly", "No", "Haven't tried", "Skip this app"] {
        s.press(Key::DownArrow);
        assert!(s.tv_on(next), "{next}: {:?}", s.focused());
    }
    s.press(Key::RightArrow);
    assert!(s.tv_on("Back to the app before"));
    s.press(Key::DownArrow);
    assert!(s.tv_on("Sign in to send 1 answer"));
    s.press(Key::RightArrow);
    assert!(s.tv_on("Make a GitHub account"));
    // Nobody types an account's details with a remote who has a phone: its page is there to scan.
    assert!(s.has("github.com/signup") && s.store().get_ask_signup_picture().size().width > 0);
    s.press(Key::LeftArrow);
    s.press(Key::Return);
    assert!(s.store().get_ask_signed_in(), "{:?}", s.focused());
    assert!(!kept(&s)[0].2, "{:?} {}", kept(&s), s.store().get_ask_state());
    assert!(s.tv_on("Sign out"), "{:?}", s.focused());
    // And out again: up past the answers, the two words, and the bar.
    for _ in 0..7 {
        s.press(Key::UpArrow);
    }
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 3, "one Right of it on the bar is Settings");
}

#[test]
fn a_page_says_what_people_say_and_whose_word_it_is() {
    let s = start_with("linux-tv", Shell::Tv, Some(APPS));
    know(&s);
    let said = on_page(&s, GLACIER);
    let titles: Vec<&str> = said.iter().map(|check| check.title.as_str()).collect();
    assert_eq!(titles, ["People say: works with just the remote", "People say: did not work with a game controller"]);
    assert_eq!((said[0].mark, said[0].note.as_str()), (0, "14 of 16 who tried it say so"));
    // About a version before this one: said as that, and no warning of this one.
    assert_eq!((said[1].mark, said[1].note.as_str()), (1, "Older version · 9 of 10 who tried it say so"));
    assert!(said[1].more.contains("That was version 2.6.0."), "{}", said[1].more);
    // On another system it is another thing.
    let mac = start_with("macos-arm64", Shell::Desktop, Some(APPS));
    know(&mac);
    let said: Vec<String> = on_page(&mac, GLACIER).iter().map(|check| check.title.to_string()).collect();
    assert_eq!(said, ["People say: works with a game controller"]);
    // Asked, the person is told how many answered, and what only after their own word.
    mac.app.ask_about(&mac.ui, GLACIER);
    assert_eq!(mac.store().get_ask().people, "10 people have answered this so far.");
    mac.store().invoke_answer_ask(3);
    mac.store().invoke_back_ask();
    assert_eq!(
        mac.store().get_ask().people,
        "People say: works with a game controller · Older version · 9 of 10 who tried it say so"
    );
    mac.store().invoke_set_show_people(false);
    assert!(mac.saved().settings.hide_people && on_page(&mac, GLACIER).is_empty(), "switched off");
}

#[test]
fn an_apps_page_leads_to_its_question() {
    let s = start_with("macos-arm64", Shell::Desktop, Some(APPS));
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    assert_eq!(s.store().get_app_ask(), "", "one that is not here is not asked about");
    s.app.open(&s.ui, GLACIER);
    assert_eq!(s.store().get_app_ask(), "Say if it works with a game controller");
    s.store().invoke_ask_about(GLACIER.into());
    assert_eq!((s.store().get_page(), s.store().get_tips_tab(), asked(&s).0), (5, 1, "Glacier".to_string()));
    assert!(!s.store().get_details_open());
    s.click("Yes, all of it");
    s.app.open(&s.ui, GLACIER);
    assert_eq!(s.store().get_app_ask(), "Change what you said about it");
    // On a TV it is a row of the page's list.
    let tv = start_with("linux-tv", Shell::Tv, Some(APPS));
    tv.app.open(&tv.ui, GLACIER);
    assert_eq!(tv.store().get_app_ask(), "Say if it works with the remote");
}
