//! Downloading and installing: the button, the queue, what an app needs first, and
//! reporting how it went.

use crate::activity::{is_there, InstallEvent};
use crate::cards::HIDDEN_BASE;
use crate::first::Then;
use crate::gate::Guarded;
use crate::music::End;
use crate::options::Picked;
use crate::state::{now_unix, InstalledApp};
use crate::text::{l, plural};
use crate::{App, AppWindow, Store, Waiting, ICON_PNG};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::platform::{FormFactor, Os};
use crumpet_fetch::told::First;
use crumpet_fetch::Error;
use crumpet_fetch_install::install::finish::{self, keeper_of, Keeper, Step};
use crumpet_fetch_install::install::{self, Action, Dirs};
use slint::{ComponentHandle, SharedString};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Why the PIN is asked for.
pub(crate) const PIN_FOR_INSTALLS: &str = "Installing and removing apps on this device needs the PIN.";

impl App {
    /// The software source installing option `index` of the open app sets up, as its
    /// recipe says (see `Asset::adds_source`): only where the package manager
    /// installs it, which is where its scripts run.
    pub(crate) fn source_it_sets_up(&self, index: i32) -> Option<String> {
        let current = self.current.lock().unwrap();
        let option = current.release()?.options.get(index.max(0) as usize)?;
        (option.plan.action == Action::SystemPackage).then(|| option.asset.adds_source.clone()).flatten()
    }
}

/// Can a file that is not for this device be fetched all the same? Not an AI model: it is
/// of many gigabytes, for the app that cannot open it here.
pub(crate) fn can_be_fetched(asset: &crumpet_fetch::model::Asset) -> bool {
    use crumpet_fetch::asset::Format::{AiModel, NewerAiModel};
    !asset.info.as_ref().is_some_and(|info| matches!(info.format, AiModel | NewerAiModel))
}

/// Would installing this accept licences the person has not read yet?
fn owes_licences(
    app: &crumpet_fetch::model::AppSummary,
    plan: &install::InstallPlan,
    accepted: &[crumpet_fetch::agreements::Accepted],
) -> bool {
    !crumpet_fetch_install::first::owed_by_plan(app, plan, accepted).is_empty()
}

/// Has another of the app's sources been chosen, which has not answered yet? What the page
/// lists is then still the last one's, and the person has just turned that down: nothing
/// is fetched from it, whichever button, file or question's answer asked for it.
pub(crate) fn left_already(store: &Store) -> bool {
    !store.get_switching_to().is_empty()
}

impl App {
    /// Fetch a file the store would not install on this device. It is checked like any
    /// other download and shown in the downloads folder; nothing is run or recorded.
    pub fn download_hidden(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let store = ui.global::<Store>();
        if left_already(&store) {
            return;
        }
        // One such download at a time, and none while this page's own install runs.
        if store.get_install_state() == 1 || self.hidden_downloads.load(Ordering::SeqCst) > 0 {
            return;
        }
        let id = store.get_app().id.to_string();
        let asset = {
            let current = self.current.lock().unwrap();
            let Some(release) = current.release() else { return };
            let Some(hidden) = release.hidden.get(index.max(0) as usize) else { return };
            if !can_be_fetched(&hidden.asset) {
                return;
            }
            hidden.asset.clone()
        };
        // Past any real option's index, so no install button takes it for its own.
        store.set_install_index(HIDDEN_BASE + index);
        store.set_install_state(1);
        store.set_install_progress(0.0);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        *self.cancel_hidden.lock().unwrap() = cancel.clone();
        *self.install_started.lock().unwrap() = Some(std::time::Instant::now());
        self.hidden_downloads.fetch_add(1, Ordering::SeqCst);
        let kept = asset.clone();
        self.job(
            move |app| {
                let http = app.catalog().http();
                let mut progress = |_: u64, _: Option<u64>| !cancel.load(Ordering::SeqCst);
                // A GOG game's installer for another system is fetched with the
                // person's sign-in, like one that is installed here.
                let from_gog =
                    asset.info.as_ref().is_some_and(|info| info.format == crumpet_fetch::asset::Format::GogGame);
                if from_gog {
                    app.lend_gog_key()?;
                }
                let _loan = app.lend_store_key(&asset.url)?;
                let done = install::execute(
                    &install::save_only(),
                    &asset,
                    http.as_ref(),
                    &app.dirs_with(None),
                    app.opener.as_ref(),
                    &mut progress,
                );
                if from_gog {
                    crumpet_fetch_accounts::gog_account::take_back();
                }
                done
            },
            move |app, ui, result| {
                app.hidden_downloads.fetch_sub(1, Ordering::SeqCst);
                // The page says it is done only where it still shows this download: on
                // another app's page an install of its own may be under way.
                let store = ui.global::<Store>();
                let here = store.get_app().id.as_str().eq_ignore_ascii_case(&id);
                if here && store.get_install_index() == HIDDEN_BASE + index {
                    store.set_install_state(0);
                }
                // No longer the number of what is under way, whatever page is open.
                if store.get_install_index() >= HIDDEN_BASE {
                    store.set_install_index(app.installing_index.load(Ordering::SeqCst));
                }
                match result {
                    Ok(outcome) if install::steam_link::waiting() => {
                        let _ = outcome;
                        app.watch_steam_starting(ui, None);
                    }
                    Ok(outcome) => app.toast(ui, &outcome.message, false),
                    Err(Error::Cancelled) => {
                        // What had come is not wanted, and nothing here carries it on.
                        install::discard_unfinished(&install::save_only(), &kept, &app.dirs_with(None));
                        app.toast(ui, "Download cancelled", false)
                    }
                    Err(e) => app.toast(ui, &format!("Download failed: {e}"), true),
                }
                // An update asked for meanwhile waited for this.
                app.next_in_line(ui);
            },
        );
    }

    /// What was under way has ended: whatever waited its turn behind it is begun.
    pub(crate) fn next_in_line(self: &Arc<Self>, ui: &AppWindow) {
        self.go_on(ui);
        self.start_queued(ui);
        self.update_next(ui);
    }

    /// Is Steam missing from this device? By what could start it (its own program, its
    /// Flatpak: `steam::installed_here`), on the device itself: a Steam installed and
    /// never started has no library of games yet, and a folder of Steam's name with no
    /// Steam to start (Proton's) did not mean there was one. For a made-up device, and
    /// a test's, by its library.
    pub(crate) fn lacks_steam(&self) -> bool {
        let os = self.platform.read().unwrap().os;
        if let Some(libraries) = &self.steam_libraries {
            return libraries.is_empty();
        }
        if self.real_device {
            return !crumpet_fetch::source::steam::installed_here(os);
        }
        crumpet_fetch::source::steam::default_libraries(os).is_empty()
    }

    /// The page of an app that nothing here can install until a source is set up or turned
    /// on (Flatpak, a Flathub that is off): done, and the app installed after it.
    pub fn install_helper(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let helper = store.get_helper_id().to_string();
        if helper == crate::pages::TURN_ON_FLATHUB {
            return self.turn_on_flathub(ui);
        }
        if helper == crate::pages::TURN_ON_MULTILIB {
            return self.turn_on_multilib(ui);
        }
        let Some(id) = AppId::parse(&helper) else { return };
        // A new source of apps comes with these two, which the PIN guards wherever it is
        // asked for.
        use crumpet_fetch::told::Helper;
        let page = store.get_app().id.to_string();
        match id.key.to_lowercase().as_str() {
            "flatpak" => self.request_setting(ui, crate::settings::Change::SetUp(Helper::Flatpak, page)),
            "snapd" => self.request_setting(ui, crate::settings::Change::SetUp(Helper::Snapd, page)),
            _ => {
                let first = First { name: store.get_helper_name().to_string(), any: vec![id], ..First::default() };
                self.ask_first(ui, first, page, Then::Page);
            }
        }
    }

    /// Set up Flatpak or snapd from this system's own repositories, so that the apps of
    /// Flathub or the Snap Store are searched and installed here: from Settings for
    /// itself (`page` is empty), from the page of an app that needs it with that app after it.
    pub fn set_up(self: &Arc<Self>, ui: &AppWindow, helper: crumpet_fetch::told::Helper, page: String) {
        let first = self.first_for(helper);
        let name = first.name.clone();
        let Some(package) = first.any.first() else {
            return self.toast(ui, &format!("{name} is set up already, or isn't set up this way here."), true);
        };
        if self.catalog().source_summary(package).is_err() {
            return self.toast(ui, &format!("{name} isn't in this system's software sources."), true);
        }
        let then = if page.is_empty() { Then::Nothing } else { Then::Page };
        self.toast(ui, &format!("Setting up {name}…"), false);
        self.put_in_first(ui, first, page, then);
    }

    /// Is this the app being downloaded right now?
    pub(crate) fn installing_is(&self, id: &str) -> bool {
        self.installing.lock().unwrap().as_ref().is_some_and(|(busy, _)| busy.eq_ignore_ascii_case(id))
    }

    /// Why this file of the page is not to be installed now, on a Linux: it is an Android app
    /// and they were switched off, or the app is here as the other kind.
    fn kept_from_installing(&self, index: i32) -> Option<&'static str> {
        let (id, format) = {
            let current = self.current.lock().unwrap();
            let option = current.release()?.options.get(index.max(0) as usize)?;
            (current.details.as_ref()?.summary.id.clone(), option.info.format)
        };
        let installed = self.state().installed(&id.to_string()).is_some();
        self.catalog().kept_from_installing(&id, installed, format)
    }

    /// Is this file of the page a version its maker wants chosen by whoever has the app?
    fn is_to_be_chosen(&self, index: i32) -> bool {
        let current = self.current.lock().unwrap();
        let option = current.release().and_then(|release| release.options.get(index.max(0) as usize));
        option.is_some_and(|option| option.plan.action == Action::UpgradeMacApp)
    }

    pub fn install(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let store = ui.global::<Store>();
        if store.get_install_state() == 1 {
            return;
        }
        if left_already(&store) {
            // (What was said yes to was for this one time, and is not kept for a later one.)
            self.forget_answers();
            let card = store.get_app();
            return self.toast_about(ui, &format!("{} could not be installed.", card.name), &card.id);
        }
        let (here, answered_as) = {
            let current = self.current.lock().unwrap();
            let answered = current.details.as_ref().map(|details| details.summary.id.to_string());
            (current.id.clone(), answered.unwrap_or_else(|| current.id.clone()))
        };
        // (Put back while it is being taken off, the two would get in each other's way.)
        if self.is_leaving(&here) {
            return self.toast(ui, &format!("Uninstalling {}…", store.get_app().name), false);
        }
        // Already waiting its turn: asking again takes it out of the queue.
        let gone = {
            let mut queue = self.download_queue.lock().unwrap();
            let at = queue.iter().position(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(&here));
            at.and_then(|at| queue.remove(at))
        };
        if let Some(gone) = gone {
            store.set_queued(false);
            self.not_coming(ui, &here);
            self.show_activity(ui);
            self.toast(ui, &format!("{} is no longer queued", gone.name), false);
            return;
        }
        // (By the name its source answers to: a page opened under a project's old name
        // is the same app.)
        if self.updated_elsewhere(ui, &answered_as) {
            return;
        }
        // What is here, or the switch for Android apps, may have changed since the page was read.
        if let Some(why) = self.kept_from_installing(index) {
            return self.toast(ui, why, true);
        }
        // (An update the store installs by itself does not come this way, and asks
        // nothing: see `update_app`.)
        // A source where nobody checks what is published: said once, before the PIN.
        if self.warns_before_first_install(ui, index) {
            return;
        }
        // The first torrent Crumpet Market's own client downloads: whether to share
        // what it downloads, asked once.
        if self.asks_to_share(ui, index) {
            return;
        }
        // Licences it accepts for the person: read and accepted first, once each.
        if self.asks_to_accept(ui, index) {
            return;
        }
        // A package that sets up its maker's own software source: from then on the
        // system takes updates from there. Asked before anything is fetched, and so
        // before the password.
        if let Some(source) = self.source_it_sets_up(index) {
            if !self.answered(&self.source_accepted, &here) {
                let name = store.get_app().name.to_string();
                let text = format!(
                    "Installing {name} also sets up {source} as a software source: this system then takes its updates from there, with the rest of its updates."
                );
                self.ask(ui, 1, &format!("Add {source} as a software source?"), &text, Guarded::AddsSource(index));
                store.set_gate_no(l("Cancel"));
                store.set_gate_yes(l("Install"));
                return;
            }
        }
        // It changed hands since it was installed: never installed without a word.
        // An update the store was making by itself is left for the person.
        let changed = self.guard.lock().unwrap().as_ref().filter(|(id, _, _)| *id == here).map(|(_, _, c)| c.clone());
        if let Some(changes) = changed.filter(|changes| !changes.is_empty()) {
            if !self.answered(&self.change_accepted, &here) {
                self.ask_about_changes(
                    ui,
                    "This has changed since you installed it",
                    &changes,
                    Guarded::Changed(index),
                );
                return;
            }
        }
        // A Mac app's version that its maker wants chosen: the one that is here goes, and the
        // licence for it may not do for the new one. Said nowhere else before the button.
        if self.is_to_be_chosen(index) && !self.answered(&self.upgrade_accepted, &here) {
            let name = store.get_app().name.to_string();
            let title = format!("Replace {name} with its new version?");
            let text = "Its maker wants you to choose this version yourself: it may need a new licence. The version you have now is replaced.";
            self.ask(ui, 1, &title, text, Guarded::Upgrade(index));
            store.set_gate_no(l("Not now"));
            store.set_gate_yes(l("Update"));
            return;
        }
        if self.needs_pin_to_install(&format!("install:{here}")) {
            let name = store.get_app().name;
            self.ask(ui, 2, &format!("Enter the PIN to install {name}"), PIN_FOR_INSTALLS, Guarded::Install(index));
            return;
        }
        // Every question is answered: those answers are spent on this install.
        let replaces = self.replace_accepted.lock().unwrap().take().filter(|(app, _)| *app == here).map(|(_, id)| id);
        self.forget_answers();
        // "Ask where to save each download": now, before anything is fetched.
        let action = {
            let current = self.current.lock().unwrap();
            current.release().and_then(|r| r.options.get(index.max(0) as usize).map(|o| o.plan.action.clone()))
        };
        // The folder the person chose, if asked: it goes with this install, and no other.
        let folder = match action.map(|action| self.ask_where_to_save(&action)) {
            Some(None) => return,
            Some(Some(folder)) => folder,
            None => None,
        };
        let (details, option, version) = {
            let current = self.current.lock().unwrap();
            let Some(details) = current.details.clone() else { return };
            let Some(release) = current.release() else { return };
            let Some(option) = release.options.get(index.max(0) as usize).cloned() else { return };
            (details, option, release.version.clone())
        };
        let placing = option.plan.action == Action::PlaceAppImage;
        let requirement = if placing { self.needed.lock().unwrap().clone() } else { None };
        let lacks_fuse = placing && self.lacks_fuse.load(Ordering::SeqCst);
        let name = self.name_on_page(&store, &details.summary);
        let seen =
            self.guard.lock().unwrap().as_ref().filter(|(id, _, _)| *id == here).map(|(_, seen, _)| seen.clone());
        let asked_to_update = self.aur_update.lock().unwrap().take_if(|update| *update == here).is_some();
        let replacing = match self.makes_way_said.lock().unwrap() {
            said if said.id == here && !asked_to_update => said.names.clone(),
            _ => Vec::new(),
        };
        let waiting = Waiting {
            details,
            option,
            version,
            index,
            name,
            folder,
            requirement,
            lacks_fuse,
            seen,
            replaces,
            replacing,
            got: Vec::new(),
            unattended: false,
            only_first: false,
            updates: false,
        };
        // One at a time: behind another app's download, this one waits its turn.
        let busy = self.installing.lock().unwrap().as_ref().map(|(_, name)| name.clone());
        if let Some(busy) = busy {
            let name = waiting.name.clone();
            self.download_queue.lock().unwrap().push_back(waiting);
            *self.queued_at.lock().unwrap() = Some(std::time::Instant::now());
            store.set_queued(true);
            self.show_activity(ui);
            self.toast(ui, &format!("{name} is queued. It starts when {busy} has finished."), false);
            return;
        }
        self.start_install(ui, waiting, false);
    }

    /// Is this favourite not on this device: neither in the library nor part of the system?
    pub(crate) fn is_missing(&self, state: &crate::state::State, id: &str) -> bool {
        state.installed(id).is_none() && !AppId::parse(id).is_some_and(|app| self.catalog().is_built_in(&app))
    }

    /// Is it missing, and something "Install them all" can put in? (Not where its source has no
    /// page yet: see `not_yet`.)
    pub(crate) fn is_to_install(&self, state: &crate::state::State, id: &str) -> bool {
        self.is_missing(state, id) && !AppId::parse(id).is_some_and(|app| crate::not_yet::is(app.source))
    }

    /// Install every favourite that is not installed yet, one after another, each the
    /// best file for this device. Those that need the person (a password, an installer
    /// to click through, FUSE put in first) are left for their own page.
    pub fn install_favourites(self: &Arc<Self>, ui: &AppWindow) {
        // One PIN is for all of them: it was asked for them together.
        if self.needs_pin_to_install("install:favourites") {
            return self.ask(ui, 2, "Enter the PIN to install them", PIN_FOR_INSTALLS, Guarded::Favourites);
        }
        let state = self.state();
        let wanted: Vec<(AppId, String, bool)> = state
            .favourites
            .iter()
            .filter(|app| {
                self.is_to_install(&state, &app.id) && !self.installing_is(&app.id) && !self.is_queued(&app.id)
            })
            .filter_map(|app| Some((AppId::parse(&app.id)?, app.name.clone(), app.brought)))
            .collect();
        // (One of a project's several apps may be here by another of its ids.)
        let library = state.shared.library.clone();
        let library = crumpet_fetch::library::Library { library, ..Default::default() };
        let warned = state.settings.warned_sources.clone();
        let accepted = state.accepted.clone();
        if wanted.is_empty() {
            return self.toast(ui, "Every one of your favourites is already here.", false);
        }
        self.toast(ui, &format!("Looking up {}…", plural(wanted.len(), "app")), false);
        let lacks_fuse = self.lacks_fuse.load(Ordering::SeqCst);
        self.job(
            move |app| {
                let catalog = app.catalog();
                let (mut ready, mut left) = (Vec::new(), Vec::new());
                for (id, name, brought) in wanted {
                    // What the Install button on its page would ask first is not skipped
                    // here: a source nobody vets needs its warning read, and anything
                    // from one that came by a list needs a look at its page; licences it
                    // accepts for the person are read there too.
                    let unvetted = crumpet_fetch::safety::before_first_install(id.source, "").is_some();
                    if unvetted && (brought || !warned.iter().any(|seen| seen == id.source.prefix())) {
                        left.push(name);
                        continue;
                    }
                    let looked = catalog.details_here(&id, &library.of_project(&id)).ok();
                    if looked.as_ref().is_some_and(|(details, known)| {
                        known.is_some() || library.installed(&details.summary.id.to_string()).is_some()
                    }) {
                        continue;
                    }
                    let found = looked.and_then(|(details, _)| {
                        let release = details.release.clone()?;
                        let option = release.options.first().cloned()?;
                        Some((details, option, release.version))
                    });
                    // (Liked by two of its addresses, it is one app and one file.)
                    let twice = |option: &crumpet_fetch::model::InstallOption| {
                        ready.iter().any(|other: &Waiting| other.option.asset.url == option.asset.url)
                    };
                    match found {
                        Some((_, option, _)) if twice(&option) => {}
                        // Only what can be done with nobody there.
                        Some((details, option, version))
                            if install::unattended(&option.plan)
                                && !(option.plan.action == Action::PlaceAppImage && lacks_fuse)
                                && !owes_licences(&details.summary, &option.plan, &accepted) =>
                        {
                            let seen = Some(catalog.seen_now(&details.summary));
                            ready.push(Waiting {
                                details,
                                option,
                                version,
                                index: 0,
                                name,
                                folder: None,
                                requirement: None,
                                lacks_fuse: false,
                                seen,
                                replaces: None,
                                replacing: Vec::new(),
                                got: Vec::new(),
                                unattended: false,
                                only_first: false,
                                updates: false,
                            });
                        }
                        _ => left.push(name),
                    }
                }
                (ready, left)
            },
            |app, ui, (mut ready, left)| {
                // Pressed twice while the first was still looking things up: what the
                // first press queued (or has since installed) is not queued again.
                let state = app.state();
                ready.retain(|waiting| {
                    let id = waiting.details.summary.id.to_string();
                    state.installed(&id).is_none() && !app.installing_is(&id) && !app.is_queued(&id)
                });
                let count = ready.len();
                app.download_queue.lock().unwrap().extend(ready);
                let waiting = !app.download_queue.lock().unwrap().is_empty();
                let mut said = match count {
                    0 if left.is_empty() && !waiting => "Every one of your favourites is already here.".to_string(),
                    0 => "None of them can be installed with nobody there.".to_string(),
                    n => format!("Installing {}, one after another.", plural(n, "app")),
                };
                if !left.is_empty() {
                    said = format!("{said} Open these to install them: {}.", left.join(", "));
                }
                if app.installing.lock().unwrap().is_none() {
                    app.start_queued(ui);
                }
                app.show_activity(ui);
                app.toast(ui, &said, false);
            },
        );
    }

    /// For tests, where a download is over before the next thing can be asked for:
    /// say that one is going (`Some((id, name))`), or that it has just finished.
    #[doc(hidden)]
    pub fn hold_download(self: &Arc<Self>, ui: &AppWindow, going: Option<(String, String)>) {
        let finished = going.is_none();
        let for_another = going.as_ref().is_some_and(|(id, _)| self.afters.lock().unwrap().wants(id));
        self.installing_only_first.store(for_another, Ordering::SeqCst);
        *self.installing.lock().unwrap() = going;
        self.show_first(&ui.global::<Store>());
        if finished {
            self.start_queued(ui);
            self.update_next(ui);
        }
        self.show_activity(ui);
    }

    /// For tests: was the install that is going told to stop?
    #[doc(hidden)]
    pub fn is_to_stop(&self) -> bool {
        self.cancel_install.lock().unwrap().load(Ordering::SeqCst)
    }

    /// For tests: the next download pauses itself part-way, as if Pause had been
    /// pressed while it was going (under test a download is over at once).
    #[doc(hidden)]
    pub fn pause_the_next_download(&self) {
        self.pause_next.store(true, Ordering::SeqCst);
    }

    /// An app's name as its page gives it, when that page is the one open.
    pub(crate) fn name_on_page(&self, store: &Store, app: &AppSummary) -> String {
        let shown = store.get_app();
        if shown.id.as_str().eq_ignore_ascii_case(&app.id.to_string()) && !shown.name.is_empty() {
            shown.name.to_string()
        } else {
            app.name.clone()
        }
    }

    /// Is this app waiting its turn to be downloaded?
    pub(crate) fn is_queued(&self, id: &str) -> bool {
        self.download_queue.lock().unwrap().iter().any(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(id))
    }

    /// Start the next download that was waiting, if nothing is going.
    pub(crate) fn start_queued(self: &Arc<Self>, ui: &AppWindow) {
        if self.installing.lock().unwrap().is_some() {
            return;
        }
        loop {
            let Some(next) = self.download_queue.lock().unwrap().pop_front() else { return };
            // (What was asked to be uninstalled since then is not put back.)
            if !self.is_leaving(&next.details.summary.id.to_string()) {
                return self.start_install(ui, next, true);
            }
        }
    }

    /// An install that is not to be begun after all: what it had downloaded goes, its page
    /// and the Library no longer say that it is on its way, and the next one has its turn.
    fn let_go_of(self: &Arc<Self>, ui: &AppWindow, waiting: Waiting) {
        let id = waiting.details.summary.id.to_string();
        install::discard_unfinished(
            &waiting.option.plan,
            &waiting.option.asset,
            &self.dirs_with(waiting.folder.clone()),
        );
        let store = ui.global::<Store>();
        if store.get_updating_id().as_str().eq_ignore_ascii_case(&id) {
            store.set_updating_id(SharedString::new());
        }
        if store.get_app().id.as_str().eq_ignore_ascii_case(&id) {
            store.set_install_state(0);
            store.set_install_message(SharedString::new());
            store.set_queued(false);
        }
        self.not_coming(ui, &id);
        self.show_activity(ui);
        self.next_in_line(ui);
    }

    pub(crate) fn start_install(self: &Arc<Self>, ui: &AppWindow, waiting: Waiting, queued: bool) {
        let store = ui.global::<Store>();
        // Asked to be uninstalled while it was looked up.
        if self.is_leaving(&waiting.details.summary.id.to_string()) {
            return;
        }
        // An update of a copy the person had beside the system's, and has removed since:
        // resumed or come to its turn, it would put that copy back.
        if self.updated_elsewhere(ui, &waiting.details.summary.id.to_string()) {
            return self.let_go_of(ui, waiting);
        }
        // One at a time: something was begun while this one was looked up, and this one
        // takes its turn after it.
        if self.installing.lock().unwrap().is_some() {
            let id = waiting.details.summary.id.to_string();
            // Asked for by something else that needs it, while it is being installed.
            if self.installing_is(&id) && self.afters.lock().unwrap().wants(&id) {
                self.installing_only_first.fetch_and(waiting.only_first, Ordering::SeqCst);
                return self.show_first(&store);
            }
            {
                let mut queue = self.download_queue.lock().unwrap();
                match queue.iter_mut().find(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(&id)) {
                    Some(queued) => queued.only_first &= waiting.only_first,
                    None => queue.push_back(waiting),
                }
            }
            if store.get_app().id.as_str().eq_ignore_ascii_case(&id) {
                store.set_queued(true);
            }
            return self.show_activity(ui);
        }
        // What it cannot do without goes in before it.
        if let Some(first) = self.needs_first(&waiting) {
            return self.install_after(ui, first, waiting);
        }
        // Kept whole, to be resumed from if it is paused.
        let again = waiting.clone();
        self.pausing.store(false, Ordering::SeqCst);
        self.paused.lock().unwrap().retain(|paused| paused.details.summary.id != waiting.details.summary.id);
        let Waiting {
            details,
            option,
            version,
            index,
            name: asked_name,
            folder,
            requirement,
            lacks_fuse,
            seen,
            replaces,
            replacing,
            got,
            unattended: _,
            only_first,
            updates,
        } = waiting;
        self.installing_only_first.store(only_first, Ordering::SeqCst);
        // (An update that waited for something else: it let the others go on meanwhile.)
        if updates && !got.is_empty() {
            store.set_updating_id(details.summary.id.to_string().into());
        }
        // What the library's entry has already is what a Flatpak file may update.
        let mut accepted = self.accepted_keys();
        let entry = self.state().installed(&details.summary.id.to_string()).map(|entry| entry.flatpak.clone());
        accepted.extend(entry.filter(|flatpak| !flatpak.is_empty()).map(|flatpak| install::holds(&flatpak)));
        let take_over = replaces.clone();
        accepted.extend(replaces.map(|flatpak| install::may_replace(&flatpak)));
        // From the queue, the page that is open may be some other app's: its buttons
        // are left as they are.
        let on_page = store.get_app().id.as_str().eq_ignore_ascii_case(&details.summary.id.to_string());
        self.failed_away.lock().unwrap().remove(&details.summary.id.to_string().to_lowercase());
        if on_page || !queued {
            self.show_problem(&store, None);
            store.set_install_index(index);
            store.set_install_state(1);
            store.set_install_message(SharedString::new());
            store.set_queued(false);
            // (What stopped the last try goes from the list of what is known of it: "The
            // install stopped" stood there in red all through the next one.)
            if on_page {
                self.show_glance(&store);
            }
        }
        store.set_install_progress(0.0);
        store.set_install_live(SharedString::new());
        self.installing_index.store(index, Ordering::SeqCst);
        *self.installing.lock().unwrap() = Some((details.summary.id.to_string(), asked_name.clone()));
        if option.plan.action == Action::ServerApp {
            self.server_install_begins(ui, &details.summary.id.key);
        }
        self.install_event(ui, &details.summary.id.to_string(), &asked_name, InstallEvent::Started);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        *self.cancel_install.lock().unwrap() = cancel.clone();
        self.carried.begins(&again, &cancel);
        // A package manager at work (a package, or a package file handed to it, or Ubuntu
        // Touch's installing service, which goes on whoever asked it) is
        // let finish: stopping it half way can leave the system broken. (A package
        // file's download could be stopped, but the button would then be there for
        // the first part only, and gone as the person reaches for it.)
        let changes_system = matches!(option.plan.action, Action::RunCommand | Action::SystemPackage | Action::Click);
        self.install_changes_system.store(changes_system, Ordering::SeqCst);
        if on_page || !queued {
            // Its page offers no Cancel for what cannot be stopped half way.
            store.set_install_locked(changes_system);
        }
        *self.install_started.lock().unwrap() = Some(std::time::Instant::now());
        // (The page that waits for it said that it was queued.)
        self.show_first(&store);
        self.show_activity(ui);

        let inline = self.inline;
        let weak = self.ui.clone();
        let mut work_option = option.clone();
        // Crumpet Market's own update on Windows, over the copy its installer put in
        // place: the installer is run asking nothing, puts the new copy there and starts
        // it, and this one leaves (see packaging/windows/installer.nsi). Anything else
        // that ends in an installer is opened for the person, as before.
        let silent_self = crate::updates::is_own(self.store_app.as_ref(), &details.summary.id.to_string())
            && cfg!(target_os = "windows")
            && crate::updates::installed_copy(
                // (Only on Linux is `self_program` filled in at the start.)
                self.self_program.clone().or_else(|| std::env::current_exe().ok()).as_deref(),
                std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).as_deref(),
            )
            && work_option.plan.action == Action::OpenFile
            && work_option.asset.name.ends_with("-windows.exe"); // (not shown)
        if silent_self {
            work_option.plan.action = Action::RunSilently;
            // The new copy, started by the installer, must start as the store, not be
            // taken for a second one of this.
            let _ = std::fs::remove_file(crate::instance::note(&self.dirs.cache));
        }
        // Only the game's page in Steam is opened ("See it in Steam"): nothing is
        // installed, and the Activity list keeps no row for it.
        let page_only = option.asset.url.starts_with("steam://store/");
        // What it needs first (FUSE, for an AppImage) is installed first, as part of this.
        let layering = if lacks_fuse { self.layering.clone() } else { None };
        let log_id = details.summary.id.clone();
        let offered = version.clone();
        let log_title = format!("{} · {}", details.summary.name, option.label());
        // For the question to restart, once FUSE has been added for it.
        let fuse_for = details.summary.name.clone();
        let whole = again.clone();
        // For "Installing …", once it is here.
        let its_name = details.summary.name.clone();
        self.job(
            move |app| {
                // Everything it does is noted, for the person to read on the app's
                // page if they ask: most useful when it goes wrong.
                // Each line also goes to the page as it is written, for whoever
                // opens the log while it is still going.
                let tell = {
                    let weak = weak.clone();
                    move |line: &str| {
                        let line = line.to_string();
                        let add = move |ui: AppWindow| {
                            let store = ui.global::<Store>();
                            let so_far = store.get_install_live();
                            // The last of it: a page has room for a screenful.
                            let mut lines: Vec<&str> = so_far.lines().collect();
                            lines.push(&line);
                            let from = lines.len().saturating_sub(200);
                            store.set_install_live(lines[from..].join("\n").into());
                        };
                        if inline {
                            if let Some(ui) = weak.upgrade() {
                                add(ui);
                            }
                        } else {
                            let weak = weak.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = weak.upgrade() {
                                    add(ui);
                                }
                            });
                        }
                    }
                };
                // What it is on once its own download is over (Proton being fetched for a
                // Windows program, its installer running): said in place of the
                // download's figure, which stood at 100% all that while.
                let by_steps = std::rc::Rc::new(std::cell::Cell::new(false));
                let say_step = {
                    let (weak, by_steps) = (weak.clone(), by_steps.clone());
                    let name = its_name.clone();
                    move |stage: install::stage::Stage| {
                        by_steps.set(true);
                        let mut line = crate::i18n::tr(&stage.line(&name));
                        if let Some(size) = stage.downloaded() {
                            line = format!("{line}  ·  {size}");
                        }
                        let share = stage.share();
                        let say = move |ui: AppWindow| {
                            let store = ui.global::<Store>();
                            store.set_install_step(line.into());
                            // (Not back from where the download had brought it, for the last step.)
                            let last = stage == install::stage::Stage::Installing;
                            store.set_install_progress(if last {
                                share.max(store.get_install_progress().min(0.98))
                            } else {
                                share
                            });
                            // The same in the Activity list and the corner.
                            crate::activity::tick(&ui);
                        };
                        if inline {
                            if let Some(ui) = weak.upgrade() {
                                say(ui);
                            }
                        } else {
                            let weak = weak.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = weak.upgrade() {
                                    say(ui);
                                }
                            });
                        }
                    }
                };
                let (result, lines) =
                    install::journal::keep_telling(tell, || -> crumpet_fetch::Result<install::Outcome> {
                        // FUSE from the system's repositories where it can be had. Where it
                        // cannot (no such package, or the install did not go through), the app
                        // is unpacked instead, which needs none. Either way the person is not
                        // sent to do anything.
                        let mut unpack = lacks_fuse && requirement.is_none() && layering.is_none();
                        if let Some(package) = &requirement {
                            unpack = app.install_requirement(package).is_err();
                        }
                        let mut last_percent = 0u64;
                        let mut progress = |done: u64, total: Option<u64>| {
                            if let Some(total) = total.filter(|t| *t > 0 && !by_steps.get()) {
                                let percent = done * 100 / total;
                                // One UI update per percent is plenty.
                                if percent != last_percent {
                                    last_percent = percent;
                                    app.music_install_at(percent as f32 / 100.0);
                                    app.carried_so_far(&whole.name, percent as u32);
                                    let set = move |ui: AppWindow| {
                                        ui.global::<Store>().set_install_progress(percent as f32 / 100.0);
                                        // The same in the Activity list, whatever page is open.
                                        crate::activity::tick(&ui);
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
                                }
                            }
                            // (A test's stand-in for Pause pressed while it is going.)
                            if app.pause_next.swap(false, Ordering::SeqCst) {
                                app.pausing.store(true, Ordering::SeqCst);
                                return false;
                            }
                            !cancel.load(Ordering::SeqCst)
                        };
                        // A website on a TV opens in Crumpet Browser: fetched first when it is not there.
                        let on_a_tv = work_option.asset.info.as_ref().is_some_and(|info| info.tv);
                        if work_option.plan.action == Action::WebApp && on_a_tv {
                            app.ensure_browser(&mut progress)?;
                        }
                        // A server's page on a TV opens in it as well. The server runs without
                        // it, so one that can't be had now is fetched when its page is opened.
                        if work_option.plan.action == Action::ServerApp && app.opens_sites_in_browser() {
                            match app.ensure_browser(&mut progress) {
                                Err(Error::Cancelled) => return Err(Error::Cancelled),
                                Err(e) => install::journal::note(e.to_string()),
                                Ok(_) => {}
                            }
                        }
                        let http = app.catalog().http();
                        // A website's entry among the device's apps carries the site's own
                        // picture: fetched now if the page has not got it yet.
                        if work_option.plan.action == Action::WebApp {
                            let host = work_option.asset.url.trim_start_matches("https://").trim_end_matches('/');
                            if let Some(id) = AppId::parse(&format!("web:{host}")) {
                                let key = crumpet_fetch::icons::app_key(&id);
                                let _ = crumpet_fetch::icons::fetch_site(
                                    http.as_ref(),
                                    &app.dirs.cache.join("icons"),
                                    &key,
                                    &id.key,
                                );
                            }
                        }
                        // A build from the AUR runs on the computer the store looks at (a
                        // made-up one in tests), through the same password prompt as the rest.
                        let mut outcome = if crumpet_fetch_install::community::is_one(&log_id) {
                            // An add-on goes into its game or app, with what it needs.
                            let platform = app.platform.read().unwrap().clone();
                            let version = Some(offered.as_str()).filter(|version| !version.is_empty());
                            crumpet_fetch_install::community::add(
                                &app.catalog(),
                                &app.dirs,
                                &platform,
                                &log_id,
                                version,
                                take_over.as_deref(),
                                &mut progress,
                            )?
                        } else if work_option.plan.action == Action::ServerApp {
                            // Said in words as it goes: what is downloaded is unpacked,
                            // and then the app has to come up.
                            let weak = weak.clone();
                            let mut say = |line: &str, share: Option<f32>| {
                                let line = l(line);
                                let say = move |ui: AppWindow| {
                                    let store = ui.global::<Store>();
                                    store.set_install_step(line);
                                    if let Some(share) = share {
                                        store.set_install_progress(share);
                                    }
                                    crate::activity::tick(&ui);
                                };
                                if inline {
                                    if let Some(ui) = weak.upgrade() {
                                        say(ui);
                                    }
                                } else {
                                    let weak = weak.clone();
                                    let _ = slint::invoke_from_event_loop(move || {
                                        if let Some(ui) = weak.upgrade() {
                                            say(ui);
                                        }
                                    });
                                }
                            };
                            let server = work_option.asset.url.clone();
                            let server = crumpet_fetch::servers::asked_in(&server).unwrap_or_default();
                            // (Or a test's stand-in for Pause, as with a download.)
                            let goes_on = || {
                                if app.pause_next.swap(false, Ordering::SeqCst) {
                                    app.pausing.store(true, Ordering::SeqCst);
                                    return false;
                                }
                                !cancel.load(Ordering::SeqCst)
                            };
                            app.set_up_server(server, &mut say, &goes_on)?
                        } else if work_option.plan.action == Action::BuildFromAur {
                            let name = work_option.asset.name.split_whitespace().next().unwrap_or_default();
                            // Said in words as it goes: a build has no size to count down.
                            let weak = weak.clone();
                            let mut stepping = |done: u64, total: Option<u64>| {
                                let doing = match done {
                                    0 => "Fetching the build script…".to_string(),
                                    1 => "Checking what the build needs. Your system may ask for your password…".into(),
                                    2 => "Building it. This can take a while…".into(),
                                    _ if replacing.is_empty() => "Installing it. Your system asks for your password…".into(),
                                    _ => format!(
                                        "Installing it in place of {}. Your system asks for your password…",
                                        replacing.join(", ")
                                    ),
                                };
                                let say = move |ui: AppWindow| ui.global::<Store>().set_install_step(l(doing));
                                if inline {
                                    if let Some(ui) = weak.upgrade() {
                                        say(ui);
                                    }
                                } else {
                                    let weak = weak.clone();
                                    let _ = slint::invoke_from_event_loop(move || {
                                        if let Some(ui) = weak.upgrade() {
                                            say(ui);
                                        }
                                    });
                                }
                                progress(done, total)
                            };
                            install::aur::carry_out(app.host.as_ref(), http.as_ref(), &app.dirs, name, &replacing, &mut stepping)?
                        } else if let (Action::Torrent, Some(client)) = (&work_option.plan.action, app.own_torrents()) {
                            // Crumpet Market's own client fetches it, unless the person chose another:
                            // the torrent file itself, where its checksum is published, once
                            // Crumpet Market has checked it.
                            let checked = install::checked_torrent(http.as_ref(), &work_option.asset, &app.dirs)?;
                            match &checked {
                                Some((file, _)) => client.add(&log_id.to_string(), &file.to_string_lossy())?,
                                None => client.add(&log_id.to_string(), &work_option.asset.url)?,
                            }
                            // Read as it was added: not needed any more.
                            if let Some((file, _)) = &checked {
                                let _ = std::fs::remove_file(file);
                            }
                            install::Outcome {
                                message: match checked {
                                    Some(_) => "Checksum verified. Crumpet Market is downloading it.".to_string(),
                                    None => "Crumpet Market is downloading it.".to_string(),
                                },
                                file: None,
                                store_managed: false,
                                flatpak_app: None,
                                package: None,
                                source: None,
                            }
                        } else if let (Action::Torrent, Some(qbittorrent)) =
                            (&work_option.plan.action, app.qbittorrent())
                        {
                            // The person's own qBittorrent takes it, where they chose that: by
                            // the magnet link of the torrent file Crumpet Market checked, where it could.
                            let checked = install::checked_torrent(http.as_ref(), &work_option.asset, &app.dirs)?;
                            let link =
                                checked.as_ref().map_or(work_option.asset.url.clone(), |(_, magnet)| magnet.clone());
                            if let Some((file, _)) = &checked {
                                let _ = std::fs::remove_file(file);
                            }
                            crumpet_fetch_install::qbittorrent::sign_in(http.as_ref(), &qbittorrent)?.add(&link)?;
                            install::Outcome {
                                message: match checked {
                                    Some(_) => {
                                        "Checksum verified. qBittorrent has it, and is downloading it.".to_string()
                                    }
                                    None => "qBittorrent has it, and is downloading it.".to_string(),
                                },
                                file: None,
                                store_managed: false,
                                flatpak_app: None,
                                package: None,
                                source: None,
                            }
                        } else {
                            // Crumpet Market itself: only a file that Crumpet Market's own release workflow built,
                            // as GitHub's signed build record says, is put in place. The
                            // download is then held to that file's checksum.
                            #[cfg(target_os = "linux")]
                            if app.real_device && crate::updates::is_own(app.store_app.as_ref(), &log_id.to_string()) {
                                crate::provenance::check(
                                    http.as_ref(),
                                    &log_id.key,
                                    install::checkable_digest(&work_option.asset),
                                    &offered,
                                )?;
                            }
                            // A game from the person's GOG library is fetched with their
                            // sign-in: the key is lent for this one install, and taken back
                            // however it ends.
                            let from_gog = work_option.plan.action == install::Action::GogGame;
                            if from_gog {
                                app.lend_gog_key()?;
                            }
                            // So is one bought at a store the person added.
                            let _loan = app.lend_store_key(&work_option.asset.url)?;
                            // One from their Epic library likewise.
                            let from_epic = work_option.plan.action == install::Action::EpicGame;
                            if from_epic {
                                app.lend_epic()?;
                            }
                            // On the machine the store asks of its system updates: on a TV, a
                            // package file's password is asked for on screen; in the demo and
                            // the tests, the machine is made up.
                            // (A newer Windows program goes where the one here is.)
                            let own = log_id.to_string();
                            let here = app.state().installed(&own).cloned();
                            let done = install::stage::telling(say_step, || {
                                install::execute_for(
                                    Some(install::ForApp { id: &own, here: here.as_ref() }),
                                    app.host.as_ref(),
                                    &work_option.plan,
                                    &work_option.asset,
                                    http.as_ref(),
                                    &app.dirs_with(folder.clone()),
                                    app.opener.as_ref(),
                                    &accepted,
                                    &mut progress,
                                )
                            });
                            if from_gog {
                                crumpet_fetch_accounts::gog_account::take_back();
                            }
                            if from_epic {
                                crumpet_fetch_accounts::epic_account::take_back();
                            }
                            done?
                        };
                        // On a read-only system, once the file is here and is seen to need it:
                        // FUSE is added on top of the image, to work from the next restart.
                        if let (Some(tool), Some(file)) = (&layering, outcome.file.as_ref()) {
                            if crumpet_fetch_install::needs::wants_fuse_library(file) != Some(false) {
                                // (Added: the question to restart, which follows, says so.)
                                if !app.stage_fuse(tool) {
                                    unpack = true;
                                }
                            }
                        }
                        if unpack {
                            if let Some(file) = outcome.file.clone() {
                                match install::unpack_appimage(&file) {
                                    Ok(program) => {
                                        outcome.file = Some(program);
                                        outcome.message =
                                            format!("{} Unpacked, so it runs here without FUSE.", outcome.message);
                                    }
                                    // Left as the file it is; opening it will say what is wrong.
                                    Err(e) => outcome.message = format!("{} {e}", outcome.message),
                                }
                            }
                        }
                        // Sunshine's files alone do not play anything yet.
                        let new = app.state().installed(&log_id.to_string()).is_none();
                        if new && crumpet_fetch::servers::is_sunshine(&log_id) {
                            app.set_up_sunshine();
                        }
                        Ok(outcome)
                    });
                // Steam was started and did not come up: what it said goes into this
                // log ("See the log" on the page), and into a file among Market's own.
                let mut lines = lines;
                if result.is_err() && work_option.asset.url.starts_with("steam://") {
                    lines.extend(app.keep_steam_start());
                }
                // Handed to another store, and it took it: nothing was installed here,
                // and a log of that would give the page a Manage tab holding only the
                // hand-over, as if the game were here. (One that failed is kept.)
                if result.is_ok() && matches!(work_option.plan.action, Action::OpenStore | Action::OpenLauncher) {
                    let _ = std::fs::remove_file(app.install_log_path(&log_id));
                } else {
                    app.keep_install_log(&log_id, &log_title, &lines);
                }
                app.install_ended(whole, result);
            },
            move |app, ui, ()| {
                let Some(result) = app.take_ended() else { return };
                ui.global::<Store>().set_install_step(SharedString::new());
                app.show_install_log(ui);
                if app.fuse_just_staged.swap(false, Ordering::SeqCst) {
                    app.when_answered(ui, move |app, ui| app.ask_restart(ui, &fuse_for));
                }
                let store = ui.global::<Store>();
                let fetched = app.record_fetched(ui);
                // Started from the Library page rather than an app page?
                let updating_in_place = !store.get_updating_id().is_empty();
                store.set_updating_id(SharedString::new());
                *app.installing.lock().unwrap() = None;
                if option.plan.action == Action::ServerApp {
                    app.look_at_server(&details.summary.id.key);
                }
                // (Installed again: no longer on its way out.)
                app.leaving.lock().unwrap().remove(&details.summary.id.key.to_lowercase());
                // It stopped at something that is missing: that is put in, and this begun
                // again after it. Nothing has failed.
                if result.as_ref().is_err_and(|e| app.goes_on_after(ui, e, &again)) {
                    return app.show_activity(ui);
                }
                // Something waits for it (a game, for its launcher): that goes on, or says
                // why it cannot.
                // (An archive with no program in it is no help to it, and never will be.)
                let no_program = result.as_ref().ok().filter(|outcome| {
                    option.plan.action == Action::PlaceArchive && !outcome.store_managed
                });
                let no_program = no_program.map(|outcome| Error::Unsupported(outcome.message.clone()));
                let there = match (&result, &no_program) {
                    (Err(e), _) | (_, Some(e)) => Err(e),
                    (Ok(_), None) => Ok(!matches!(option.plan.action, Action::OpenFile | Action::Reveal)),
                };
                let first_of = app.first_ended(ui, &details.summary.id, there);
                // Is its page the one that is open? If the person has moved on to
                // another app's, that page is not the place to say how this one went.
                // Nor is a page that has been shut: the last app shown stays on
                // record behind Home or the Library, and a failure was "said" on a
                // page nobody was looking at, with no message at all.
                // Nor one on its way to another of the app's sources: what is said on it
                // goes with it.
                let on_page = store.get_details_open()
                    && !left_already(&store)
                    && store.get_app().id.as_str().eq_ignore_ascii_case(&details.summary.id.to_string());
                // Its page was shut while it went on: nothing is under way there any more.
                // Left as it was, Crumpet Market went on believing that something was
                // being installed: it would not close, and no update began. (A file for
                // another device that is still being fetched is its own page's.)
                if !on_page && store.get_install_state() == 1 && app.hidden_downloads.load(Ordering::SeqCst) == 0 {
                    store.set_install_state(0);
                }
                let from_aur = option.plan.action == Action::BuildFromAur;
                // How it ended is kept for the Activity list, whatever page is open.
                // (One the person stopped is not an ending worth keeping.)
                let whose = (details.summary.id.to_string(), app.name_on_page(&store, &details.summary));
                // Steam was not running: it is starting, and the page in it comes once
                // it is ready. Said on the button meanwhile.
                // (What Steam does next is said once Steam has the address.)
                let steam_starting = result.is_ok() && install::steam_link::waiting();
                // Its own installer is at work and starts the new copy: this one leaves.
                if silent_self && result.is_ok() {
                    app.toast(ui, "Restarting into the new Crumpet Market…", false);
                    if !app.inline {
                        let _ = slint::quit_event_loop();
                    }
                    return;
                }
                match &result {
                    Ok(_) if steam_starting && page_only => app.watch_steam_starting(ui, None),
                    Ok(outcome) if steam_starting => {
                        app.watch_steam_starting(ui, Some((whose.0.clone(), whose.1.clone(), outcome.message.clone())));
                    }
                    Ok(outcome) if page_only => app.toast(ui, &outcome.message, false),
                    Ok(outcome) => {
                        let how = is_there(&option.plan.action, details.summary.id.source, outcome);
                        let event = InstallEvent::Ended { said: &outcome.message, how };
                        app.install_event(ui, &whose.0, &whose.1, event);
                        // The browser chosen for web apps, now here: they open in it.
                        #[cfg(not(target_os = "android"))]
                        app.browser_installed(ui, &whose.0);
                    }
                    Err(crumpet_fetch::Error::Cancelled) => {}
                    // (The line Fetch tells, about this app by name: the list has no
                    // room for more, and its page has the rest.)
                    Err(e) => {
                        let said = e.told(&whose.1).summary;
                        app.install_event(ui, &whose.0, &whose.1, InstallEvent::Ended { said: &said, how: End::Failed });
                    }
                }
                // Stopped, or handed on: its bells go, with nothing to mark.
                app.music_install_ended(&whose.0, End::Stopped);
                // Said in the Activity list at once, whichever way the rest of this
                // goes: a hand-over to another store ends here with nothing more to
                // redraw, and its row would otherwise stand there as still starting.
                app.show_activity(ui);
                match result {
                    Ok(mut outcome) => {
                        if fetched {
                            outcome.message = format!("{} Crumpet Browser was installed for it.", outcome.message);
                        }
                        // (While Steam is still starting, the button says so; what Steam
                        // does next is said once it has the address.)
                        if on_page && !steam_starting {
                            store.set_install_state(2);
                            store.set_install_message(l(outcome.message.as_str()));
                        } else if on_page {
                            store.set_install_state(0);
                        }
                        match keeper_of(&option.plan.action, details.summary.id.source) {
                            // A command to run, or another store taking over: nothing was
                            // installed by this store, so nothing goes in its library.
                            Keeper::Nobody => {
                                // How far the client has got with it is said on the page.
                                if option.plan.action == Action::Torrent && on_page {
                                    app.watch_torrent(ui, &details.summary.id.to_string());
                                }
                                // Steam installs it: how far it has got is read from Steam's
                                // own records, until it is there.
                                if option.asset.url.starts_with("steam://install/") {
                                    app.watch_steam_install(ui, &details.summary.id.to_string(), &details.summary.name);
                                }
                                return app.next_in_line(ui);
                            }
                            // The system's package manager installed it and keeps track of
                            // it; the page says so, and the store's own library stays as it is.
                            Keeper::System => {
                                // Built from the AUR: what is installed is looked at
                                // again, and the next one waiting has its turn.
                                if option.plan.action == Action::BuildFromAur {
                                    let package = format!("pacman:{}", details.summary.id.key); // (not shown)
                                    // (What it took the place of is not updated any more: built
                                    // now, that would take its place in turn.)
                                    const INSTEAD: &str = "Built and installed, in place of "; // (not shown)
                                    if let Some(gone) = outcome.message.strip_prefix(INSTEAD) {
                                        let gone: Vec<&str> = gone.trim_end_matches('.').split(", ").collect();
                                        app.aur_queue.lock().unwrap().retain(|waiting| {
                                            !waiting.strip_prefix("aur:").is_some_and(|name| gone.contains(&name))
                                        });
                                    }
                                    app.package_updated(&whose.0, &details.summary.name, &package);
                                    app.scan_installed(ui);
                                    app.toast(ui, &format!("{} is installed", details.summary.name), false);
                                    return app.next_in_line(ui);
                                }
                                // A Mac app is the version it was just given, and no longer
                                // one with an update waiting. (No other list says so: it was
                                // offered again until the next look for updates. Which
                                // version it is, it says itself.)
                                // [Fetch's part was tried on a Mac, this not: no test's
                                // device is one.]
                                let mac = matches!(option.plan.action, Action::UpdateMacApp | Action::UpgradeMacApp);
                                let on_disk = || app.catalog().package_on_device(&details.summary.id).map(|(is, _)| is);
                                let version = mac.then(on_disk).flatten().unwrap_or(version);
                                if mac {
                                    app.has_the_newest(ui, &details.summary.id.to_string());
                                }
                                if on_page {
                                    store.set_installed_version(if version.is_empty() {
                                        "installed".into()
                                    } else {
                                        version.as_str().into()
                                    });
                                }
                                // What is installed is looked at again: until then the
                                // page knows no menu entry to open it by, and offered
                                // "Reinstall" with no Open and no Uninstall (seen with
                                // pacman's Steam, and with apt's VLC on a Debian).
                                app.scan_installed(ui);
                                // By the name its page has ("Steam"), not its package's
                                // ("steam").
                                let shown = store.get_app();
                                let name = if on_page && !shown.name.is_empty() {
                                    shown.name.to_string()
                                } else {
                                    asked_name.clone()
                                };
                                // (Flatpak and snapd are said to be set up once they are.)
                                if mac && outcome.message == crumpet_fetch::catalog::NEWEST_HERE {
                                    app.toast(ui, &format!("{name} already has the newest version"), false);
                                } else if mac {
                                    app.toast(ui, &format!("{name} updated to {version}"), false);
                                } else if !first_of {
                                    app.toast(ui, &format!("{name} is installed"), false);
                                }
                                return app.next_in_line(ui);
                            }
                            Keeper::Library => {}
                        }
                        // Its name as its page gives it. Updated from the Library, the
                        // page that is open (if any) is some other app's: then its own.
                        let shown = store.get_app();
                        let name = if shown.id.as_str().eq_ignore_ascii_case(&details.summary.id.to_string()) {
                            shown.name.to_string()
                        } else {
                            asked_name.clone()
                        };
                        let id = details.summary.id.to_string();
                        let before = app.state().installed(&id).cloned();
                        let is_bilby = crate::updates::is_own(app.store_app.as_ref(), &id);
                        // An app found on the computer gets its new version where the person
                        // keeps it: the file is moved there now (never Crumpet Market's own update).
                        let kept_at = if is_bilby { None } else { app.written_over_found(&id, &outcome) };
                        let own_copy_stays = !is_bilby
                            && kept_at.is_none()
                            && outcome.store_managed
                            && before.as_ref().is_some_and(|before| !before.found_at.is_empty());
                        // What the core makes of it (see `install::finish`); carried out here.
                        let offered = details.release.as_ref();
                        let mut finished = finish::finish(finish::Done {
                            summary: &details.summary,
                            name: &name,
                            version: &version,
                            label: &option.label(),
                            file_name: &option.asset.name,
                            outcome: &outcome,
                            before: before.as_ref(),
                            is_bilby,
                            kept_at,
                            seen: seen.clone(),
                            offered: offered.map(|release| {
                                let label = release.options.first().map(|o| o.label()).unwrap_or_default();
                                (release.version.as_str(), label)
                            }),
                            now: now_unix(),
                        });
                        // Extra content for a GOG game went into that game: kept, so
                        // that it leaves the library when the game does.
                        finished.entry.inside = install::gog::put_into(&option.asset.url, &outcome).unwrap_or_default();
                        // On Android the app is Android's from here on: kept by the
                        // package it is known there by, which is what it is opened,
                        // looked for and removed by.
                        #[cfg(target_os = "android")]
                        if let Some(package) = crate::android::take_installed_package() {
                            finished.entry.package = format!("android:{package}");
                            // (not shown)
                        }
                        // Comet, for what the game will record, is fetched now rather
                        // than when the game first starts.
                        if id.starts_with("gog:") {
                            app.comet_ahead();
                        }
                        let mut message = finished.message.clone();
                        // A newer Crumpet Browser is another file: the websites in a
                        // TV's list of apps are pointed at it (once the steps below
                        // have taken the old one away).
                        let browser =
                            id.eq_ignore_ascii_case(&format!("github:{}", crumpet_fetch::source::web::BROWSER));
                        for step in &finished.steps {
                            match step {
                                // Crumpet Market's own file from before stays until the new
                                // one has started: if that never does, there is still one
                                // to go back to (see `clear_left_behind`).
                                Step::RemoveOld(old) if is_bilby => {
                                    finished.entry.left_behind.push(old.display().to_string());
                                }
                                // A newer copy of the store itself. It offers to restart into
                                // it now, wherever the update was started from, the Library
                                // included, where there is no Open button to find. (Installed
                                // by the store itself with nobody asking, it is offered with
                                // whatever else is left, when the round is over.)
                                Step::BecomeStore(file) => {
                                    let _ = install::register_self(&app.dirs, file, ICON_PNG);
                                    *app.self_new.lock().unwrap() = Some(file.clone());
                                    if !app.unattended.load(Ordering::SeqCst) {
                                        app.ask_restart_bilby(ui, &version);
                                    }
                                }
                                // Said to be in the menu only once it is.
                                Step::MenuEntry { id, name, file } => {
                                    if install::add_menu_entry(&app.dirs, id, name, file).is_err() {
                                        message = None;
                                    }
                                }
                                Step::RemoveOld(old) => {
                                    // (Not one that another app is started by: earlier
                                    // versions could put two in one place.)
                                    let library = app.state().shared;
                                    install::replace_old(&app.dirs, &library, &mut finished.entry, old);
                                }
                            }
                        }
                        if browser {
                            install::mend_tv_web_entries(&app.dirs);
                        }
                        if let (Some(message), true) = (message, on_page) {
                            store.set_install_message(l(message));
                        }
                        // Still open in the version before, perhaps: asked about once
                        // everything is done. (Crumpet Market asks for itself, above.)
                        if let Some(before) = before.as_ref().filter(|b| !is_bilby && b.version != version) {
                            app.library_updated(before, &finished.entry);
                        }
                        // What the open page held for it is spent.
                        let _ = app.guard.lock().unwrap().take_if(|(known, _, _)| *known == id);
                        app.update_state(ui, |state| state.record_install(finished.entry.clone()));
                        app.clear_left_behind(ui);
                        app.updates.lock().unwrap().insert(id, finished.update.clone());
                        if on_page {
                            store.set_installed_version(crate::details::version_on_page(Some(&finished.entry)));
                        }
                        app.refresh(ui);
                        // (Its rows are only on the page of one that is installed.)
                        if crumpet_fetch::servers::is_sunshine(&details.summary.id) {
                            app.look_at_sunshine();
                        }
                        if updating_in_place {
                            store.set_install_state(0);
                        }
                        if own_copy_stays {
                            app.toast(ui, &format!("{name} is updated, but your own copy of it could not be replaced and stays as it was. Open the new one from Crumpet Market."), true);
                        } else if updating_in_place {
                            app.toast(ui, &format!("{name} updated to {version}"), false);
                        } else if !(first_of && no_program.is_some()) {
                            // (Fetched, but no help to what waited for it, which has said so.)
                            app.toast(ui, &format!("{name} is in your library"), false);
                        }
                    }
                    // Paused: what has come is kept, and it waits to be resumed.
                    Err(Error::Cancelled) if app.pausing.swap(false, Ordering::SeqCst) => {
                        let name = again.name.clone();
                        app.paused.lock().unwrap().push(again);
                        if on_page {
                            store.set_install_state(4);
                            store.set_install_message(l("Paused. Resume carries on from where it stopped."));
                        }
                        app.toast(ui, &format!("{name} paused"), false);
                        app.show_activity(ui);
                    }
                    Err(Error::Cancelled) => {
                        store.set_install_state(0);
                        // What had come is not wanted.
                        install::discard_unfinished(&option.plan, &option.asset, &app.dirs_with(again.folder.clone()));
                        // Cancelling one stops the rest of an "Update all" too.
                        app.update_queue.lock().unwrap().clear();
                        app.stop_aur_updates(ui);
                        app.toast(ui, "Download cancelled", false);
                    }
                    // Plain http on the internet: asked about, on the page it was
                    // asked for from, and tried again on a yes.
                    Err(Error::PlainHttp { host, .. }) if on_page && !updating_in_place => {
                        store.set_install_state(0);
                        let checked = install::checkable_digest(&option.asset).is_some();
                        let then = crate::gate::AfterPlainHttp::Install(index);
                        app.ask_on_its_page(ui, &details.summary.id, &asked_name, move |app, ui| {
                            app.ask_plain_http(ui, &option.asset.url, &host, Some(checked), then)
                        });
                    }
                    // Its Flatpak file goes by the name of an app from elsewhere: asked on
                    // its page, where Install was pressed. An update is not asked about:
                    // it is left, and said with the way to its page.
                    Err(crumpet_fetch::Error::Told(told))
                        if matches!(
                            told.action,
                            crumpet_fetch::told::Action::AllowReplacing { .. } | crumpet_fetch::told::Action::TakeOver(_)
                        ) =>
                    {
                        store.set_install_state(0);
                        match &told.action {
                            crumpet_fetch::told::Action::AllowReplacing { id, there }
                                if on_page && !updating_in_place =>
                            {
                                let (id, there) = (id.clone(), there.clone());
                                app.ask_on_its_page(ui, &details.summary.id, &asked_name, move |app, ui| {
                                    app.ask_about_replacing(ui, index, &id, &there)
                                });
                            }
                            crumpet_fetch::told::Action::TakeOver(there) if on_page && !updating_in_place => {
                                let there = there.clone();
                                app.ask_on_its_page(ui, &details.summary.id, &asked_name, move |app, ui| {
                                    app.ask_about_taking_over(ui, index, &there)
                                });
                            }
                            _ => {
                                let id = details.summary.id.to_string();
                                let told = told.about(&asked_name);
                                app.toast_about(ui, &told.summary, &id);
                                app.left_for_a_yes.lock().unwrap().insert(id.clone());
                                app.failed_away.lock().unwrap().insert(id.to_lowercase(), told);
                            }
                        }
                    }
                    // Said on the page of what waited for it.
                    Err(_) if first_of && !on_page => {}
                    // Its page is not open: said in a line, with the way to the page,
                    // where the reason, the button for it and the log are. (The whole
                    // error after the name was cut off, and gone in seven seconds.)
                    Err(e) if !on_page => {
                        let id = details.summary.id.to_string();
                        app.failed_away.lock().unwrap().insert(id.to_lowercase(), e.told(&asked_name));
                        app.toast_about(ui, &format!("{asked_name} could not be installed."), &id);
                    }
                    // Its package sets up its maker's own software source, which its page
                    // did not name: asked, as if the page had said so.
                    Err(crumpet_fetch::Error::Told(told))
                        if !updating_in_place && matches!(told.action, crumpet_fetch::told::Action::AllowSource(_)) =>
                    {
                        if let crumpet_fetch::told::Action::AllowSource(host) = &told.action {
                            let host = host.clone();
                            store.set_install_state(0);
                            app.ask_on_its_page(ui, &details.summary.id, &asked_name, move |app, ui| {
                                app.ask_about_found_source(ui, index, &host)
                            });
                        }
                    }
                    // One of several from the AUR: the rest go on, on their own pages, and
                    // why this one stopped is kept for when its page is opened again.
                    Err(e) if from_aur && !app.aur_queue.lock().unwrap().is_empty() => {
                        app.aur_update_failed(ui, &details.summary.id.to_string(), &asked_name, e.told(&asked_name));
                    }
                    Err(e) => {
                        if updating_in_place {
                            // There is no app page open to show the message on.
                            store.set_install_state(0);
                            app.toast(ui, &format!("Update failed: {e}"), true);
                        } else {
                            store.set_install_state(3);
                            // In its parts: the line, the reason, and what would put
                            // it right (see `problems`).
                            let told = e.told(store.get_app().name.as_str());
                            store.set_install_message(l(told.summary.as_str()));
                            app.show_problem(&store, Some(told));
                            // First among what is worth knowing of it now.
                            app.show_glance(&store);
                        }
                    }
                }
                // Whatever was waiting its turn behind this one.
                app.next_in_line(ui);
            },
        );
    }

    /// Carry on with a paused install, from where its download stopped (its own turn,
    /// if another is under way).
    pub fn resume_install(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let waiting = {
            let mut paused = self.paused.lock().unwrap();
            let at = paused.iter().position(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(id));
            at.map(|at| paused.remove(at))
        };
        let Some(waiting) = waiting else { return };
        if self.installing.lock().unwrap().is_some() {
            // Behind the one that is going: its page says queued, not paused.
            let store = ui.global::<Store>();
            if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
                store.set_install_state(0);
                store.set_queued(true);
            }
            self.download_queue.lock().unwrap().push_back(waiting);
            self.show_activity(ui);
            return;
        }
        // (Resumed from the Library, the last page that was open may be another app's.)
        self.start_install(ui, waiting, true);
    }

    /// Let a paused install go: what its download had brought is thrown away.
    pub fn discard_paused(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let waiting = {
            let mut paused = self.paused.lock().unwrap();
            let at = paused.iter().position(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(id));
            at.map(|at| paused.remove(at))
        };
        let Some(waiting) = waiting else { return };
        install::discard_unfinished(
            &waiting.option.plan,
            &waiting.option.asset,
            &self.dirs_with(waiting.folder.clone()),
        );
        let store = ui.global::<Store>();
        if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            store.set_install_state(0);
            store.set_install_message(SharedString::new());
        }
        self.not_coming(ui, id);
        self.toast(ui, "Download cancelled", false);
        self.show_activity(ui);
    }

    /// Is this app's install paused?
    pub(crate) fn is_paused(&self, id: &str) -> bool {
        self.paused.lock().unwrap().iter().any(|w| w.details.summary.id.to_string().eq_ignore_ascii_case(id))
    }

    /// The folders for a download: as usual, but saving where the person said to,
    /// when they were asked for this one.
    pub(crate) fn dirs_with(&self, folder: Option<PathBuf>) -> Dirs {
        let mut dirs = self.dirs.clone();
        dirs.downloads = folder.unwrap_or_else(|| self.downloads_folder());
        dirs
    }

    /// With "ask where to save each download" on: ask now. None when the person backed
    /// out, which stops the download; else the folder they chose, or none where they
    /// were not asked (also where this system has no dialog to ask with, so that the
    /// setting cannot block every install).
    pub(crate) fn ask_where_to_save(&self, action: &Action) -> Option<Option<PathBuf>> {
        if !self.state.lock().unwrap().settings.ask_where || !install::saves_a_file(action) {
            return Some(None);
        }
        match (self.picker)(&self.downloads_folder()) {
            Picked::Folder(folder) => Some(Some(folder)),
            Picked::Cancelled => None,
            Picked::NoDialog => Some(None),
        }
    }

    /// Install a package an app needs before it will run, from the system's own
    /// repository, the way any package is installed (the system asks for the password).
    pub(crate) fn install_requirement(&self, package: &AppId) -> crumpet_fetch::Result<()> {
        let details = self.catalog().details(package)?;
        let option = details.release.as_ref().and_then(|release| release.options.first()).ok_or_else(|| {
            Error::Unsupported(format!("{} could not be installed: nothing to install was found.", package.key))
        })?;
        let http = self.catalog().http();
        let (id, state) = (package.to_string(), self.state());
        install::execute_for(
            Some(install::ForApp { id: &id, here: state.installed(&id) }),
            self.host.as_ref(),
            &option.plan,
            &option.asset,
            http.as_ref(),
            &self.dirs,
            self.opener.as_ref(),
            &[],
            &mut |_, _| true,
        )
        .map_err(|e| {
            Error::Unsupported(format!("What this app needs ({}) could not be installed: {e}", package.key))
        })?;
        // Look again at what the system has, so the notice goes once it is there.
        let now = match self.fuse_given {
            true => crumpet_fetch_install::needs::Fuse { library: true, mounter: true },
            false => crumpet_fetch_install::needs::fuse_here(),
        };
        *self.fuse.write().unwrap() = now;
        Ok(())
    }

    /// [`App::ensure_browser`] for something the person waits for, while `going`. A download of it
    /// that was stopped a moment ago holds the file until its last question to the network ends
    /// (half a minute at most): waited for, not taken for another app's.
    pub(crate) fn ensure_browser_soon(&self, going: &dyn Fn() -> bool) -> crumpet_fetch::Result<()> {
        let begun = std::time::Instant::now();
        loop {
            let fetched = self.ensure_browser(&mut |_, _| going()).map(|_| ());
            let held = matches!(&fetched, Err(e) if e.to_string().contains(crumpet_fetch::http::ALREADY_COMING));
            if !held || !going() || begun.elapsed().as_secs() > 40 {
                return fetched;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    /// Crumpet Browser, ready to start: the copy on this device, or, when there is none, one
    /// the store fetches and installs here and now. The person is never sent to get it.
    /// What was installed waits in `fetched` for [`App::record_fetched`].
    pub(crate) fn ensure_browser(
        &self,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<install::TvBrowser> {
        if let Some(found) = install::find_tv_browser(&self.dirs) {
            return Ok(found);
        }
        let cannot = |why: String| {
            Error::Unsupported(format!(
                "This opens in Crumpet Browser, a browser for TVs, which Crumpet Market tried to install for you and could not: {why}"
            ))
        };
        let id = AppId::new(SourceKind::GitHub, crumpet_fetch::source::web::BROWSER);
        let details = self.catalog().details(&id).map_err(|e| cannot(e.to_string()))?;
        let release = details.release.as_ref().ok_or_else(|| cannot("it has no release yet.".into()))?;
        // The kinds the store can finish on its own, in the order it prefers them here.
        let option = release
            .options
            .iter()
            .find(|o| matches!(o.plan.action, Action::PlaceAppImage | Action::FlatpakBundle))
            .ok_or_else(|| cannot("none of its files suits this device.".into()))?;
        let http = self.catalog().http();
        let (known, state) = (id.to_string(), self.state());
        let mut outcome = install::execute_for(
            Some(install::ForApp { id: &known, here: state.installed(&known) }),
            self.host.as_ref(),
            &option.plan,
            &option.asset,
            http.as_ref(),
            &self.dirs,
            self.opener.as_ref(),
            &[],
            progress,
        )
        .map_err(|e| match e {
            Error::Cancelled => Error::Cancelled,
            e => cannot(e.to_string()),
        })?;
        // An AppImage on a system that cannot start one as it is: unpacked, which needs
        // nothing more and no password.
        if let Some(file) = outcome.file.clone().filter(|_| outcome.store_managed) {
            let fuse = *self.fuse.read().unwrap();
            let starts = match crumpet_fetch_install::needs::wants_fuse_library(&file) {
                Some(false) => fuse.mounter,
                _ => fuse.library,
            };
            if !starts {
                if let Ok(program) = install::unpack_appimage(&file) {
                    outcome.file = Some(program);
                }
            }
            let _ = install::add_menu_entry(
                &self.dirs,
                &id.to_string(),
                &details.summary.name,
                outcome.file.as_ref().unwrap_or(&file),
            );
        }
        let mut entry =
            InstalledApp::new(&details.summary, &release.version, &option.label(), &option.asset.name, now_unix());
        entry.path = outcome.file.as_ref().map(|p| p.display().to_string());
        entry.store_managed = outcome.store_managed;
        entry.flatpak = outcome.flatpak_app.clone().unwrap_or_default();
        *self.fetched.lock().unwrap() = Some(entry);
        install::find_tv_browser(&self.dirs).ok_or_else(|| cannot("it was installed but cannot be found.".into()))
    }

    /// Write the Crumpet Browser that [`App::ensure_browser`] installed into the library.
    /// Says whether there was one.
    pub(crate) fn record_fetched(&self, ui: &AppWindow) -> bool {
        let Some(entry) = self.fetched.lock().unwrap().take() else { return false };
        self.updates.lock().unwrap().insert(entry.id.clone(), UpdateStatus::UpToDate);
        self.update_state(ui, |state| state.record_install(entry));
        self.refresh(ui);
        true
    }

    /// On a Linux TV a website opens in Crumpet Browser; anywhere else in the usual browser.
    pub(crate) fn opens_sites_in_browser(&self) -> bool {
        let platform = self.platform.read().unwrap();
        platform.os == Os::Linux && platform.form_factor == FormFactor::Tv
    }

    /// Add FUSE on top of a read-only system's image, once. True when it is in place
    /// and waiting for a restart.
    pub(crate) fn stage_fuse(&self, tool: &std::path::Path) -> bool {
        if self.fuse_staged.load(Ordering::SeqCst) {
            return true;
        }
        let added = crumpet_fetch_install::needs::layer_fuse(tool).is_ok();
        if added {
            self.fuse_staged.store(true, Ordering::SeqCst);
            self.fuse_just_staged.store(true, Ordering::SeqCst);
        }
        added
    }
}

impl App {
    /// Where the notes of an app's last install are kept: one small file each, with
    /// the pictures and other things that can be fetched again.
    pub(crate) fn install_log_path(&self, id: &AppId) -> std::path::PathBuf {
        self.dirs.cache.join("logs").join(format!("{}.log", crumpet_fetch::icons::app_key(id)))
    }

    /// Write down what an install did, in place of what the one before it did.
    fn keep_install_log(&self, id: &AppId, title: &str, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        let platform = self.platform.read().unwrap().title();
        let head = format!("{title}\n{id}\nCrumpet Market {} on {platform}\n\n", crate::shown_version()); // (not shown)
        let path = self.install_log_path(id);
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(path, format!("{head}{}\n", lines.join("\n")));
    }

    /// Write the log the page has open (the install under way, else the last one)
    /// into the downloads folder, for the person to keep or to send with a report,
    /// and say where it went.
    pub fn save_install_log(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let live = store.get_install_live().to_string();
        let text = if live.trim().is_empty() { store.get_install_log().to_string() } else { live };
        if text.trim().is_empty() {
            return;
        }
        let name: String = store.get_app().name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let folder = self.downloads_folder();
        let path = folder.join(format!("{name}-install-log.txt")); // (not shown)
        match std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, format!("{}\n", text.trim_end()))) {
            Ok(()) => self.toast(ui, &format!("Saved to {}", path.display()), false),
            Err(e) => self.toast(ui, &format!("The log could not be saved: {e}"), true),
        }
    }

    /// Put the open app's last install log where its page can show it. The page keeps
    /// it folded away until asked.
    pub(crate) fn show_install_log(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let log = AppId::parse(store.get_app().id.as_str())
            .and_then(|id| std::fs::read_to_string(self.install_log_path(&id)).ok())
            .unwrap_or_default();
        store.set_install_log(log.trim_end().into());
    }
}

impl App {
    /// An install found something to ask about, on its page: asked there, once no other
    /// question is on screen. Where the page is another's by then, it is said instead,
    /// with the way back to it.
    fn ask_on_its_page(
        self: &Arc<Self>,
        ui: &AppWindow,
        id: &AppId,
        name: &str,
        ask: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        let (id, name) = (id.to_string(), name.to_string());
        self.when_answered(ui, move |app, ui| {
            let store = ui.global::<Store>();
            // (On its way to another of its sources, the page is no longer this one's: a yes
            // would come to nothing.)
            let here = store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&id);
            match here && !left_already(&store) {
                true => ask(app, ui),
                false => app.toast_about(ui, &format!("{name} could not be installed."), &id),
            }
        });
    }

    /// For an app that was found on the computer and taken on: put the AppImage just
    /// downloaded over the file the person keeps, and say where that is. `None` when
    /// this is no such app, or the file could not be written over (a folder the
    /// person may not write in): then the new one stays where the store put it.
    pub(crate) fn written_over_found(&self, id: &str, outcome: &install::Outcome) -> Option<PathBuf> {
        let kept = self.state().installed(id).map(|a| a.found_at.clone()).filter(|at| !at.is_empty())?;
        let kept = PathBuf::from(kept);
        let new = outcome.file.as_ref().filter(|_| outcome.store_managed)?;
        if crumpet_fetch_install::needs::as_appimage(new).is_none() || !new.is_file() || *new == kept {
            return None;
        }
        // Moved where that can be done; copied across to another disk where not.
        // (Copied beside it first: a disk that fills up part way must not leave the
        // person with half a file where theirs was.)
        if std::fs::rename(new, &kept).is_err() {
            let mut beside = kept.file_name()?.to_os_string();
            beside.push(".crumpet-new"); // (not shown)
            let beside = kept.with_file_name(beside);
            if std::fs::copy(new, &beside).and_then(|_| std::fs::rename(&beside, &kept)).is_err() {
                let _ = std::fs::remove_file(&beside);
                return None;
            }
            let _ = std::fs::remove_file(new);
        }
        Some(kept)
    }
}

impl App {
    /// Steam was not running: it is starting, and the address goes to it once it is
    /// ready (see `steam_link`). Said on the main button meanwhile, then that it is
    /// open in Steam.
    pub(crate) fn watch_steam_starting(self: &Arc<Self>, ui: &AppWindow, then: Option<(String, String, String)>) {
        let store = ui.global::<Store>();
        store.set_steam_starting(true);
        let weak = ui.as_weak();
        let timer = Rc::new(slint::Timer::default());
        let kept = timer.clone();
        let app = self.clone();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
            if install::steam_link::waiting() {
                return;
            }
            kept.stop();
            if let Some(ui) = weak.upgrade() {
                ui.global::<Store>().set_steam_starting(false);
                match &then {
                    // What Steam does now, where the install would have said it.
                    Some((id, name, said)) => {
                        app.install_event(&ui, id, name, InstallEvent::Ended { said, how: End::Stopped });
                        let store = ui.global::<Store>();
                        if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
                            store.set_install_state(2);
                            store.set_install_message(crate::l(said.as_str()));
                        }
                    }
                    None => app.toast(&ui, "Opened in Steam", false),
                }
            }
        });
        // (The timer keeps itself while it runs: it holds `kept`.)
        drop(timer);
    }
}

/// A game handed to Steam to install, until Steam says it is there.
#[derive(Debug, Clone)]
pub(crate) struct SteamComing {
    pub id: String,
    pub name: String,
    /// How far, 0 to 1; below 0 until Steam has begun (its own install question may
    /// still be open).
    pub progress: f32,
    pub since: std::time::Instant,
}

impl SteamComing {
    /// What is said of it, in the Activity list, the corner and on its page.
    pub fn status(&self) -> String {
        match self.progress {
            // A while with nothing begun: Steam is most likely waiting on its own
            // window (its sign-in, its install question), which the person may not
            // have seen. "Waiting for Steam to start it…" stood there for good.
            p if p < 0.0 && self.since.elapsed() >= STEAM_ASKS_AFTER => {
                "Steam is waiting for you in its own window: sign in, or answer its question.".to_string()
            }
            p if p < 0.0 => "Waiting for Steam to start it…".to_string(),
            p => format!("Steam is downloading it  ·  {}%", (p * 100.0).floor() as u32),
        }
    }
}

/// How long Steam may not begin a game before it is said to be waiting on its own window.
const STEAM_ASKS_AFTER: std::time::Duration = std::time::Duration::from_secs(20);

/// How long a game handed to Steam may go without Steam beginning it, before it is
/// taken to be one the person said no to in Steam's own install question.
const STEAM_NEVER_BEGAN: std::time::Duration = std::time::Duration::from_secs(30 * 60);

impl App {
    /// Follow a game Steam was asked to install: every two seconds Steam's manifest
    /// of it is read (see `steam::ManifestState`), its progress shown in the Activity
    /// list, the corner and its page, and once Steam says it is wholly there it joins
    /// what is installed, without a restart.
    /// [Progress read from manifests as Steam wrote them on a Debian VM; followed for
    /// real only with stand-in manifests.]
    pub(crate) fn watch_steam_install(self: &Arc<Self>, ui: &AppWindow, id: &str, name: &str) {
        {
            let mut coming = self.steam_coming.lock().unwrap();
            coming.retain(|known| !known.id.eq_ignore_ascii_case(id));
            coming.push(SteamComing {
                id: id.to_string(),
                name: name.to_string(),
                progress: -1.0,
                since: std::time::Instant::now(),
            });
        }
        self.steam_install_tick(ui);
        if self.steam_watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = ui.as_weak();
        let app = self.clone();
        let timer = Rc::new(slint::Timer::default());
        let kept = timer.clone();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(2), move || {
            let Some(ui) = weak.upgrade() else { return kept.stop() };
            if !app.steam_install_tick(&ui) {
                app.steam_watching.store(false, Ordering::SeqCst);
                kept.stop();
            }
        });
        drop(timer);
    }

    /// Read Steam's manifests of the games coming, and say how each stands. Whether
    /// any is still coming.
    pub(crate) fn steam_install_tick(self: &Arc<Self>, ui: &AppWindow) -> bool {
        use crumpet_fetch::source::steam;
        let os = self.platform.read().unwrap().os;
        let libraries = self.steam_libraries.clone().unwrap_or_else(|| steam::default_libraries(os));
        let mut arrived: Vec<SteamComing> = Vec::new();
        let left = {
            let mut coming = self.steam_coming.lock().unwrap();
            coming.retain_mut(|game| {
                let key = AppId::parse(&game.id).map(|id| id.key).unwrap_or_default();
                match steam::manifest_state(&libraries, &key) {
                    Some(state) if state.installed => {
                        arrived.push(game.clone());
                        false
                    }
                    Some(state) => {
                        game.progress = state.progress().map_or(0.0, |done| done as f32 / 1000.0);
                        true
                    }
                    None => game.since.elapsed() < STEAM_NEVER_BEGAN,
                }
            });
            coming.clone()
        };
        let store = ui.global::<Store>();
        let open = if store.get_details_open() { store.get_app().id.to_string() } else { String::new() };
        for game in &left {
            if game.id.eq_ignore_ascii_case(&open) {
                store.set_install_state(2);
                store.set_install_message(l(game.status()));
            }
        }
        if !arrived.is_empty() {
            self.scan_installed(ui);
            for game in &arrived {
                self.note_ended(&game.id, &game.name, "Installed by Steam", false);
                self.toast(ui, &format!("{} is installed", game.name), false);
                if game.id.eq_ignore_ascii_case(&open) {
                    self.open_again(ui, &game.id);
                }
            }
            self.refresh(ui);
        }
        self.show_activity(ui);
        !left.is_empty()
    }
}

/// How long Steam's question whether to uninstall a game is waited on.
const STEAM_UNINSTALL_WAIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

impl App {
    /// Steam was asked to uninstall `id`: once its manifest of the game is gone, what
    /// is installed is looked at again and its page, if open, says so. (Said no to in
    /// Steam, it stays as it was.)
    pub(crate) fn watch_steam_uninstall(self: &Arc<Self>, ui: &AppWindow, id: &str, name: &str) {
        use crumpet_fetch::source::steam;
        let Some(key) = AppId::parse(id).map(|id| id.key) else { return };
        let (id, name) = (id.to_string(), name.to_string());
        let since = std::time::Instant::now();
        let weak = ui.as_weak();
        let app = self.clone();
        let timer = Rc::new(slint::Timer::default());
        let kept = timer.clone();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(2), move || {
            let Some(ui) = weak.upgrade() else { return kept.stop() };
            let os = app.platform.read().unwrap().os;
            let libraries = app.steam_libraries.clone().unwrap_or_else(|| steam::default_libraries(os));
            if steam::manifest_state(&libraries, &key).is_some() {
                if since.elapsed() > STEAM_UNINSTALL_WAIT {
                    kept.stop();
                }
                return;
            }
            kept.stop();
            {
                let mut known = app.elsewhere.write().unwrap();
                known.apps.retain(|(known, _)| !known.eq_ignore_ascii_case(&id));
                known.ids.remove(&id.to_ascii_lowercase());
            }
            app.scan_installed(&ui);
            let store = ui.global::<Store>();
            if store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&id) {
                store.set_installed_version(slint::SharedString::new());
                app.open_again(&ui, &id);
            }
            app.refresh(&ui);
            app.toast(&ui, &format!("{name} is uninstalled"), false);
        });
        drop(timer);
    }
}

impl App {
    /// The package of option `index` would set up `host` as a software source, which
    /// its page did not name (a recipe from before recipes said so): its page now
    /// names it, and the person is asked as for any package that does (see `install`).
    /// The package already downloaded is used for the install that follows.
    pub(crate) fn ask_about_found_source(self: &Arc<Self>, ui: &AppWindow, index: i32, host: &str) {
        let store = ui.global::<Store>();
        store.set_install_state(0);
        {
            let mut current = self.current.lock().unwrap();
            let selected = current.selected;
            let Some(details) = current.details.as_mut() else { return };
            let release = match selected {
                Some(at) => details.versions.get_mut(at),
                None => details.release.as_mut(),
            };
            let Some(option) = release.and_then(|release| release.options.get_mut(index.max(0) as usize)) else {
                return;
            };
            option.asset.adds_source = Some(host.to_string());
        }
        self.install(ui, index);
    }
}

impl App {
    /// The Flatpak file goes by the name of an app that is there from elsewhere (`there`
    /// to the person, `flatpak` to Flatpak), whose place it would take: asked, and the
    /// file, kept for the answer, goes in with a yes.
    pub(crate) fn ask_about_replacing(self: &Arc<Self>, ui: &AppWindow, index: i32, flatpak: &str, there: &str) {
        let store = ui.global::<Store>();
        let name = store.get_app().name.to_string();
        let text = format!(
            "The file for {name} goes by the same name in Flatpak as the {there} already on this device ({flatpak}). If you install it, opening {there} starts this one instead, and it can read what {there} has saved. Go on only if you know that both come from the same maker."
        );
        self.ask(ui, 1, &format!("Replace {there}?"), &text, Guarded::Replaces(index, flatpak.to_string()));
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Replace it"));
    }

    /// The same for an add-on, where something of its name is in the game already that was
    /// not put there from here.
    fn ask_about_taking_over(self: &Arc<Self>, ui: &AppWindow, index: i32, there: &str) {
        let store = ui.global::<Store>();
        let text = format!(
            "Already in the game, and not put there by Crumpet Market: {there}. If you replace it, what is there now is kept in a folder of Crumpet Market's."
        );
        self.ask(ui, 1, &format!("Replace {there}?"), &text, Guarded::Replaces(index, there.to_string()));
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Replace it"));
    }

    /// World of Warcraft is not where it usually is: ask for its folder, remember it, and
    /// begin again.
    pub(crate) fn find_the_game(self: &Arc<Self>, ui: &AppWindow) {
        let home = std::env::home_dir().unwrap_or_default();
        let folder = match (self.picker)(&home) {
            Picked::Folder(folder) => folder,
            Picked::Cancelled => return,
            Picked::NoDialog => {
                return self.toast(ui, "This system has no folder chooser Crumpet Market can call.", true)
            }
        };
        let platform = self.platform.read().unwrap().clone();
        match crumpet_fetch_install::addons::remember_folder(&self.dirs, &platform, &folder) {
            Ok(_) => self.install(ui, ui.global::<Store>().get_install_index().max(0)),
            Err(e) => self.toast(ui, &e.told("").summary, true),
        }
    }
}

impl App {
    /// A place apps come from is turned on: the PIN is asked for that wherever there is
    /// one, as in Settings, whether or not installs need it too. True where it was asked.
    fn needs_pin_to_turn_on(&self, ui: &AppWindow, what: crumpet_fetch::told::Switched) -> bool {
        let has_pin = !self.state().settings.pin_hash.is_empty();
        if !has_pin || self.take_answer(&self.install_cleared, crate::gate::TURNING_ON) {
            return false;
        }
        self.ask(ui, 2, "Enter the PIN", "The PIN guards these settings.", Guarded::TurnOn(what));
        true
    }

    /// Turn on Flathub where the system ships it turned off (stock Fedora), with the
    /// system's password; then it is searched like any source (see
    /// `install::turn_on_flathub`).
    pub(crate) fn turn_on_flathub(self: &Arc<Self>, ui: &AppWindow) {
        if self.needs_pin_to_turn_on(ui, crumpet_fetch::told::Switched::Flathub) {
            return;
        }
        self.toast(ui, "Turning on Flathub…", false);
        self.job(
            |app| crumpet_fetch_install::install::turn_on_flathub(&app.dirs),
            |app, ui, done| {
                if let Err(e) = done {
                    return app.toast(ui, &e.told("Flathub").summary, true); // (not shown)
                }
                if let Some(linux) = app.platform.write().unwrap().linux.as_mut() {
                    linux.flathub_off = false;
                }
                app.rebuild_catalog();
                app.lists_changed(ui);
                app.refresh_settings(ui);
                app.refresh(ui);
                app.toast(ui, "Flathub is on. Its apps are searched now.", false);
                // The page that waited for it offers the app itself now.
                let store = ui.global::<Store>();
                if store.get_details_open() && store.get_app().id.starts_with("flathub:") {
                    app.open_again(ui, &store.get_app().id);
                }
            },
        );
    }
}

impl App {
    /// Turn on Arch's multilib, with the system's password (see
    /// `os::turn_on_multilib`), then read the catalog again: its packages, Steam among
    /// them, are installable from then on, and a page that waited for it offers its
    /// own Install.
    pub(crate) fn turn_on_multilib(self: &Arc<Self>, ui: &AppWindow) {
        if self.needs_pin_to_turn_on(ui, crumpet_fetch::told::Switched::Multilib) {
            return;
        }
        self.toast(ui, "Turning on multilib…", false);
        self.job(
            |app| crumpet_fetch_install::os::turn_on_multilib(app.host.as_ref()),
            |app, ui, done| {
                if let Err(e) = done {
                    return app.toast(ui, &e.told("multilib").summary, true); // (not shown)
                }
                if let Some(linux) = app.platform.write().unwrap().linux.as_mut() {
                    linux.multilib_off = false;
                }
                app.rebuild_catalog();
                app.lists_changed(ui);
                app.refresh_settings(ui);
                app.refresh(ui);
                app.toast(ui, "Multilib is on. Its apps can be installed now.", false);
                let store = ui.global::<Store>();
                if store.get_details_open() {
                    app.open_again(ui, &store.get_app().id);
                }
            },
        );
    }
}

/// What was last said to Android of the work under way (see `App::watch_android`).
#[cfg(target_os = "android")]
#[derive(Default, Clone, PartialEq)]
pub(crate) struct AndroidSaid {
    asking: Option<crate::android::Asking>,
    working: Option<(String, String, i32)>,
    tv: Option<bool>,
    front: bool,
}

#[cfg(target_os = "android")]
impl App {
    /// Looked at twice a second on Android. While Android waits on the person (its
    /// setting to allow installs, its question about one), the page, the Activity list
    /// and the corner say so, in place of "Downloading · 100%", which stood there for
    /// good when the question came while the person was elsewhere. While anything is
    /// downloading or installing, Android is told, with a notification: without it,
    /// Android 14 and newer froze Crumpet Market moments after the person pressed Home,
    /// and the download stopped. [Run on the Lab's Android images.]
    pub(crate) fn watch_android(self: &Arc<Self>, ui: &AppWindow, said: &std::cell::RefCell<AndroidSaid>) {
        use crate::android::Asking;
        self.watch_carried(ui);
        let store = ui.global::<Store>();
        let asking = crate::android::asking();
        let words = match asking {
            Asking::Leave => "Allow installs on the screen that opened",
            Asking::OnScreen => "Confirm on Android's screen",
            Asking::Later => "Waiting for you to confirm the install",
            Asking::Nothing => "",
        };
        let mut last = said.borrow_mut();
        // Back on screen: what Android has now is looked at again, so an app removed
        // in Android's own settings meanwhile leaves the library (it stayed listed).
        let front = crate::android::in_front();
        if front && !last.front {
            self.scan_installed(ui);
            crate::android::note_metered();
        }
        last.front = front;
        // The TV layout has its own keyboard, for the remote: Android's is kept away
        // while it is up (Gboard came up over it and took the letters).
        let tv = store.get_shell() == crate::Shell::Tv;
        if last.tv != Some(tv) {
            crate::android::system_keyboard(!tv);
            last.tv = Some(tv);
        }
        if last.asking != Some(asking) {
            // Only what this said is taken back: an AUR build's words are not Android's.
            if !words.is_empty() || last.asking.is_some_and(|was| was != Asking::Nothing) {
                store.set_install_step(l(words));
                crate::activity::say(ui, &l(words));
            }
            last.asking = Some(asking);
        }
        let installing = self.installing.lock().unwrap().clone();
        let working = installing.map(|(_, name)| {
            let percent = (store.get_install_progress() * 100.0).round() as i32;
            let text = match words {
                "" if percent > 0 => crate::text::l(format!("Downloading…  {percent}%")).to_string(),
                "" => crate::text::l("Getting it ready…").to_string(),
                words => l(words).to_string(),
            };
            (name, text, if words.is_empty() && percent > 0 { percent } else { -1 })
        });
        if last.working != working {
            match &working {
                Some((name, text, percent)) => crate::android::working(name, text, *percent),
                None => crate::android::work_done(),
            }
            last.working = working;
        }
    }
}

#[cfg(test)]
mod tests;
