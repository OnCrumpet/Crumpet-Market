//! "Make Crumpet better": what is suggested, that its buttons do it, and that "Not now"
//! is kept, in each layout.

use super::*;

/// Games of both stores among the favourites, so that signing in to each would help. The
/// other stores are off, Family mode is on and Crumpet Browser is there, so that nothing
/// else is suggested: a short list to move about in.
const GAMES: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true,"family_mode":true,
    "disabled_sources":["epic","amazon"]},"library":[
    {"id":"github:OnCrumpet/Crumpet-Browser","name":"Crumpet Browser","version":"v99","held":true}],"favourites":[
    {"id":"steam:440","name":"Hat Game"},{"id":"gog:1","name":"Old Game"}]}"#;

/// The same, with an app that a look for updates finds one for.
fn with_an_update() -> String {
    let library = r#""library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v0.1.0"},"#;
    GAMES.replace(r#""library":["#, library)
}

/// The same with no games, and those stores off too.
const PLAIN: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true,"family_mode":true,
    "disabled_sources":["steam","gog","epic","amazon"]},"library":[
    {"id":"github:OnCrumpet/Crumpet-Browser","name":"Crumpet Browser","version":"v99","held":true}]}"#;

/// A device as it is at first, with everything there is to suggest.
const NEW: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

fn ids(s: &Session) -> Vec<String> {
    s.store().get_tips().iter().map(|tip| tip.id.to_string()).collect()
}

/// A second press just after the first is taken for a double press; this one is not.
fn later() {
    std::thread::sleep(std::time::Duration::from_millis(520));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
}

#[test]
fn only_what_would_help_here_is_suggested() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(PLAIN));
    assert_eq!(ids(&s), ["github"], "no games, no controller, nothing to update");
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    assert_eq!(ids(&s), ["steam", "gog", "github"]);
    // A source that is switched off is not one to sign in to, nor is one whose games do
    // not run here, nor one the person is signed in to.
    let off = GAMES.replace(r#"["epic","amazon"]"#, r#"["epic","amazon","steam","github"]"#);
    assert_eq!(ids(&start_with("linux-x64-arch", Shell::Desktop, Some(&off))), ["gog"]);
    assert_eq!(ids(&start_with("android-arm64", Shell::Mobile, Some(GAMES))), ["github"]);
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(PLAIN));
    s.store().invoke_save_token("ghp_made_up".into());
    assert!(ids(&s).is_empty());
    // What is played first, then what changes most; each store there is to sign in to.
    // (Amazon where Nile has a program for the computer this runs on: not on a Mac, nor on ARM.)
    let mut all = vec!["github", "community", "steam", "gog", "epic", "amazon", "family"];
    all.retain(|id| *id != "amazon" || crumpet_fetch_install::nile::release().is_some());
    assert_eq!(ids(&start_with("linux-x64-arch", Shell::Desktop, Some(NEW))), all);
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
    // The second half of a double press lands on the one that took its place. (Pressed at
    // once, the first half too: looking at the screen in between takes a busy computer longer
    // than a double press does.)
    s.store().invoke_put_tip_away("steam".into());
    s.store().invoke_put_tip_away("gog".into());
    s.store().invoke_take_tip("gog".into());
    assert_eq!((ids(&s), s.store().get_page()), (vec!["gog".to_string(), "github".to_string()], 5));
    later();
    s.click("Not now: Sign in to GOG");
    later();
    // The button that has them back came up where the last one was.
    assert!(s.has("Not now: Sign in to GitHub"));
    s.store().invoke_put_tip_away("github".into());
    s.store().invoke_bring_tips_back();
    assert!(ids(&s).is_empty());
    assert!(!s.has("Crumpet Market is set up well for you."), "they were only put away");
    assert_eq!(s.saved().settings.tips_away.len(), 3);
    later();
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
    let seed = r#"{"settings":{"welcomed":true,"family_mode":true,"disabled_sources":["steam","gog","epic","amazon"]},
        "library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v0.1.0"}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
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
    s.tv_tab("Make Crumpet better");
    assert_eq!((store.get_page(), store.get_tips_new()), (5, 0));
    // The second OK of a double press on the bar presses nothing here.
    s.press(Key::Return);
    assert_eq!((store.get_page(), ids(&s).len()), (5, 3));
    later();
    // Right to "Not now".
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(ids(&s), ["gog", "github"]);
    later();
    // Past the last one, those put away.
    for _ in 0..5 {
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    assert_eq!(ids(&s), ["steam", "gog", "github"]);
    s.press(Key::Return);
    assert_eq!(store.get_page(), 5, "nor does one on the way to have them back sign in");
    later();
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
    let nothing = PLAIN.replace(r#"["steam","#, r#"["github","steam","#);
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

#[test]
fn a_tv_never_presses_what_took_the_place_of_what_was_chosen() {
    let s = start_with("linux-tv", Shell::Tv, Some(GAMES));
    s.app.go_to_page(&s.ui, 5);
    // (Once to go there, and once until OK counts there.)
    later();
    later();
    // On GOG's "Not now", when the one above it goes: OK still puts GOG's away.
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.store().invoke_put_tip_away("steam".into());
    later();
    assert_eq!(ids(&s), ["gog", "github"]);
    s.press(Key::Return);
    assert_eq!(ids(&s), ["github"]);
}

#[test]
fn a_tv_double_press_on_the_last_does_not_have_them_all_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(GAMES));
    s.app.go_to_page(&s.ui, 5);
    // (Once to go there, and once until OK counts there.)
    later();
    later();
    for key in [Key::DownArrow, Key::DownArrow, Key::RightArrow, Key::Return] {
        s.press(key);
    }
    // What came under the highlight is the way to have them back.
    assert!(s.tv_on("Show the 1 you put away"));
    s.press(Key::Return);
    assert_eq!(ids(&s), ["steam", "gog"]);
}

#[test]
fn a_new_one_on_a_tv_leaves_the_highlight_on_the_way_to_have_them_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(&with_an_update()));
    s.app.go_to_page(&s.ui, 5);
    s.store().invoke_put_tip_away("steam".into());
    later();
    (0..5).for_each(|_| s.press(Key::DownArrow));
    assert!(s.tv_on("Show the 1 you put away"));
    s.app.check_updates(&s.ui, false);
    later();
    assert_eq!(ids(&s), ["gog", "github", "updates"]);
    assert!(s.tv_on("Show the 1 you put away"));
}

#[test]
fn what_comes_up_while_the_page_is_open_goes_last_and_counts_as_seen() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(&with_an_update()));
    let before = ids(&s);
    assert!(!before.contains(&"updates".to_string()), "the test needs the update to be found later");
    s.app.open_tips(&s.ui);
    s.app.check_updates(&s.ui, false);
    assert_eq!(ids(&s), ["steam", "gog", "github", "updates"]);
    s.store().set_page(0);
    s.app.refresh(&s.ui);
    assert_eq!(ids(&s), ["updates", "steam", "gog", "github"], "the next time in the usual order");
    assert_eq!(s.store().get_tips_new(), 0);
}

#[test]
fn an_app_that_is_never_to_update_by_itself_suggests_nothing() {
    let seed = r#"{"settings":{"welcomed":true,"family_mode":true,"disabled_sources":["steam","gog","epic","amazon"]},"library":[
        {"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v0.1.0","auto_update":false}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
    s.app.check_updates(&s.ui, false);
    assert_eq!(s.store().get_updates_count(), 1, "the test needs an update waiting");
    assert_eq!(ids(&s), ["github"]);
}

#[test]
fn a_sign_in_under_way_is_not_started_again() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    let store = s.store();
    s.app.open_tips(&s.ui);
    store.set_steam_state(1);
    store.set_gog_state(1);
    store.invoke_take_tip("steam".into());
    assert_eq!((store.get_page(), store.get_settings_section()), (3, 4), "it is shown where it is");
    later();
    store.invoke_take_tip("gog".into());
    assert_eq!((store.get_steam_state(), store.get_gog_state()), (1, 1));
    assert!(!store.get_steam_signed_in() && !store.get_gog_signed_in());
}

/// Home has the first few as small banners, in every layout: pressed, each does what the
/// page's button does, and put away it is gone from there too.
#[test]
fn home_has_the_first_few_as_banners() {
    let row = |rows: slint::ModelRc<crumpet_market::Section>| rows.iter().find(|row| row.look == 14);
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    let banners = row(s.store().get_sections()).expect("there are some");
    assert_eq!((banners.title.as_str(), banners.apps.row_count()), ("Make Crumpet better", 3));
    let first = banners.apps.row_data(0).unwrap();
    assert_eq!((first.id.to_string(), first.badge.is_empty()), (format!("tip:{}", ids(&s)[0]), false));
    s.store().invoke_put_tip_away(ids(&s)[0].as_str().into());
    let after = row(s.store().get_sections()).unwrap().apps.row_data(0).unwrap();
    assert_ne!(after.id, first.id);
    later();
    s.store().invoke_open("tip:github".into());
    assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 4), "to where its sign-in is");

    // On a TV the row ends with the way to all of them.
    let tv = start_with("linux-tv", Shell::Tv, Some(NEW));
    let rows = tv.store().get_tv_rows();
    let at = tv.store().get_tv_tips_row();
    let banners = rows.row_data(at as usize).expect("it says which row it is");
    assert_eq!((banners.look, banners.apps.row_count()), (14, 4));
    tv.store().invoke_open(banners.apps.row_data(3).unwrap().id);
    assert_eq!(tv.store().get_page(), 5);
}

/// The cross on one of Home's banners puts that one away, whatever the page of all of them
/// has come to hold since Home was made.
#[test]
fn homes_cross_puts_away_the_one_it_is_on() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(GAMES));
    let mut other: Vec<_> = s.store().get_tips().iter().collect();
    other.rotate_right(1);
    s.store().set_tips(slint::ModelRc::new(slint::VecModel::from(other)));
    s.click("Not now: Sign in to Steam");
    let away: Vec<String> = s.saved().settings.tips_away.iter().map(|put| put.tip.clone()).collect();
    assert_eq!(away, ["steam"]);
}

/// On a TV the suggestion leads into Plugins, with the remote on what people share.
#[test]
fn on_a_tv_the_suggestion_of_community_puts_the_remote_there() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    // (Also when one source was being looked through.)
    s.store().invoke_browse_source("github".into());
    s.app.open_tips(&s.ui);
    s.store().invoke_take_tip("community".into());
    // (The rows are there first, then the remote comes to one of them.)
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    }
    assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (6, ""));
    assert!(s.tv_on("Plugins other people share"), "{:?}", s.focused());
}

/// The most liked of what other people share is recommended by name, once it was read, and
/// nothing is asked of anyone for it.
#[test]
fn plugins_other_people_share_are_recommended_once_read() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(NEW));
    s.app.open_tips(&s.ui);
    assert!(!ids(&s).iter().any(|id| id.starts_with("plugin:")), "nobody was asked");
    later();
    s.store().invoke_take_tip("community".into());
    assert_eq!((s.store().get_page(), s.store().get_plugins_view()), (6, 1));
    s.app.open_tips(&s.ui);
    let shared: Vec<String> = ids(&s).into_iter().filter(|id| id.starts_with("plugin:")).collect();
    assert!(!shared.is_empty() && shared.len() <= 2, "{shared:?}");
    later();
    s.store().invoke_put_tip_away(shared[0].as_str().into());
    assert!(!ids(&s).contains(&shared[0]));
    let off = NEW.replace(r#""welcomed":true"#, r#""welcomed":true,"family_mode":true"#);
    let family = start_with("linux-x64-arch", Shell::Desktop, Some(&off));
    assert!(!ids(&family).iter().any(|id| id == "community" || id == "family"));
}
