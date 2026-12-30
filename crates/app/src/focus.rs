//! Where the keyboard goes when what it was on is gone.
//!
//! Slint hands a key to the control that has the keyboard and to what that control lies
//! in, and to nobody where no control has it. So once the control goes (a button that
//! takes itself away, a window that is closed, a tile behind an app's page), Escape,
//! Ctrl+K and the arrows were dead until Tab was pressed, and Tab began at the top of the
//! window again. Here is remembered what had the keyboard, and it is given back.
//!
//! The layouts and the windows over them ask (`ui/desktop.slint`, `ui/mobile.slint`,
//! `ui/overlays.slint`); a TV has a highlight of its own and asks nothing.
//! [Slint has no public way to ask which control has the keyboard. What is used here is
//! what its generated code uses, and may change with the version `Cargo.toml` names.]

use crate::{AppWindow, Store};
use slint::private_unstable_api::re_exports::{ensure_item_tree_instantiated, FocusReason, ItemWeak, WindowInner};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

/// How far past a control that went Tab looks for one that is still there: more than any
/// card or row holds.
const PAST: usize = 200;

#[derive(Default)]
struct Place {
    /// What had the keyboard at the last key.
    last: ItemWeak,
    /// What came after it when that key was one that presses.
    after: Vec<ItemWeak>,
    /// That key was one that presses, and what had the keyboard was in view.
    pressed_in_view: bool,
    /// What an app's page was opened from.
    page: ItemWeak,
    /// What each window that is open was opened from.
    windows: Vec<ItemWeak>,
}

fn now(ui: &AppWindow) -> ItemWeak {
    WindowInner::from_pub(ui.window()).focus_item.borrow().clone()
}

/// Give the keyboard to it. False where it is gone, or not in view.
fn give(ui: &AppWindow, item: &ItemWeak) -> bool {
    let Some(item) = item.upgrade().filter(|item| item.is_visible()) else { return false };
    WindowInner::from_pub(ui.window()).set_focus_item(&item, true, FocusReason::Programmatic);
    true
}

pub(crate) fn wire(ui: &AppWindow) {
    // (Borrowed only while something is read or noted: giving the keyboard to a control
    // runs code of its own, which may ask here again.)
    let place: Rc<RefCell<Place>> = Rc::default();
    let store = ui.global::<Store>();
    store.on_note_focus({
        let (weak, place) = (ui.as_weak(), place.clone());
        move |presses| {
            let Some(ui) = weak.upgrade() else { return };
            let last = now(&ui);
            if presses {
                let mut after = Vec::new();
                let mut item = last.upgrade();
                for _ in 0..PAST {
                    let Some(next) = item.map(|item| item.next_focus_item()) else { break };
                    after.push(next.downgrade());
                    item = Some(next);
                }
                place.borrow_mut().after = after;
            }
            let mut place = place.borrow_mut();
            place.pressed_in_view = presses && last.upgrade().is_some_and(|item| item.is_visible());
            place.last = last;
        }
    });
    store.on_focus_lost({
        let (weak, place) = (ui.as_weak(), place.clone());
        move || {
            let Some(ui) = weak.upgrade() else { return false };
            // What is no longer to be shown goes only when the window is next drawn;
            // it goes now, so that the answer is about what is left.
            ensure_item_tree_instantiated(&WindowInner::from_pub(ui.window()).component());
            // (Hidden, it hears nothing either. One a page has only scrolled away does:
            // so what counts is one that was in view when it was pressed, and is not now.)
            let pressed_in_view = place.borrow().pressed_in_view;
            now(&ui).upgrade().is_none_or(|item| pressed_in_view && !item.is_visible())
        }
    });
    store.on_note_opener({
        let (weak, place) = (ui.as_weak(), place.clone());
        move |window| {
            let Some(ui) = weak.upgrade() else { return };
            let mut place = place.borrow_mut();
            let from = match now(&ui) {
                item if item.upgrade().is_some() => item,
                _ => place.last.clone(),
            };
            match window {
                // (One that took the place of another in the same step, as the PIN does of
                // the list a country was chosen from, was opened from where that one was: if
                // that is still there. It is not where the layout changed under the window; the new
                // layout's `PageKeys` counts that one too, and this is for when it could not.)
                true => {
                    let others = usize::try_from(ui.global::<Store>().get_windows() - 1).unwrap_or(0);
                    let first = others.min(place.windows.len());
                    let replaced = place.windows.drain(first..).next();
                    let still = replaced.filter(|item| item.upgrade().is_some_and(|item| item.is_visible()));
                    place.windows.push(still.unwrap_or(from));
                }
                false => place.page = from,
            }
        }
    });
    store.on_focus_opener({
        let (weak, place) = (ui.as_weak(), place.clone());
        move |windows| {
            let Some(ui) = weak.upgrade() else { return false };
            let to = match usize::try_from(windows).unwrap_or(0) {
                0 => std::mem::take(&mut place.borrow_mut().page),
                closed => {
                    let mut place = place.borrow_mut();
                    let first = place.windows.len().saturating_sub(closed);
                    let to = place.windows.drain(first..).next();
                    to.unwrap_or_default()
                }
            };
            give(&ui, &to)
        }
    });
    store.on_focus_past({
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return false };
            let next = place.borrow().after.iter().find_map(|item| item.upgrade().filter(|item| item.is_visible()));
            let Some(next) = next else { return false };
            let before = now(&ui);
            WindowInner::from_pub(ui.window()).set_focus_item(&next, true, FocusReason::TabNavigation);
            now(&ui) != before
        }
    });
}
