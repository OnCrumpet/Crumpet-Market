//! The keyboard on the desk and the phone layout: where it goes, and where it comes back to.

use super::*;
use slint::{ModelRc, VecModel};

/// The names of the controls a whole round of Tab comes to, from where the keyboard is.
fn round(s: &Session, presses: usize) -> Vec<String> {
    (0..presses)
        .map(|_| {
            s.press(Key::Tab);
            s.focused().unwrap_or_else(|| "nothing".into())
        })
        .collect()
}

fn tab_to(s: &Session, label: &str) {
    for _ in 0..200 {
        if s.focused().as_deref() == Some(label) {
            return;
        }
        s.press(Key::Tab);
    }
    panic!("Tab never reaches {label:?}");
}

/// The moment there is between a key and the next, which a person never notices.
fn a_moment() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(5));
}

fn ctrl_k(s: &Session) {
    s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    s.press("k");
    s.ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
}

fn choices() -> ModelRc<crumpet_market::MatchChoice> {
    let one =
        |line: &str| crumpet_market::MatchChoice { name: "Tidewave".into(), line: line.into(), ..Default::default() };
    ModelRc::new(VecModel::from(vec![one("a player"), one("a wave")]))
}

/// "Which of these is it?" swallowed Tab: nothing in it could be chosen by keyboard.
#[test]
fn the_window_of_matches_is_gone_round_with_tab_and_gives_the_keyboard_back() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    tab_to(&s, "Safety");
    s.store().set_match_choices(choices());
    s.store().set_picker_open(true);
    assert!(s.has("None of these"));
    let first = s.focused();
    assert!(first.is_some(), "the keyboard starts on something in the window");
    assert_ne!(first.as_deref(), Some("Safety"));
    let names = round(&s, 12);
    assert!(names.contains(&"None of these".into()) || names.iter().any(|n| n.contains("None")), "{names:?}");
    assert!(names.contains(&first.unwrap()), "Tab comes round again: {names:?}");
    for behind in ["Safety", "Discover", "Library", "nothing"] {
        assert!(!names.contains(&behind.to_string()), "Tab stays in the window: {names:?}");
    }
    s.press(Key::Escape);
    assert!(!s.store().get_picker_open());
    assert_eq!(s.focused().as_deref(), Some("Safety"), "back to what had it before");
}

/// The same of the choice of browser.
#[test]
fn a_browser_is_chosen_with_the_keyboard_alone() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_look_at_browsers();
    s.store().set_browser_picker_open(true);
    let names = round(&s, 14);
    assert!(!names.iter().any(|n| n == "Library" || n == "nothing"), "{names:?}");
    assert!(names.iter().any(|n| n == "Close" || n == "Cancel"), "{names:?}");
    s.press(Key::Escape);
    assert!(!s.store().get_browser_picker_open());
    ctrl_k(&s);
    s.press("a");
    assert_eq!(s.store().get_query(), "a", "Ctrl+K is heard once the window is closed");
}

/// The log of an update: its buttons are reached, and its text goes by with the keys.
#[test]
fn the_update_log_is_read_and_closed_with_the_keyboard() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let log: Vec<String> = (0..400).map(|line| format!("line {line}")).collect();
    s.store().set_system_log(log.join("\n").into());
    s.store().set_system_log_open(true);
    let names = round(&s, 10);
    assert!(names.contains(&"Copy log".into()) && names.contains(&"Close".into()), "{names:?}");
    assert!(!names.iter().any(|n| n == "Library"), "{names:?}");
    tab_to(&s, "Close");
    s.press(Key::Return);
    assert!(!s.store().get_system_log_open());
}

/// A button that goes away once pressed left nothing with the keyboard, and then no
/// key was heard: not Ctrl+K, not an arrow.
#[test]
fn keys_are_heard_after_a_button_has_taken_itself_away() {
    let s = start_with("linux-x64-debian", Shell::Desktop, None);
    tab_to(&s, "Got it");
    s.press(Key::Return);
    assert!(!s.has("Got it"));
    a_moment();
    ctrl_k(&s);
    s.press("a");
    assert_eq!(s.store().get_query(), "a");
}

/// Back from an app's page, the keyboard is on the app it was opened from.
#[test]
fn escape_from_an_apps_page_comes_back_to_its_tile() {
    for (preset, shell) in [("linux-x64-debian", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start(preset, shell);
        tab_to(&s, "View Tidewave");
        s.press(Key::Return);
        assert!(s.store().get_details_open(), "{preset}");
        tab_to(&s, "Safety");
        s.press(Key::Escape);
        assert!(!s.store().get_details_open(), "{preset}");
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("View Tidewave"), "{preset}");
    }
}

/// Page Down shows what lies under the last control; Home goes back to the top.
#[test]
fn page_keys_move_a_page_along() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.ui.window().set_size(slint::LogicalSize::new(1180.0, 560.0));
    let top = |label: &str| s.labelled(label).last().map(|e| e.absolute_position().y);
    s.store().set_page(3);
    s.store().set_settings_section(3);
    let heading = "Licences you accepted";
    let before = top(heading).expect("the heading is on the page");
    s.press(Key::End);
    // (What is under it is longer than the window: its heading leaves at the top.)
    let after = top(heading);
    assert!(
        after.is_none_or(|after| after < before),
        "End brings the foot of the page into view: {before} to {after:?}"
    );
    s.press(Key::Home);
    assert_eq!(top(heading), Some(before));
    s.press(Key::PageDown);
    let after = top(heading);
    assert!(after.is_none_or(|after| after < before), "Page Down moves the page: {before} to {after:?}");
    s.press(Key::PageUp);
    assert_eq!(top(heading), Some(before));
    // And an app's page, from wherever the keyboard is on it.
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let before = top("Safety").unwrap();
    s.press(Key::PageDown);
    assert!(top("Safety").is_none_or(|now| now < before));
}

/// "VLC could not be installed.   Show": the button is a stop for Tab, and the message
/// waits while the keyboard is on it.
#[test]
fn the_button_on_a_message_is_reached_with_tab() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_toast_opens("github:tidewave/tidewave".into());
    s.store().set_toast("Tidewave could not be installed.".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    tab_to(&s, "Show what happened");
    assert!(s.store().get_toast_held());
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_toast(), "");
}

/// The PIN: how many digits are in is said, and its buttons are there for Tab.
#[test]
fn a_pin_is_typed_and_pressed_from_the_keyboard() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    assert_eq!(s.store().get_gate(), 3);
    assert!(s.has("0 of 4 digits"));
    s.press("2");
    s.press("5");
    assert!(s.has("2 of 4 digits"));
    let names = round(&s, 14);
    assert_eq!(names[0], "Digit 1", "Tab begins at the first of them");
    assert!(names.contains(&"Digit 1".into()) && names.contains(&"Cancel the PIN".into()), "{names:?}");
    assert!(!names.iter().any(|n| n == "Library"), "{names:?}");
    tab_to(&s, "Clear");
    s.press(Key::Return);
    assert!(s.has("0 of 4 digits"));
    // Digits typed while the keyboard is on a button count as well.
    for digit in ["2", "5", "8", "0"] {
        s.press(digit);
    }
    assert_eq!(s.store().get_gate(), 4);
    tab_to(&s, "Cancel the PIN");
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 0);
}

/// Shift+Tab from the first control goes to the last, not to the page behind.
#[test]
fn shift_tab_goes_round_a_window_the_other_way() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_match_choices(choices());
    s.store().set_picker_open(true);
    assert!(s.has("None of these"));
    let first = s.focused().expect("something has the keyboard");
    let mut names = Vec::new();
    for _ in 0..8 {
        s.press(Key::Backtab);
        names.push(s.focused().unwrap_or_else(|| "nothing".into()));
    }
    assert!(names.contains(&first) && names[0] != first, "{first}, then {names:?}");
    assert!(!names.iter().any(|n| ["nothing", "Library", "Discover"].contains(&n.as_str())), "{names:?}");
}

/// On a phone the picks are turned by swiping, or by pressing beside their dots.
#[test]
fn a_phones_picks_are_turned_by_a_press() {
    let s = start("android-arm64", Shell::Mobile);
    let shown = || s.labelled("Next pick").len();
    assert_eq!(shown(), 1, "a control to go on with");
    let views = || {
        let mut names: Vec<String> = Vec::new();
        for app in s.store().get_picks().iter() {
            if s.has(&format!("View {}", app.name)) {
                names.push(app.name.to_string());
            }
        }
        names
    };
    let before = views();
    s.click("Next pick");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    let after = views();
    assert_ne!(before, after, "another pick is shown");
    s.click("Previous pick");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    assert_eq!(views(), before);
}

/// Ubuntu Touch's keyboard comes up over the window after a field has asked for it. A field
/// low on the page is then brought above it, and is not typed into unseen.
#[test]
#[cfg(target_os = "linux")]
fn a_field_is_brought_above_the_phones_keyboard() {
    // (Held sideways, or on a tablet, there is room for the desktop's layout.)
    for (shell, wide, tall) in [(Shell::Mobile, 400.0, 760.0), (Shell::Desktop, 1000.0, 500.0)] {
        let s = start("android-arm64", shell);
        s.ui.window().set_size(slint::LogicalSize::new(wide, tall));
        s.click("Settings");
        s.store().set_settings_section(4);
        let label = "GitHub token";
        let bottom = || {
            let field = s.labelled(label).into_iter().next().expect("the field is in view");
            field.absolute_position().y + field.size().height
        };
        let comes = (0..300).any(|_| {
            s.press(Key::Tab);
            s.focused().as_deref() == Some(label)
        });
        assert!(comes, "{shell:?}: Tab comes to the field");
        let wait = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        wait();
        let before = bottom();
        let keyboard = tall - before + 40.0;
        assert!(before > tall / 3.0 && before < tall + 1.0, "{shell:?}: it starts in view, at {before} of {tall}");
        crumpet_market::keyboard_covers(&s.ui, keyboard);
        wait();
        assert!(
            bottom() < tall - keyboard + 1.0,
            "{shell:?}: {} is under the keyboard at {}",
            bottom(),
            tall - keyboard
        );
    }
}

/// So is what is written in an app's own page, which has no tabs below it to rise.
#[test]
#[cfg(target_os = "linux")]
fn an_apps_page_ends_where_the_phones_keyboard_begins() {
    let s = start("android-arm64", Shell::Mobile);
    let lowest = || {
        let all = s.ui.root_element().query_descendants().match_inherits("DetailsBody").find_all();
        all.first().map(|body| body.absolute_position().y + body.size().height).expect("an app's page")
    };
    s.click("Tidewave");
    let whole = lowest();
    crumpet_market::keyboard_covers(&s.ui, 300.0);
    assert_eq!(lowest(), whole - 300.0);
    crumpet_market::keyboard_covers(&s.ui, 0.0);
    assert_eq!(lowest(), whole);
}
