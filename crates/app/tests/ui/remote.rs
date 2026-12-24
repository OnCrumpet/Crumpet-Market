//! What OK and Back do on a TV when they come at the wrong moment: twice, held down, or
//! where the person was only just taken to.

use super::*;
use std::time::Duration;

fn tv() -> Session {
    start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#))
}

/// A key held down: pressed once, then again and again, as a keyboard sends it.
fn hold(s: &Session, key: Key) {
    let text: SharedString = key.into();
    s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    for _ in 0..4 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(300));
        s.ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
    }
    s.ui.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// Long enough for the remote to be where it was taken to.
fn settle() {
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(900));
    }
}

#[test]
fn on_a_tv_a_review_for_a_stores_own_page_needs_no_stars() {
    use crumpet_fetch::reviewing::Place;
    let s = tv();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let steam = Place {
        id: "steam".into(),
        name: "Steam".into(),
        from_here: false,
        target: "https://store.steampowered.com/app/1/".into(),
        note: "Opens Steam's page with your words copied, ready to paste.".into(),
        key: "1".into(),
        account: false,
    };
    s.app.offer_review_at(&s.ui, vec![steam]);
    assert!(s.store().get_review_copies() && !s.store().get_review_from_here());
    s.store().invoke_send_review(0, "".into(), "A farm, a town and all the time in the world.".into(), "".into());
    assert_eq!(s.store().get_review_problem(), "", "the stars are chosen on Steam's own page");
    assert_eq!(s.store().get_review_state(), 2);
}

#[test]
fn signing_in_to_github_from_anywhere_shows_the_code_and_a_second_press_keeps_it() {
    for shell in [Shell::Tv, Shell::Desktop, Shell::Mobile] {
        let s = start("linux-tv", shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        // A code is waiting to be entered, asked for before.
        s.store().set_signin_state(2);
        s.store().set_signin_code("ABCD-1234".into());
        s.store().invoke_github_signin();
        assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 4), "{shell:?}");
        assert!(!s.store().get_details_open(), "{shell:?}");
        assert_eq!(s.store().get_signin_code(), "ABCD-1234", "{shell:?}: the same code, not a new one");
    }
    let s = tv();
    s.store().invoke_github_signin();
    settle();
    assert!(
        s.tv_on("Signed in to GitHub") || s.tv_on("Sign in to GitHub for more searches an hour"),
        "the remote is on GitHub's row"
    );
}

#[test]
fn a_tv_sent_to_settings_for_one_thing_has_the_remote_on_it() {
    let s = tv();
    s.store().invoke_connect_steam();
    assert_eq!(s.store().get_page(), 3);
    settle();
    assert!(s.tv_on("Sign in to Steam with a QR code, to see what you own"));
    // Again, from somewhere else and after another setting was looked at.
    s.press(Key::DownArrow);
    s.store().set_page(0);
    s.store().invoke_connect_steam();
    settle();
    assert!(s.tv_on("Sign in to Steam with a QR code, to see what you own"));
}

#[test]
fn a_tvs_device_page_always_opens_on_a_button_that_is_lit() {
    let s = tv();
    s.app.check_system(&s.ui, false);
    // A setting was looked at before.
    s.store().invoke_connect_steam();
    settle();
    s.store().set_page(0);
    s.store().set_page(4);
    settle();
    assert!(s.tv_on("Update system"), "what OK would press is lit");
}

#[test]
fn on_a_tv_the_check_for_updates_stays_under_the_remote() {
    let s = tv();
    s.store().set_page(4);
    s.app.check_system(&s.ui, false);
    settle();
    s.press(Key::RightArrow);
    while !s.tv_on("Check again") {
        s.press(Key::RightArrow);
    }
    // What the check finds puts a button in front of it.
    s.press(Key::Return);
    settle();
    assert!(s.has("Update system") && s.tv_on("Check again"));
}

#[test]
fn on_a_tv_only_the_file_that_is_coming_down_is_stopped_from_its_row() {
    let s = tv();
    let stopped = std::rc::Rc::new(std::cell::Cell::new(0));
    s.store().on_cancel_install({
        let stopped = stopped.clone();
        move || stopped.set(stopped.get() + 1)
    });
    // OK on the row this many down the list, while the file with this number comes down.
    let press_row = |down: usize, coming: i32| {
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().set_install_index(coming);
        s.store().set_install_state(1);
        s.activate("Files and versions");
        for _ in 0..=down {
            s.press(Key::DownArrow);
        }
        settle();
        s.press(Key::Return);
        stopped.take()
    };
    // None of these is the one coming down.
    for down in 0..4 {
        assert_eq!(press_row(down, 99), 0, "row {down}");
    }
    // Its own row stops it, once.
    let own: i32 = (0..6).map(|down| press_row(down, 0)).sum();
    assert_eq!(own, 1);
}

#[test]
fn on_a_tv_holding_ok_down_is_one_press() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,"github_token":"a-token"}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    s.store().invoke_connect_steam();
    settle();
    s.tv_up_to("Signed in to GitHub");
    hold(&s, Key::Return);
    assert!(s.store().get_has_token(), "held down, it asks and does not answer itself");
    s.press(Key::Return);
    assert!(!s.store().get_has_token(), "the second press signs out");
}

#[test]
fn install_pressed_twice_stays_in_the_queue() {
    let s = tv();
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().invoke_install(0);
    assert!(s.store().get_queued());
    s.store().invoke_install(0);
    assert!(s.store().get_queued(), "the second of two quick presses is the same press");
    s.app.hold_download(&s.ui, None);
    assert_eq!(s.saved().shared.library.len(), 1);
}

#[test]
fn a_tvs_rows_for_accounts_and_the_pin_can_be_pressed_themselves() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,"github_token":"a-token"}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    s.store().invoke_connect_steam();
    settle();
    s.tv_up_to("Signed in to GitHub");
    s.activate("Signed in to GitHub");
    assert!(s.store().get_has_token(), "asks first");
    s.activate("Signed in to GitHub");
    assert!(!s.store().get_has_token());
    let pin = "Set a PIN to guard these settings, adult content and new sources";
    s.tv_down_to(pin);
    s.activate(pin);
    assert_eq!(s.store().get_gate(), 3, "a PIN is asked for");
}

#[test]
fn back_from_one_thing_about_an_app_returns_to_the_list_of_them() {
    let s = tv();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert!(s.has("Everything about Tidewave"));
    let before = s.ui.root_element().query_descendants().find_all().len();
    s.press(Key::Return);
    let opened = s.ui.root_element().query_descendants().find_all().len();
    assert_ne!(before, opened, "one of them is open");
    s.press(Key::Escape);
    assert!(s.has("Everything about Tidewave"), "back on the list");
    assert_eq!(s.ui.root_element().query_descendants().find_all().len(), before);
    s.press(Key::Escape);
    assert!(!s.has("Everything about Tidewave") && s.store().get_details_open());
}

#[test]
fn a_password_asked_for_during_an_update_is_seen_over_its_log() {
    let s = tv();
    s.store().set_page(4);
    s.store().set_system_log("Fetching…".into());
    s.store().set_system_log_open(true);
    assert!(s.has("Update log"));
    s.store().set_password_ask(true);
    assert!(!s.has("Update log"), "the question is not hidden behind the log");
    s.store().set_password_ask(false);
    assert!(s.has("Update log"));
}

#[test]
fn a_session_left_by_a_review_can_be_signed_out_of_on_every_layout() {
    for shell in [Shell::Tv, Shell::Desktop, Shell::Mobile] {
        let s = start("linux-tv", shell);
        let session = s.dirs.config.join("steam-session");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::write(session.join("cookies"), "stand-in").unwrap();
        // (Settings look again at what there is.)
        s.store().invoke_gate_cancel();
        s.store().invoke_connect_steam();
        settle();
        assert!(s.store().get_steam_session_left() && !s.store().get_gog_session_left(), "{shell:?}");
        if shell == Shell::Tv {
            s.tv_down_to("Sign out of Steam");
            s.press(Key::Return);
            s.press(Key::Return);
        } else {
            s.click("Sign out of Steam");
            s.click("Confirm signing out of Steam");
        }
        assert!(!s.store().get_steam_session_left(), "{shell:?}");
        assert!(!crumpet_fetch_accounts::window::session_kept(&session), "{shell:?}");
        assert!(!s.has("Sign out of Steam"), "{shell:?}");
    }
}
