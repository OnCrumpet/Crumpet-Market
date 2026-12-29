//! Changing what Crumpet OS is made of: Arch's own packages added to it and taken away,
//! everything moved to Arch's newest, and back to what was tested. Crumpet Fetch does it
//! (`os::change_system`); every change is asked about in one place, [`App::ask_change`].

use crate::device::UpdateLog;
use crate::gate::Guarded;
use crate::text::{counted, l};
use crate::{App, AppWindow, Store, SystemPackage, i18n};
use crumpet_fetch::arch_packages::{self, ArchPackage};
use crumpet_fetch_install::os::{self, Change, Changes, HeldBack};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// What a search for packages is told and shows, in `Store.system-search-state`.
const NOTHING_ASKED: i32 = 0;
const LOOKING: i32 = 1;
const FOUND: i32 = 2;

/// A tested update that is out and does not go together with what the person added, where
/// the way past it can be taken now.
pub(crate) fn held_back(check: &os::Check) -> Option<HeldBack> {
    let changes = check.changes.as_ref().filter(|changes| changes.not_now.is_none())?;
    let held = changes.held_back.clone()?;
    // One after it is out: that one may fit, and is offered like any other.
    let other = check.pending.iter().any(|p| p.manager == os::Manager::CrumpetOs && p.to != held.version);
    (!other).then_some(held)
}

/// The words on the button that takes that way.
pub(crate) fn way_past(held: &HeldBack) -> &'static str {
    match held.packages.is_empty() {
        true => "Update without your changes",
        false => "Remove and update",
    }
}

/// What an update held back means for the person, before the system's own reason.
pub(crate) fn held_back_words(held: &HeldBack) -> Vec<String> {
    let first = match held.packages.is_empty() {
        true => i18n::tr("Version {} does not go together with your changes to the system."),
        false => i18n::tr("Version {} does not go together with what you added: {}."),
    };
    vec![
        first.replacen("{}", &held.version, 1).replacen("{}", &held.packages.join(", "), 1),
        i18n::tr("Until that is settled, this device gets no system updates, security fixes among them."),
        i18n::tr(&held.why),
    ]
}

impl App {
    /// What can be changed, and what was, for Settings › Updates.
    pub(crate) fn show_changes(&self, ui: &AppWindow, changes: Option<&Changes>) {
        let store = ui.global::<Store>();
        store.set_system_changeable(changes.is_some());
        let Some(changes) = changes else { return };
        store.set_system_changed(changes.any());
        store.set_system_not_now(l(changes.not_now.unwrap_or_default()));
        let version = |text: &str| i18n::tr(&text.replacen("{}", &changes.tested, 1));
        // (The version and the count are sentences of their own: a text is found in the
        // other languages by one number, not two.)
        let made_of = match (changes.newest, changes.packages.len() as u64) {
            (false, 0) => version("This is the tested system, version {}, with nothing changed."),
            (false, n) => format!(
                "{} {}",
                version("This is the tested system, version {}."),
                i18n::tr(&counted(n, "You added {n} package to it.", "You added {n} packages to it."))
            ),
            (true, _) => version(
                "Everything is as new as Arch Linux had it when you changed it. Nobody tested these versions together. The tested system underneath is version {}.",
            ),
        };
        store.set_system_made_of(made_of.into());
        let added: Vec<SharedString> = changes.packages.iter().map(|name| name.as_str().into()).collect();
        // Only where it is news: a list made anew takes the keyboard's place away.
        if store.get_system_added().iter().ne(added.iter().cloned()) {
            store.set_system_added(ModelRc::new(VecModel::from(added)));
        }
    }

    /// Look for packages in Arch's own repositories. What was chosen before stays, first.
    pub fn search_system_packages(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        let store = ui.global::<Store>();
        let words = words.trim().to_string();
        *self.system_words.lock().unwrap() = words.clone();
        store.set_system_words(words.as_str().into());
        store.set_system_search_note(SharedString::new());
        if words.is_empty() {
            self.show_system_packages(ui, Vec::new());
            store.set_system_search_state(NOTHING_ASKED);
            return;
        }
        store.set_system_search_state(LOOKING);
        self.job(
            move |app| {
                let found = arch_packages::search(app.catalog().http().as_ref(), &words);
                (words, found)
            },
            |app, ui, (words, found)| {
                // Other words were typed meanwhile: their answer is the one to show.
                if *app.system_words.lock().unwrap() != words {
                    return;
                }
                let store = ui.global::<Store>();
                store.set_system_search_state(FOUND);
                match found {
                    Ok(found) => {
                        if found.is_empty() {
                            store.set_system_search_note(l("Arch Linux has no package like that."));
                        }
                        app.show_system_packages(ui, found);
                    }
                    Err(e) => {
                        app.show_system_packages(ui, Vec::new());
                        store.set_system_search_note(l(e.told("").summary));
                    }
                }
            },
        );
    }

    fn show_system_packages(&self, ui: &AppWindow, found: Vec<ArchPackage>) {
        let store = ui.global::<Store>();
        let mut rows: Vec<SystemPackage> = store.get_system_found().iter().filter(|row| row.chosen).collect();
        for package in found {
            if rows.iter().any(|row| row.name == package.name.as_str()) {
                continue;
            }
            rows.push(SystemPackage {
                added: store.get_system_added().iter().any(|name| name == package.name.as_str()),
                name: package.name.into(),
                version: package.version.into(),
                about: package.summary.into(),
                chosen: false,
            });
        }
        store.set_system_found(ModelRc::new(VecModel::from(rows)));
    }

    /// Choose a package that was found, or leave it out again. Several are added at once:
    /// each change makes a whole version of the system, and wants a restart.
    pub fn choose_system_package(&self, ui: &AppWindow, name: &str) {
        let store = ui.global::<Store>();
        let rows = store.get_system_found();
        let at = rows.iter().position(|row| row.name == name && !row.added);
        if let Some((at, mut row)) = at.and_then(|at| Some((at, rows.row_data(at)?))) {
            row.chosen = !row.chosen;
            rows.set_row_data(at, row);
        }
        store.set_system_chosen(rows.iter().filter(|row| row.chosen).count() as i32);
    }

    /// Those chosen, as the change that adds them.
    pub(crate) fn chosen_packages(&self, ui: &AppWindow) -> Vec<String> {
        ui.global::<Store>().get_system_found().iter().filter(|row| row.chosen).map(|row| row.name.into()).collect()
    }

    /// Every change to the system is asked about here and nowhere else, whatever button
    /// it came from: first the PIN, where this device has one for what is installed.
    pub(crate) fn ask_change(&self, ui: &AppWindow, change: Change) {
        let store = ui.global::<Store>();
        let changes = self.system_check.lock().unwrap().as_ref().and_then(|check| check.changes.clone());
        let Some(changes) = changes else { return };
        if matches!(store.get_system_state(), 1 | 4) {
            return self.toast(ui, "The system is being looked at or updated. Try again when that has finished.", true);
        }
        if let Some(why) = changes.not_now {
            return self.toast(ui, why, true);
        }
        if self.needs_pin_to_install("system") {
            let why = "Installing and removing apps on this device needs the PIN.";
            return self.ask(ui, 2, "Enter the PIN to change the system", why, Guarded::ChangeSystem(change));
        }
        let first = |text: &str, names: &[String]| i18n::tr(text).replacen("{}", &names.join(", "), 1);
        let many = match &change {
            Change::Add(names) => names.len() as u64,
            _ => 0,
        };
        let untested = "Crumpet OS has not been tested with them, so something may stop working.";
        let (title, mut text, yes) = match &change {
            Change::Add(names) => (
                counted(many, "Add {n} package to the system?", "Add {n} packages to the system?"),
                vec![first("From Arch Linux's own packages: {}.", names), i18n::tr(untested)],
                "Add",
            ),
            Change::Remove(names) => (
                "Remove this from the system?".to_string(),
                vec![first("What goes: {}, and what only it needed.", names)],
                "Remove",
            ),
            Change::Newest => (
                "Move everything to Arch's newest?".to_string(),
                vec![i18n::tr(
                    "Everything in the system becomes as new as Arch Linux has it today. Nobody has tested these versions together, so something may stop working. You can go back to the tested system at any time.",
                )],
                "Move to the newest",
            ),
            Change::Tested => {
                let gone = match changes.packages.is_empty() {
                    true => i18n::tr("Everything in the system goes back to the versions that were tested together."),
                    false => first(
                        "Everything goes back to the versions that were tested together, and what you added goes: {}.",
                        &changes.packages,
                    ),
                };
                ("Go back to the tested system?".to_string(), vec![gone], "Go back")
            }
            Change::UpdateWithout(names) => (
                "Remove what does not fit, and update?".to_string(),
                vec![first("What goes: {}. The rest of what you added stays.", names)],
                "Remove and update",
            ),
            Change::UpdateTested => (
                "Update without your changes?".to_string(),
                vec![match changes.packages.is_empty() {
                    true => i18n::tr("Everything in the system goes back to the versions that were tested together."),
                    false => first(
                        "Everything goes back to the versions that were tested together, and what you added goes: {}.",
                        &changes.packages,
                    ),
                }],
                "Update",
            ),
        };
        text.push(i18n::tr("Your apps and files stay as they are."));
        text.push(i18n::tr("It takes effect at the next restart. If the system does not start with it, this device goes back by itself."));
        let no =
            if matches!(change, Change::UpdateWithout(_) | Change::UpdateTested) { "Keep for now" } else { "Cancel" };
        self.ask(ui, 1, &title, "", Guarded::ChangeSystem(change));
        store.set_gate_text(text.join(" ").into());
        store.set_gate_no(l(no));
        store.set_gate_yes(l(yes));
    }

    /// The person said yes: a version of the system with the change is made, and a restart
    /// into it offered.
    pub(crate) fn change_system(self: &Arc<Self>, ui: &AppWindow, change: Change) {
        let store = ui.global::<Store>();
        if matches!(store.get_system_state(), 1 | 4) {
            return;
        }
        self.changing.store(true, Ordering::SeqCst);
        store.set_system_progress(0.0);
        store.set_system_by_steps(false);
        store.set_system_step(l("Making your version of the system…"));
        self.show_system(ui, 4, "");
        let (weak, inline) = (self.ui.clone(), self.inline);
        self.job(
            move |app| {
                let what = "Changing the system"; // (not shown)
                let title = l("Changing the system").to_string();
                let mut log = UpdateLog::start(&app.dirs, what, "system-update", title, inline, weak.clone()); // (not shown)
                let mut shown = 0;
                let result = os::change_system(app.host.as_ref(), &change, &mut |line| {
                    // How far it is comes as a line of its own ("45%"), a hundred of them.
                    let Some(percent) = line.trim().strip_suffix('%').and_then(|n| n.parse::<u8>().ok()) else {
                        return log.line(line);
                    };
                    if percent > shown {
                        shown = percent;
                        let set = move |ui: AppWindow| {
                            ui.global::<Store>().set_system_progress(f32::from(percent.min(100)) / 100.0);
                            crate::activity::tick_system(&ui);
                        };
                        if inline {
                            weak.upgrade().into_iter().for_each(set);
                        } else {
                            let _ = weak.upgrade_in_event_loop(set);
                        }
                    }
                });
                log.end(&result);
                (result, log.tail(), os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache))
            },
            move |app, ui, (result, log, check)| {
                app.changing.store(false, Ordering::SeqCst);
                *app.system_check.lock().unwrap() = Some(check);
                app.show_system(ui, 0, if log.is_empty() { " " } else { &log });
                app.refresh(ui);
                match result {
                    Ok(()) => {
                        // Added: chosen no longer.
                        let store = ui.global::<Store>();
                        store.set_system_found(ModelRc::default());
                        store.set_system_chosen(0);
                        app.search_system_packages(ui, "");
                        app.when_answered(ui, |app, ui| {
                            app.ask(
                                ui,
                                1,
                                "Restart to change the system",
                                "Your version of the system is ready, and starts at the next restart.",
                                Guarded::Restart,
                            );
                            let store = ui.global::<Store>();
                            store.set_gate_no(l("Restart later"));
                            store.set_gate_yes(l("Restart now"));
                        });
                    }
                    Err(e) => {
                        let told = e.told("");
                        app.toast(ui, &told.summary, true);
                        app.show_update_failed(ui, &told);
                    }
                }
                app.when_idle(ui);
            },
        );
    }
}
