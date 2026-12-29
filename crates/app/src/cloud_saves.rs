//! Saved games in GOG's cloud, for GOG games set up to run through Proton.
//!
//! Finding the game's folders, asking GOG, and what is moved and when are Crumpet
//! Fetch's (`crumpet_fetch_install::gog_play`). Here: saying how things stand on the
//! game's page, and passing on which side the person keeps.
//!
//! [Tried for real on 2026-12-06 with a real account, for Tyrian 2000: looked at,
//! one file sent, removed here, brought back the same.]

use crate::i18n::trn;
use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_install::gog_play::saves::{game_through_proton, Saves};
use crumpet_fetch_install::gog_saves::Keep;
use crumpet_fetch_install::install;
use slint::{ComponentHandle, SharedString};
use std::sync::Arc;

/// How a game's saves stand, in the person's language, and whether the two sides
/// differ (the person then chooses which to keep).
fn words(saves: Saves) -> (String, bool) {
    let said = match saves {
        Saves::Differ => {
            l("Your saves changed here and in GOG's cloud since they were last in step. Choose which to keep.")
        }
        Saves::InStep { files: 0 } => l("GOG's cloud has no saves of this game yet."),
        Saves::InStep { files } => {
            trn("In step with GOG's cloud: {n} saved file.", "In step with GOG's cloud: {n} saved files.", files).into()
        }
        Saves::Waiting { here: true, there: false } => {
            l("Saved here since: goes to GOG's cloud the next time you play.")
        }
        Saves::Waiting { here: false, .. } => {
            l("Newer saves in GOG's cloud: they will be brought here before the game next starts.")
        }
        Saves::Waiting { here: true, there: true } => {
            l("Saved here and in GOG's cloud since: each goes to the other before the game next starts.")
        }
        Saves::Moved { sent, fetched, kept_aside } => {
            let mut said: Vec<String> = Vec::new();
            if sent > 0 {
                said.push(trn("{n} saved file sent to GOG's cloud.", "{n} saved files sent to GOG's cloud.", sent));
            }
            if fetched > 0 {
                said.push(trn(
                    "{n} saved file brought from GOG's cloud.",
                    "{n} saved files brought from GOG's cloud.",
                    fetched,
                ));
            }
            if kept_aside {
                said.push(l("What was replaced is kept on this device.").to_string());
            }
            if said.is_empty() {
                said.push(l("In step with GOG's cloud.").to_string());
            }
            said.join(" ").into()
        }
    };
    (said.to_string(), saves == Saves::Differ)
}

impl App {
    /// Say on the game's page, if it is the one open, how its saves stand.
    fn show_saves(&self, ui: &AppWindow, id: &str, said: crumpet_fetch::Result<Option<Saves>>) {
        let store = ui.global::<Store>();
        if !store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            return;
        }
        let (text, differ) = match said {
            Ok(Some(saves)) => {
                let (text, differ) = words(saves);
                (text.into(), differ)
            }
            Ok(None) => (SharedString::new(), false),
            Err(e) => (l(format!("Your saves in GOG's cloud could not be looked at: {e}")), false),
        };
        store.set_cloud_saves(text);
        store.set_cloud_saves_differ(differ);
    }

    /// Look at, or bring into step, a GOG game's saves on this device and in GOG's
    /// cloud: `keep` is `None` to look only. Said on the game's page when done.
    pub fn cloud_saves(self: &Arc<Self>, ui: &AppWindow, id: &str, keep: Option<Keep>) {
        let Some(game) = game_through_proton(self.as_ref(), id) else { return };
        // A choice of which to keep, while the game runs: not now. Its files could be
        // replaced under it, or it could write over what was brought.
        if matches!(keep, Some(Keep::ThisDevice | Keep::TheCloud)) && self.playing.lock().unwrap().contains(id) {
            ui.global::<Store>().set_cloud_saves(l("Close the game first, then choose which saves to keep."));
            return;
        }
        let generation = self.gog_play.keys.sign_in();
        // After a game, with its page shut: that there is a choice to make is said anyway.
        let after_playing = matches!(keep, Some(Keep::SendOnly));
        let shown = id.to_string();
        let store = ui.global::<Store>();
        if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            store.set_cloud_saves(l(if keep.is_some() {
                "Bringing your saves into step with GOG's cloud…"
            } else {
                "Looking at your saves in GOG's cloud…"
            }));
        }
        self.job(
            move |app| app.gog_play.saves(app, game, keep),
            move |app, ui, said| {
                if app.gog_play.keys.sign_in() == generation {
                    let store = ui.global::<Store>();
                    let seen = store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&shown);
                    if after_playing && !seen && matches!(said, Ok(Some(Saves::Differ))) {
                        app.toast_about(ui, &words(Saves::Differ).0, &shown);
                    }
                    app.show_saves(ui, &shown, said);
                }
            },
        );
    }

    /// A game's page was opened: how its saves stand in GOG's cloud, for a GOG game
    /// set up here through Proton; and, for one installed in its Linux version, that
    /// GOG keeps no saves for that version.
    pub(crate) fn saves_on_open(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        store.set_cloud_saves(SharedString::new());
        store.set_cloud_saves_differ(false);
        if game_through_proton(self.as_ref(), id).is_some() {
            return self.cloud_saves(ui, id, None);
        }
        let native = AppId::parse(id).is_some_and(|app| app.source == SourceKind::Gog)
            && self
                .state()
                .installed(id)
                .and_then(|entry| entry.path.clone())
                .is_some_and(|path| install::gog::folder_of(&self.dirs, std::path::Path::new(&path)).is_some());
        if native {
            store.set_cloud_saves(l("GOG keeps saves in its cloud for the Windows and Mac versions of games, not for this one's Linux version."));
        }
    }

    /// Before a GOG game set up through Proton starts (on its own thread): its saves
    /// brought from GOG's cloud where they are newer there. Where both sides changed,
    /// it does not start, and its page asks which to keep. Where the cloud cannot be
    /// reached, it starts all the same, with its page saying so.
    pub(crate) fn saves_before_play(self: &Arc<Self>, id: &str) -> crumpet_fetch::Result<()> {
        let Some(game) = game_through_proton(self.as_ref(), id) else { return Ok(()) };
        let said = self.gog_play.saves(self.as_ref(), game, Some(Keep::Ask));
        let differ = matches!(said, Ok(Some(Saves::Differ))).then(|| words(Saves::Differ).0);
        let (app, shown) = (self.clone(), id.to_string());
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = app.ui.upgrade() {
                app.show_saves(&ui, &shown, said);
            }
        });
        match differ {
            Some(message) => Err(Error::Unsupported(message)),
            None => Ok(()),
        }
    }
}
