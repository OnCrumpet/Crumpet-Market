//! Keeping the library and Crumpet Market itself up to date, asked for or on their own.

use crate::gate::Guarded;
use crate::options::Options;
use crate::state::{now_unix, InstalledApp, State};
use crate::text::{l, plural};
use crate::{i18n, instance, App, AppWindow, Store, Waiting};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch_install::install::{self, Dirs};
use crumpet_fetch_install::teacake::{self, Renewed};
use slint::{ComponentHandle, SharedString};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Set for a copy that was started by an older one handing over, so that two copies
/// can never pass the person back and forth.
pub(crate) const HANDED_OVER: &str = "CRUMPET_HANDED_OVER";

/// A newer copy of the store than the one starting, which the store itself placed and
/// which is still there.
pub(crate) fn newer_own_copy(options: &Options) -> Option<PathBuf> {
    if std::env::var_os(HANDED_OVER).is_some() {
        return None;
    }
    // A copy that something else keeps up to date is the one to run.
    let family = crumpet_fetch::platform::Platform::detect().linux.map(|linux| linux.family);
    if kept_by(&family, false, std::env::current_exe().ok().as_deref()).is_some() {
        return None;
    }
    let dirs = options.dirs.clone().unwrap_or_else(Dirs::for_current_user);
    let state = State::load(&crate::files_of(options, &dirs));
    let own = options
        .store_app
        .clone()
        .unwrap_or_else(|| AppId::new(SourceKind::GitHub, crumpet_fetch::catalog::STORE_REPOSITORY).to_string());
    newer_copy_in(&state, &own, &dirs, env!("CARGO_PKG_VERSION"), options.self_program.as_deref())
}

/// Is this copy of Crumpet Market part of the system's own image? On Crumpet OS, the
/// one under `/usr`, which nothing but the system's update can replace: not one the
/// person downloaded. A made-up Crumpet OS (`pretend`) has it built in.
pub(crate) fn in_the_image(
    family: &Option<crumpet_fetch::platform::LinuxFamily>,
    pretend: bool,
    program: Option<&std::path::Path>,
) -> bool {
    *family == Some(crumpet_fetch::platform::LinuxFamily::CrumpetOs)
        && (pretend || program.is_some_and(|program| program.starts_with("/usr")))
}

/// What put this copy of Crumpet Market on the device and brings its newer versions,
/// where that is not Crumpet Market itself. A copy it fetched beside such a one would
/// leave the person with two, the older of them still the one in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptBy {
    /// Part of the system's own image (Crumpet OS).
    Image,
    /// The system's package manager: the AUR's `crumpet-market-bin`, or a package
    /// someone made for another system.
    Package,
    Scoop,
}

impl KeptBy {
    /// As the interface knows it (`Store.store-kept-by`).
    pub(crate) fn number(this: Option<KeptBy>) -> i32 {
        match this {
            None => 0,
            Some(KeptBy::Image) => 1,
            Some(KeptBy::Package) => 2,
            Some(KeptBy::Scoop) => 3,
        }
    }
}

/// What keeps the copy at `program` up to date, by where it is. winget is not among
/// them: it runs Crumpet Market's own installer, and reads the version from the entry
/// that installer writes, so a copy from there updates itself and winget sees it.
pub(crate) fn kept_by(
    family: &Option<crumpet_fetch::platform::LinuxFamily>,
    pretend: bool,
    program: Option<&std::path::Path>,
) -> Option<KeptBy> {
    if in_the_image(family, pretend, program) {
        return Some(KeptBy::Image);
    }
    let program = program?;
    // `/usr/local` is where a person puts things by hand.
    if family.is_some() && program.starts_with("/usr") && !program.starts_with("/usr/local") {
        return Some(KeptBy::Package);
    }
    // Scoop writes down beside a program how it was installed, under one of two names
    // (the second is the older); wherever the person keeps Scoop, that file is there.
    let folder = program.parent()?;
    let written = folder.join("scoop-install.json").is_file() // (not shown)
        || (folder.join("install.json").is_file() && folder.join("manifest.json").is_file()); // (not shown)
    written.then_some(KeptBy::Scoop)
}

/// The rule itself, apart from the machine: the library's record of the store, when it
/// names a file in the store's own Applications folder, of a newer version, that is
/// not the one already running.
pub fn newer_copy_in(
    state: &State,
    own: &str,
    dirs: &Dirs,
    running: &str,
    program: Option<&std::path::Path>,
) -> Option<PathBuf> {
    let entry = state.library.iter().find(|app| app.id.eq_ignore_ascii_case(own))?;
    let path = PathBuf::from(entry.path.as_deref()?);
    let placed = entry.store_managed && path.starts_with(&dirs.applications) && path.is_file();
    let newer = crumpet_fetch::version::is_newer(&entry.version, running);
    if !(placed && newer && program != Some(path.as_path())) {
        return None;
    }
    // Handing over to a copy that cannot start would leave no Crumpet Market that
    // opens at all: not to one that failed to start before, nor to a file that is
    // no longer what was put in place (the power went as it was written, say).
    let failed = std::fs::read_to_string(bad_copy_note(dirs)).is_ok_and(|bad| bad.trim() == path.to_string_lossy());
    (!failed && entry.file_is_whole()).then_some(path)
}

/// Where it is kept that a newer copy of the store was started and did not start.
fn bad_copy_note(dirs: &Dirs) -> PathBuf {
    dirs.cache.join("own-copy-did-not-start") // (not shown)
}

/// Hand over to the newer copy at `newer`: start it with what this one was started
/// with, and say whether it took over. It is watched for a moment first. One that
/// ends at once with an error (a damaged file, a system it cannot run on) did not
/// take over: that is kept, so it is not tried at every start, and this copy
/// carries on as the store. [Tried with stand-in scripts; a real AppImage that
/// fails to start was not at hand.]
pub(crate) fn hand_over_to(newer: &std::path::Path, dirs: &Dirs) -> bool {
    let mut command = std::process::Command::new(newer);
    for name in crumpet_fetch_install::install::APPIMAGE_SAYS {
        command.env_remove(name);
    }
    let Ok(mut child) = command.args(std::env::args_os().skip(1)).env(HANDED_OVER, "1").spawn() else {
        return false;
    };
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_millis(2500) {
        match child.try_wait() {
            // Ended already and well: it passed what was asked on to a store that
            // is running, as a second start does.
            Ok(Some(status)) if status.success() => return true,
            Ok(Some(_)) | Err(_) => {
                let _ = std::fs::create_dir_all(&dirs.cache);
                let _ = std::fs::write(bad_copy_note(dirs), newer.to_string_lossy().as_bytes());
                return false;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    true
}

/// What the person is told after a try to bring what runs Android apps up to date (`None`: it
/// failed). `told`: it was said before, since Crumpet Market was opened.
fn said_of_teacake(done: Option<Renewed>, announce: bool, told: bool) -> Option<slint::SharedString> {
    match done {
        Some(Renewed::NotNeeded | Renewed::Yes) => None,
        Some(Renewed::SystemsIsOld) => (announce || !told).then(|| l("Teacake, which runs your Android apps, is too old to keep them away from your saved passwords. Update it the way you installed it.")),
        Some(Renewed::StillOld) | None => announce.then(|| l("Teacake, which runs your Android apps, could not be updated. The next check for updates tries again.")),
    }
}

impl App {
    /// Update every library app that has an update waiting, one after another. A failure
    /// is reported and the rest carry on.
    pub fn update_all(self: &Arc<Self>, ui: &AppWindow) {
        self.start_updates(ui, false);
    }

    /// Every update there is, whoever installed the app: the library's own, then what
    /// the system's tools have waiting. Asked for by the person, so a password or an
    /// installer may appear.
    pub fn update_everything(self: &Arc<Self>, ui: &AppWindow) {
        // An earlier update left the system to repair (pacman's lock, a kernel's files):
        // nothing is begun over it, the system's own packages least of all (A13).
        if self.repair_wanted().is_some() {
            self.toast(ui, "Repair the system first: an earlier update did not finish.", true);
            return;
        }
        self.update_all(ui);
        let system = self.system_check.lock().unwrap().as_ref().is_some_and(|c| !c.pending.is_empty());
        // (Firmware too: this is the one button that is everything.)
        if system {
            self.update_system_part(ui, crate::device::SystemPart::Everything);
        }
        self.update_aur_packages(ui);
    }

    /// With "update apps automatically" on: install what the last check found, with
    /// nobody asked. Updates that need the person stay waiting in the Library.
    pub fn update_unattended(self: &Arc<Self>, ui: &AppWindow) {
        // Any app that updates by itself (the setting, or its own word).
        if self.state().any_updates_itself() && self.update_queue.lock().unwrap().is_empty() {
            self.start_updates(ui, true);
        }
    }

    /// How many updates the store had to leave for the person (a password, an
    /// installer), and whether Crumpet Market or the device waits for a restart.
    pub(crate) fn left_for_the_person(&self, ui: &AppWindow) -> (usize, bool, bool) {
        let apps = {
            let updates = self.updates.lock().unwrap();
            // Only what would have been updated with nobody asked: an app the person
            // keeps as it is, or updates by hand, is not waiting on anyone.
            let state = self.state();
            state
                .library
                .iter()
                .filter(|app| state.updates_itself(app))
                .filter(|app| matches!(updates.get(&app.id), Some(UpdateStatus::Available { .. })))
                .count()
        };
        let check = self.system_check.lock().unwrap().clone();
        // (Firmware is not something the store would have installed by itself.)
        let system = check
            .as_ref()
            .map(|c| c.pending.iter().filter(|p| p.manager != crumpet_fetch_install::os::Manager::Firmware).count())
            .unwrap_or(0);
        let device = check.as_ref().is_some_and(|c| c.restart_needed);
        let _ = ui;
        (apps + system, self.self_new.lock().unwrap().is_some(), device)
    }

    /// With "update apps automatically" on, when the store has done what it can by
    /// itself: say what is left for the person. With the window open they are asked,
    /// once each time it is opened, whether to finish now or later; with the store in
    /// the system tray, a notification says so instead.
    pub fn offer_to_finish(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if !self.state().any_updates_itself() || store.get_gate() != 0 {
            return;
        }
        // Still at it: asked when it has finished.
        if self.unattended.load(Ordering::SeqCst)
            || !store.get_updating_id().is_empty()
            || matches!(store.get_system_state(), 1 | 4)
            || store.get_checking_updates()
        {
            return;
        }
        // Asked once about everything, not about each half as it comes in: wait until
        // both the apps and the system have been looked at.
        let apps_unknown = self.last_checked.load(Ordering::SeqCst) == 0 && !self.looked_after().is_empty();
        let system_unknown = self.system_check.lock().unwrap().is_none() && !self.system.managers.is_empty();
        if apps_unknown || system_unknown {
            return;
        }
        let (updates, bilby, device) = self.left_for_the_person(ui);
        if updates == 0 && !bilby && !device {
            return;
        }
        let said = if updates > 0 {
            format!(
                "{} waiting for you to finish: a password, an installer or a restart is needed.",
                plural(updates, "update")
            )
        } else if bilby {
            "A newer Crumpet Market is installed. Restart Crumpet Market to start using it.".to_string()
        } else if self.restart_for() == crate::device::RESTART_REPAIR {
            crate::device::REPAIRED_RESTART.to_string()
        } else {
            "Updates installed. Restart this device to finish.".to_string()
        };
        if self.in_tray.load(Ordering::SeqCst) {
            let mut notified = self.notified.lock().unwrap();
            if *notified != said {
                (self.notifier)("Crumpet Market", &i18n::tr(&said));
                *notified = said;
            }
            return;
        }
        if self.offered.swap(true, Ordering::SeqCst) {
            return;
        }
        if updates > 0 {
            self.ask(ui, 1, "Updates are waiting for you", &said, Guarded::FinishUpdates);
            store.set_gate_no(l("Later"));
            store.set_gate_yes(l("Finish now"));
        } else if bilby {
            self.ask(ui, 1, "Crumpet Market is updated", &said, Guarded::RestartStore);
            store.set_gate_no(l("Later"));
            store.set_gate_yes(l("Restart Crumpet Market now"));
        } else {
            self.ask_restart_for_updates(ui);
        }
    }

    /// The window has been opened again from the system tray (or the store started a
    /// second time): what is waiting for the person is offered afresh.
    pub fn window_opened(self: &Arc<Self>, ui: &AppWindow) {
        // (Only where it had gone: one that was open may still be behind another.)
        #[cfg(not(target_os = "android"))]
        if self.in_tray.load(Ordering::SeqCst) {
            self.music_away(false);
        }
        self.in_tray.store(false, Ordering::SeqCst);
        self.offered.store(false, Ordering::SeqCst);
        self.offer_to_finish(ui);
        self.when_idle(ui);
    }

    /// The window has been closed and the store stays in the system tray.
    pub fn window_closed_to_tray(&self) {
        self.in_tray.store(true, Ordering::SeqCst);
        // (Not every system says that a window which is gone is no longer in front.)
        #[cfg(not(target_os = "android"))]
        self.music_away(true);
        // The PIN opened adult content for this sitting, and the sitting ends with
        // the window: whoever opens it next is asked again.
        self.adult_unlocked.store(false, Ordering::SeqCst);
    }

    /// Look for everything there is to update, as "update apps automatically" does when
    /// the store opens and every few hours after: apps, Crumpet Market itself and the system.
    pub fn check_everything(self: &Arc<Self>, ui: &AppWindow) {
        self.check_updates(ui, false);
        self.check_store_update(ui);
        self.check_system(ui, false);
    }

    pub(crate) fn start_updates(self: &Arc<Self>, ui: &AppWindow, unattended: bool) {
        if !ui.global::<Store>().get_updating_id().is_empty() {
            return;
        }
        let waiting: Vec<String> = {
            let updates = self.updates.lock().unwrap();
            let state = self.state();
            state
                .library
                .iter()
                .filter(|app| matches!(updates.get(&app.id), Some(UpdateStatus::Available { .. })))
                // With nobody asked, only the apps that update by themselves.
                .filter(|app| !unattended || state.updates_itself(app))
                // (Nor one that turned out to need a yes: see `ask_about_replacing`.)
                .filter(|app| !unattended || !self.left_for_a_yes.lock().unwrap().contains(&app.id))
                .map(|app| app.id.clone())
                .collect()
        };
        self.unattended.store(unattended, Ordering::SeqCst);
        *self.update_queue.lock().unwrap() = waiting.into();
        self.update_next(ui);
    }

    /// Start the next queued update, if any and if nothing is running. (Nor while an
    /// update's own page asks something: that is answered first.)
    pub(crate) fn update_next(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        while store.get_updating_id().is_empty()
            && store.get_install_state() != 1
            && self.installing.lock().unwrap().is_none()
            && self.install_when_loaded.lock().unwrap().is_none()
            && !self.asking_of_the_page()
        {
            let Some(id) = self.update_queue.lock().unwrap().pop_front() else {
                // The store's own round is over: what it had to leave is the person's.
                if self.unattended.swap(false, Ordering::SeqCst) {
                    self.offer_to_finish(ui);
                }
                // Then what is to be built from the AUR.
                if !self.aur_queue.lock().unwrap().is_empty() {
                    return self.update_next_aur(ui);
                }
                // A restart into a newer Crumpet Market waited for the round to be over.
                self.when_idle(ui);
                return;
            };
            self.update_app(ui, &id);
        }
    }

    /// Update a library app in place: look up its newest release for this device and
    /// install the best option, without leaving the Library page.
    pub fn update_app(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        // (An update would put back what is just being taken off.)
        if self.is_leaving(id) {
            return;
        }
        if self.updated_elsewhere(ui, id) {
            return;
        }
        let store = ui.global::<Store>();
        // Not the store's own: the tool that installed it is asked to update it.
        if let Some(waiting) = self.outside_update(id) {
            return self.update_outside(ui, id, waiting);
        }
        if store.get_install_state() == 1
            || !store.get_updating_id().is_empty()
            || self.installing.lock().unwrap().is_some()
        {
            // Something is downloading: this update takes its turn after it.
            let mut queue = self.update_queue.lock().unwrap();
            if self.state.lock().unwrap().installed(id).is_some() && !queue.iter().any(|waiting| waiting == id) {
                queue.push_back(id.to_string());
            }
            return;
        }
        let Some(app_id) = AppId::parse(id) else { return };
        let Some(entry) = self.state.lock().unwrap().installed(id).cloned() else { return };
        store.set_updating_id(id.into());
        store.set_install_progress(0.0);
        let id = id.to_string();
        let asked = app_id.clone();
        let version = entry.version.clone();
        self.job(
            move |app| {
                let catalog = app.catalog();
                // (By the version it is: a project that releases several programs has this
                // one's next, not another's.)
                let details = catalog.details_for(&app_id, Some(&version)).map_err(|e| e.to_string())?;
                // Who publishes it and what its build does now, as a page finds it.
                let seen = catalog.seen_now(&details.summary);
                Ok::<_, String>((details, seen))
            },
            move |app, ui, result| {
                let store = ui.global::<Store>();
                let fail = |message: String| {
                    store.set_updating_id(SharedString::new());
                    app.toast(ui, &message, true);
                    app.update_next(ui);
                };
                let (details, seen) = match result {
                    Ok(found) => found,
                    Err(e) => return fail(format!("Couldn't update {}: {e}", entry.name)),
                };
                let Some(release) = details.release.clone().filter(|r| !r.options.is_empty()) else {
                    return fail(format!("{} no longer has a file for this device", entry.name));
                };
                // Its project was renamed since: its entry follows it there first, so that
                // the update is this app's and not a second one's. Where an earlier
                // version made that second one, the two are one now, and may already
                // be the newest.
                let (id, entry) = match app.follow_rename(ui, &asked, &details.summary.id) {
                    true => {
                        let id = details.summary.id.to_string();
                        let entry = app.state().installed(&id).cloned().unwrap_or(entry);
                        if !crumpet_fetch::version::is_newer(&release.version, &entry.version) {
                            app.updates.lock().unwrap().insert(id, UpdateStatus::UpToDate);
                            store.set_updating_id(SharedString::new());
                            app.refresh(ui);
                            return app.update_next(ui);
                        }
                        store.set_updating_id(id.as_str().into());
                        (id, entry)
                    }
                    false => (id, entry),
                };
                // An AppImage found on the computer is updated with an AppImage, to go
                // over the file the person keeps, whatever else would suit this device.
                let option = (!entry.found_at.is_empty())
                    .then(|| release.options.iter().position(|o| o.plan.action == install::Action::PlaceAppImage))
                    .flatten()
                    .unwrap_or(0);
                let quiet = app.unattended.load(Ordering::SeqCst);
                // A list on the person's network that came over plain http could have
                // been changed on the way: what it offers waits for the person.
                let plain_list = details.summary.id.source == crumpet_fetch::model::SourceKind::Own && {
                    let list = details.summary.id.key.split('/').next().unwrap_or_default().to_string();
                    app.state().settings.own_sources.iter().any(|source| {
                        crumpet_fetch::source::own::slug(&source.name) == list && source.url.starts_with("http://")
                    })
                };
                // Nor what comes over plain http itself, with nothing to check it against.
                let open_to_change = plain_list || release.options[option].asset.may_be_changed_on_the_way();
                if quiet && (open_to_change || !install::unattended_update(&release.options[option].plan, &entry)) {
                    // It needs the person: it stays waiting in the Library.
                    store.set_updating_id(SharedString::new());
                    return app.update_next(ui);
                }
                // The checks an install from its page makes, made here, since this
                // update does not go through its page.
                let changes = entry
                    .seen
                    .as_ref()
                    .map(|before| crumpet_fetch::guard::changes(details.summary.id.source, before, &seen))
                    .unwrap_or_default();
                let needs_pin = !quiet && app.needs_pin_to_install(&format!("install:{id}"));
                if !changes.is_empty() || needs_pin {
                    store.set_updating_id(SharedString::new());
                    if quiet {
                        app.toast(ui, &format!("{} was not updated by itself: it has changed since you installed it. Open its page to decide.", entry.name), true);
                        return app.update_next(ui);
                    }
                    // Asked by the person: its page opens, and asks there.
                    *app.install_when_loaded.lock().unwrap() = Some(id.clone());
                    return app.open(ui, &id);
                }
                // Handed straight to the install: the page that is open, whichever
                // app's it is, is left as it is.
                // (Of a project that publishes several apps, by its own name, where it was
                // kept under the project's until its page was its own.)
                let name = match details.summary.id.program() {
                    Some(_) => details.summary.name.clone(),
                    None => app.library_card(&entry).name.to_string(),
                };
                let waiting = Waiting {
                    option: release.options[option].clone(),
                    version: release.version.clone(),
                    index: option as i32,
                    name,
                    folder: None,
                    requirement: None,
                    lacks_fuse: false,
                    seen: Some(seen),
                    replaces: None,
                    got: Vec::new(),
                    unattended: quiet,
                    only_first: false,
                    updates: true,
                    details,
                };
                app.start_install(ui, waiting, true);
            },
        );
    }

    /// What is in the library and has its newer versions looked for here, with the version
    /// that it is.
    fn looked_after(&self) -> Vec<(AppId, String)> {
        let state = self.state();
        let library = state.shared.library.iter();
        library
            .filter(|a| !(self.kept_by.is_some() && is_own(self.store_app.as_ref(), &a.id)) && !a.without_updates())
            .filter_map(|a| Some((AppId::parse(&a.id)?, a.version.clone())))
            .collect()
    }

    /// With the check for updates: what runs the Android apps is brought up to date, in the
    /// background, where there are any. (Else it would stay as old as the last app that was
    /// installed.) See [`App::tell_of_teacake`] for where that fails.
    fn renew_teacake(self: &Arc<Self>, announce: bool) {
        if !self.real_device || !self.android_possible {
            return;
        }
        // (Also where one is under way: whoever asks now is told what comes of it.)
        self.teacake_asked.fetch_or(announce, Ordering::SeqCst);
        if self.teacake_coming.swap(true, Ordering::SeqCst) {
            return;
        }
        self.job(
            |app| {
                let http = app.catalog().http();
                teacake::renew(http.as_ref(), &app.dirs, &mut |_, _| true)
            },
            |app, ui, done| {
                *app.teacake_came.lock().unwrap() = Some(done.ok());
                app.teacake_coming.store(false, Ordering::SeqCst);
                app.tell_of_teacake(ui);
            },
        );
    }

    /// Where what runs the Android apps stayed old, say so: to whoever asked for the check, and
    /// where only the person can change it, once to anyone. Said when both this and the check
    /// of the apps are over, since the last word of the two is the one that is read.
    fn tell_of_teacake(&self, ui: &AppWindow) {
        if self.teacake_coming.load(Ordering::SeqCst) || ui.global::<Store>().get_checking_updates() {
            return;
        }
        let Some(done) = self.teacake_came.lock().unwrap().take() else { return };
        let asked = self.teacake_asked.swap(false, Ordering::SeqCst);
        let Some(said) = said_of_teacake(done, asked, self.teacake_told.load(Ordering::SeqCst)) else { return };
        if done == Some(Renewed::SystemsIsOld) {
            self.teacake_told.store(true, Ordering::SeqCst);
        }
        if self.in_tray.load(Ordering::SeqCst) {
            (self.notifier)("Crumpet Market", &said);
        } else {
            self.toast(ui, &said, true);
        }
    }

    pub fn check_updates(self: &Arc<Self>, ui: &AppWindow, announce: bool) {
        self.renew_proton();
        self.renew_teacake(announce);
        let store = ui.global::<Store>();
        let apps = self.looked_after();
        if store.get_checking_updates() {
            return;
        }
        let library = self.state().shared.library.clone();
        if apps.is_empty() {
            if announce && !library.is_empty() && self.system.managers.is_empty() {
                self.toast(ui, "There is nothing to check for updates.", false);
            }
            return;
        }
        // (Of an app nobody looks at, nobody says that it is up to date.)
        let not_all = library.iter().any(InstalledApp::without_updates);
        store.set_checking_updates(true);
        let work_apps = apps.clone();
        self.job(
            move |app| app.catalog().check_updates(&work_apps),
            move |app, ui, statuses| {
                let available = statuses.iter().filter(|s| matches!(s, UpdateStatus::Available { .. })).count();
                let failed = statuses.iter().filter(|s| matches!(s, UpdateStatus::Unknown(_))).count();
                // Not one could be asked, for want of the internet: said as that.
                let offline = failed > 0
                    && statuses.iter().all(|s| match s {
                        UpdateStatus::Unknown(why) => crate::updates::sounds_offline(why),
                        _ => true,
                    });
                {
                    let mut updates = app.updates.lock().unwrap();
                    let state = app.state();
                    for ((id, _), status) in apps.iter().zip(statuses) {
                        let id = id.to_string();
                        // A version the person chose to skip is not announced again.
                        let skipped = state.installed(&id).map(|a| a.skipped_version.clone()).unwrap_or_default();
                        // Nor is any version, for an app the person keeps where it is.
                        let held = state.installed(&id).is_some_and(|a| a.held);
                        let status = match status {
                            UpdateStatus::Available { .. } if held => UpdateStatus::UpToDate,
                            UpdateStatus::Available { version, .. } if version == skipped => UpdateStatus::UpToDate,
                            other => other,
                        };
                        updates.insert(id, status);
                    }
                }
                // (Not when nothing could be asked for want of the internet: "Last
                // checked just now" said so over a check that never happened.)
                if !offline {
                    app.last_checked.store(now_unix(), Ordering::SeqCst);
                }
                ui.global::<Store>().set_checking_updates(false);
                app.refresh(ui);
                if announce {
                    let message = match (available, failed) {
                        (0, _) if offline => "Couldn't check for updates: no internet connection.".to_string(),
                        (0, 0) if not_all => "No updates found".to_string(),
                        // (Of the apps: the system's own are said on its card.)
                        (0, 0) if !app.system.managers.is_empty() => "Your apps are up to date".to_string(),
                        (0, 0) => "Everything is up to date".to_string(),
                        (0, f) => format!("Couldn't check {}", plural(f, "app")),
                        (n, _) => format!("{} available", plural(n, "update")),
                    };
                    app.toast(ui, &message, available == 0 && failed > 0);
                }
                app.tell_of_teacake(ui);
                app.update_unattended(ui);
            },
        );
    }

    /// Is the copy of `id` that is here the one in the system's own image (Crumpet Browser
    /// on Crumpet OS), and not one the person put beside it before?
    pub(crate) fn is_part_of_system(&self, id: &str) -> bool {
        AppId::parse(id).is_some_and(|app| self.catalog().is_built_in(&app)) && self.state().installed(id).is_none()
    }

    /// Whether something else keeps the copy of `id` that is here up to date: Crumpet
    /// Market itself where a package brought it, or an app that is part of the system.
    /// Then that is said, and nothing is fetched to stand beside it.
    pub(crate) fn updated_elsewhere(&self, ui: &AppWindow, id: &str) -> bool {
        if self.is_part_of_system(id) {
            let name = AppId::parse(id).and_then(|app| self.catalog().built_in_name(&app)).unwrap_or_default();
            self.toast(ui, &format!("{name} is part of this system and is updated with it."), false);
            return true;
        }
        if self.kept_by.is_none() || !is_own(self.store_app.as_ref(), id) {
            return false;
        }
        let said = ui.global::<crate::SettingsWords>().get_kept_by();
        self.toast(ui, &said, false);
        true
    }

    /// Is there a newer release of the store itself with a file for this device? One
    /// request, and quiet: the answer appears in Settings.
    pub fn check_store_update(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        let Some(id) = self.store_app.clone().filter(|_| self.kept_by.is_none()) else { return };
        self.job(
            move |app| app.catalog().check_update(&id, env!("CARGO_PKG_VERSION")),
            |_app, ui, status| {
                let version = match status {
                    UpdateStatus::Available { version, .. } => version,
                    // Up to date, nothing for this device, or could not be checked: say nothing.
                    _ => String::new(),
                };
                show_store_update(ui, version);
            },
        );
    }

    /// `from` answered as `to`: its project was renamed. Its entry in the library, its
    /// place among the favourites and its entry in the app menu go by the new name
    /// from now on (see `Library::follow_rename`). Says whether there was one.
    pub(crate) fn follow_rename(&self, ui: &AppWindow, from: &AppId, to: &AppId) -> bool {
        let (old, new) = (from.to_string(), to.to_string());
        if !self.state().follow_rename(from, to) {
            return false;
        }
        self.update_state(ui, |state| {
            state.follow_rename(from, to);
        });
        install::rename_menu_entry(&self.dirs, &old, &new);
        {
            // What was found for it under the old name is still so.
            let mut updates = self.updates.lock().unwrap();
            if let (Some(found), None) = (updates.get(&old).cloned(), updates.get(&new)) {
                updates.insert(new.clone(), found);
            }
            updates.remove(&old);
        }
        // What waits for its turn, and what waits for a yes, waits by the new name.
        for waiting in self.update_queue.lock().unwrap().iter_mut().filter(|id| id.eq_ignore_ascii_case(&old)) {
            *waiting = new.clone();
        }
        if self.left_for_a_yes.lock().unwrap().remove(&old) {
            self.left_for_a_yes.lock().unwrap().insert(new.clone());
        }
        let failed = self.failed_away.lock().unwrap().remove(&old.to_lowercase());
        if let Some(told) = failed {
            self.failed_away.lock().unwrap().insert(new.to_lowercase(), told);
        }
        self.clear_left_behind(ui);
        true
    }

    /// Take away the files that were left behind when two entries in the library
    /// turned out to be one app (see `install::clear_left_behind`).
    pub(crate) fn clear_left_behind(&self, ui: &AppWindow) {
        let mut state = self.state();
        // Crumpet Market's own file from before its last update goes once the new one has
        // started, and that is the one running now. Until then it is the way back. (Where
        // which file is running is not known, there is no telling, and it goes.)
        for own in state.library.iter_mut().filter(|app| is_own(self.store_app.as_ref(), &app.id)) {
            let running = self.self_program.as_ref().is_none_or(|program| {
                own.path.as_deref().is_some_and(|path| std::path::Path::new(path) == program.as_path())
            });
            if !running {
                own.left_behind.clear();
            }
        }
        if state.library.iter().all(|app| app.left_behind.is_empty()) {
            return;
        }
        let done = install::clear_left_behind(&self.dirs, &state, self.self_program.as_deref());
        if !done.is_empty() {
            self.update_state(ui, |state| state.forget_left_behind(&done));
        }
    }

    /// The store is an app like any other and is, plainly, installed: it is kept in
    /// the library at the version that is running, so that it is listed, marked
    /// installed wherever it is shown, and offered updates like the rest.
    pub(crate) fn note_self(&self, ui: &AppWindow) {
        let Some(id) = self.store_app.clone() else { return };
        // An earlier version recorded its own update as a second app, once its
        // repository was renamed. The two are one now: written down first, since an
        // older copy goes by the file to find the newest, and then the old file goes.
        if crumpet_fetch::library::Library::unsettled(&self.state_path.library) {
            self.update_state(ui, |_| {});
        }
        self.clear_left_behind(ui);
        let running = format!("v{}", env!("CARGO_PKG_VERSION"));
        let program = self.self_program.as_ref().map(|path| path.display().to_string());
        // Nothing to note when the record already says this version, or names a newer
        // copy the store placed that is still there: then an older copy is running
        // (the update was put off until later) and the record of the newer one stands.
        let unchanged = self.state.lock().unwrap().installed(&id.to_string()).is_some_and(|own| {
            let placed =
                own.store_managed && own.path.as_deref().is_some_and(|path| std::path::Path::new(path).is_file());
            own.version == running || (placed && crumpet_fetch::version::is_newer(&own.version, &running))
        });
        // An earlier version could write the store's name over another app's when that
        // app was updated from the Library: "Bilby" or "Crumpet Store", as the store was
        // called then. Such
        // an entry gets its own name back.
        let own_id = id.to_string();
        let misnamed = |app: &InstalledApp| {
            matches!(app.name.as_str(), "Bilby" | "Crumpet Store" | "Crumpet Market") // (not shown)
                && !app.id.eq_ignore_ascii_case(&own_id)
                && AppId::parse(&app.id).is_some_and(|id| {
                    id.source.is_forge()
                        && !["/Bilby", "/Crumpet-Store", "/Crumpet-Market"].iter().any(|name| id.key.ends_with(name)) // (not shown)
                })
        };
        let renamed: Vec<InstalledApp> =
            self.state.lock().unwrap().library.iter().filter(|a| misnamed(a)).cloned().collect();
        if !renamed.is_empty() {
            self.update_state(ui, |state| {
                for app in state.library.iter_mut().filter(|a| misnamed(a)) {
                    app.name = app.id.rsplit('/').next().unwrap_or(&app.id).to_string();
                }
            });
            for app in renamed {
                let name = app.id.rsplit('/').next().unwrap_or(&app.id).to_string();
                if let (true, Some(path)) = (app.store_managed, app.path.as_deref().map(PathBuf::from)) {
                    if path.exists() {
                        let _ = install::add_menu_entry(&self.dirs, &app.id, &name, &path);
                    }
                }
            }
        }
        if unchanged {
            return;
        }
        self.update_state(ui, |state| {
            let text = id.to_string();
            match state.library.iter_mut().find(|app| app.id.eq_ignore_ascii_case(&text)) {
                // A newer copy is running than the one last noted.
                Some(own) => {
                    own.version = running.clone();
                    own.skipped_version.clear();
                    // And it is the file that is running, not the one an older version
                    // was in: an older copy hands over to the file named here, and was
                    // sent to a still older one by its new version number.
                    if let Some(program) = program.as_ref().filter(|program| Some(*program) != own.path.as_ref()) {
                        own.path = Some(program.clone());
                        own.store_managed = std::path::Path::new(program).starts_with(&self.dirs.applications);
                        own.bytes = 0;
                        own.sha256.clear();
                    }
                }
                None => {
                    let mut summary = AppSummary::new(id.clone(), "Crumpet Market");
                    summary.author = "This store".to_string();
                    summary.summary = "The app store you are using.".to_string();
                    let mut own = InstalledApp::new(&summary, &running, "", "", now_unix());
                    own.path = program.clone();
                    state.library.push(own);
                }
            }
        });
    }

    /// Look for a newer Crumpet Market because the person asked, and say what was found.
    pub fn check_store_update_now(self: &Arc<Self>, ui: &AppWindow) {
        // Built into the system: a newer one comes with the system's next update.
        if self.kept_by == Some(KeptBy::Image) {
            ui.global::<Store>().set_page(4);
            return self.check_system(ui, true);
        }
        if self.updated_elsewhere(ui, self.store_app.as_ref().map(AppId::to_string).as_deref().unwrap_or_default()) {
            return;
        }
        let Some(id) = self.store_app.clone() else { return };
        self.toast(ui, "Looking for a newer Crumpet Market…", false);
        self.job(
            move |app| app.catalog().check_update(&id, env!("CARGO_PKG_VERSION")),
            |app, ui, status| {
                let have = env!("CARGO_PKG_VERSION");
                let (version, message, bad) = match status {
                    UpdateStatus::Available { version, .. } => {
                        let message = format!("Crumpet Market {version} is available. You have {have}.");
                        (version, message, false)
                    }
                    UpdateStatus::Unknown(why) => {
                        (String::new(), format!("Could not look for a newer Crumpet Market: {why}"), true)
                    }
                    _ => (String::new(), format!("Crumpet Market {have} is the newest version."), false),
                };
                show_store_update(ui, version);
                app.refresh(ui);
                app.toast(ui, &message, bad);
            },
        );
    }

    /// Whether the open app updates with nobody asked: 0 as Settings says, 1 always,
    /// 2 never.
    pub fn set_app_auto_update(self: &Arc<Self>, ui: &AppWindow, choice: i32) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let auto = match choice {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        // Letting an app install with nobody asked is what the PIN is for, here as in
        // Settings: with one set, "always" is chosen there, PIN in hand.
        if auto == Some(true) && !self.state().settings.pin_hash.is_empty() && !self.state().settings.auto_update {
            return self.toast(ui, "Switch on automatic updates in Settings first.", true);
        }
        let mut known = false;
        self.update_state(ui, |state| known = state.set_auto_update(&id, auto));
        if known {
            store.set_app_auto_update(choice.clamp(0, 2));
        }
    }

    /// Keep the open app at the version that is installed, or go back to being
    /// offered its updates.
    pub fn toggle_hold(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let held = !self.state().installed(&id).is_some_and(|app| app.held);
        let mut known = false;
        self.update_state(ui, |state| known = state.hold(&id, held));
        if !known {
            return;
        }
        store.set_held(held);
        if held {
            // What was waiting for it is no longer waiting.
            self.updates.lock().unwrap().insert(id, UpdateStatus::UpToDate);
            self.refresh(ui);
            self.toast(
                ui,
                "Kept at this version. Crumpet Market will not offer or install a newer one until you say so.",
                false,
            );
        } else {
            self.refresh(ui);
            self.check_updates(ui, false);
            self.toast(ui, "Updates for it are offered again.", false);
        }
    }

    /// Stop offering the update that is waiting for this app; the one after it is
    /// announced as usual.
    pub fn skip_update(&self, ui: &AppWindow, id: &str) {
        let waiting = self.updates.lock().unwrap().get(id).cloned();
        let Some(UpdateStatus::Available { version, .. }) = waiting else { return };
        let mut name = String::new();
        self.update_state(ui, |state| {
            if state.skip_version(id, &version) {
                name = state.installed(id).map(|a| a.name.clone()).unwrap_or_default();
            }
        });
        if name.is_empty() {
            return;
        }
        self.updates.lock().unwrap().insert(id.to_string(), UpdateStatus::UpToDate);
        self.refresh(ui);
        self.toast(ui, &format!("Skipping {name} {version}. You'll hear about the next one."), false);
    }

    /// Is something being installed, updated or waiting its turn? Leaving now would
    /// cut it off: a system update stopped half way can leave the system broken.
    pub(crate) fn working(&self, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        store.get_system_state() == 4
            || store.get_install_state() == 1
            || !store.get_updating_id().is_empty()
            || self.installing.lock().unwrap().is_some()
            || !self.update_queue.lock().unwrap().is_empty()
            || !self.aur_queue.lock().unwrap().is_empty()
            || self.install_when_loaded.lock().unwrap().is_some()
            || self.hidden_downloads.load(Ordering::SeqCst) > 0
            || !self.extras_fetching.lock().unwrap().is_empty()
    }

    /// Everything that was being installed has finished: what waited for that has
    /// its turn. A restart into the new Crumpet Market the person already said yes to
    /// happens now, and one they have yet to be asked about is asked now.
    pub(crate) fn when_idle(self: &Arc<Self>, ui: &AppWindow) {
        self.keep_awake(ui);
        if self.working(ui) {
            return;
        }
        if self.restart_when_idle.swap(false, Ordering::SeqCst) {
            *self.restart_to_ask.lock().unwrap() = None;
            return self.restart_into_new(ui);
        }
        // The apps first: Crumpet Market's own restart would forget them.
        if self.offer_to_reopen(ui) {
            return;
        }
        let asked = self.restart_to_ask.lock().unwrap().take();
        if let Some(version) = asked {
            // Another question is on screen: this one waits for it.
            if ui.global::<Store>().get_gate() != 0 {
                *self.restart_to_ask.lock().unwrap() = Some(version);
                return;
            }
            self.ask(
                ui,
                1,
                "Crumpet Market is updated",
                &format!("Crumpet Market {version} is installed. Restart Crumpet Market to start using it."),
                Guarded::RestartStore,
            );
            let store = ui.global::<Store>();
            store.set_gate_no(l("Later"));
            store.set_gate_yes(l("Restart Crumpet Market now"));
        }
    }

    /// Start the newer copy of the store that was just placed, and leave. Not while
    /// something is being installed: then it happens when that has finished.
    pub(crate) fn restart_into_new(&self, ui: &AppWindow) {
        if self.working(ui) {
            self.restart_when_idle.store(true, Ordering::SeqCst);
            self.toast(ui, "Crumpet Market will restart when what is being installed has finished.", false);
            return;
        }
        let Some(path) = self.self_new.lock().unwrap().clone() else { return };
        // The new copy must start as the store, not be taken for a second one of this.
        let _ = std::fs::remove_file(instance::note(&self.dirs.cache));
        match (self.launcher)(&path) {
            Ok(()) => {
                self.toast(ui, "Restarting into the new Crumpet Market…", false);
                if !self.inline {
                    let _ = slint::quit_event_loop();
                }
            }
            Err(e) => {
                self.toast(ui, &format!("The new Crumpet Market is installed but could not be started: {e}"), true)
            }
        }
    }

    /// A newer Crumpet Market is in place: restart into it now, or later? Asked once nothing
    /// else is being installed, so that the answer cannot cut an update off.
    pub(crate) fn ask_restart_bilby(self: &Arc<Self>, ui: &AppWindow, version: &str) {
        *self.restart_to_ask.lock().unwrap() = Some(version.to_string());
        self.when_idle(ui);
    }
}

/// Say in Settings that a newer store is available (`""`: none).
fn show_store_update(ui: &AppWindow, version: String) {
    ui.global::<Store>().set_store_update(version.into());
}

/// The names the store's own repository goes by: the one it has, and the one it is to
/// have.
const OWN_NAMES: [&str; 2] = ["/Crumpet-Store", "/Crumpet-Market"]; // (not shown)

/// Is the program running the copy Crumpet Market's Windows installer put in place
/// (`%LOCALAPPDATA%\Programs\Crumpet Market`)? Its own update runs that installer
/// again, silently; a copy anywhere else (one started from its download) has the
/// installer opened for the person instead.
pub(crate) fn installed_copy(program: Option<&std::path::Path>, local_app_data: Option<&std::path::Path>) -> bool {
    let (Some(program), Some(local)) = (program, local_app_data) else { return false };
    // Part by part, in any case: Windows takes / and \ alike, and ignores case.
    let folder = local.join("Programs").join("Crumpet Market"); // (not shown)
    let parts = |path: &std::path::Path| {
        path.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>()
    };
    program.parent().is_some_and(|parent| parts(parent) == parts(&folder))
}

/// Is `id` the store's own listing, `own`? Under either of its repository's names. The
/// repository is to be renamed Crumpet-Market, and GitHub answers a request for a
/// renamed repository under its new name: asked for `OnCrumpet/Crumpet-Store`, the
/// listing then comes back as `OnCrumpet/Crumpet-Market`, while `own` and the
/// library's record of the store still give the old name. Without this, the store
/// would stop knowing its own listing: it would lose its own picture and its place
/// among the installed apps, and its own update would not be held to its signed
/// build record.
pub(crate) fn is_own(own: Option<&AppId>, id: &str) -> bool {
    let Some(own) = own else { return false };
    // Asked of every tile each time pictures arrive: most are told apart by their last
    // letters, without writing either name out.
    let ends = |with: &str| {
        let at = id.len().wrapping_sub(with.len());
        id.get(at..).is_some_and(|end| end.eq_ignore_ascii_case(with))
    };
    if !ends(&own.key) && !OWN_NAMES.iter().any(|name| ends(name)) {
        return false;
    }
    let own = own.to_string();
    match OWN_NAMES.iter().find_map(|name| own.strip_suffix(name)) {
        Some(base) => OWN_NAMES.iter().any(|name| id.eq_ignore_ascii_case(&format!("{base}{name}"))),
        None => id.eq_ignore_ascii_case(&own),
    }
}

/// Does why something could not be asked mean there was no internet? By the words
/// Fetch uses for it (`told::NO_INTERNET`, and "Check your internet connection"
/// where a host could not be reached).
pub(crate) fn sounds_offline(why: &str) -> bool {
    const UNREACHED: &str = "Check your internet connection"; // (not shown)
    why.contains(crumpet_fetch::told::NO_INTERNET) || why.contains(UNREACHED)
}

#[cfg(test)]
mod tests {

    /// What nobody asked for and mends itself is not worth a word; that saved passwords can be
    /// read, and only the person can change it, is worth one.
    #[test]
    fn a_teacake_that_stays_old_is_told_to_whoever_can_do_something() {
        use super::{said_of_teacake as said, Renewed};
        for done in [Renewed::NotNeeded, Renewed::Yes] {
            assert_eq!(said(Some(done), true, false), None);
        }
        for done in [Some(Renewed::StillOld), None] {
            assert!(said(done, false, false).is_none() && said(done, true, true).is_some());
        }
        let old = Some(Renewed::SystemsIsOld);
        assert!(
            said(old, false, false).is_some() && said(old, false, true).is_none() && said(old, true, true).is_some()
        );
    }

    #[test]
    fn only_the_copy_in_crumpet_os_s_own_image_is_updated_with_it() {
        use crumpet_fetch::platform::LinuxFamily;
        let built_in = Some(std::path::Path::new("/usr/lib/crumpet-market/crumpet-market"));
        let own = Some(LinuxFamily::CrumpetOs);
        assert!(super::in_the_image(&own, false, built_in));
        assert!(super::in_the_image(&own, true, None), "the demo's");
        let downloaded = Some(std::path::Path::new("/var/home/someone/Applications/crumpet-market.AppImage"));
        assert!(!super::in_the_image(&own, false, downloaded) && !super::in_the_image(&own, false, None));
        assert!(!super::in_the_image(&Some(LinuxFamily::Arch), false, built_in), "a package there");
        assert!(!super::in_the_image(&None, true, built_in));
    }

    #[test]
    fn a_copy_a_package_manager_put_in_place_is_left_to_it() {
        use super::{kept_by, KeptBy};
        use crumpet_fetch::platform::LinuxFamily;
        use std::path::Path;
        let arch = Some(LinuxFamily::Arch);
        let packaged = Some(Path::new("/usr/lib/crumpet-market/crumpet-market"));
        assert_eq!(kept_by(&arch, false, packaged), Some(KeptBy::Package));
        assert_eq!(kept_by(&Some(LinuxFamily::CrumpetOs), false, packaged), Some(KeptBy::Image));
        for own in ["/home/ann/Applications/crumpet-market.AppImage", "/usr/local/bin/crumpet-market"] {
            assert_eq!(kept_by(&arch, false, Some(Path::new(own))), None, "{own}");
        }
        assert_eq!(kept_by(&arch, false, None), None);
        // Scoop, by what it writes beside the program, in its newer and its older way.
        let root = std::env::temp_dir().join(format!("crumpet-kept-by-{}", std::process::id()));
        for (version, files) in [("new", &["scoop-install.json"][..]), ("old", &["install.json", "manifest.json"][..])]
        {
            let folder = root.join(version);
            std::fs::create_dir_all(&folder).unwrap();
            let program = folder.join("crumpet-market.exe");
            assert_eq!(kept_by(&None, false, Some(&program)), None, "one unpacked by hand");
            for file in files {
                std::fs::write(folder.join(file), "{}").unwrap();
            }
            assert_eq!(kept_by(&None, false, Some(&program)), Some(KeptBy::Scoop), "{version}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_copy_windows_installer_put_in_place_updates_itself_silently() {
        use std::path::Path;
        let local = Path::new("C:/Users/lab/AppData/Local");
        let installed = Path::new("C:/Users/lab/AppData/Local/Programs/Crumpet Market/crumpet-market.exe");
        assert!(super::installed_copy(Some(installed), Some(local)));
        let shouted = Path::new("C:/Users/lab/AppData/Local/Programs/CRUMPET MARKET/crumpet-market.exe");
        assert!(super::installed_copy(Some(shouted), Some(local)), "Windows' names ignore case");
        let downloaded = Path::new("C:/Users/lab/Downloads/crumpet-market-v0.10.1-x86_64-windows.exe");
        assert!(!super::installed_copy(Some(downloaded), Some(local)), "one run from its download is left alone");
        assert!(!super::installed_copy(None, Some(local)) && !super::installed_copy(Some(installed), None));
    }
    /// A newer copy that ends at once with an error did not take over, and that is
    /// remembered; one that ends well, or is still running a moment later, did.
    #[cfg(unix)]
    #[test]
    fn a_newer_copy_that_does_not_start_is_not_handed_over_to() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("crumpet-handover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut dirs = super::Dirs::for_current_user();
        dirs.cache = root.join("cache");
        let copy = |name: &str, does: &str| {
            let path = root.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{does}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let note = super::bad_copy_note(&dirs);
        assert!(super::hand_over_to(&copy("passes-on", "exit 0"), &dirs) && !note.exists());
        assert!(super::hand_over_to(&copy("opens", "sleep 4"), &dirs) && !note.exists());
        let broken = copy("broken", "exit 1");
        assert!(!super::hand_over_to(&broken, &dirs));
        assert_eq!(std::fs::read_to_string(&note).unwrap(), broken.to_string_lossy());
        assert!(!super::hand_over_to(&root.join("not-there"), &dirs));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The store knows its own listing under its repository's new name as well.
    #[test]
    fn the_stores_listing_is_its_own_under_either_name() {
        let own = super::AppId::new(super::SourceKind::GitHub, "OnCrumpet/Crumpet-Store");
        assert!(super::is_own(Some(&own), "github:OnCrumpet/Crumpet-Store"));
        assert!(super::is_own(Some(&own), "github:OnCrumpet/Crumpet-Market"));
        assert!(super::is_own(Some(&own), "github:oncrumpet/crumpet-market"));
        assert!(!super::is_own(Some(&own), "github:someone/Crumpet-Market"));
        assert!(!super::is_own(Some(&own), "github:OnCrumpet/Crumpet-Browser"));
        assert!(!super::is_own(None, "github:OnCrumpet/Crumpet-Store"));
        let stand_in = super::AppId::new(super::SourceKind::GitHub, "demo/store");
        assert!(super::is_own(Some(&stand_in), "github:demo/store"));
        assert!(!super::is_own(Some(&stand_in), "github:demo/Crumpet-Market"));
    }
}
