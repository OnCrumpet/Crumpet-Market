//! Apps on the device that the store did not install: whether one has an update
//! waiting, bringing that update in, and starting what the system's packages put in
//! the app menu.
//!
//! Such an app is looked after by the tool that installed it (Flatpak, the system's
//! package manager). The store never keeps a second record of it: what is waiting is
//! what the last look for system updates found, and updating is asking that tool.

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch_install::os::{self, Manager, Pending};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// "1.2 → 1.3". Within a line of Arabic it is kept together and from left to right:
/// there "5.2.0-1" was turned round to "1-5.2.0", and the arrow with it.
pub(crate) fn change(from: &str, to: &str) -> String {
    match crate::i18n::language() {
        "ar" => format!("\u{2066}{from} → {to}\u{2069}"),
        _ => format!("{from} → {to}"),
    }
}

/// The two versions of such a change; none where it is no such line.
pub(crate) fn versions_of(change: &str) -> Option<(String, String)> {
    let (from, to) = change.split_once('→')?;
    let bare = |version: &str| version.trim_matches([' ', '\u{2066}', '\u{2069}']).to_string();
    Some((bare(from), bare(to)))
}

/// Is this entry of the library only a page that is opened, and no program by that name?
fn is_a_page(id: &str) -> bool {
    AppId::parse(id).is_some_and(|id| matches!(id.source, SourceKind::Web | SourceKind::XboxCloud))
}

/// A Mac app is a folder, which the system opens as the program in it.
pub(crate) fn is_mac_app(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "app") && path.is_dir()
}

/// What a waiting update changes, as much of it as the tool said.
pub(crate) fn change_of(pending: &Pending) -> String {
    match (pending.from.is_empty(), pending.to.is_empty()) {
        (false, false) => change(&pending.from, &pending.to),
        _ => pending.to.clone(),
    }
}

impl App {
    /// The name the device knows an app by, when the store did not install it.
    pub(crate) fn outside_name(&self, id: &str) -> Option<String> {
        let known = self.elsewhere.read().unwrap();
        known.apps.iter().find(|(app, _)| app.eq_ignore_ascii_case(id)).map(|(_, name)| name.clone())
    }

    /// The update waiting for an app the store did not install, as the last look for
    /// system updates found it. `None` for an app in the library: the store looks
    /// after those itself.
    pub(crate) fn outside_update(&self, id: &str) -> Option<Pending> {
        if self.state.lock().unwrap().installed(id).is_some() {
            return None;
        }
        self.outside_name(id)?;
        let app = AppId::parse(id)?;
        // The AUR's are found by comparing what is installed with what the AUR has.
        if app.source == SourceKind::Aur {
            return self.aur.lock().unwrap().pending.iter().find(|p| p.name == app.key).cloned();
        }
        let manager = match app.source {
            SourceKind::Flathub | SourceKind::FlatpakStore => Manager::Flatpak,
            SourceKind::Pacman => Manager::Pacman,
            SourceKind::Apt => Manager::Apt,
            SourceKind::Dnf => Manager::Dnf,
            SourceKind::Zypper => Manager::Zypper,
            SourceKind::Apk => Manager::Apk,
            _ => return None,
        };
        let name = crate::library::flatpak_of(id).unwrap_or(&app.key);
        let check = self.system_check.lock().unwrap();
        check.as_ref()?.pending.iter().find(|p| p.manager == manager && p.release.is_none() && p.name == name).cloned()
    }

    /// Is this one of those that only Crumpet Market looks for a newer version of? A Mac app
    /// whose maker says where the newest is, and what somebody installed with Scoop
    /// themselves: no tool here lists what waits for them. Not one that is in the library
    /// already under another id, by its name or its place: Rectangle, installed here from
    /// Homebrew, says where its newest is all the same, and was listed twice.
    pub(crate) fn is_looked_after(state: &crate::state::State, id: &AppId, name: &str, entry: Option<&Path>) -> bool {
        let same = |app: &crumpet_fetch::library::InstalledApp| {
            app.id.eq_ignore_ascii_case(&id.to_string())
                || (id.source == SourceKind::Sparkle
                    && !is_a_page(&app.id)
                    && (app.name.eq_ignore_ascii_case(name)
                        || entry.is_some_and(|entry| app.path.as_deref().is_some_and(|path| Path::new(path) == entry))))
        };
        matches!(id.source, SourceKind::Sparkle | SourceKind::Scoop) && !state.library.iter().any(same)
    }

    /// Those, each with the version that is here. (Reads them off the disk: not for the
    /// thread that draws.)
    pub(crate) fn looked_after_outside(&self) -> Vec<(AppId, String)> {
        let (catalog, state) = (self.catalog(), self.state());
        let mut found = catalog.installed_programs();
        found.retain(|(id, name, entry)| App::is_looked_after(&state, id, name, entry.as_deref()));
        found.into_iter().filter_map(|(id, _, _)| Some((id.clone(), catalog.package_on_device(&id)?.0))).collect()
    }

    /// The newer version there is of such an app, as the last look for updates found it.
    pub(crate) fn newer_outside(&self, id: &str) -> Option<String> {
        if self.state.lock().unwrap().installed(id).is_some() {
            return None;
        }
        self.outside_name(id)?;
        match self.updates.lock().unwrap().get(id) {
            Some(UpdateStatus::Available { version, .. }) => Some(version.clone()),
            _ => None,
        }
    }

    /// It has the newest version now: nothing waits for it any more, on any page.
    pub(crate) fn has_the_newest(&self, ui: &AppWindow, id: &str) {
        self.updates.lock().unwrap().insert(id.to_string(), UpdateStatus::UpToDate);
        self.refresh(ui);
    }

    /// Such an app as an entry of the library, for the update of it that is asked for: with
    /// that, what Scoop has becomes one, and a Mac app stays its maker's. None for any other,
    /// and for one that is gone.
    pub(crate) fn as_an_entry(&self, id: &str) -> Option<crumpet_fetch::library::InstalledApp> {
        let (app, name) = (AppId::parse(id)?, self.outside_name(id)?);
        if !matches!(app.source, SourceKind::Sparkle | SourceKind::Scoop) {
            return None;
        }
        let (version, _) = self.catalog().package_on_device(&app)?;
        let summary = crumpet_fetch::model::AppSummary::new(app, name);
        Some(crumpet_fetch::library::InstalledApp::new(&summary, &version, "", "", 0))
    }

    /// Say on the open app's page whether an update is waiting for it outside the store.
    pub(crate) fn show_outside_update(&self, store: &Store) {
        let waiting = self.outside_update(store.get_app().id.as_str());
        store.set_outside_change(waiting.as_ref().map(change_of).unwrap_or_default().into());
        store.set_outside_update(waiting.is_some());
    }

    /// Bring in the update waiting for an app the store did not install, by asking the
    /// tool that looks after it. Where that tool only updates everything together,
    /// the person is asked whether to do that.
    pub(crate) fn update_outside(self: &Arc<Self>, ui: &AppWindow, id: &str, pending: Pending) {
        let store = ui.global::<Store>();
        // From the AUR: built again from its newer script, on its own page, where
        // the progress and the log of the build are.
        if id.starts_with("aur:") {
            *self.install_when_loaded.lock().unwrap() = Some(id.to_string());
            *self.aur_update.lock().unwrap() = Some(id.to_string());
            return self.open(ui, id);
        }
        let name = self.outside_name(id).unwrap_or_else(|| pending.name.clone());
        // One change to the system at a time: two would wait on each other's lock.
        if matches!(store.get_system_state(), 1 | 4) {
            self.toast(ui, "The system is being updated. Try again when that has finished.", false);
            return;
        }
        if os::update_one_command(&pending).is_none() {
            let why = format!(
                "{name} is updated together with everything else {} looks after, so that all of it keeps working together.",
                pending.manager.label()
            );
            self.ask(ui, 1, "Update the whole system?", &why, Guarded::UpdateSystem);
            store.set_gate_no(l("Later"));
            store.set_gate_yes(l("Update everything"));
            return;
        }
        self.show_system(ui, 4, "");
        store.set_system_progress(0.0);
        store.set_system_by_steps(false);
        store.set_system_step(name.as_str().into());
        self.toast(ui, &format!("Updating {name}…"), false);
        let id = id.to_string();
        let (weak, inline) = (self.ui.clone(), self.inline);
        let updated = pending.clone();
        self.job(
            move |app| {
                let what = format!("Updating {}", pending.name); // (not shown)
                let title = crate::text::l(format!("Updating {}", pending.name)).to_string();
                let mut log =
                    crate::device::UpdateLog::start(&app.dirs, &what, "system-update", title, inline, weak.clone()); // (not shown)
                                                                                                                     // Looked over first, as before any change to the system (`os::preflight`).
                let one = std::slice::from_ref(&pending);
                let result = os::preflight(app.host.as_ref(), &app.system, one, true).and_then(|notes| {
                    notes.iter().for_each(|note| log.line(&crate::i18n::tr(note)));
                    os::update_one(app.host.as_ref(), &pending, &mut |line| log.line(line))
                });
                log.end(&result);
                (result, log.tail(), os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache))
            },
            move |app, ui, (result, log, check)| {
                *app.system_check.lock().unwrap() = Some(check);
                app.system_updated(&[updated]);
                app.show_system(ui, 0, if log.is_empty() { " " } else { &log });
                // Whether it is still waiting is asked of the tool, not assumed.
                let left = app.outside_update(&id).is_some();
                app.refresh(ui);
                match result {
                    Ok(()) if left => {
                        let said = format!("{name} could not be updated. The log shows what the updater said.");
                        app.toast(ui, &said, true);
                        app.show_update_failed(ui, &crumpet_fetch::told::Told::new(said.clone()));
                    }
                    Ok(()) => app.toast(ui, &format!("{name} updated"), false),
                    Err(e) => {
                        let said = format!("{name} was not updated. {e}");
                        app.toast(ui, &said, true);
                        app.show_update_failed(ui, &crumpet_fetch::told::Told::new(said.clone()));
                    }
                }
                app.offer_to_finish(ui);
                app.when_idle(ui);
            },
        );
    }

    /// The version of an AUR package that is on this computer, on its page: so the
    /// page can say it is installed, update it and take it off again.
    pub(crate) fn show_aur_installed(&self, store: &Store) {
        let Some(name) = store.get_app().id.strip_prefix("aur:").map(str::to_string) else { return };
        let have = self.aur.lock().unwrap().installed.iter().find(|(known, _)| *known == name).map(|(_, v)| v.clone());
        if let Some(version) = have {
            store.set_installed_version(version.as_str().into());
            store.set_can_uninstall(self.can_uninstall(&self.state(), store));
        }
    }

    /// Every AUR package with an update waiting, one build after another.
    pub(crate) fn update_aur_packages(self: &Arc<Self>, ui: &AppWindow) {
        let waiting: Vec<String> = self.aur.lock().unwrap().pending.iter().map(|p| format!("aur:{}", p.name)).collect();
        self.build_in_turn(ui, waiting);
    }

    /// These pages' packages, one build after another. (Public for the tests.)
    #[doc(hidden)]
    pub fn build_in_turn(self: &Arc<Self>, ui: &AppWindow, ids: Vec<String>) {
        *self.aur_queue.lock().unwrap() = ids.into();
        self.update_next_aur(ui);
    }

    /// The next AUR package in line, once nothing else is being installed.
    pub(crate) fn update_next_aur(self: &Arc<Self>, ui: &AppWindow) {
        let system_busy = matches!(ui.global::<Store>().get_system_state(), 1 | 4);
        // (Nor over a question about the page that is open: once it is answered, that
        // install, and then this, goes on.)
        let updating = !ui.global::<Store>().get_updating_id().is_empty();
        if system_busy || updating || self.installing.lock().unwrap().is_some() || self.asking_of_the_page() {
            return;
        }
        let Some(id) = self.aur_queue.lock().unwrap().pop_front() else { return };
        *self.install_when_loaded.lock().unwrap() = Some(id.clone());
        *self.aur_update.lock().unwrap() = Some(id.clone());
        self.open(ui, &id);
    }

    /// The person stopped, or went elsewhere, in the middle of the updates from the AUR:
    /// those left are not begun, and wait where they are listed. (Kept in line, they
    /// counted as work under way for good.)
    pub(crate) fn stop_aur_updates(&self, ui: &AppWindow) {
        let left = std::mem::take(&mut *self.aur_queue.lock().unwrap());
        if !left.is_empty() {
            self.toast(ui, "The other updates wait in your Library.", false);
        }
    }

    /// The same for the library's own updates.
    pub(crate) fn stop_updates(&self, ui: &AppWindow) {
        let left = std::mem::take(&mut *self.update_queue.lock().unwrap());
        if !left.is_empty() {
            self.toast(ui, "The other updates wait in your Library.", false);
        }
    }

    /// An update from the AUR did not go in, with others waiting behind it: why is kept
    /// in the Activity list and for its own page, since the next one's page takes its
    /// place on screen.
    pub(crate) fn aur_update_failed(&self, ui: &AppWindow, id: &str, name: &str, told: crumpet_fetch::told::Told) {
        let store = ui.global::<Store>();
        if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            store.set_install_state(0);
        }
        self.note_ended(id, name, &told.summary, true);
        *self.corner_failed.lock().unwrap() = Some((id.to_string(), name.to_string(), told.summary.clone()));
        self.failed_away.lock().unwrap().insert(id.to_lowercase(), told);
        self.show_activity(ui);
        self.toast_about(ui, &format!("{name} could not be installed."), id);
    }

    /// The app-menu entry of an app the system's package manager installed.
    pub(crate) fn outside_entry(&self, id: &str) -> Option<PathBuf> {
        let entry = self.elsewhere.read().unwrap().entries.get(&id.to_ascii_lowercase()).cloned()?;
        (entry.is_file() || is_mac_app(&entry)).then_some(entry)
    }

    /// Start an app the system's package manager installed, the way its menu entry
    /// says to.
    pub(crate) fn launch_outside(&self, entry: &std::path::Path) -> crumpet_fetch::Result<()> {
        let text = std::fs::read_to_string(entry)?;
        let (program, args) = crumpet_fetch::source::system::menu_entry_command(&text)
            .ok_or_else(|| crumpet_fetch::Error::Unsupported("Its menu entry does not say how to start it.".into()))?;
        (self.runner)(std::path::Path::new(&program), &args)
    }
}
