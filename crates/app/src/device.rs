//! The page about this device, and the operating system's own updates.

use crate::gate::Guarded;
use crate::state::now_unix;
use crate::text::{counted, l, plural};
use crate::{i18n, App, AppWindow, Fact, Store, SystemUpdate};
use crumpet_fetch_install::os::Tell;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What an updater is doing, from a line it printed, in a few words for the screen:
/// "Updating through Flatpak…", or the name of the app or package it is on.
pub(crate) fn system_step(line: &str) -> Option<String> {
    let line = line.trim();
    if line.starts_with("Updating through ") {
        return Some(line.to_string());
    }
    // Flatpak: "Updating app/org.example.App/x86_64/stable".
    for start in ["Updating ", "Installing "] {
        if let Some(name) = line.strip_prefix(start).and_then(|rest| rest.split('/').nth(1)) {
            return Some(name.to_string());
        }
    }
    // pacman and dnf: "(3/12) upgrading foo", "[3/12] Upgrading foo-1.2".
    let rest = line.strip_prefix(['(', '['])?.split_once([')', ']'])?.1.trim();
    let (verb, name) = rest.split_once(' ')?;
    ["upgrading", "installing", "reinstalling"]
        .contains(&verb.to_ascii_lowercase().as_str())
        .then(|| name.split_whitespace().next().unwrap_or(name).to_string())
}

/// Where a new image of the system is, in the person's language: "Step 1 of 4:
/// Downloading  ·  325 MB  ·  20.0 MB/s".
fn image_step(step: &crumpet_fetch_install::os::Step) -> String {
    let mut said = i18n::tr("Step {} of {}: {}");
    for part in [step.number.to_string(), step.of.to_string(), i18n::tr(step.what)] {
        said = said.replacen("{}", &part, 1);
    }
    for part in [step.downloaded(), step.pace()].into_iter().flatten() {
        said.push_str("  ·  ");
        said.push_str(&part);
    }
    said
}

/// Which of the system's waiting updates to install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemPart {
    /// Its packages and Flatpaks, and its firmware.
    Everything,
    /// Its packages and Flatpaks.
    Packages,
    /// Its firmware and that of what is plugged in.
    Firmware,
}

impl SystemPart {
    fn takes(self, manager: crumpet_fetch_install::os::Manager) -> bool {
        let firmware = manager == crumpet_fetch_install::os::Manager::Firmware;
        match self {
            SystemPart::Everything => true,
            SystemPart::Packages => !firmware,
            SystemPart::Firmware => firmware,
        }
    }
}

/// Crumpet Market's page on copyright and takedowns.
pub(crate) const COPYRIGHT: &str = "https://github.com/OnCrumpet/Crumpet-Market/blob/main/docs/COPYRIGHT.md"; // (not shown)

/// What a restart that is waiting is for.
pub(crate) const RESTART_BACK: &str = "Restart to go back";
pub(crate) const RESTART_REPAIR: &str = "Restart to finish the repair";
pub(crate) const RESTART_UPDATES: &str = "Restart to finish updating";
pub(crate) const REPAIRED_RESTART: &str = "The repair is done. Restart this device to finish.";

impl App {
    /// Put the system's details and the last look for updates on screen. `state` is
    /// what is going on right now: 0 for "as last found", 1 checking, 4 installing.
    pub(crate) fn show_system(&self, ui: &AppWindow, state: i32, log: &str) {
        let store = ui.global::<Store>();
        let report = &self.system;
        store.set_system_tagline(l(report.tagline.as_str()));
        // (The room as of the last check, not as of the start: an update fills it.)
        let storage = self.system_check.lock().unwrap().as_ref().and_then(|c| c.storage.clone());
        let storage = storage.map(|room| crate::system_face::room_said(&room));
        let room = report.facts.iter().find(|fact| fact.name == "Storage").map(|fact| fact.value.as_str());
        self.show_face(ui, storage.as_deref().or(room));
        let mut facts: Vec<Fact> = report
            .facts
            .iter()
            .map(|f| match (f.name, &storage) {
                ("Storage", Some(now)) => Fact { name: l(f.name), value: l(now) },
                ("Storage", None) => Fact { name: l(f.name), value: l(&crate::system_face::room_said(&f.value)) },
                // (By itself the word is read as the kind of computer, and was translated so.)
                ("Desktop", _) => Fact { name: l("Desktop environment"), value: l(&f.value) },
                _ => Fact { name: l(f.name), value: l(&f.value) },
            })
            .collect();
        // How old this image of the system is, after its version.
        let built = store.get_system_built();
        if !built.is_empty() {
            let version = l("Version");
            let after = facts.iter().position(|fact| fact.name == version).map_or(facts.len(), |at| at + 1);
            // ("today" stands alone here, as every value does.)
            let mut letters = built.chars();
            let value: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
            facts.insert(after, Fact { name: l("Released"), value: value.into() });
        }
        // What draws the window: the first thing to know of a device it moves slowly on.
        let drawn_by = store.get_drawn_by();
        if !drawn_by.is_empty() {
            facts.push(Fact { name: l("Drawn with"), value: drawn_by });
        }
        store.set_system_facts(ModelRc::new(VecModel::from(facts)));
        store.set_system_supported(!report.managers.is_empty());
        store.set_system_no_password(report.managers.contains(&crumpet_fetch_install::os::Manager::CrumpetOs));
        store.set_system_note(l(report.note.as_str()));
        store.set_system_handoff(l(report.handoff.as_ref().map(|h| h.label).unwrap_or_default()));
        if !log.is_empty() {
            store.set_system_log(log.into());
        }
        let check = self.system_check.lock().unwrap().clone();
        // A whole new release, where moving to it is the system's own upgrader's work:
        // said under the updates, which are still worth installing first.
        if let Some(newer) = check.as_ref().and_then(|c| c.newer_release.as_deref()) {
            let said =
                l("A newer release of this system is out: {}. Ubuntu's own upgrader moves to it.").replace("{}", newer);
            let note = match report.note.is_empty() {
                true => said,
                false => format!("{} {said}", crate::i18n::tr(&report.note)),
            };
            store.set_system_note(note.into());
        }
        let pending = check.as_ref().map(|c| c.pending.clone()).unwrap_or_default();
        let rows: Vec<SystemUpdate> = pending
            .iter()
            .map(|p| SystemUpdate {
                name: p.name.as_str().into(),
                change: if p.from.is_empty() { p.to.clone() } else { crate::outside::change(&p.from, &p.to) }.into(),
                via: p.manager.label().into(),
            })
            .collect();
        store.set_system_updates(ModelRc::new(VecModel::from(rows)));
        // How many of them are firmware, and how many the system's own: each has its
        // button.
        let firmware = pending.iter().filter(|p| p.manager == crumpet_fetch_install::os::Manager::Firmware).count();
        store.set_system_firmware(firmware as i32);
        store.set_system_packages((pending.len() - firmware) as i32);
        // (Kept in step here too: this is shown again whenever a check comes back.)
        let aur = self.aur.lock().unwrap().pending.len();
        store.set_all_waiting(store.get_updates_count() + (pending.len() + aur) as i32);
        // (A restart that did not take the update in is not asked for a second time:
        // it would go round again. What happened is said instead.)
        let not_applied = check.as_ref().and_then(|c| c.restart_failed.clone());
        store.set_system_restart(check.as_ref().is_some_and(|c| c.restart_needed) && not_applied.is_none());
        let repair = self.repair_wanted();
        // A software source that stops every update: its way out stands where Repair's
        // would, and what it is replaces "the list has not been fetched yet", which
        // Check again only said again (the source was never named).
        let broken = self.broken_source.lock().unwrap().clone();
        // An update that does not fit what the person added has its way out there too.
        let held_back = check.as_ref().and_then(crate::system_changes::held_back);
        store.set_system_repair(repair.is_some() || broken.is_some() || held_back.is_some());
        store.set_system_repair_label(l(match &held_back {
            _ if repair.is_some() => "Repair",
            _ if broken.is_some() => "Switch it off",
            Some(held) => crate::system_changes::way_past(held),
            None => "Repair",
        }));
        self.show_changes(ui, check.as_ref().and_then(|c| c.changes.as_ref()));
        let restart_for = self.restart_for();
        store.set_restart_title(l(restart_for));
        store.set_restart_updates(restart_for == RESTART_UPDATES);
        let problems = check.as_ref().map(|c| c.problems.join(" ")).unwrap_or_default();
        use crumpet_fetch_install::os::Manager;
        let system_own = report.managers.is_empty()
            || report.managers.iter().any(|m| !matches!(m, Manager::Flatpak | Manager::Firmware));
        let (state, headline) = match (state, &check) {
            (1, _) => (1, "Checking for updates…".to_string()),
            // (A repair is said as that: it is not an update being installed.)
            (4, _) if self.repairing.load(std::sync::atomic::Ordering::SeqCst) => (4, "Repairing…".to_string()),
            (4, _) if self.changing.load(std::sync::atomic::Ordering::SeqCst) => {
                (4, "Changing the system…".to_string())
            }
            (4, _) => (4, "Installing updates…".to_string()),
            // Begun earlier and still going (Crumpet Market was closed and opened again).
            (_, Some(c)) if c.installing => (4, "Installing updates…".to_string()),
            (_, None) => (0, "Not checked yet".to_string()),
            // An update that was cut off comes before anything else can be installed.
            (_, Some(_)) if repair.is_some() => (5, "An earlier update did not finish".to_string()),
            // A source that stops every update: said first, with its button.
            (_, Some(_)) if broken.is_some() => {
                (5, broken.as_ref().map(|told| told.summary.clone()).unwrap_or_default())
            }
            (_, Some(_)) if held_back.is_some() => (5, "An update does not fit what you added".to_string()),
            // A whole new release of the system is named, not counted.
            (_, Some(_)) if pending.iter().any(|p| p.release.is_some()) => {
                let release = pending.iter().find(|p| p.release.is_some()).map(|p| p.name.clone()).unwrap_or_default();
                match pending.len() - 1 {
                    0 => (3, format!("{release} is available")),
                    more => (3, format!("{release} and {} available", plural(more, "update"))),
                }
            }
            (_, Some(_)) if pending.len() == 1 => (3, "1 update available".to_string()),
            (_, Some(_)) if !pending.is_empty() => (3, format!("{} updates available", pending.len())),
            (_, Some(_)) if not_applied.is_some() => {
                (5, "The update was not applied when this device restarted".to_string())
            }
            // Nothing of the system's own is updated here (a Linux whose package
            // manager Crumpet Market does not know): never a green "Up to date" over
            // what was never looked at, only the way to its own updater.
            (_, Some(_)) if !system_own => (0, "Use this system's own updater".to_string()),
            (_, Some(_)) if !problems.is_empty() => (5, "Could not check for updates".to_string()),
            // (An older image waiting goes back, and a repair is no update: each said as that.)
            (_, Some(c)) if c.restart_needed => (2, restart_for.to_string()),
            // Nothing apt will install, but something it keeps back: not "up to date".
            (_, Some(c)) if !c.held.is_empty() => (2, "Up to date, with updates held back".to_string()),
            (_, Some(_)) => (2, "Up to date".to_string()),
        };
        // Where a check relies on a list fetched earlier, say how old that list is.
        let age = check.as_ref().and_then(|c| c.lists_fetched).filter(|then| *then > 0).map(|then| {
            match now_unix().saturating_sub(then) / 3600 {
                0 => "The list of updates was fetched within the last hour.".to_string(),
                hours if hours < 48 => counted(
                    hours,
                    "The list of updates was fetched {n} hour ago.",
                    "The list of updates was fetched {n} hours ago.",
                ),
                hours => counted(
                    hours / 24,
                    "The list of updates was fetched {n} day ago, so there may be more.",
                    "The list of updates was fetched {n} days ago, so there may be more.",
                ),
            }
        });
        // Each sentence in the language in use by itself, then together.
        // First what has to be put right, and an update that did not go in at the
        // last restart, with the system's own word for why (its own, so as it wrote it).
        let own_image = report.managers.contains(&Manager::CrumpetOs);
        let mut first: Vec<String> = repair.iter().map(|repair| repair.why().to_string()).collect();
        if let Some(why) = &not_applied {
            if !pending.is_empty() || repair.is_some() {
                first.push("The last update was not applied when this device restarted.".to_string());
            }
            first.push(why.clone());
            // (Crumpet OS never offers one again that did not start.)
            if !own_image {
                first.push("Updating again has another try.".to_string());
            }
        }
        if let Some(held) = &held_back {
            first.extend(crate::system_changes::held_back_words(held));
        }
        // Settings an update could not replace (Arch's .pacnew): named, with how to merge them.
        let pacnew = check.as_ref().map(|c| c.pacnew.clone()).unwrap_or_default();
        let merge: Vec<String> = match pacnew.len() {
            0 => Vec::new(),
            n => vec![
                counted(
                    n as u64,
                    "An update left {n} settings file to merge by hand.",
                    "An update left {n} settings files to merge by hand.",
                ),
                i18n::tr("Until then the old settings stay in use."),
                i18n::tr("Compare them with pacdiff, from pacman-contrib: {}").replacen("{}", &pacnew.join(", "), 1),
            ],
        };
        // What apt keeps back is said, not left behind an "Up to date".
        let held = check.as_ref().map(|c| c.held.clone()).unwrap_or_default();
        let kept: Vec<String> = match held.len() {
            0 => Vec::new(),
            n => vec![
                counted(
                    n as u64,
                    "{n} update is held back and is not installed.",
                    "{n} updates are held back and are not installed.",
                ),
                i18n::tr("Held back: {}").replacen("{}", &held.join(", "), 1),
            ],
        };
        // On Arch with a second kernel: where to start from if the computer does not
        // start, said while updates wait or a repair is wanted (in the boot menu).
        let back: Vec<String> = check
            .as_ref()
            .and_then(|c| c.way_back.clone())
            .filter(|_| !pending.is_empty() || repair.is_some())
            .map(|(kernel, snapshots)| {
                let said = match snapshots {
                    true => i18n::tr("If your computer doesn't start, choose {} or a snapshot in the start menu."),
                    false => i18n::tr("If your computer doesn't start, choose {} in the start menu."),
                };
                said.replacen("{}", &kernel, 1)
            })
            .into_iter()
            // Started from the second kernel because the usual one failed: said, as
            // the boot loader may go on starting it.
            .chain(check.as_ref().and_then(|c| c.started_from.clone()).map(|kernel| {
                i18n::tr("This computer was started from {}: the usual kernel does not start yet. Repair puts it back.")
                    .replacen("{}", &kernel, 1)
            }))
            .collect();
        // "Not fetched yet" is said only where it is the news: not beside updates that
        // were found, under an update going on, or over a broken source named instead.
        let no_lists = !pending.is_empty() || state == 4 || broken.is_some();
        let detail = first
            .iter()
            .chain(
                check
                    .iter()
                    .flat_map(|c| c.problems.iter())
                    .filter(|p| !(no_lists && p.as_str() == crumpet_fetch_install::os::APT_NO_LISTS)),
            )
            .chain(broken.iter().map(|told| told.detail.clone()).collect::<Vec<_>>().iter())
            .chain(age.iter())
            .filter(|t| !t.is_empty())
            .map(|t| i18n::tr(t))
            // Where to start from comes before the lists of files and packages: a list
            // ends without a full stop, and a sentence after it would read as part of it.
            .chain(back)
            .chain(merge.iter().chain(kept.iter()).filter(|t| !t.is_empty()).map(|t| i18n::tr(t)))
            .collect::<Vec<_>>()
            .join(" ");
        // (What a run said last is not carried past its end.)
        if state != 4 {
            store.set_system_step(SharedString::new());
        }
        store.set_system_state(state);
        // The card that opens this page doesn't say that all is well over it.
        store.set_device_trouble(if repair.is_some() { l(headline.as_str()) } else { SharedString::new() });
        self.show_activity(ui);
        store.set_system_headline(l(headline));
        store.set_system_detail(detail.into());
        // The image before this one, to go back to (Settings › Updates).
        let before = check.as_ref().and_then(|c| c.rollback.clone()).unwrap_or_default();
        store.set_system_rollback(before.into());
        self.renew_card(ui);
    }

    /// Look for system updates. A quiet check (`asked` false) never asks for a
    /// password. One the person asked for first fetches a fresh list of updates where the
    /// one on disk is more than a day old (apt), which does.
    pub fn check_system(self: &Arc<Self>, ui: &AppWindow, asked: bool) {
        if self.system.managers.is_empty() || matches!(ui.global::<Store>().get_system_state(), 1 | 4) {
            return;
        }
        self.show_system(ui, 1, "");
        let fetched = self.system_check.lock().unwrap().as_ref().and_then(|c| c.lists_fetched);
        let stale = asked && fetched.is_some_and(|then| now_unix().saturating_sub(then) > 86_400);
        self.job(
            move |app| {
                let refreshed = match stale {
                    true => crumpet_fetch_install::os::refresh_lists(app.host.as_ref(), &app.system, &mut |_| {}),
                    false => Ok(()),
                };
                let check = crumpet_fetch_install::os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache);
                // For "Update automatically": is this a moment an update can be left
                // to itself in? Not on the battery, nor short of room, nor beside
                // another updater; and never a move to a whole new release, which
                // somebody should be there for and have chosen.
                let own: Vec<_> = check
                    .pending
                    .iter()
                    .filter(|p| p.manager != crumpet_fetch_install::os::Manager::Firmware)
                    .cloned()
                    .collect();
                // (On Crumpet OS what waits is never the version that did not start, but
                // one after it, which may be what puts that right.)
                let own_image = app.system.managers.contains(&crumpet_fetch_install::os::Manager::CrumpetOs);
                // (Nor one known not to fit what the person added: it would be fetched
                // whole, each time, to fail the same way.)
                let settled = check.repair.is_none()
                    && crate::system_changes::held_back(&check).is_none()
                    && (check.restart_failed.is_none() || own_image)
                    && own.iter().all(|p| p.release.is_none())
                    && crumpet_fetch_install::os::preflight(app.host.as_ref(), &app.system, &own, false).is_ok();
                (refreshed, check, settled)
            },
            move |app, ui, (refreshed, check, settled)| {
                // The Library's card for the device says what was found.
                let after = app.clone();
                let weak = ui.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(0), move || {
                    if let Some(ui) = weak.upgrade() {
                        after.refresh(&ui);
                    }
                });
                let installing = check.installing;
                *app.system_check.lock().unwrap() = Some(check);
                app.show_system(ui, 0, "");
                if installing {
                    let store = ui.global::<Store>();
                    store.set_system_progress(0.0);
                    store.set_system_by_steps(false);
                    store.set_system_step(l("Started earlier and still going"));
                    app.watch_system(ui);
                }
                match refreshed {
                    // The lists were fetched: a source that stopped them before has come back.
                    Ok(()) if stale => {
                        *app.broken_source.lock().unwrap() = None;
                        app.show_system(ui, 0, "");
                    }
                    Ok(()) => {}
                    Err(e) => {
                        let told = e.told("");
                        app.toast(ui, &told.summary, true);
                        if matches!(told.action, crumpet_fetch::told::Action::SwitchOffSource(_)) {
                            *app.broken_source.lock().unwrap() = Some(told);
                            app.show_system(ui, 0, "");
                        } else {
                            app.source_can_be_read_again(ui, &told);
                        }
                    }
                }
                // "Update automatically": what needs no password is installed now; the
                // rest is the person's to finish.
                // (Firmware aside: it is never installed with nobody there, and its
                // waiting does not hold up what can be.)
                let waiting: Vec<crumpet_fetch_install::os::Manager> = {
                    let check = app.system_check.lock().unwrap();
                    check
                        .as_ref()
                        .map(|c| {
                            c.pending
                                .iter()
                                .map(|p| p.manager)
                                .filter(|manager| *manager != crumpet_fetch_install::os::Manager::Firmware)
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let alone = !waiting.is_empty() && waiting.iter().all(|manager| !manager.asks_for_password());
                if app.state().settings.auto_update && !asked && !installing && alone && settled {
                    app.update_system(ui);
                } else {
                    app.offer_to_finish(ui);
                }
            },
        );
    }

    /// An update begun before Crumpet Market was opened is still being installed: look again
    /// every few seconds, without the page flickering, until it is over.
    pub(crate) fn watch_system(self: &Arc<Self>, ui: &AppWindow) {
        let (app, weak) = (self.clone(), ui.as_weak());
        slint::Timer::single_shot(std::time::Duration::from_secs(5), move || {
            if weak.upgrade().is_none() {
                return;
            }
            app.job(
                |app| crumpet_fetch_install::os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache),
                |app, ui, check| {
                    // Something else took over meanwhile (an update started from here).
                    if !app.system_check.lock().unwrap().as_ref().is_some_and(|c| c.installing) {
                        return;
                    }
                    let (installing, restart) = (check.installing, check.restart_needed);
                    *app.system_check.lock().unwrap() = Some(check);
                    app.show_system(ui, 0, "");
                    if installing {
                        app.watch_system(ui);
                        return;
                    }
                    app.refresh(ui);
                    if restart {
                        app.toast(ui, "Updates installed. Restart this device to finish.", false);
                    }
                },
            );
        });
    }

    /// News that names a package in the update: each item as a link, "Read it" (the
    /// newest), or "Update anyway".
    fn ask_about_news(&self, ui: &AppWindow, part: SystemPart, news: &[crumpet_fetch::news::News]) {
        let text = format!(
            "{} {}",
            i18n::tr("{} posted news about a package in this update.").replacen("{}", news[0].from, 1),
            i18n::tr("It may ask you to do something by hand first.")
        );
        self.ask(ui, 1, "Read this before updating", "", Guarded::News(part, news[0].link.clone()));
        let store = ui.global::<Store>();
        store.set_gate_text(text.into());
        let links: Vec<crate::LinkRow> = news
            .iter()
            .map(|item| crate::LinkRow { label: item.title.as_str().into(), url: item.link.as_str().into() })
            .collect();
        store.set_gate_links(ModelRc::new(VecModel::from(links)));
        store.set_gate_no(l("Read it"));
        store.set_gate_yes(l("Update anyway"));
    }

    /// The answer to the news: read it (the update waits), or update anyway.
    pub(crate) fn answer_news(self: &Arc<Self>, ui: &AppWindow, part: SystemPart, link: &str, update: bool) {
        match update {
            true => {
                self.news_read.store(true, std::sync::atomic::Ordering::SeqCst);
                self.update_system_part(ui, part);
            }
            false => self.open_address(ui, link),
        }
    }

    /// Install the system's own waiting updates (its packages, Flatpaks), firmware not
    /// among them.
    pub fn update_system(self: &Arc<Self>, ui: &AppWindow) {
        self.update_system_part(ui, SystemPart::Packages)
    }

    /// Install the firmware waiting, and nothing else.
    pub fn update_firmware(self: &Arc<Self>, ui: &AppWindow) {
        self.update_system_part(ui, SystemPart::Firmware)
    }

    /// Install what waits for the system: all of it, or one part.
    pub(crate) fn update_system_part(self: &Arc<Self>, ui: &AppWindow, part: SystemPart) {
        if self.system.managers.is_empty() || matches!(ui.global::<Store>().get_system_state(), 1 | 4) {
            return;
        }
        // Only what was asked for. (With nothing of that part waiting there is nothing
        // to do: an empty list would mean "run every tool".)
        let wanted: Vec<crumpet_fetch_install::os::Pending> = self
            .system_check
            .lock()
            .unwrap()
            .as_ref()
            .map(|c| c.pending.iter().filter(|p| part.takes(p.manager)).cloned().collect())
            .unwrap_or_default();
        if wanted.is_empty() {
            return;
        }
        // Arch's news first (and CachyOS's there): an item since the last update that
        // names a package in this one may ask for something to be done by hand, and
        // is put in front of the person to read, or to update anyway. Looked for
        // each time, unless the person has just said to go on.
        let pacman: Vec<String> = wanted
            .iter()
            .filter(|p| p.manager == crumpet_fetch_install::os::Manager::Pacman)
            .map(|p| p.name.clone())
            .collect();
        if !pacman.is_empty() && !self.news_read.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let platform = self.platform.read().unwrap().clone();
            self.job(
                move |app| {
                    // (With no record of a whole update, the last three months.)
                    let since = crumpet_fetch_install::os::last_full_update(app.host.as_ref())
                        .unwrap_or_else(|| now_unix() as i64 - 90 * 86_400);
                    crumpet_fetch::news::before_update(app.catalog().http().as_ref(), &platform, &pacman, since)
                },
                move |app, ui, news| match news.is_empty() {
                    true => {
                        app.news_read.store(true, std::sync::atomic::Ordering::SeqCst);
                        app.update_system_part(ui, part);
                    }
                    false => app.when_answered(ui, move |app, ui| app.ask_about_news(ui, part, &news)),
                },
            );
            return;
        }
        // (The step first: the Activity row is built from it, and kept the last
        // run's last line, "pkexec failed with exit status 100.", into this one.)
        let store = ui.global::<Store>();
        store.set_system_progress(0.0);
        store.set_system_by_steps(false);
        store.set_system_step(SharedString::new());
        self.show_system(ui, 4, "");
        let updated = wanted.clone();
        let pending = wanted;
        let (weak, inline) = (self.ui.clone(), self.inline);
        self.job(
            move |app| {
                // (The file's own heading, in English, and its name.)
                let (what, kind) = match part {
                    SystemPart::Firmware => ("Updating the firmware", "firmware-update"), // (not shown)
                    _ => ("Updating the system", "system-update"),                        // (not shown)
                };
                let title = match part {
                    SystemPart::Firmware => l("Updating the firmware"),
                    _ => l("Updating the system"),
                };
                let mut log = UpdateLog::start(&app.dirs, what, kind, title.to_string(), inline, weak.clone());
                let mut progress = crumpet_fetch_install::os::Progress::of(&pending);
                let mut shown = (-1, String::new(), false);
                let mut told = |told: Tell| {
                    // How far it has got and what it is on, sent to the screen when
                    // either changes.
                    let (share, step, by_steps) = match told {
                        Tell::Step(step) => (progress.step(step), image_step(step), true),
                        Tell::Line(line) => {
                            log.line(line);
                            let share = progress.line(line);
                            let begins = line.starts_with("Updating through "); // (not shown)
                            if shown.2 && !begins {
                                // (The steps say it better than what is printed between them.)
                                (share, shown.1.clone(), true)
                            } else {
                                // What it is on: a name where one can be read, else what it
                                // just said, so that something is seen to be happening.
                                let said: String = line.trim().chars().take(70).collect();
                                let step = system_step(line)
                                    .or_else(|| {
                                        (said.chars().filter(|c| c.is_alphabetic()).count() > 3).then_some(said)
                                    })
                                    .map_or_else(|| shown.1.clone(), |step| i18n::tr(&step));
                                (share, step, false)
                            }
                        }
                    };
                    let now = ((share * 100.0) as i32, step, by_steps);
                    if now == shown {
                        return;
                    }
                    shown = now.clone();
                    let set = move |ui: AppWindow| {
                        let (percent, step, by_steps) = now;
                        let store = ui.global::<Store>();
                        store.set_system_progress(percent as f32 / 100.0);
                        store.set_system_step(step.into());
                        store.set_system_by_steps(by_steps);
                        // The same in the Activity list, whatever page is open.
                        crate::activity::tick_system(&ui);
                    };
                    if inline {
                        if let Some(ui) = weak.upgrade() {
                            set(ui);
                        }
                    } else {
                        let weak = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = weak.upgrade() {
                                set(ui);
                            }
                        });
                    }
                };
                // Looked over first: an update likely to be cut off (a low battery, a
                // full disk, another updater at work) is not begun. What is only
                // worth knowing ("on battery") is said and it goes ahead.
                let ready = crumpet_fetch_install::os::preflight(app.host.as_ref(), &app.system, &pending, true);
                let result = ready.and_then(|notes| {
                    notes.iter().for_each(|note| told(Tell::Line(&i18n::tr(note))));
                    crumpet_fetch_install::os::update_telling(app.host.as_ref(), &app.system, &pending, &mut told)
                });
                log.end(&result);
                (
                    result,
                    log.tail(),
                    crumpet_fetch_install::os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache),
                )
            },
            move |app, ui, (result, log, check)| {
                let restart = check.restart_needed;
                // Of the part that was asked for: the other part still waiting is not
                // something that failed.
                let left = check.pending.iter().filter(|p| part.takes(p.manager)).count();
                let others = check.pending.len() - left;
                *app.system_check.lock().unwrap() = Some(check);
                app.system_updated(&updated);
                // (A restart from here on finishes this, not a repair before it.)
                if result.is_ok() {
                    app.repaired.store(false, std::sync::atomic::Ordering::SeqCst);
                }
                // The log says how it ended, in its heading: it went on saying
                // "Updating the system" over an update that was done.
                let ended = match (&result, part) {
                    (Err(_), _) => l("The update stopped"),
                    (Ok(()), SystemPart::Firmware) => l("Firmware updated"),
                    (Ok(()), _) => l("System updated"),
                };
                let store = ui.global::<Store>();
                store.set_system_log_title(ended);
                // (And a restart put off before is asked for again after this one.)
                store.set_system_restart_later(false);
                app.show_system(ui, 0, if log.is_empty() { " " } else { &log });
                // The Library's card and the top bar say what is waiting now.
                app.refresh(ui);
                match result {
                    // Said to have worked, and something is still waiting: said so, not
                    // "up to date" over a list that has not changed.
                    Ok(()) if left > 0 => {
                        // (One line; the log, which opens with it, has what the updater said.)
                        let said = format!("{} could not be installed.", plural(left, "update"));
                        app.toast(ui, &said, true);
                        app.show_update_failed(ui, &crumpet_fetch::told::Told::new(said.clone()).with_log());
                    }
                    Ok(()) if restart => app.toast(ui, "Updates installed. Restart this device to finish.", false),
                    // (The firmware, or the system's own, is still to do: not "up to date".)
                    Ok(()) if others > 0 => app.toast(ui, "Updates installed.", false),
                    Ok(()) => app.toast(ui, "The system is up to date.", false),
                    // The line as a message; in the log's panel, the line and what
                    // is under it (how full the battery is, how much room is left).
                    Err(e) => {
                        let told = e.told("");
                        app.toast(ui, &told.summary, true);
                        app.show_update_failed(ui, &told);
                    }
                }
                app.offer_to_finish(ui);
                // What came from the AUR waited for the system's own updates: both
                // work through pacman, one at a time.
                app.update_next_aur(ui);
                // And a restart into a newer Crumpet Market waited for all of it.
                app.when_idle(ui);
            },
        );
    }

    /// What Repair would put right, if anything: as the look at the system found it, or as
    /// an update that stopped said. (Where the folder the computer starts from can only be
    /// read by the administrator, the update sees that a kernel's files are gone and the
    /// look does not: Repair was offered, and did nothing when pressed.)
    pub(crate) fn repair_wanted(&self) -> Option<crumpet_fetch_install::os::Repair> {
        let found = self.system_check.lock().unwrap().as_ref().and_then(|c| c.repair);
        let reported = self.kernels_reported.load(std::sync::atomic::Ordering::SeqCst);
        found.or(reported.then_some(crumpet_fetch_install::os::Repair::ArchKernels))
    }

    /// Something ended with Repair as its way out: kept, where the system is pacman's.
    pub(crate) fn note_repair(&self, told: &crumpet_fetch::told::Told) {
        let pacman = self.system.managers.contains(&crumpet_fetch_install::os::Manager::Pacman);
        if pacman && told.action == crumpet_fetch::told::Action::Repair {
            self.kernels_reported.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Put right what an update that was cut off left behind (see `os::Repair`), so
    /// that updates can be installed again. Asks for the password as an update does.
    pub fn repair_system(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        // Where Repair's button stands for switching a broken source off.
        let wanted = self.repair_wanted();
        let off = self.broken_source.lock().unwrap().as_ref().and_then(|told| match &told.action {
            crumpet_fetch::told::Action::SwitchOffSource(off) => Some(off.clone()),
            _ => None,
        });
        if let (None, Some(off)) = (wanted, off) {
            return self.switch_off_source(ui, &off);
        }
        // Or for updating without what holds the update back.
        let held = self.system_check.lock().unwrap().as_ref().and_then(crate::system_changes::held_back);
        if let (None, Some(held)) = (wanted, held) {
            use crumpet_fetch_install::os::Change;
            return match held.packages.is_empty() {
                true => self.ask_change(ui, Change::UpdateTested),
                false => self.ask_change(ui, Change::UpdateWithout(held.packages)),
            };
        }
        let Some(repair) = wanted.filter(|_| !matches!(store.get_system_state(), 1 | 4)) else { return };
        self.repairing.store(true, std::sync::atomic::Ordering::SeqCst);
        store.set_system_progress(0.0);
        store.set_system_by_steps(false);
        store.set_system_step(l("Repairing…"));
        self.show_system(ui, 4, "");
        let (weak, inline) = (self.ui.clone(), self.inline);
        self.job(
            move |app| {
                let what = "Repairing after an update that was cut off"; // (not shown)
                let title = l("Repairing after an update that was cut off").to_string();
                let mut log = UpdateLog::start(&app.dirs, what, "system-update", title, inline, weak.clone()); // (not shown)
                let result = crumpet_fetch_install::os::repair(app.host.as_ref(), repair, &mut |line| log.line(line));
                log.end(&result);
                (
                    result,
                    log.tail(),
                    crumpet_fetch_install::os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache),
                )
            },
            move |app, ui, (result, log, check)| {
                app.repairing.store(false, std::sync::atomic::Ordering::SeqCst);
                if result.is_ok() {
                    app.kernels_reported.store(false, std::sync::atomic::Ordering::SeqCst);
                }
                let still = check.repair.is_some();
                app.repaired.store(result.is_ok() && !still, std::sync::atomic::Ordering::SeqCst);
                // Kernels still missing: the computer may not start, said over what
                // stopped the repair too, as the log's panel covers the page that says it
                // (retest 4, Arch: Repair refused on a full disk said only "The disk is full").
                let unsafe_start = check.repair == Some(crumpet_fetch_install::os::Repair::ArchKernels)
                    || app.kernels_reported.load(std::sync::atomic::Ordering::SeqCst);
                *app.system_check.lock().unwrap() = Some(check);
                app.show_system(ui, 0, if log.is_empty() { " " } else { &log });
                app.refresh(ui);
                match result {
                    // Said to have worked, and it is still as it was: said so.
                    Ok(()) if still => {
                        let said = "The repair did not put it right. The log shows what it said.";
                        app.toast(ui, said, true);
                        app.show_update_failed(ui, &crumpet_fetch::told::Told::new(said));
                    }
                    Ok(()) => app.toast(ui, "Repaired. Updates can be installed again.", false),
                    // The line as a message; in the log's panel, the line and what
                    // is under it (how full the battery is, how much room is left).
                    Err(e) => {
                        let told = e.told("");
                        app.toast(ui, &told.summary, true);
                        app.show_update_failed(ui, &told);
                        let why = crumpet_fetch_install::os::Repair::ArchKernels.why();
                        // (Its first words, "Your computer may not start", from why() itself.)
                        let warned = why.split(':').next().is_some_and(|first| told.summary.starts_with(first));
                        if unsafe_start && !warned {
                            let store = ui.global::<Store>();
                            let said = format!("{} {}", l(why), store.get_system_log_error());
                            store.set_system_log_error(said.into());
                        }
                    }
                }
                app.offer_to_finish(ui);
                app.when_idle(ui);
            },
        );
    }

    /// Go back to the system image before this one: asked first, as it changes what
    /// starts next time.
    pub fn ask_roll_back(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let before = store.get_system_rollback().to_string();
        if before.is_empty() || matches!(store.get_system_state(), 1 | 4) {
            return;
        }
        let text = format!(
            "{} {}",
            i18n::tr("The system starts {} again from the next restart.").replacen("{}", &before, 1),
            i18n::tr("Your apps and files stay as they are.")
        );
        self.ask(ui, 1, "Go back to the previous system?", "", Guarded::RollBack);
        store.set_gate_text(text.into());
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Go back"));
    }

    /// The person said yes: the image before this one is made the next to start.
    pub(crate) fn roll_back(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if matches!(store.get_system_state(), 1 | 4) {
            return;
        }
        let before = store.get_system_rollback().to_string();
        store.set_system_progress(0.0);
        store.set_system_by_steps(false);
        store.set_system_step(l("Going back to the previous system…"));
        self.show_system(ui, 4, "");
        let (weak, inline) = (self.ui.clone(), self.inline);
        self.job(
            move |app| {
                let what = "Going back to the previous system"; // (not shown)
                let title = l("Going back to the previous system").to_string();
                let mut log = UpdateLog::start(&app.dirs, what, "system-update", title, inline, weak.clone()); // (not shown)
                let result = crumpet_fetch_install::os::roll_back(app.host.as_ref(), &mut |line| log.line(line));
                log.end(&result);
                (
                    result,
                    log.tail(),
                    crumpet_fetch_install::os::check_at(app.host.as_ref(), &app.system, &app.dirs.cache),
                )
            },
            move |app, ui, (result, log, check)| {
                *app.system_check.lock().unwrap() = Some(check);
                app.show_system(ui, 0, if log.is_empty() { " " } else { &log });
                app.refresh(ui);
                app.refresh_settings(ui);
                match result {
                    // (Said as going back, not as updates installed, K08.)
                    Ok(()) => {
                        let text =
                            i18n::tr("The system starts {} again from the next restart.").replacen("{}", &before, 1);
                        app.when_answered(ui, move |app, ui| {
                            app.ask(ui, 1, "Restart to go back", "", Guarded::Restart);
                            let store = ui.global::<Store>();
                            store.set_gate_text(text.into());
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
            },
        );
    }

    /// What the restart that is waiting is for, as its heading says it.
    pub(crate) fn restart_for(&self) -> &'static str {
        if self.system_check.lock().unwrap().as_ref().is_some_and(|c| c.goes_back) {
            RESTART_BACK
        } else if self.repaired.load(std::sync::atomic::Ordering::SeqCst) {
            RESTART_REPAIR
        } else {
            RESTART_UPDATES
        }
    }

    /// Updates are in place and wait for a restart: offer one, and ask before doing it.
    pub fn ask_restart_for_updates(&self, ui: &AppWindow) {
        // An older image waiting (gone back to, or put there by hand) is no update.
        let title = self.restart_for();
        let text = match title {
            RESTART_BACK => "The previous system starts after a restart.",
            RESTART_REPAIR => REPAIRED_RESTART,
            _ => "Updates installed. Restart this device to finish.",
        };
        self.ask(ui, 1, title, text, Guarded::Restart);
        let store = ui.global::<Store>();
        store.set_gate_no(l("Restart later"));
        store.set_gate_yes(l("Restart now"));
    }
}

/// Where the logs of system and firmware updates are kept: with Crumpet Market's
/// own settings and library, where clearing caches does not take them.
pub(crate) fn logs_folder(dirs: &crumpet_fetch_install::install::Dirs) -> std::path::PathBuf {
    dirs.config.join("market").join("logs") // (not shown)
}

/// Up to 0.10 the logs were kept with the cache: moved to their own folder, once.
fn move_old_logs(dirs: &crumpet_fetch_install::install::Dirs, folder: &std::path::Path) {
    let old = dirs.cache.join("logs");
    let Ok(files) = std::fs::read_dir(&old) else { return };
    for file in files.flatten() {
        let name = file.file_name();
        if name.to_string_lossy().starts_with("system-update-") && !folder.join(&name).exists() {
            let _ = std::fs::rename(file.path(), folder.join(&name));
        }
    }
    let _ = std::fs::remove_dir(&old);
}

/// What an updater prints that is not for the log: a password or a token in an
/// address it names (a repository behind a sign-in, `https://name:secret@host/`).
/// The rest is as it was printed. (pkexec asks for the password in its own window,
/// and the tools are not handed one: nothing else secret passes through here.)
pub(crate) fn without_secrets(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("://") {
        out.push_str(&rest[..at + 3]);
        rest = &rest[at + 3..];
        // The address's own part, up to where it ends.
        let end =
            rest.find(|c: char| c.is_whitespace() || matches!(c, '/' | '"' | '\'' | '<' | '>')).unwrap_or(rest.len());
        if let Some(sign) = rest[..end].rfind('@') {
            out.push_str("…@"); // (not shown)
            rest = &rest[sign + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// What a system update prints, kept as it comes: all of it in a file of its own,
/// for the person to open or send to someone, and its last few thousand lines on
/// screen while the update is still going (`Store.system-log`).
pub(crate) struct UpdateLog {
    /// (Shared with what shows a line held back, see `line`.)
    lines: Arc<Mutex<Vec<String>>>,
    file: Option<std::fs::File>,
    path: std::path::PathBuf,
    shown: std::time::Instant,
    /// A showing is on its way that will have every line up to then.
    coming: Arc<AtomicBool>,
    /// The run has ended: what is on screen is no longer this log's to change.
    over: Arc<AtomicBool>,
    inline: bool,
    ui: slint::Weak<AppWindow>,
}

/// How many of the last lines are shown. The file has them all.
const SHOWN_LINES: usize = 2000;

fn last_of(lines: &[String]) -> String {
    lines[lines.len().saturating_sub(SHOWN_LINES)..].join("\n")
}

impl UpdateLog {
    /// Begin a log, in a new file named for the moment and for what it is (`kind`:
    /// "system-update", "firmware-update"). The last ten of each kind are kept. Where
    /// the file cannot be made, the update goes on without one. `title` is what the
    /// person is shown it was.
    pub(crate) fn start(
        dirs: &crumpet_fetch_install::install::Dirs,
        what: &str,
        kind: &str,
        title: String,
        inline: bool,
        ui: slint::Weak<AppWindow>,
    ) -> UpdateLog {
        use std::io::Write;
        let folder = logs_folder(dirs);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_secs() as i64)
            .unwrap_or(0);
        let day = crumpet_fetch::model::date_from_unix(now);
        let clock = now.rem_euclid(86_400);
        let (hours, minutes, seconds) = (clock / 3600, clock % 3600 / 60, clock % 60);
        let path = folder.join(format!("{kind}-{day}-{hours:02}{minutes:02}{seconds:02}.log")); // (not shown)
        let _ = std::fs::create_dir_all(&folder);
        move_old_logs(dirs, &folder);
        let mine = format!("{kind}-"); // (not shown)
        let mut kept: Vec<_> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|file| file.path())
            .filter(|file| file.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&mine)))
            .collect();
        kept.sort();
        for old in kept.iter().rev().skip(9) {
            let _ = std::fs::remove_file(old);
        }
        let mut file = std::fs::File::create(&path).ok();
        if let Some(file) = file.as_mut() {
            let version = crate::shown_version();
            let time = format!("{hours:02}:{minutes:02}:{seconds:02}"); // (not shown)
            let head = format!("{what}. {day} {time} UTC. Crumpet Market {version}"); // (not shown)
            let _ = writeln!(file, "{head}"); // (not shown)
        }
        let log = UpdateLog {
            lines: Arc::default(),
            file,
            path,
            shown: std::time::Instant::now(),
            coming: Arc::default(),
            over: Arc::default(),
            inline,
            ui,
        };
        log.begin(title);
        log.show(String::from(" "));
        log
    }

    /// One more line the updater printed.
    pub(crate) fn line(&mut self, text: &str) {
        use std::io::Write;
        let text = without_secrets(text);
        let text = text.as_str();
        if let Some(file) = self.file.as_mut() {
            // Written through at once: it is there to read if the update stops badly.
            let _ = writeln!(file, "{text}");
            let _ = file.flush();
        }
        {
            let mut lines = self.lines.lock().unwrap();
            lines.push(text.to_string());
            // The last few thousand are what is shown and copied: the file has them all.
            if lines.len() > 2 * SHOWN_LINES {
                lines.drain(..SHOWN_LINES);
            }
        }
        // The page follows along, a couple of times a second at most.
        const PACE: std::time::Duration = std::time::Duration::from_millis(400);
        if self.inline || self.shown.elapsed() >= PACE {
            self.shown = std::time::Instant::now();
            self.show(self.tail());
        } else if !self.coming.swap(true, Ordering::SeqCst) {
            // Too soon after the last: shown in a moment, whether or not another line
            // comes. (It waited for the next one, and rpm-ostree says nothing for as long
            // as it downloads: the log stood empty for minutes.)
            let (lines, coming, over) = (self.lines.clone(), self.coming.clone(), self.over.clone());
            let ui = self.ui.clone();
            let _ = slint::invoke_from_event_loop(move || {
                slint::Timer::single_shot(PACE, move || {
                    coming.store(false, Ordering::SeqCst);
                    if let (false, Some(ui)) = (over.load(Ordering::SeqCst), ui.upgrade()) {
                        let text = last_of(&lines.lock().unwrap());
                        ui.global::<Store>().set_system_log(text.into());
                    }
                });
            });
        }
    }

    /// How it ended, as the file's last line.
    pub(crate) fn end(&mut self, result: &crumpet_fetch::Result<()>) {
        use std::io::Write;
        self.over.store(true, Ordering::SeqCst);
        if let Some(file) = self.file.as_mut() {
            let _ = match result {
                Ok(()) => writeln!(file, "[finished]"),    // (not shown)
                Err(e) => writeln!(file, "[stopped] {e}"), // (not shown)
            };
        }
    }

    /// The end of it: where a failure explains itself.
    pub(crate) fn tail(&self) -> String {
        last_of(&self.lines.lock().unwrap())
    }

    /// What it is, on screen, and nothing said yet of how it went.
    fn begin(&self, title: String) {
        self.on_screen(move |store| {
            store.set_system_log_title(title.as_str().into());
            store.set_system_log_error(SharedString::new());
        });
    }

    /// Change what is on screen, from whichever thread the update runs on.
    fn on_screen(&self, change: impl FnOnce(&Store) + Send + 'static) {
        if self.inline {
            if let Some(ui) = self.ui.upgrade() {
                change(&ui.global::<Store>());
            }
        } else {
            let weak = self.ui.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    change(&ui.global::<Store>());
                }
            });
        }
    }

    fn show(&self, text: String) {
        let file = if self.file.is_some() { self.path.to_string_lossy().into_owned() } else { String::new() };
        self.on_screen(move |store| {
            store.set_system_log(text.as_str().into());
            store.set_system_log_file(file.as_str().into());
        });
    }
}

impl App {
    /// What Steam printed when it was last started and did not come up, less any
    /// secret in an address: as lines for the install's log, and kept in a file of its
    /// own among the logs (`steam-start-<date-time>.log`, the last ten). Nothing where
    /// it printed nothing.
    pub(crate) fn keep_steam_start(&self) -> Vec<String> {
        steam_start_kept(&logs_folder(&self.dirs), now_unix() as i64)
    }
}

/// The work of `App::keep_steam_start`, in `folder` at the moment `now`.
pub(crate) fn steam_start_kept(folder: &std::path::Path, now: i64) -> Vec<String> {
    {
        use std::io::Write;
        let raw = folder.join("steam-start.out"); // (not shown)
        let said = std::fs::read_to_string(&raw).unwrap_or_default();
        let _ = std::fs::remove_file(&raw);
        let said: Vec<String> = said.lines().map(without_secrets).filter(|line| !line.trim().is_empty()).collect();
        if said.is_empty() {
            return Vec::new();
        }
        let day = crumpet_fetch::model::date_from_unix(now);
        let clock = now.rem_euclid(86_400);
        let name = format!("steam-start-{day}-{:02}{:02}{:02}.log", clock / 3600, clock % 3600 / 60, clock % 60); // (not shown)
        let mut kept: Vec<_> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|file| file.path())
            .filter(|file| file.file_name().is_some_and(|name| name.to_string_lossy().starts_with("steam-start-")))
            .collect();
        kept.sort();
        for old in kept.iter().rev().skip(9) {
            let _ = std::fs::remove_file(old);
        }
        let path = folder.join(name);
        if let Ok(mut file) = std::fs::File::create(&path) {
            let _ = writeln!(file, "{}", said.join("\n"));
        }
        // (A line of the log, which is in English as the tools' own lines are.)
        let head = format!("What Steam said as it was started (kept in {}):", path.display()); // (not shown)
        let mut lines = vec![head];
        lines.extend(said);
        lines
    }
}

impl App {
    /// A source that could not be read this time is worth another try, not switching off
    /// (the system's own): what was kept of one to switch off is over.
    fn source_can_be_read_again(&self, ui: &AppWindow, told: &crumpet_fetch::told::Told) {
        // (A password not given is to be tried again too, and says nothing of a source.)
        let own = crumpet_fetch_install::said::system_source_unread("").told("").summary;
        if told.summary == own && self.broken_source.lock().unwrap().take().is_some() {
            self.show_system(ui, 0, "");
        }
    }

    /// An update of the system went wrong: what went wrong, over its log, opened by
    /// itself, so that what the updater said is in front of the person and not a
    /// button away.
    pub(crate) fn show_update_failed(&self, ui: &AppWindow, told: &crumpet_fetch::told::Told) {
        let store = ui.global::<Store>();
        self.note_repair(told);
        if self.repair_wanted().is_some() {
            self.show_system(ui, 0, "");
        }
        self.source_can_be_read_again(ui, told);
        // A broken software source is kept, with its way out, until it is switched off.
        if matches!(told.action, crumpet_fetch::told::Action::SwitchOffSource(_)) {
            *self.broken_source.lock().unwrap() = Some(told.clone());
            self.show_system(ui, 0, "");
        }
        let said = match told.detail.is_empty() {
            true => l(told.summary.as_str()).to_string(),
            false => format!("{} {}", l(told.summary.as_str()), l(told.detail.as_str())),
        };
        store.set_system_log_error(said.into());
        store.set_system_log_open(true);
    }
}

impl App {
    /// Open the file with everything the last system update printed.
    pub fn open_system_log(&self, ui: &AppWindow) {
        let file = ui.global::<Store>().get_system_log_file().to_string();
        if let Err(e) = (self.opener)(std::path::Path::new(&file)) {
            self.toast(ui, &e.to_string(), true);
        }
    }

    /// Crumpet Market's page on copyright and takedowns: where what it shows comes from,
    /// and how to have it removed there.
    pub fn open_copyright(&self, ui: &AppWindow) {
        self.open_address(ui, COPYRIGHT);
    }

    /// Crumpet Market's licence and the notices owed to everything it is built from and the
    /// lists it carries, as a file the system opens. Where nothing here can open one
    /// (a phone), the licence on Crumpet Market's own page.
    pub fn open_licences(&self, ui: &AppWindow) {
        const LICENCE: &str = include_str!("../../../LICENSE");
        const NOTICES: &str = include_str!(concat!(env!("OUT_DIR"), "/notices.md"));
        const ONLINE: &str = "https://github.com/OnCrumpet/Crumpet-Market/blob/main/LICENSE"; // (not shown)
        let file = self.dirs.cache.join("crumpet-market-licence-and-notices.txt"); // (not shown)
        let written = std::fs::create_dir_all(&self.dirs.cache)
            .and_then(|_| std::fs::write(&file, format!("{LICENCE}\n\n{NOTICES}")))
            .map_err(crumpet_fetch::Error::from);
        if written.and_then(|_| (self.opener)(&file)).is_err() {
            self.open_address(ui, ONLINE);
        }
    }

    /// Open the folder the logs of system updates are kept in.
    pub fn open_system_logs(&self, ui: &AppWindow) {
        let folder = logs_folder(&self.dirs);
        let opened =
            std::fs::create_dir_all(&folder).map_err(crumpet_fetch::Error::from).and_then(|_| (self.opener)(&folder));
        if let Err(e) = opened {
            self.toast(ui, &e.to_string(), true);
        }
    }
}

#[cfg(test)]
mod tests {
    /// What Steam said as a start failed is kept among the logs, in a file named for
    /// the moment, less a password an address carried, the last ten of them; and
    /// the same lines are given for the install's own log.
    #[test]
    fn what_steam_said_is_kept_with_the_logs_without_secrets() {
        let folder = std::env::temp_dir().join(format!("crumpet-steam-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for day in 1..=12 {
            std::fs::write(folder.join(format!("steam-start-2026-11-{day:02}-120000.log")), "old").unwrap();
        }
        assert!(super::steam_start_kept(&folder, 1_797_000_000).is_empty(), "nothing said, nothing kept");
        let said = "bwrap: Can't find source path /run/user/1000/doc\nfetching https://me:hunter2@example.org/x\n";
        std::fs::write(folder.join("steam-start.out"), said).unwrap();
        let lines = super::steam_start_kept(&folder, 1_797_000_000);
        assert!(lines[0].starts_with("What Steam said as it was started (kept in "), "{lines:?}");
        assert_eq!(lines[1], "bwrap: Can't find source path /run/user/1000/doc");
        assert_eq!(lines[2], "fetching https://…@example.org/x");
        assert!(!folder.join("steam-start.out").exists(), "what was read is put away");
        let mut kept: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect();
        kept.sort();
        assert_eq!(kept.len(), 10, "{kept:?}");
        let newest = std::fs::read_to_string(folder.join(kept.last().unwrap())).unwrap();
        assert!(newest.contains("bwrap") && !newest.contains("hunter2"), "{newest}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
