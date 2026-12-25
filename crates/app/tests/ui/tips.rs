//! "Make Crumpet better": what is suggested, that its buttons do it, and that "Not now"
//! is kept, in each layout.

use super::*;

/// Games of both stores among the favourites, so that signing in to each would help.
const GAMES: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true},"favourites":[
    {"id":"steam:440","name":"Hat Game"},{"id":"gog:1","name":"Old Game"}]}"#;

const PLAIN: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

fn ids(s: &Session) -> Vec<String> {
    s.store().get_tips().iter().map(|tip| tip.id.to_string()).collect()
}

/// A second press just after the first is taken for a double press; this one is not.
fn later() {
    std::thread::sleep(std::time::Duration::from_millis(520));
}

#[test]
fn only_what_would_help_here_is_suggested() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(PLAIN));
    assert_eq!(ids(&s), ["github"], "no games, no controller, nothing to update");
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    assert_eq!(ids(&s), ["steam", "gog", "github"]);
    // A source that is switched off is not one to sign in to, nor is one whose games do
    // not run here, nor one the person is signed in to.
    let off = GAMES.replace(r#""welcomed":true"#, r#""welcomed":true,"disabled_sources":["steam","github"]"#);
    assert_eq!(ids(&start_with("linux-x64-arch", Shell::Desktop, Some(&off))), ["gog"]);
    assert_eq!(ids(&start_with("android-arm64", Shell::Mobile, Some(GAMES))), ["github"]);
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(PLAIN));
    s.store().invoke_save_token("ghp_made_up".into());
    assert!(ids(&s).is_empty());
}

#[test]
fn the_number_is_what_is_new_since_the_page_was_open() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    assert_eq!(s.store().get_tips_new(), 3);
    assert!(s.has("Make Crumpet better, 3 new suggestions"));
    s.click("Make Crumpet better, 3 new suggestions");
    assert_eq!((s.store().get_page(), s.store().get_tips_new()), (5, 0));
    // Seen is seen, also after another page and another start.
    s.store().set_page(0);
    s.app.refresh(&s.ui);
    assert_eq!(s.store().get_tips_new(), 0);
    assert_eq!(s.saved().settings.tips_seen, ["steam", "gog", "github"]);
}

#[test]
fn not_now_puts_one_away_and_it_can_be_had_back() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    s.click("Make Crumpet better, 3 new suggestions");
    s.click("Not now: Sign in to Steam");
    assert_eq!(ids(&s), ["gog", "github"]);
    // The second half of a double press lands on the one that took its place.
    s.store().invoke_put_tip_away("gog".into());
    s.store().invoke_take_tip("gog".into());
    assert_eq!((ids(&s), s.store().get_page()), (vec!["gog".to_string(), "github".to_string()], 5));
    later();
    s.click("Not now: Sign in to GOG");
    later();
    s.click("Not now: Sign in to GitHub");
    assert!(ids(&s).is_empty());
    assert!(s.has("Crumpet Market is set up well for you."));
    assert_eq!(s.saved().settings.tips_away.len(), 3);
    s.click("Show the 3 you put away");
    assert_eq!(ids(&s), ["steam", "gog", "github"]);
    assert!(s.saved().settings.tips_away.is_empty());
}

#[test]
fn signing_in_starts_where_its_code_is_shown() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(PLAIN));
    s.click("Make Crumpet better, 1 new suggestion");
    s.click("Sign in: Sign in to GitHub");
    let store = s.store();
    assert_eq!((store.get_page(), store.get_settings_section()), (3, 4));
    // (The made-up GitHub agrees at once.)
    assert!(store.get_has_token() || store.get_signin_state() != 0);
}

#[test]
fn updates_waiting_suggest_updating_by_themselves_behind_the_pin() {
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["github"]},
        "library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v0.1.0"}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(&seed.replace(r#","disabled_sources":["github"]"#, "")));
    s.app.check_updates(&s.ui, false);
    assert_eq!(s.store().get_updates_count(), 1, "the test needs an update waiting");
    assert_eq!(ids(&s), ["updates", "github"]);
    s.app.open_tips(&s.ui);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("1234".into());
    s.store().invoke_gate_pin("1234".into());
    s.click("Switch it on: Update apps automatically");
    assert_eq!(s.store().get_gate(), 2, "asked for the PIN first");
    assert!(!s.saved().settings.auto_update);
    s.store().invoke_gate_pin("1234".into());
    assert!(s.saved().settings.auto_update);
    assert!(!ids(&s).contains(&"updates".to_string()));
}

#[test]
fn a_phone_reaches_it_from_settings_and_back_returns_there() {
    let s = start_with("android-arm64", Shell::Mobile, Some(PLAIN));
    s.store().set_page(3);
    s.click("Make Crumpet better");
    assert_eq!(s.store().get_page(), 5);
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 3);
    s.click("Make Crumpet better");
    s.click("Back");
    assert_eq!(s.store().get_page(), 3);
}

#[test]
fn a_tv_does_it_all_with_the_arrows_ok_and_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(GAMES));
    let store = s.store();
    // Up from the picks to search, to the bar, and along it: Library, Categories, this.
    for key in [Key::UpArrow, Key::UpArrow, Key::RightArrow, Key::RightArrow, Key::RightArrow, Key::Return] {
        s.press(key);
    }
    assert_eq!((store.get_page(), store.get_tips_new()), (5, 0));
    // Right to "Not now".
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(ids(&s), ["gog", "github"]);
    // Past the last one, those put away.
    for _ in 0..5 {
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    assert_eq!(ids(&s), ["steam", "gog", "github"]);
    // Up from the first is the bar, on this page's entry; Down is the page again.
    s.press(Key::UpArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(store.get_page(), 3, "one Right of it is Settings");
    s.press(Key::Escape);
    s.press(Key::Escape);
    assert_eq!(store.get_page(), 0);
}

#[test]
fn a_tv_with_nothing_to_suggest_still_has_the_remote_on_something() {
    let nothing = PLAIN.replace(r#""welcomed":true"#, r#""welcomed":true,"disabled_sources":["github"]"#);
    let s = start_with("linux-tv", Shell::Tv, Some(&nothing));
    s.app.go_to_page(&s.ui, 5);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
    assert_eq!((s.store().get_page(), ids(&s).len()), (5, 0));
    assert!(s.has("Crumpet Market is set up well for you."));
    s.press(Key::Return);
    s.press(Key::DownArrow);
    assert_eq!(s.store().get_page(), 5);
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
}
