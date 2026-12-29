//! Which browser a computer's web apps open in: the system's own by default, or one
//! the person chose (Settings, or "Change" on a website's page), installed for them
//! when it is not here yet. A TV opens websites in Crumpet Browser whatever is chosen.

use crate::text::l;
use crate::{App, AppWindow, BrowserChoice, Store};
use crumpet_fetch::model::SourceKind;
use crumpet_fetch_install::install::{self, KNOWN_BROWSERS};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::Arc;

impl App {
    /// Tell the installs which browser web apps open in, as the settings say.
    pub(crate) fn apply_web_browser(&self) {
        install::choose_web_browser(&self.state().settings.web_browser);
    }

    /// What a website's page and Settings say of the browser: which it opens in, and
    /// every known one to choose from, installed or not.
    pub(crate) fn show_browsers(&self, store: &Store) {
        let chosen = self.state().settings.web_browser.clone();
        let here: Vec<&str> = if self.opens_sites_in_browser() {
            Vec::new()
        } else {
            install::installed_web_browsers(&self.dirs).iter().map(|opener| opener.browser.key).collect()
        };
        let opener = install::web_opener(&self.dirs);
        // (A choice not installed yet opens nothing until it is: the system's own does.)
        let (name, window) = match &opener {
            // (A browser's name is its own, in every language.)
            Some(opener) => (SharedString::from(opener.browser.name), opener.browser.own_window()),
            None => (l("your browser"), false),
        };
        store.set_web_browser(name);
        store.set_web_browser_window(window);
        // [Windows and macOS: their web apps open in the system's own browser, and
        // which is not yet looked for there.]
        store.set_can_choose_browser(cfg!(target_os = "linux") && !self.opens_sites_in_browser());
        let system = install::system_web_browser(&self.dirs).map(|browser| browser.name).unwrap_or_default();
        let mut choices = vec![BrowserChoice {
            key: SharedString::new(),
            name: l("Your system's browser"),
            note: SharedString::from(system),
            installed: true,
            on: chosen.is_empty(),
        }];
        choices.extend(KNOWN_BROWSERS.iter().map(|browser| BrowserChoice {
            key: browser.key.into(),
            name: SharedString::from(browser.name),
            note: if here.contains(&browser.key) { SharedString::new() } else { l("Not installed") },
            installed: here.contains(&browser.key),
            on: chosen == browser.key,
        }));
        let said = choices.iter().find(|choice| choice.on).map(|choice| match choice.note.as_str() {
            "" => choice.name.clone(),
            note => format!("{}  ·  {note}", choice.name).into(),
        });
        store.set_browser_chosen(said.unwrap_or_default());
        store.set_browsers(ModelRc::new(VecModel::from(choices)));
    }

    /// The person chose a browser for web apps (`""` for the system's own). Kept, and
    /// the web apps already added are set to open in it; one that is not here yet is
    /// installed the usual way (its page opens and carries on to the install), and
    /// they open in it once it is in.
    pub(crate) fn pick_browser(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let store = ui.global::<Store>();
        store.set_browser_picker_open(false);
        self.update_state(ui, |state| state.settings.web_browser = key.to_string());
        self.apply_web_browser();
        let known = KNOWN_BROWSERS.iter().find(|browser| browser.key == key);
        let here = known.is_none() || known.is_some_and(|browser| browser.here(&self.dirs).is_some());
        if here {
            self.rewrite_web_shortcuts();
        } else if let Some(browser) = known {
            let sources = self.catalog().active_sources();
            if let Some(id) = browser.install_id(&sources) {
                let id = self.lead_of(&id.to_string());
                *self.install_when_loaded.lock().unwrap() = Some(id.clone());
                self.open(ui, &id);
            }
        }
        self.show_browsers(&store);
        self.show_glance(&store);
    }

    /// The web apps already added on this computer, set to open in the browser now
    /// chosen (their menu entries written again). Nothing on a TV, where they open in
    /// Crumpet Browser.
    pub(crate) fn rewrite_web_shortcuts(&self) {
        if self.opens_sites_in_browser() || !cfg!(target_os = "linux") {
            return;
        }
        let library = self.state().library.clone();
        for app in library.iter() {
            let Some(url) = crumpet_fetch::source::in_a_browser(&app.id, &app.name) else { continue };
            let _ = install::write_web_shortcut(&self.dirs, &app.id, &app.name, &url);
        }
    }

    /// Is this the install of one of the known browsers? Then the web apps already
    /// added are set to open in it, if it is the one chosen.
    pub(crate) fn browser_installed(&self, ui: &AppWindow, id: &str) {
        let chosen = self.state().settings.web_browser.clone();
        let Some(browser) = KNOWN_BROWSERS.iter().find(|browser| browser.key == chosen) else { return };
        let ours = [
            SourceKind::Flathub,
            SourceKind::Pacman,
            SourceKind::Apt,
            SourceKind::Dnf,
            SourceKind::Zypper,
            SourceKind::Apk,
            SourceKind::GitHub,
        ]
        .iter()
        .filter_map(|kind| browser.install_id(&[*kind]))
        .any(|known| known.to_string().eq_ignore_ascii_case(id));
        if ours {
            self.rewrite_web_shortcuts();
            // (Settings no longer says that it is not installed.)
            self.show_browsers(&ui.global::<Store>());
        }
    }
}
