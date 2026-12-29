//! Apps that were open while they were updated: they go on as their old version until
//! they are closed and opened again, and the person is asked whether to do that now.
//!
//! Which of them are still open as they were, and closing one, is Crumpet Fetch's
//! (`running`). Here is when to ask: once everything that was being installed is done,
//! and once about all of them, not after each.

use crate::gate::Guarded;
use crate::state::now_unix;
use crate::text::l;
use crate::{App, AppWindow, Store, i18n};
use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::AppId;
use crumpet_fetch_install::os::{Manager, Pending};
use crumpet_fetch_install::running::{self, Known, Updated};
use slint::ComponentHandle;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// How long an app may take to close before the person is told that it did not. One
/// that asks what to do with unsaved work is given the time to be answered.
const TO_CLOSE: Duration = Duration::from_secs(20);

/// An app that was updated, and may have been open.
#[derive(Debug, Clone)]
pub(crate) struct WasOpen {
    id: String,
    name: String,
    updated: Updated,
}

/// The apps' names in one line: the first few, where there are many.
fn names(apps: &[WasOpen]) -> String {
    let mut said = apps.iter().take(6).map(|app| app.name.as_str()).collect::<Vec<_>>().join(", ");
    if apps.len() > 6 {
        said.push('…');
    }
    said
}

impl App {
    fn note_updated(&self, id: &str, name: &str, known: Known) {
        let mut waiting = self.updated_open.lock().unwrap();
        waiting.retain(|app| app.updated.known != known);
        let updated = Updated { known, at: now_unix() };
        waiting.push(WasOpen { id: id.to_string(), name: name.to_string(), updated });
        self.told_of_open.store(false, Ordering::SeqCst);
    }

    /// An app in the store's own library has a new version.
    pub(crate) fn library_updated(&self, before: &InstalledApp, now: &InstalledApp) {
        // One that came as a package file is the package manager's.
        if self.package_updated(&now.id, &now.name, &now.package) {
            return;
        }
        if let Some(known) = Known::of(Some(before), now) {
            self.note_updated(&now.id, &now.name, known);
        }
    }

    /// The system's package `package` ("apt:harbor") has a new version. False where it
    /// is none, or has nothing in the app menu to open again.
    pub(crate) fn package_updated(&self, id: &str, name: &str, package: &str) -> bool {
        let entry = self.package_entry(package);
        let (Some(package), Some(entry)) = (AppId::parse(package), entry) else { return false };
        self.note_updated(id, name, Known::Package { id: package, entry });
        true
    }

    /// The system's tools have updated these, but for what still waits.
    pub(crate) fn system_updated(&self, updated: &[Pending]) {
        let left: Vec<(Manager, String)> = match self.system_check.lock().unwrap().as_ref() {
            Some(check) => check.pending.iter().map(|p| (p.manager, p.name.clone())).collect(),
            None => return,
        };
        let in_library: Vec<(String, String, String)> = {
            let state = self.state();
            let known = state.library.iter().map(|app| (app.id.clone(), app.name.clone(), app.flatpak.clone()));
            known.collect()
        };
        let outside = self.elsewhere.read().unwrap().apps.clone();
        for pending in updated.iter().filter(|p| !left.iter().any(|(m, name)| *m == p.manager && *name == p.name)) {
            let source = match pending.manager {
                Manager::Flatpak => "flathub",
                Manager::Pacman => "pacman",
                Manager::Apt => "apt",
                Manager::Dnf => "dnf",
                Manager::Zypper => "zypper",
                Manager::Apk => "apk",
                _ => continue,
            };
            let id = format!("{source}:{}", pending.name); // (not shown)
            let named = outside.iter().find(|(known, _)| known.eq_ignore_ascii_case(&id)).cloned();
            if pending.manager == Manager::Flatpak {
                // (What is no app, a runtime, is in neither list.)
                let own = in_library.iter().find(|(known, _, flatpak)| {
                    known.eq_ignore_ascii_case(&id) || flatpak.eq_ignore_ascii_case(&pending.name)
                });
                if let Some((id, name)) = named.or_else(|| own.map(|(id, name, _)| (id.clone(), name.clone()))) {
                    self.note_updated(&id, &name, Known::Flatpak(pending.name.clone()));
                }
            } else if let (Some((id, name)), Some(entry), Some(package)) =
                (named, self.outside_entry(&id), AppId::parse(&id))
            {
                self.note_updated(&id, &name, Known::Package { id: package, entry });
            }
        }
    }

    /// Ask about the apps updated since the last time that are still open as they were.
    /// True while there are some to look at, or to ask about: whatever else waits to be
    /// asked comes after.
    pub(crate) fn offer_to_reopen(self: &Arc<Self>, ui: &AppWindow) -> bool {
        // Told of already, while the window is away: asked when it is opened.
        if self.in_tray.load(Ordering::SeqCst) && self.told_of_open.load(Ordering::SeqCst) {
            return false;
        }
        // Another question is on screen: this one waits for its answer.
        if ui.global::<Store>().get_gate() != 0 {
            return false;
        }
        let waiting = std::mem::take(&mut *self.updated_open.lock().unwrap());
        if waiting.is_empty() {
            return false;
        }
        self.job(
            move |app| {
                let updated: Vec<Updated> = waiting.iter().map(|app| app.updated.clone()).collect();
                let open = running::still_open(app.host.as_ref(), &app.dirs.flatpak_roots, &updated);
                open.into_iter().map(|(at, _)| waiting[at].clone()).collect::<Vec<_>>()
            },
            |app, ui, open| {
                if open.is_empty() {
                    return app.when_idle(ui);
                }
                let away = app.in_tray.load(Ordering::SeqCst);
                if away || app.working(ui) || ui.global::<Store>().get_gate() != 0 {
                    let said = format!("Updated while open: {}. Restart to use the new version.", names(&open));
                    app.updated_open.lock().unwrap().extend(open);
                    if away && !app.told_of_open.swap(true, Ordering::SeqCst) {
                        (app.notifier)("Crumpet Market", &i18n::tr(&said));
                    }
                    return;
                }
                app.ask_to_reopen(ui, open);
            },
        );
        true
    }

    fn ask_to_reopen(&self, ui: &AppWindow, open: Vec<WasOpen>) {
        let (title, text) = match open.as_slice() {
            [app] => (
                format!("Restart {}?", app.name),
                format!(
                    "{} was updated while it was open, and is still running the old version. Save your work there before you restart it.",
                    app.name
                ),
            ),
            _ => (
                "Restart the updated apps?".to_string(),
                format!(
                    "These were updated while they were open, and are still running their old versions: {}. Save your work there before you restart them.",
                    names(&open)
                ),
            ),
        };
        // Said of the app: "Restart now" is the device's, and some languages have another
        // word for that.
        let yes = if open.len() == 1 { l("Restart app") } else { l("Restart apps") };
        self.ask(ui, 1, &title, &text, Guarded::Reopen(open));
        let store = ui.global::<Store>();
        store.set_gate_no(l("Later"));
        store.set_gate_yes(yes);
    }

    /// The person said yes: each is asked to close, and opened again once it has. One
    /// that does not close is left as it is, and said.
    pub(crate) fn reopen(self: &Arc<Self>, ui: &AppWindow, apps: Vec<WasOpen>) {
        self.toast(ui, &format!("Restarting {}…", names(&apps)), false);
        self.job(
            move |app| {
                let updated: Vec<Updated> = apps.iter().map(|app| app.updated.clone()).collect();
                // Looked at again: the person may have closed one while the question stood.
                let open = running::still_open(app.host.as_ref(), &app.dirs.flatpak_roots, &updated);
                let host = app.host.as_ref();
                // (A made-up machine answers at once, or never.)
                let within = if app.inline { Duration::from_millis(200) } else { TO_CLOSE };
                // All at once, so that a slow one does not hold up the rest.
                let stayed: Vec<usize> = std::thread::scope(|scope| {
                    let asked: Vec<_> = open
                        .iter()
                        .map(|(at, open)| (*at, scope.spawn(move || running::close(host, open, within))))
                        .collect();
                    asked.into_iter().filter_map(|(at, done)| (!done.join().unwrap_or(false)).then_some(at)).collect()
                });
                let (mut closed, mut still) = (Vec::new(), Vec::new());
                for (at, app) in apps.into_iter().enumerate() {
                    if stayed.contains(&at) { &mut still } else { &mut closed }.push(app);
                }
                (closed, still)
            },
            |app, ui, (closed, still)| {
                for was in closed {
                    let path = match was.updated.known {
                        Known::Package { entry, .. } => entry,
                        Known::Flatpak(_) => app.dirs.flatpak.clone(),
                        Known::File { now, .. } => now,
                    };
                    #[cfg(target_os = "linux")]
                    app.vouch_for_next(ui);
                    app.start_app(ui, was.id, path, was.name, None, false);
                }
                if !still.is_empty() {
                    let said = format!("Still open: {}. Close it yourself, then open it again.", names(&still));
                    app.toast(ui, &said, true);
                }
            },
        );
    }

    /// A question has been answered: one that waited behind it has its turn.
    pub(crate) fn gate_done(self: &Arc<Self>, ui: &AppWindow) {
        if ui.global::<Store>().get_gate() == 0 {
            self.when_idle(ui);
        }
    }
}
