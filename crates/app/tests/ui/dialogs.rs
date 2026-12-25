//! The questions and dialogs that lie over a page, from the keyboard, a controller (whose
//! directions are Tab here) and Android's Back.

use super::*;

/// Tab round what is open, once: the names of what the keyboard came to.
fn round(s: &Session, steps: usize) -> Vec<String> {
    let mut reached = Vec::new();
    for _ in 0..steps {
        s.press(Key::Tab);
        reached.extend(s.focused());
    }
    reached
}

/// From wherever the keyboard is, Tab to this one and press it.
fn tab_and_press(s: &Session, label: &str) {
    for _ in 0..60 {
        s.press(Key::Tab);
        if s.focused().as_deref() == Some(label) {
            s.press(Key::Return);
            return;
        }
    }
    panic!("Tab never reaches {label:?}");
}

#[test]
fn a_dialogs_own_controls_and_no_others_are_reached_with_tab() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        // The browser web apps open in.
        s.store().set_browser_picker_open(true);
        let names: Vec<String> = s.store().get_browsers().iter().map(|browser| browser.name.to_string()).collect();
        let reached = round(&s, 2 * (names.len() + 3));
        for name in &names {
            assert!(reached.iter().any(|label| label.starts_with(name.as_str())), "{shell:?}: {name} in {reached:?}");
        }
        let outside: Vec<_> = reached
            .iter()
            .filter(|label| *label != "Close" && !names.iter().any(|name| label.starts_with(name.as_str())))
            .collect();
        assert!(outside.is_empty(), "{shell:?}: nothing behind it: {outside:?}");
        tab_and_press(&s, "Close");
        assert!(!s.store().get_browser_picker_open(), "{shell:?}");
        // What an update printed.
        s.store().set_system_log("Fetching…".into());
        s.store().set_system_log_open(true);
        let reached = round(&s, 12);
        assert!(reached.iter().any(|label| label == "Copy log"), "{shell:?}: {reached:?}");
        tab_and_press(&s, "Close");
        assert!(!s.store().get_system_log_open(), "{shell:?}");
    }
}

#[test]
fn a_pin_is_entered_without_typing_a_digit() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_set_pin();
    for _ in 0..4 {
        tab_and_press(&s, "Digit 7");
    }
    assert_eq!(s.store().get_gate(), 4, "7777 entered once");
    for _ in 0..4 {
        s.press("7");
    }
    assert!(s.store().get_has_pin() && s.store().get_gate() == 0, "and typed, the second time");
}

#[test]
fn a_pin_asked_for_straight_after_another_question_can_be_typed() {
    let s = start("linux-x64-arch", Shell::Desktop);
    // One answered and the next put in the same turn, as an install does.
    s.store().set_gate_title("Install it?".into());
    s.store().set_gate_yes("Yes".into());
    s.store().set_gate_no("No".into());
    s.store().set_gate(1);
    assert!(s.has("Yes"));
    s.store().set_gate(0);
    s.store().invoke_set_pin();
    for key in ["1", "2", "3", "4", "1", "2", "3", "4"] {
        s.press(key);
    }
    assert!(s.store().get_has_pin(), "the digits went to the question");
}

#[test]
fn back_leaves_a_dialog_and_then_the_page() {
    for shell in [Shell::Mobile, Shell::Desktop] {
        let s = start("android-arm64", shell);
        // The page is there, as it is before anything on it can be pressed.
        let page = || {
            s.app.open(&s.ui, "github:tidewave/tidewave");
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
        };
        page();
        type Opens = (&'static str, fn(&Session));
        let open: [Opens; 4] = [
            ("the browsers", |s| s.store().set_browser_picker_open(true)),
            ("the matches", |s| s.store().set_picker_open(true)),
            ("the log", |s| s.store().set_system_log_open(true)),
            ("the PIN", |s| s.store().invoke_set_pin()),
        ];
        let any = |s: &Session| {
            let store = s.store();
            store.get_browser_picker_open()
                || store.get_picker_open()
                || store.get_system_log_open()
                || store.get_gate() != 0
        };
        for (what, open) in open {
            open(&s);
            assert!(any(&s), "{shell:?}: {what}");
            // (Drawn, as it is before a key can come.)
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
            s.press(Key::Back);
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
            assert!(!any(&s), "{shell:?}: Back leaves {what}");
            assert!(s.store().get_details_open(), "{shell:?}: and only that");
            s.press(Key::Escape);
            assert!(!s.store().get_details_open(), "{shell:?}: after {what} the page has the keyboard again");
            page();
        }
    }
}

#[test]
fn enter_in_an_empty_field_forgets_nothing() {
    let seed = r#"{"settings":{"welcomed":true,"github_token":"a-token"}}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
    s.store().set_page(3);
    let folder = s.dirs.config.join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    s.store().invoke_set_sync_folder(folder.to_string_lossy().to_string().into());
    s.store().invoke_save_game_key(0, "a-key".into());
    assert!(s.store().get_has_steamgriddb_key() && s.store().get_sync_folder() != "");
    for (section, field) in [
        (4, "GitHub token"),
        (4, "SteamGridDB key"),
        (8, "Downloads folder path"),
        (8, "Folder kept in sync between your devices"),
    ] {
        s.store().set_settings_section(section);
        let mut on_it = false;
        for _ in 0..200 {
            s.press(Key::Tab);
            on_it = s.focused().as_deref() == Some(field);
            if on_it {
                break;
            }
        }
        assert!(on_it, "Tab reaches {field}");
        s.press(Key::Return);
    }
    assert!(s.store().get_has_token(), "still signed in to GitHub");
    assert!(s.store().get_has_steamgriddb_key());
    assert_ne!(s.store().get_sync_folder(), "");
    // And there is a way to say so where it is meant.
    s.click("Forget SteamGridDB key");
    assert!(!s.store().get_has_steamgriddb_key());
}

#[test]
fn an_apps_page_opens_from_the_library_while_another_app_is_updated() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.4.0"}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-arch", shell, Some(seed));
        s.store().set_page(2);
        s.store().set_updating_id("github:kestrel-sh/kestrel".into());
        s.click("Details of Tidewave");
        assert!(s.store().get_details_open(), "{shell:?}");
    }
}

#[test]
fn managing_the_sources_opens_the_list_of_them() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().set_settings_section(6);
    // (Tall enough for the panel to be in view, wherever Home puts it.)
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 12000.0));
    s.click("Manage sources in Settings");
    assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 1));
}
