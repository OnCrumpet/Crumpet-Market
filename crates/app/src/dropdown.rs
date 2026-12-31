//! Typing in a list that drops down in Settings (`DropdownList` in ui/dropdown.slint):
//! which choice the letters typed so far go to.

use crate::{AppWindow, Dropdown, Store};
use slint::{ComponentHandle, Model};

pub(crate) fn wire(ui: &AppWindow) {
    ui.global::<Dropdown>().on_letter(|key| letter(&key));
    let weak = ui.as_weak();
    ui.global::<Dropdown>().on_named(move |which, typed, from| {
        let Some(ui) = weak.upgrade() else { return -1 };
        let store = ui.global::<Store>();
        let names: Vec<String> = match which {
            1 => store.get_languages().iter().map(|choice| choice.label.to_string()).collect(),
            2 => store.get_browsers().iter().map(|choice| choice.name.to_string()).collect(),
            _ => store.get_countries().iter().map(|choice| choice.label.to_string()).collect(),
        };
        let from = usize::try_from(from).unwrap_or(0);
        named(&names, &typed, from).and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
    });
}

/// Slint has a control character, or one of the private ones, for a key that writes nothing.
fn letter(key: &str) -> bool {
    !key.is_empty() && !key.chars().any(|c| c.is_control() || ('\u{E000}'..='\u{F8FF}').contains(&c))
}

/// The first name that begins with this, from `from` on and round. A name that has two
/// ("日本語 · Japanese", "Schweiz / Suisse") goes by either.
fn named(names: &[String], typed: &str, from: usize) -> Option<usize> {
    let typed = typed.to_lowercase();
    if typed.trim().is_empty() || names.is_empty() {
        return None;
    }
    let begins = |name: &String| {
        // (Without the marks that say which way a name is written.)
        let name = name.to_lowercase().replace(['\u{200E}', '\u{2067}', '\u{2069}'], "");
        name.split(" · ").flat_map(|part| part.split(" / ")).any(|part| part.starts_with(&typed))
    };
    (0..names.len()).map(|step| (from + step) % names.len()).find(|&at| begins(&names[at]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_that_writes_nothing_is_no_letter() {
        use slint::platform::Key;
        for key in [Key::Shift, Key::Backspace, Key::Delete, Key::F5, Key::Tab, Key::Return, Key::Escape, Key::CapsLock]
        {
            assert!(!letter(&slint::SharedString::from(key)), "{key:?}");
        }
        assert!(["a", "Ö", "日", " ", "/"].into_iter().all(letter) && !letter(""));
    }

    #[test]
    fn letters_go_to_the_next_name_that_begins_with_them() {
        let names: Vec<String> =
            ["System (Canada)", "Canada", "Chile", "Schweiz / Suisse", "日本語 · Japanese", "Österreich"]
                .map(String::from)
                .into();
        assert_eq!(named(&names, "c", 0), Some(1));
        assert_eq!(named(&names, "C", 2), Some(2), "the same letter again goes on");
        assert_eq!(named(&names, "c", 3), Some(1), "and round");
        assert_eq!(named(&names, "ch", 1), Some(2));
        assert_eq!(
            (named(&names, "su", 0), named(&names, "jap", 0), named(&names, "日", 0)),
            (Some(3), Some(4), Some(4))
        );
        assert_eq!(named(&names, "ö", 0), Some(5));
        assert_eq!(
            (named(&names, "x", 0), named(&names, "", 0), named(&names, " ", 0), named(&[], "a", 3)),
            (None, None, None, None)
        );
        // Right to left, its label is held left to right by marks of its own.
        assert_eq!(named(&["\u{200E}\u{2067}العربية\u{2069} · Arabic".to_string()], "ال", 0), Some(0));
    }
}
