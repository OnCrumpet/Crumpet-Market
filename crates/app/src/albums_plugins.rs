//! The plugins of music: a switch for each service an artist or album can be opened at.
//! What is switched on is kept by Crumpet Fetch, for every Crumpet app, where the streaming
//! services' switches are. (The person's own servers are the same plugins as for movies: see
//! `watch_plugins.rs`.)
//!
//! None of these services is asked anything. They have no picture here, as the streaming
//! services have none without the person's key: only their letters.

use crate::cards::tint_for;
use crate::text::{initials, l};
use crate::{App, AppWindow, PluginGroup, PluginRow, Store};
use crumpet_fetch::music::services::{Service, ALL, PLUGIN};
use crumpet_fetch::watch::front::Choices;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::Arc;

/// `PluginRow.kind`.
const KIND_MUSIC: i32 = 9;

/// Whether this is one of these plugins.
pub(crate) fn is_one(id: &str) -> bool {
    id.starts_with(PLUGIN)
}

/// The website of one of them.
pub(crate) fn page(id: &str) -> &'static str {
    Service::of_plugin(id).map_or("", |service| service.front)
}

impl App {
    /// Their group on "Yours".
    pub(crate) fn music_group(&self) -> PluginGroup {
        let choices = Choices::open(&self.watch_files().choices).unwrap_or_default();
        let row = |service: &Service| PluginRow {
            on: choices.has(&service.plugin()),
            id: service.plugin().into(),
            name: service.name.into(),
            about: l("Opens artists and albums there"),
            letters: initials(service.name).into(),
            tint: tint_for(service.name),
            kind: KIND_MUSIC,
            ..Default::default()
        };
        let rows: Vec<PluginRow> = ALL.iter().map(row).collect();
        PluginGroup { title: l("Music"), accounts: false, rows: ModelRc::new(VecModel::from(rows)) }
    }

    /// Switch a service on or off.
    pub(crate) fn switch_music_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        if let Err(e) = Choices::switch(&self.watch_files().choices, id, on) {
            self.toast(ui, &e.told("").summary, true);
        }
        self.show_plugins(&ui.global::<Store>());
        self.albums_changed(ui);
    }
}
