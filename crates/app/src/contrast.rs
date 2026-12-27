//! High contrast, where the person asked the system for it.
//!
//! A Linux desktop says so through its portal, in a setting all desktops share
//! (`contrast` of `org.freedesktop.appearance`: 1 is higher contrast, 0 no preference),
//! and says it again when it is changed. Crumpet Market follows while it is open.
//! [Written to the portal's own description, version 2 of
//! `org.freedesktop.portal.Settings`. Not done for Windows, macOS and Android, which have
//! settings of their own for this.]

use crate::{AppWindow, Theme};
use slint::ComponentHandle;
use zbus::zvariant::{OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop"; // (not shown)
const PLACE: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings"; // (not shown)
const APPEARANCE: &str = "org.freedesktop.appearance"; // (not shown)
const CHANGED: &str = "SettingChanged"; // (not shown)
/// The older of the portal's two questions, answered by every version.
const READ: &str = "Read"; // (not shown)
const CONTRAST: &str = "contrast"; // (not shown)

/// Wear high contrast when the desktop has it on, now and whenever that changes.
pub(crate) fn follow(ui: &AppWindow) {
    let ui = ui.as_weak();
    let wear = move |on: bool| {
        // (Nobody to tell once the window is gone for good.)
        let _ = ui.upgrade_in_event_loop(move |ui| ui.global::<Theme>().set_high_contrast(on));
    };
    // On a thread of its own: a portal that is only now started takes its time to answer.
    // A desktop with no portal, or an old one, has said nothing: all stays as it is.
    let _ = std::thread::Builder::new().name("contrast".into()).spawn(move || listen(&wear));
}

fn listen(wear: &dyn Fn(bool)) -> zbus::Result<()> {
    let bus = zbus::blocking::Connection::session()?;
    let settings = zbus::blocking::Proxy::new(&bus, PORTAL, PLACE, SETTINGS)?;
    // Listened for before asking, so that a change in between is not missed.
    let changes = settings.receive_signal(CHANGED)?;
    if let Ok(now) = settings.call::<_, _, OwnedValue>(READ, &(APPEARANCE, CONTRAST)) {
        wear(is_higher(&now));
    }
    for change in changes {
        let body = change.body();
        if let Ok((group, name, value)) = body.deserialize::<(&str, &str, Value)>() {
            if group == APPEARANCE && name == CONTRAST {
                wear(is_higher(&value));
            }
        }
    }
    Ok(())
}

/// Is this the setting's word for higher contrast? (`Read` wraps its answer twice.)
fn is_higher(value: &Value) -> bool {
    match value {
        Value::Value(inner) => is_higher(inner),
        Value::U32(contrast) => *contrast == 1,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_one_is_higher_contrast_however_it_is_wrapped() {
        let wrapped = |value: Value<'static>| Value::Value(Box::new(value));
        assert!(is_higher(&Value::U32(1)) && is_higher(&wrapped(Value::U32(1))));
        assert!(is_higher(&wrapped(wrapped(Value::U32(1)))));
        // (A number this version does not know is no wish for more contrast.)
        for other in [Value::U32(0), Value::U32(2), Value::from("1"), wrapped(Value::U32(0))] {
            assert!(!is_higher(&other), "{other:?}");
        }
    }
}
