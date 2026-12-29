//! The settings chosen from a list that drops down: the language, the browser web apps
//! open in, the country for prices. (A TV has forms of its own for them.)

use super::*;
use slint::private_unstable_api::re_exports::AccessibleRole;

/// A setting's field: its section, the number of its list, its name. (The browser is
/// chosen on Linux alone.)
#[cfg(target_os = "linux")]
const FIELDS: [(i32, i32, &str); 3] = [(0, 1, "Language"), (0, 2, "Web apps open in"), (2, 3, "Country for prices")];

/// Long enough for a page or a list that slides to have come to rest.
fn a_moment() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
}

/// Settings, on this section, in a window this high.
fn settings(s: &Session, section: i32, height: f32) {
    let width = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    s.ui.window().set_size(slint::LogicalSize::new(width, height));
    s.store().set_page(3);
    s.store().set_settings_section(section);
    a_moment();
}

fn open(s: &Session) -> i32 {
    s.ui.global::<crumpet_market::Dropdown>().get_which()
}

fn field(s: &Session, name: &str) -> ElementHandle {
    field_in(&s.ui, name)
}

fn field_in(ui: &AppWindow, name: &str) -> ElementHandle {
    let fields = ui.root_element().query_descendants().match_accessible_role(AccessibleRole::Combobox).find_all();
    fields.into_iter().find(|e| e.accessible_label().as_deref() == Some(name)).unwrap_or_else(|| panic!("no {name}"))
}

#[cfg(target_os = "linux")]
fn value(s: &Session, name: &str) -> String {
    field(s, name).accessible_value().unwrap().to_string()
}

#[cfg(target_os = "linux")]
fn rows(s: &Session) -> Vec<ElementHandle> {
    s.ui.root_element().query_descendants().match_accessible_role(AccessibleRole::ListItem).find_all()
}

fn tab_to(s: &Session, name: &str) {
    for _ in 0..80 {
        if s.focused().as_deref() == Some(name) {
            a_moment();
            return;
        }
        s.press(Key::Tab);
    }
    panic!("Tab never reaches {name:?}");
}

/// This row is whole in the part of the list that is in sight, and that in the window.
fn assert_in_sight(s: &Session, name: &str) {
    let list = ElementHandle::find_by_element_id(&s.ui, "DropdownList::shown").next().expect("no list is open");
    let window = (list.absolute_position().y - 0.5, list.absolute_position().y + list.size().height + 0.5);
    let high = s.ui.window().size().to_logical(s.ui.window().scale_factor()).height;
    assert!(window.0 >= 0.0 && window.1 <= high, "the list from {window:?} in {high}");
    let row = rows(s).into_iter().find(|e| e.accessible_label().as_deref() == Some(name));
    let row = row.unwrap_or_else(|| panic!("{name} is not in sight"));
    let (top, bottom) = (row.absolute_position().y, row.absolute_position().y + row.size().height);
    assert!(top >= window.0 && bottom <= window.1, "{name} from {top} to {bottom}, the list {window:?}");
}

#[test]
#[cfg(target_os = "linux")]
fn a_setting_with_many_choices_drops_down_a_list_of_them() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        for (section, which, name) in FIELDS {
            settings(&s, section, 3000.0);
            assert_eq!(rows(&s).len(), 0, "{shell:?}: only what is chosen is on the page");
            s.click(name);
            a_moment();
            assert_eq!(open(&s), which, "{shell:?}: {name}");
            assert!(rows(&s).len() >= 5, "{shell:?}: {name} has {} in sight", rows(&s).len());
            // A press beside it puts it away, and changes nothing.
            let before = value(&s, name);
            let position = slint::LogicalPosition::new(4.0, 2900.0);
            s.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
            s.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
            a_moment();
            assert_eq!((open(&s), value(&s, name)), (0, before), "{shell:?}: {name}");
        }

        settings(&s, 2, 3000.0);
        s.click("Country for prices");
        a_moment();
        s.click("Canada");
        a_moment();
        assert_eq!((open(&s), s.saved().settings.country.as_str()), (0, "CA"), "{shell:?}");
        assert_eq!(value(&s, "Country for prices"), "Canada");

        settings(&s, 0, 3000.0);
        s.click("Web apps open in");
        a_moment();
        let brave = rows(&s).into_iter().find(|e| e.accessible_label().unwrap().starts_with("Brave")).unwrap();
        assert_eq!(brave.accessible_label().unwrap(), "Brave, Not installed", "{shell:?}");
        brave.mock_single_click(PointerEventButton::Left);
        a_moment();
        assert_eq!(s.saved().settings.web_browser, "brave", "{shell:?}");
        assert!(s.store().get_details_open(), "{shell:?}: one that is not here opens its page, to be installed");
        s.press(Key::Escape);
        a_moment();
        assert!(!s.store().get_details_open(), "{shell:?}: and Escape comes back from it");
        assert!(value(&s, "Web apps open in").starts_with("Brave"), "{shell:?}");

        s.click("Language");
        a_moment();
        s.click("Deutsch");
        a_moment();
        assert_eq!((open(&s), s.saved().settings.language.as_str()), (0, "de"), "{shell:?}");
        // (Findable by who cannot read German, as before.)
        let combos = s.ui.root_element().query_descendants().match_accessible_role(AccessibleRole::Combobox).find_all();
        let language = combos.iter().find(|e| e.accessible_label().unwrap().contains("Language")).unwrap();
        assert_eq!(language.accessible_value().unwrap(), "Deutsch");
        let browser = s.store().get_browsers().row_data(0).unwrap().name;
        assert_ne!(browser, "Your system's browser", "{shell:?}: the choices are in the new language too");
        s.store().invoke_set_language("en".into());
    }
}

#[test]
fn a_list_that_dropped_down_is_worked_with_the_keyboard_alone() {
    for (shell, height) in [(Shell::Desktop, 700.0), (Shell::Desktop, 500.0), (Shell::Mobile, 640.0)] {
        let s = start("linux-x64-arch", shell);
        s.store().invoke_set_country("FR".into());
        settings(&s, 2, height);
        tab_to(&s, "Country for prices");
        s.press(Key::Return);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("France"), "{shell:?}: it starts on the chosen one");
        assert_in_sight(&s, "France");
        s.press(Key::DownArrow);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("Deutschland"));
        s.press(Key::UpArrow);
        s.press(Key::UpArrow);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("Ireland"));
        s.press(Key::End);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("New Zealand"));
        assert_in_sight(&s, "New Zealand");
        s.press(Key::Home);
        a_moment();
        assert!(s.focused().unwrap().starts_with("System"), "{:?}", s.focused());
        // The beginning of a name; the same letter again, the next one with it.
        for there in ["Nederland", "Norge", "New Zealand"] {
            s.press("n");
            a_moment();
            assert_eq!(s.focused().as_deref(), Some(there), "{shell:?}");
        }
        // A name typed as people type: slowly, all at once, with a capital, with a space.
        for (name, pause) in
            [("Portugal", 400), ("Portugal", 0), ("united s", 300), ("United K", 0), ("South Africa", 0)]
        {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
            s.press(Key::Home);
            a_moment();
            for letter in name.chars() {
                if letter.is_uppercase() {
                    s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
                }
                s.press(letter);
                if letter.is_uppercase() {
                    s.ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
                }
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(pause));
            }
            a_moment();
            let there = match name {
                "united s" => "United States",
                "United K" => "United Kingdom",
                whole => whole,
            };
            assert_eq!((open(&s), s.focused().as_deref()), (3, Some(there)), "{shell:?}: {name} typed");
            assert_in_sight(&s, there);
        }
        // Turned out of sight by the wheel, a key that does nothing leaves it where it was.
        let list = ElementHandle::find_by_element_id(&s.ui, "DropdownList::shown").next().unwrap();
        let position =
            slint::LogicalPosition::new(list.absolute_position().x + 50.0, list.absolute_position().y + 50.0);
        s.ui.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: 2000.0 });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        s.press(Key::F5);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("South Africa"), "{shell:?}");
        assert_in_sight(&s, "South Africa");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));

        // An arrow ends the typing: a space after it chooses.
        s.press("f");
        s.press(Key::UpArrow);
        s.press(" ");
        a_moment();
        assert_eq!((open(&s), s.saved().settings.country.as_str()), (0, "IE"), "{shell:?}");
        s.store().invoke_set_country("FR".into());
        s.press(Key::Return);
        a_moment();
        assert_eq!(s.focused().as_deref(), Some("France"), "{shell:?}");

        // Escape: nothing chosen, and the keyboard is on the field again.
        s.press(Key::Escape);
        a_moment();
        assert_eq!((open(&s), s.saved().settings.country.as_str()), (0, "FR"), "{shell:?}");
        assert_eq!(s.focused().as_deref(), Some("Country for prices"), "{shell:?}");

        // Return held down opens it and chooses nothing.
        let text: SharedString = Key::Return.into();
        s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        a_moment();
        s.press(Key::DownArrow);
        for _ in 0..3 {
            s.ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
        }
        s.ui.window().dispatch_event(WindowEvent::KeyReleased { text });
        a_moment();
        assert_eq!((open(&s), s.saved().settings.country.as_str()), (3, "FR"), "{shell:?}");
        s.press(Key::Return);
        a_moment();
        assert_eq!((open(&s), s.saved().settings.country.as_str()), (0, "DE"), "{shell:?}");
        assert_eq!(s.focused().as_deref(), Some("Country for prices"), "{shell:?}");
    }
}

/// Tab stays in the open list, and the wheel does not take the page from under it.
#[test]
fn an_open_list_keeps_the_keyboard_and_the_wheel_to_itself() {
    let s = start("linux-x64-arch", Shell::Desktop);
    settings(&s, 2, 700.0);
    tab_to(&s, "Country for prices");
    let was = field(&s, "Country for prices").absolute_position().y;
    s.press(Key::Return);
    a_moment();
    for _ in 0..60 {
        s.press(Key::Tab);
        a_moment();
        let on = s.focused().expect("the keyboard is somewhere");
        assert!(
            s.store().get_countries().iter().any(|country| country.label == on.as_str()),
            "{on} is not in the list"
        );
    }
    for x in [40.0, 1200.0] {
        let position = slint::LogicalPosition::new(x, 300.0);
        s.ui.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: 200.0 });
        a_moment();
    }
    assert_eq!(field(&s, "Country for prices").absolute_position().y, was);
    // A window that changes its size, or another page, puts it away: its field moved.
    s.ui.window().set_size(slint::LogicalSize::new(1000.0, 3000.0));
    a_moment();
    assert_eq!(open(&s), 0, "another size");
    s.click("Country for prices");
    a_moment();
    assert_eq!(open(&s), 3);
    s.store().set_page(0);
    a_moment();
    assert_eq!((open(&s), s.store().get_windows()), (0, 0), "another page");
}

/// With an age chosen another country takes the PIN, which the list leaves the keyboard to.
#[test]
fn a_choice_that_needs_the_pin_asks_for_it() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_set_country("CA".into());
    s.store().invoke_set_family_mode(true);
    s.store().invoke_set_family_age(12);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    settings(&s, 2, 3000.0);
    tab_to(&s, "Country for prices");
    s.press(Key::Return);
    a_moment();
    // (Down from Canada, twice.)
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    a_moment();
    assert_eq!(s.focused().as_deref(), Some("Brasil"));
    s.press(Key::Return);
    a_moment();
    assert_eq!((open(&s), s.store().get_gate(), s.saved().settings.country.as_str()), (0, 2, "CA"));
    for digit in ["2", "5", "8", "0"] {
        s.press(digit);
    }
    a_moment();
    assert_eq!((s.store().get_gate(), s.saved().settings.country.as_str()), (0, "BR"));
    assert_eq!(s.focused().as_deref(), Some("Country for prices"), "the keyboard is back where the list was opened");
}

// The one below starts as the program does, not in a layout the test holds it to.

fn press(ui: &AppWindow, key: Key) {
    let text: SharedString = key.into();
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// The keyboard is on this setting's field: what has it lies in the field, and can be seen.
fn on_field(ui: &AppWindow, name: &str) -> bool {
    use slint::private_unstable_api::re_exports::WindowInner;
    let Some(item) = WindowInner::from_pub(ui.window()).focus_item.borrow().upgrade() else { return false };
    let shape = item.geometry();
    let at = item.map_to_window(shape.origin + shape.size / 2.0);
    let (from, size) = (field_in(ui, name).absolute_position(), field_in(ui, name).size());
    item.is_visible() && (from.x..from.x + size.width).contains(&at.x) && (from.y..from.y + size.height).contains(&at.y)
}

/// Tab to this field, open its list, and put it away: the keyboard is on the field again.
fn opens_and_comes_back(ui: &AppWindow, name: &str) {
    let mut tabs = 0;
    while !on_field(ui, name) {
        press(ui, Key::Tab);
        tabs += 1;
        assert!(tabs < 100, "Tab never reaches {name}");
    }
    let which = || ui.global::<crumpet_market::Dropdown>().get_which();
    press(ui, Key::Return);
    a_moment();
    assert_ne!(which(), 0, "{name} is open");
    press(ui, Key::Escape);
    a_moment();
    assert_eq!(which(), 0);
    assert!(on_field(ui, name), "the keyboard is back on {name}");
}

/// A window made so narrow that the phone's layout takes over puts an open list away with
/// the field it was opened from. The next one is opened from its own.
#[test]
fn a_list_put_away_by_another_layout_does_not_keep_the_next_ones_place() {
    let (ui, _app, _file) = start_unforced("linux-x64-arch", r#"{"settings":{"welcomed":true}}"#, false);
    ui.global::<Store>().set_page(3);
    ui.global::<Store>().set_settings_section(0);
    ui.window().set_size(slint::LogicalSize::new(1000.0, 3000.0));
    a_moment();
    field_in(&ui, "Language").invoke_accessible_default_action();
    a_moment();
    assert_eq!((ui.get_effective(), ui.global::<Store>().get_windows()), (Shell::Desktop, 1));
    ui.window().set_size(slint::LogicalSize::new(600.0, 3000.0));
    // (A key has the page built anew before anything else is told of the new size, as
    // drawing it does in a real window.)
    press(&ui, Key::Shift);
    a_moment();
    assert_eq!((ui.get_effective(), ui.global::<Store>().get_windows()), (Shell::Mobile, 0));
    opens_and_comes_back(&ui, "Language");
}
