//! Crumpet's server, for the little that needs one: what is only given out to somebody with
//! a key that has to stay secret (see `crumpet_fetch::server`). One switch in Settings
//! covers all of it, and the person can give the address of a server they run themselves.
//! Both are kept where every Crumpet app goes by them.

use crate::i18n::tr;
use crate::{App, AppWindow, Store};
use crumpet_fetch::server::{address, to_ask, Choice};
use slint::ComponentHandle;
use std::sync::Arc;

impl App {
    /// The server to ask, unless the person switched it off or there is none. Whatever
    /// needs it is not offered then.
    pub(crate) fn server(&self) -> Option<String> {
        to_ask(&self.state_path.library)
    }

    pub(crate) fn show_server_settings(&self, store: &Store) {
        let choice = Choice::read(&self.state_path.library);
        store.set_server_possible(choice.address().is_some());
        store.set_server_on(!choice.off);
        store.set_server_address(choice.own.as_str().into());
        // (Switched off, or Family mode on: what it said goes from the page behind.)
        if self.streams_server().is_none() {
            self.forget_streams(store);
        }
        if self.videos_server().is_none() {
            self.forget_videos(store);
        }
    }

    pub(crate) fn switch_server(self: &Arc<Self>, ui: &AppWindow, on: bool) {
        self.change_server(ui, |choice| choice.off = !on);
    }

    /// The person's own server, as they typed it; nothing typed forgets it.
    pub(crate) fn save_server(self: &Arc<Self>, ui: &AppWindow, typed: &str) {
        let typed = typed.trim();
        let own = if typed.is_empty() { Some(String::new()) } else { address(typed) };
        let Some(own) = own else {
            let said = tr("That is no address that can be used. It starts with https, or is on your own network.");
            return ui.global::<Store>().set_server_said(said.into());
        };
        let said = if own.is_empty() { String::new() } else { tr("Saved") };
        if self.change_server(ui, |choice| choice.own = own) {
            ui.global::<Store>().set_server_said(said.into());
        }
    }

    fn change_server(self: &Arc<Self>, ui: &AppWindow, change: impl FnOnce(&mut Choice)) -> bool {
        let changed = Choice::change(&self.state_path.library, change);
        if let Err(e) = &changed {
            self.toast(ui, &format!("Couldn't save your settings: {e}"), true);
        }
        self.refresh_settings(ui);
        self.look_at_copies(&ui.global::<Store>());
        changed.is_ok()
    }
}
