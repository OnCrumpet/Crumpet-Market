//! Installing Crumpet OS beside the system in use: its page, and the window that leads
//! through it, in every layout. What the made-up installer does changes nothing.

use super::*;
use crumpet_market::{NewSystemButton, NewSystemChoice};

const PAGE: &str = "recipe:crumpet-os";
const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];
const DEVICE: &str = "linux-x64-debian";

fn on_its_page(shell: Shell) -> Session {
    let s = start(DEVICE, shell);
    s.app.open(&s.ui, PAGE);
    assert_eq!(s.store().get_app().name, "Crumpet OS", "{shell:?}: {}", s.store().get_details_error());
    s
}

/// Its page, with its file here and the window open.
fn fetched(shell: Shell) -> Session {
    let s = on_its_page(shell);
    s.store().invoke_install(0);
    for _ in 0..3 {
        if s.store().get_gate() != 0 {
            s.store().invoke_gate_answer(true);
        }
    }
    assert!(s.store().get_new_system_open(), "{shell:?}: {}", s.store().get_toast());
    s
}

fn choices(s: &Session) -> Vec<NewSystemChoice> {
    s.store().get_new_system_choices().iter().collect()
}

fn buttons(s: &Session) -> Vec<NewSystemButton> {
    s.store().get_new_system_buttons().iter().collect()
}

/// Presses the button that says this.
fn press(s: &Session, text: &str) {
    let at = buttons(s).iter().position(|button| button.text == text);
    let at = at.unwrap_or_else(|| panic!("no {text} in {:?}", buttons(s)));
    s.store().invoke_press_new_system((choices(s).len() + at) as i32);
}

fn title(s: &Session) -> String {
    s.store().get_new_system_title().to_string()
}

/// Until the made-up installer is done.
fn wait_for_the_end(s: &Session) {
    for _ in 0..500 {
        if buttons(s).iter().any(|button| button.text == "Restart now") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    }
    panic!("it never ended: {} {}", title(s), s.store().get_new_system_text());
}

#[test]
fn crumpet_os_goes_beside_the_system_in_use_after_two_yeses() {
    for shell in SHELLS {
        let s = fetched(shell);
        assert_eq!(title(&s), "Crumpet OS is downloaded", "{shell:?}");
        assert!(s.store().get_new_system_text().contains("your system asks for your password"), "{shell:?}");
        press(&s, "Continue");
        // What can be done with this computer's disks, and how much room it gets.
        assert_eq!(title(&s), "Where Crumpet OS goes", "{shell:?}: {}", s.store().get_new_system_text());
        let all = choices(&s);
        assert_eq!(all.iter().map(|choice| choice.kind).collect::<Vec<_>>(), [0, 1, 2], "{shell:?}");
        assert_eq!(all[0].title, "Beside Fedora Linux 45 (KDE Plasma)");
        assert!(all[0].on, "{shell:?}: the only way is chosen");
        s.store().invoke_size_new_system(0, 9999);
        assert_eq!(choices(&s)[1].amount, 288, "{shell:?}: no more than there is");
        s.store().invoke_size_new_system(0, 100);
        assert_eq!(choices(&s)[1].title, "100 GB for Crumpet OS", "{shell:?}");
        // A passphrase nobody could type at the start is refused, with the reason under it.
        s.store().invoke_type_new_system("schlüssel".into());
        press(&s, "Continue");
        assert_eq!(title(&s), "Where Crumpet OS goes", "{shell:?}");
        assert!(choices(&s)[2].wrong, "{shell:?}");
        s.store().invoke_type_new_system("lantern kestrel".into());
        press(&s, "Continue");
        // Asked once more, with "Not now" first.
        assert_eq!(title(&s), "Install Crumpet OS now?", "{shell:?}");
        assert!(s.store().get_new_system_text().contains("gets 100 GB smaller and keeps its files"), "{shell:?}");
        assert_eq!(buttons(&s)[0].text, "Not now", "{shell:?}");
        assert_eq!(s.store().get_new_system_at(), 0, "{shell:?}: the remote begins there");
        press(&s, "Install");
        wait_for_the_end(&s);
        assert_eq!(title(&s), "Crumpet OS starts at the next restart.", "{shell:?}");
        // Closed and opened again, it still says so.
        press(&s, "Restart later");
        assert!(!s.store().get_new_system_open(), "{shell:?}");
        assert_eq!(s.store().get_new_system_state(), 3, "{shell:?}");
        s.store().invoke_open_new_system();
        assert_eq!(title(&s), "Crumpet OS starts at the next restart.", "{shell:?}");
    }
}

#[test]
fn nothing_has_begun_where_the_window_is_closed_before_the_last_yes() {
    for steps in [&[][..], &["Continue"], &["Continue", "Continue"]] {
        let s = fetched(Shell::Desktop);
        steps.iter().for_each(|step| press(&s, step));
        s.store().invoke_close_new_system();
        assert!(!s.store().get_new_system_open());
        assert_eq!(s.store().get_new_system_state(), 1, "{steps:?}: {}", s.store().get_new_system_note());
        // From the beginning again, without fetching it once more.
        s.store().invoke_install(0);
        assert_eq!(title(&s), "Crumpet OS is downloaded", "{steps:?}");
    }
}

/// With a remote alone: up, down, left, right, OK and Back.
#[test]
fn a_remote_gets_through_all_of_it() {
    let s = fetched(Shell::Tv);
    let key = |key: i32| s.store().invoke_key_new_system(key, "".into());
    let typed = |text: &str| s.store().invoke_key_new_system(6, text.into());
    let at = || s.store().get_new_system_at();
    key(4);
    assert_eq!((title(&s).as_str(), at()), ("Where Crumpet OS goes", 3), "on Continue");
    key(3);
    assert_eq!(at(), 4, "beside it");
    key(3);
    assert_eq!(at(), 4, "and no further");
    key(0);
    assert_eq!(at(), 2, "the passphrase");
    typed("o");
    typed("k");
    typed("");
    assert_eq!(choices(&s)[2].typed, "o");
    key(0);
    let before = choices(&s)[1].amount;
    key(2);
    assert!(choices(&s)[1].amount < before, "Left is less room");
    typed("x");
    assert_eq!(choices(&s)[2].typed, "o", "typed only where it goes");
    (0..3).for_each(|_| key(1));
    assert_eq!(at(), 3);
    key(4);
    assert_eq!((title(&s).as_str(), at()), ("Where Crumpet OS goes", 2), "too short: back at it");
    typed("");
    key(1);
    key(4);
    assert_eq!((title(&s).as_str(), at()), ("Install Crumpet OS now?", 0));
    key(5);
    assert!(!s.store().get_new_system_open(), "Back closes it");
}

/// The passphrase is gone with the window.
#[test]
fn a_passphrase_is_not_kept() {
    let s = fetched(Shell::Desktop);
    press(&s, "Continue");
    s.store().invoke_type_new_system("lantern kestrel".into());
    s.store().invoke_close_new_system();
    s.store().invoke_open_new_system();
    press(&s, "Continue");
    assert_eq!(choices(&s)[2].typed, "");
}

#[test]
fn another_page_says_nothing_of_it() {
    let s = fetched(Shell::Desktop);
    s.store().invoke_close_new_system();
    assert_eq!(s.store().get_new_system_state(), 1);
    s.app.open(&s.ui, "recipe:lantern-os");
    assert_eq!(s.store().get_new_system_state(), 0);
}
