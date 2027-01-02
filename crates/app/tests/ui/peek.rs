//! More about the tile a computer's pointer rests on, in a panel beside it.

use super::*;
use crumpet_fetch::taste::{Known, Taste};
use crumpet_market::IN_BANNERS;
use slint::LogicalPosition;
use std::time::Duration;

fn pass(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// The pointer comes to the middle of what has this label.
fn rest_on(s: &Session, label: &str) {
    let found = s.labelled(label);
    let element = found.first().unwrap_or_else(|| panic!("nothing on screen is labelled {label:?}"));
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    s.ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    pass(1);
}

/// A game's page is asked what its tile does not say, once the pointer has rested on it, and
/// not for a tile that is only passed.
#[test]
fn resting_on_a_game_tells_more_of_it() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let store = s.store();
    store.set_category("New on Steam".into());
    pass(1);
    rest_on(&s, "Kiln and Kettle");
    pass(200);
    assert_eq!(store.get_preview_for(), "", "only passed");
    rest_on(&s, "Discover");
    pass(1_000);
    assert_eq!(store.get_preview_for(), "", "and left before its time");

    rest_on(&s, "Kiln and Kettle");
    pass(500);
    assert!(store.get_preview_for().starts_with("steam:"), "{}", store.get_preview_for());
    // (Here the answer comes before the question has been put to its end, and is written over.
    // The second time it is known.)
    rest_on(&s, "Discover");
    pass(1_000);
    rest_on(&s, "Kiln and Kettle");
    pass(500);
    let figures: Vec<String> = store.get_preview_figures().iter().map(|figure| figure.value.to_string()).collect();
    assert!(figures.iter().any(|value| value == "Tarn Studio"), "who made it, from its page: {figures:?}");
    assert!(store.get_peek_shots().row_count() > 0, "and its pictures");
    // Seen beside it, and gone once the pointer is.
    let said = |s: &Session| {
        let panel = ElementHandle::find_by_element_id(&s.ui, "PeekPanel::panel").next();
        panel.is_some_and(|panel| panel.computed_opacity() > 0.0 && panel.size().height > 200.0)
    };
    pass(300);
    assert!(said(&s), "in the panel");
    s.ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(3.0, 3.0) });
    pass(500);
    assert!(!said(&s), "the pointer has left");
}

/// Switched off in Settings, resting the pointer does nothing.
#[test]
fn the_panel_can_be_switched_off() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let store = s.store();
    store.invoke_set_peeks(false);
    assert!(s.saved().settings.no_peeks);
    store.set_category("New on Steam".into());
    pass(1);
    rest_on(&s, "Kiln and Kettle");
    pass(1_000);
    assert_eq!(store.get_preview_for(), "");
    assert_eq!(store.get_peek_shots().row_count(), 0);
}

/// Somebody who likes this kind of thing. Another app wrote that down, and it is read here.
fn likes(s: &Session, kind: &str) {
    Taste::change(&s.dirs.config.join("demo-library.json"), |taste| {
        taste.on = Some(true);
        let (id, name) = ("steam:990001".to_string(), "Tarn Valley".to_string());
        taste.liked.push(Known { id, name, kind: kind.to_string(), at: crumpet_market::state::now_unix() });
    })
    .unwrap();
    s.app.look_at_library(&s.ui);
    s.app.refresh(&s.ui);
}

/// The same, until the one put forward has a trailer.
fn likes_games_with_a_trailer(s: &Session) -> AppCard {
    likes(s, "games");
    for _ in 0..8 {
        s.app.load_pictures(&s.ui);
        let picks = s.store().get_picks();
        let (at, pick) = picks.iter().enumerate().find(|(_, pick)| pick.wanted).expect("something likely wanted");
        if s.store().get_pick_looks().row_data(at).is_some_and(|look| look.trailer) {
            return pick;
        }
        // (Put away with no word of its kind: that would speak against games.)
        Taste::change(&s.dirs.config.join("demo-library.json"), |taste| {
            let (id, name) = (pick.id.to_string(), pick.name.to_string());
            taste.hidden.push(Known { id, name, kind: String::new(), at: crumpet_market::state::now_unix() });
        })
        .unwrap();
        s.app.look_at_library(&s.ui);
        s.app.refresh(&s.ui);
    }
    panic!("no game with a trailer among them");
}

/// A place on the picture of the large banner, which is left of its button. (The app may be
/// shown at the top of the page too, under the same name.)
fn on_banner(s: &Session) -> LogicalPosition {
    let found = s.labelled("Not interested");
    let at = found.first().expect("a large banner").absolute_position();
    LogicalPosition::new(at.x - 120.0, at.y)
}

fn rest_on_banner(s: &Session) {
    s.ui.window().dispatch_event(WindowEvent::PointerMoved { position: on_banner(s) });
    pass(1);
}

fn press_at(s: &Session, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    s.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    pass(20);
    s.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn large(rows: slint::ModelRc<crumpet_market::Section>) -> Vec<crumpet_market::Section> {
    rows.iter().filter(|row| row.look == 4 && row.marked).collect()
}

/// A large banner is only for what the person likely wants, never more than one of them, and
/// "Not interested" on it takes it away and keeps it from being suggested again.
#[test]
fn a_large_banner_is_for_what_is_likely_wanted() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start(preset, shell);
        assert!(large(s.store().get_sections()).is_empty(), "{shell:?}: nothing is known yet");
        likes(&s, if shell == Shell::Mobile { "utilities" } else { "games" });
        let rows = large(s.store().get_sections());
        assert_eq!(rows.len(), 1, "{shell:?}");
        let shown = rows[0].apps.row_data(0).unwrap();
        assert!(shown.wanted && shown.picked_for.starts_with("Because "), "{shell:?}: {}", shown.picked_for);

        s.store().invoke_not_interested(shown.id.clone());
        let gone =
            |rows: Vec<crumpet_market::Section>| rows.iter().all(|row| row.apps.iter().all(|card| card.id != shown.id));
        assert!(gone(large(s.store().get_sections())), "{shell:?}");
        assert!(s.store().get_picks().iter().all(|card| card.id != shown.id), "{shell:?}");
    }
}

/// The remote comes to it with Down, and Right is "Not interested".
#[test]
fn a_tv_has_the_large_banner_too() {
    let s = start("linux-tv", Shell::Tv);
    let wanted_row = || s.store().get_tv_rows().iter().position(|row| row.look == 4);
    assert_eq!((wanted_row(), s.store().get_tv_wanted_row()), (None, -1));
    likes(&s, "games");
    let at = wanted_row().expect("a row of its own");
    assert_eq!(s.store().get_tv_wanted_row(), at as i32);
    let app = s.store().get_tv_rows().row_data(at).unwrap().apps.row_data(0).unwrap();

    pass(1_000);
    // Straight down from the second of the row above it, and it is on "View" all the same.
    s.tv_down_to(&format!("View {}", app.name));
    s.press(Key::UpArrow);
    pass(1_000);
    s.press(Key::RightArrow);
    s.press(Key::DownArrow);
    pass(1_000);
    assert_eq!(s.focused(), Some(format!("View {}", app.name)));
    s.press(Key::Return);
    assert!(s.store().get_details_open() && s.store().get_app().id == app.id, "OK opens its page");
    s.press(Key::Escape);
    pass(1_000);
    s.press(Key::RightArrow);
    assert_eq!(s.focused().as_deref(), Some("Not interested"));
    s.press(Key::Return);
    assert!(!s.store().get_details_open());
    assert!(s.store().get_picks().iter().all(|card| card.id != app.id));
    assert!(s.focused().is_some(), "the remote is on something that is there");
}

/// The trailer in it is asked for while the pointer or the remote is on it, and not at all
/// with Cisco's decoder switched off.
#[test]
fn a_banner_plays_only_while_it_is_come_to() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let id = s.store().get_picks().row_data(0).unwrap().id;
    s.store().invoke_play_banner(id.clone(), true);
    assert_eq!(s.store().get_banner_video(), id);
    s.store().invoke_play_banner("steam:1".into(), false);
    assert_eq!(s.store().get_banner_video(), id, "another one was left");
    s.store().invoke_play_banner(id.clone(), false);
    assert_eq!(s.store().get_banner_video(), "");
    assert!(!s.store().get_video_open());

    s.store().invoke_set_openh264(false);
    s.store().invoke_play_banner(id, true);
    assert_eq!(s.store().get_banner_video(), "");
}

/// The pointer on it has its trailer play, and it stops when the pointer leaves, when its page
/// opens and when the person is not interested: nothing is fetched for a banner that is gone.
#[test]
fn the_pointer_on_a_banner_plays_its_trailer() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.ui.window().set_size(slint::LogicalSize::new(1400.0, 3600.0));
    let pick = likes_games_with_a_trailer(&s);
    pass(500);
    let playing = || s.store().get_banner_video();
    let away = || {
        s.ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(3.0, 3.0) });
        pass(50);
    };

    s.store().invoke_set_reduce_motion(true);
    rest_on_banner(&s);
    pass(50);
    assert_eq!(playing(), "", "nothing moves by itself");
    away();
    s.store().invoke_set_reduce_motion(false);
    rest_on_banner(&s);
    pass(50);
    assert_eq!(playing(), pick.id);
    assert!(!s.store().get_video_open(), "in the banner, not in the player");
    away();
    assert_eq!(playing(), "");

    rest_on_banner(&s);
    pass(50);
    press_at(&s, on_banner(&s));
    pass(50);
    assert!(s.store().get_details_open());
    assert_eq!(playing(), "");
    s.app.close_details(&s.ui);
    away();

    rest_on_banner(&s);
    pass(50);
    assert_eq!(playing(), pick.id);
    let picture = on_banner(&s);
    let button = LogicalPosition::new(picture.x + 140.0, picture.y + 15.0);
    press_at(&s, button);
    pass(50);
    assert!(!s.store().get_details_open(), "the button, not the page behind it");
    assert!(s.store().get_picks().iter().all(|one| one.id != pick.id));
    assert_ne!(playing(), pick.id);
    // Whatever took its place, the second of two quick presses does nothing to that.
    let now: Vec<_> = s.store().get_picks().iter().map(|one| one.id).collect();
    press_at(&s, button);
    press_at(&s, picture);
    pass(50);
    assert!(!s.store().get_details_open());
    assert_eq!(s.store().get_picks().iter().map(|one| one.id).collect::<Vec<_>>(), now);
    // And a moment later a press is a press again.
    pass(1_000);
    press_at(&s, picture);
    pass(50);
    assert!(s.store().get_details_open());
}

/// The keyboard stays on the button when another app takes the place of the one put away: a
/// second Enter, pressed as quickly, does not put that one away as well.
#[test]
fn two_quick_enters_put_one_app_away() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.ui.window().set_size(slint::LogicalSize::new(1400.0, 3600.0));
    likes(&s, "games");
    Taste::change(&s.dirs.config.join("demo-library.json"), |taste| {
        let (id, name) = ("flathub:org.example.Reel".to_string(), "Reel Studio".to_string());
        taste.liked.push(Known { id, name, kind: "utilities".to_string(), at: crumpet_market::state::now_unix() });
    })
    .unwrap();
    s.app.look_at_library(&s.ui);
    s.app.refresh(&s.ui);
    s.app.load_pictures(&s.ui);
    pass(500);
    let wanted = || -> Vec<_> { s.store().get_picks().iter().filter(|one| one.wanted).map(|one| one.id).collect() };
    let before = wanted();
    assert!(before.len() > 1, "two at least: {before:?}");
    for _ in 0..400 {
        if s.focused().as_deref() == Some("Not interested") {
            break;
        }
        s.press(Key::Tab);
    }
    assert_eq!(s.focused().as_deref(), Some("Not interested"));
    let hidden = || Taste::read(&s.dirs.config.join("demo-library.json")).hidden.len();
    s.press(Key::Return);
    pass(50);
    assert_eq!(hidden(), 1);
    assert_eq!(s.focused().as_deref(), Some("Not interested"), "of the one that came");
    s.press(Key::Return);
    pass(50);
    assert_eq!(hidden(), 1, "the second was too quick");
    pass(1_000);
    s.press(Key::Return);
    pass(50);
    assert_eq!(hidden(), 2, "and a moment later it counts again");
}

/// Gone from the page with nothing in its place, or behind another window, its trailer stops
/// as well.
#[test]
fn a_banner_that_is_gone_or_hidden_stops_its_trailer() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.ui.window().set_size(slint::LogicalSize::new(1400.0, 3600.0));
    let pick = likes_games_with_a_trailer(&s);
    pass(500);
    let playing = || s.store().get_banner_video();
    rest_on_banner(&s);
    pass(50);
    assert_eq!(playing(), pick.id);
    assert_eq!(IN_BANNERS.with(|all| all.borrow().len()), 1, "and it really plays");
    s.app.another_window_is_in_front(&s.ui);
    assert_eq!(playing(), "");

    rest_on(&s, "Discover");
    pass(50);
    rest_on_banner(&s);
    pass(50);
    assert_eq!(playing(), pick.id);
    Taste::change(&s.dirs.config.join("demo-library.json"), |taste| taste.on = Some(false)).unwrap();
    s.app.look_at_library(&s.ui);
    s.app.refresh(&s.ui);
    assert!(large(s.store().get_sections()).is_empty());
    assert_eq!(playing(), "");
}

/// On a TV it plays while the remote is on it, and the second of two quick touches on
/// "Not interested" is not for the app that comes next.
#[test]
fn a_tvs_banner_plays_while_the_remote_is_on_it() {
    let s = start("linux-tv", Shell::Tv);
    let pick = likes_games_with_a_trailer(&s);
    pass(1_000);
    let playing = || s.store().get_banner_video();
    assert_eq!(playing(), "");
    s.tv_down_to(&format!("View {}", pick.name));
    pass(1_000);
    assert_eq!(playing(), pick.id);
    assert_eq!(IN_BANNERS.with(|all| all.borrow().len()), 1, "and it really plays");
    s.press(Key::DownArrow);
    pass(1_000);
    assert_eq!(playing(), "");
    s.press(Key::UpArrow);
    pass(1_000);
    assert_eq!(playing(), pick.id);

    s.click("Not interested");
    pass(20);
    assert_ne!(playing(), pick.id);
    let next = s.store().get_picks().iter().find(|pick| pick.wanted).expect("there are others");
    s.click("Not interested");
    pass(1_000);
    assert!(s.store().get_picks().iter().any(|pick| pick.id == next.id));
}

/// A video that is open in the player goes on, whatever banner is come to.
#[test]
fn a_banner_leaves_an_open_player_alone() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().set_video_open(true);
    s.store().invoke_play_banner("steam:4100010".into(), true);
    assert_eq!(s.store().get_banner_video(), "");
    assert!(s.store().get_video_open());
}
