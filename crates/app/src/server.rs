//! Crumpet's server, for the little that needs one: what is only given out to somebody with
//! a key that has to stay secret (see `crumpet_fetch::server`). One switch in Settings
//! covers all of it, and the person can give the address of a server they run themselves.

use crate::i18n::tr;
use crate::{App, AppWindow, Store};
use slint::ComponentHandle;
use std::sync::Arc;

impl App {
    /// The server to ask, unless the person switched it off or there is none. Whatever
    /// needs it is not offered then.
    pub(crate) fn server(&self) -> Option<String> {
        let settings = self.state().settings;
        crumpet_fetch::server::chosen(&settings.own_server).filter(|_| !settings.no_server)
    }

    pub(crate) fn show_server_settings(&self, store: &Store) {
        let settings = self.state().settings;
        store.set_server_possible(crumpet_fetch::server::chosen(&settings.own_server).is_some());
        store.set_server_on(!settings.no_server);
        store.set_server_address(settings.own_server.as_str().into());
        // (Switched off, or Family mode on: what it said goes from the page behind.)
        if self.streams_server().is_none() {
            self.forget_streams(store);
        }
    }

    /// The person's own server, as they typed it; nothing typed forgets it.
    pub(crate) fn save_server(self: &Arc<Self>, ui: &AppWindow, typed: &str) {
        let store = ui.global::<Store>();
        let typed = typed.trim();
        let address = if typed.is_empty() { Some(String::new()) } else { crumpet_fetch::server::address(typed) };
        let Some(address) = address else {
            let said = tr("That is no address that can be used. It starts with https, or is on your own network.");
            return store.set_server_said(said.into());
        };
        let said = if address.is_empty() { String::new() } else { tr("Saved") };
        self.update_state(ui, |state| state.settings.own_server = address);
        self.refresh_settings(ui);
        store.set_server_said(said.into());
    }
}
