//! What an app needs first: the launcher a game is played through, Steam, Flatpak,
//! Python. It is never the person's to go and get. One press puts it in, and what they
//! asked for goes on by itself once it is there.
//!
//! Crumpet Fetch says what is missing, before an install starts or in the error of one that
//! found out on the way, finds what to install for it, and keeps the line of what waits for
//! what (`crumpet_fetch_install::first`). Here that is done with this store's own installs,
//! questions (a PIN, a licence) and words, and shown on the page it was asked for from.
//!
//! Each thing is put in once for an install (`Waiting::got`): where the app still finds it
//! missing afterwards, its own error is what the person reads.

use crate::gate::{Guarded, Later};
use crate::text::l;
use crate::{App, AppWindow, Store, Waiting};
use crumpet_fetch::agreements::Agreement;
use crumpet_fetch::model::{AppId, InstallOption};
use crumpet_fetch::told::{self, First, Helper, Told};
use crumpet_fetch::Error;
use crumpet_fetch_install::first::{self, name_of};
use crumpet_fetch_install::install::Action;
use crumpet_fetch_install::needs;
use slint::ComponentHandle;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// What goes on once something is installed.
pub(crate) enum Then {
    /// Nothing: it was wanted for itself (Settings' "Set up Flatpak").
    Nothing,
    /// The install that needed it.
    Install(Box<Waiting>),
    /// The page it was asked for from had nothing to install until now: its best file.
    Page,
    /// Something else that was asked for: a game's switch, a search plugin.
    Do(Later),
    /// Something that needed this itself before it could be looked for (Steam, which comes
    /// through Flatpak here), and what waits for that.
    First(First, Box<Then>),
}

impl Then {
    /// The install all of it is for, where it is one.
    fn install(&self) -> Option<&Waiting> {
        match self {
            Then::Install(waiting) => Some(waiting),
            Then::First(_, then) => then.install(),
            _ => None,
        }
    }

    fn is_no_install_of_a_page(&self) -> bool {
        match self {
            Then::Do(_) => true,
            Then::First(_, then) => then.is_no_install_of_a_page(),
            _ => false,
        }
    }

    /// The app whose install goes on then, by its id.
    fn app(&self) -> Option<String> {
        self.install().map(|waiting| waiting.details.summary.id.to_string())
    }
}

pub(crate) type After = first::After<Then>;

/// What was found to install for something needed first, and what the person has to say yes
/// to before it is.
struct Ready {
    waiting: Waiting,
    /// The licences not accepted yet.
    owed: Vec<Agreement>,
    /// What is different from when it was last installed, a sentence each.
    changed: Vec<String>,
}

/// Flatpak and snapd bring a source of apps with them, which wants a step more.
fn brings_a_source(id: &str) -> Option<Helper> {
    match AppId::parse(id)?.key.to_lowercase().as_str() {
        "flatpak" => Some(Helper::Flatpak),
        "snapd" => Some(Helper::Snapd),
        _ => None,
    }
}

fn same(one: &str, other: &str) -> bool {
    !one.is_empty() && one.eq_ignore_ascii_case(other)
}

impl App {
    /// What to install for `helper` on this device.
    pub(crate) fn first_for(&self, helper: Helper) -> First {
        let platform = self.platform.read().unwrap().clone();
        self.or_stand_in(first::for_helper(helper, &platform, &self.catalog().available_sources()))
    }

    /// For tests, whose made-up sources have none of the real programs: what to install
    /// where `name` is needed.
    #[doc(hidden)]
    pub fn stand_in(&self, name: &str, id: &str) {
        self.stand_ins.lock().unwrap().extend(AppId::parse(id).map(|id| (name.to_string(), id)));
    }

    pub(crate) fn or_stand_in(&self, mut first: First) -> First {
        let other = self.stand_ins.lock().unwrap().iter().find(|(name, _)| *name == first.name).cloned();
        if let Some((_, id)) = other {
            first.any = vec![id];
        }
        first
    }

    /// What this install cannot do without and is not here, where that is known before it
    /// starts.
    pub(crate) fn needs_first(&self, waiting: &Waiting) -> Option<First> {
        let first = self.missing_for(&waiting.details.summary.id.to_string(), &waiting.option)?;
        (!waiting.got.contains(&first.name) && !waiting.unattended).then_some(first)
    }

    /// What installing this app from `option` needs that is not on this device.
    pub(crate) fn missing_for(&self, id: &str, option: &InstallOption) -> Option<First> {
        let id = AppId::parse(id)?;
        let platform = self.platform.read().unwrap().clone();
        let sources = self.catalog().available_sources();
        let steam = option.plan.action == Action::OpenStore && self.lacks_steam();
        first::missing(&id, option, &platform, &self.dirs, &sources, steam).map(|first| self.or_stand_in(first))
    }

    /// The same, from what an install that was under way stopped at. None where there is
    /// nothing to install for it here: its own words are then what the person reads.
    fn needed_after_all(&self, error: &Error, waiting: &Waiting) -> Option<First> {
        let platform = self.platform.read().unwrap().clone();
        let first = first::missing_after_all(error, &platform, &self.catalog().available_sources())?;
        let first = self.or_stand_in(first);
        let had = waiting.got.contains(&first.name) || waiting.unattended;
        (!had && !first.any.is_empty()).then_some(first)
    }

    /// `waiting` needs `first`: that goes in, and then it has its turn.
    pub(crate) fn install_after(self: &Arc<Self>, ui: &AppWindow, first: First, mut waiting: Waiting) {
        let store = ui.global::<Store>();
        let page = self.afters.lock().unwrap().page_of(&waiting.details.summary.id.to_string());
        waiting.got.push(first.name.clone());
        // (The updates after it do not wait for all of that.)
        if same(store.get_updating_id().as_str(), &waiting.details.summary.id.to_string()) {
            store.set_updating_id(Default::default());
        }
        if same(store.get_app().id.as_str(), &page) {
            self.show_problem(&store, None);
            store.set_install_state(0);
            store.set_queued(false);
        }
        self.put_in_source_first(ui, first, page, Then::Install(Box::new(waiting)));
    }

    /// An install stopped at something that is missing, which can be put in: done, and the
    /// install begun again after it. False where it is another matter.
    pub(crate) fn goes_on_after(self: &Arc<Self>, ui: &AppWindow, error: &Error, waiting: &Waiting) -> bool {
        let Some(first) = self.needed_after_all(error, waiting) else { return false };
        self.music_install_ended(&waiting.details.summary.id.to_string(), crate::music::End::Stopped);
        self.install_after(ui, first, waiting.clone());
        true
    }

    /// Install `first`, which something other than an install needs, once the PIN is given
    /// where installs want it.
    pub(crate) fn ask_first(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        let what = first.any.first().map(AppId::to_string).unwrap_or_default();
        if self.needs_pin_to_install(&format!("install:{what}")) {
            let title = format!("Enter the PIN to install {}", first.name);
            *self.first_asked.lock().unwrap() = Some((first, page, then));
            return self.ask(ui, 2, &title, crate::installing::PIN_FOR_INSTALLS, Guarded::First);
        }
        self.put_in_first(ui, first, page, then);
    }

    /// Install `first`, which an install turned out to need. Where it brings a new source of
    /// apps (Flatpak, snapd), the PIN is asked for as it is on every other way to one, unless
    /// installing has asked for it already.
    fn put_in_source_first(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        let settings = self.state().settings;
        let source = first.any.iter().any(|id| brings_a_source(&id.to_string()).is_some());
        if !source || settings.pin_hash.is_empty() || settings.pin_for_installs {
            return self.put_in_first(ui, first, page, then);
        }
        self.show_first(&ui.global::<Store>());
        self.when_answered(ui, move |app, ui| {
            let name = first.name.clone();
            *app.first_asked.lock().unwrap() = Some((first, page, then));
            app.ask_for_a_source(ui, &name, Guarded::First);
        });
    }

    /// The question about something needed first was answered with a yes.
    pub(crate) fn first_allowed(self: &Arc<Self>, ui: &AppWindow) {
        let Some((first, page, then)) = self.first_asked.lock().unwrap().take() else { return };
        // (Where no page shows how far it is.)
        if matches!(then, Then::Do(_)) {
            self.toast(ui, &format!("Setting up {}…", first.name), false);
        }
        self.put_in_first(ui, first, page, then);
    }

    /// The PIN was given for winget, which that needs.
    pub(crate) fn winget_allowed(self: &Arc<Self>, ui: &AppWindow) {
        let Some((first, page, then)) = self.first_asked.lock().unwrap().take() else { return };
        self.wait_for_winget(ui, first, page, then);
    }

    /// Or with a no: whatever waited for it is let go of.
    pub(crate) fn first_refused(self: &Arc<Self>, ui: &AppWindow) {
        let Some((_, _, then)) = self.first_asked.lock().unwrap().take() else { return };
        if let Some(app) = then.app() {
            self.afters.lock().unwrap().let_go(&app);
        }
        self.show_first(&ui.global::<Store>());
        self.next_in_line(ui);
    }

    /// Install `first`, and go on with `then` when it is in.
    pub(crate) fn put_in_first(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        // It is winget's to put in, and this Windows has none: that goes in before it.
        let from_winget = |id: &AppId| id.source == crumpet_fetch::model::SourceKind::Winget;
        if !first.any.is_empty() && first.any.iter().all(from_winget) && self.lacks_winget() {
            return self.put_in_winget_first(ui, first, page, then);
        }
        self.begin_first(ui, first, page, then);
    }

    /// winget goes in, and then `first`. It is a source of apps, so the PIN is asked for
    /// where there is one, unless winget is on its way in already.
    fn put_in_winget_first(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        let guarded = !self.state().settings.pin_hash.is_empty();
        if !guarded || self.setting_up_winget.load(Ordering::SeqCst) {
            return self.wait_for_winget(ui, first, page, then);
        }
        self.when_answered(ui, move |app, ui| {
            // (It went in, or was let in, while another question was up.)
            if !app.lacks_winget() || app.setting_up_winget.load(Ordering::SeqCst) {
                return app.put_in_first(ui, first, page, then);
            }
            *app.first_asked.lock().unwrap() = Some((first, page, then));
            app.ask_for_a_source(ui, "winget", Guarded::WingetFirst); // (not shown)
        });
    }

    /// `first` waits for winget, which is set up now. The page says so, and Cancel there
    /// lets go of it.
    pub(crate) fn wait_for_winget(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        {
            let mut afters = self.afters.lock().unwrap();
            if afters.asked("winget", &page).is_none() {
                let key = afters.wait("winget", &page, then.app(), Then::First(first, Box::new(then))); // (not shown)
                self.after_winget.lock().unwrap().push(key);
            }
        }
        // (A second press where Install was is no wish to cancel.)
        *self.install_started.lock().unwrap() = Some(std::time::Instant::now());
        self.show_first(&ui.global::<Store>());
        self.set_up_winget(ui);
    }

    /// What still waits for winget, now that it is in or cannot be had.
    pub(crate) fn waited_for_winget(&self) -> Vec<(First, String, Then)> {
        let keys = std::mem::take(&mut *self.after_winget.lock().unwrap());
        let mut afters = self.afters.lock().unwrap();
        let waited = keys.into_iter().filter_map(|key| afters.take(key));
        waited
            .filter_map(|after| match after.then {
                Then::First(first, then) => Some((first, after.page, *then)),
                _ => None,
            })
            .collect()
    }

    /// The PIN, for something that brings a new source of apps with it.
    pub(crate) fn ask_for_a_source(&self, ui: &AppWindow, name: &str, waiting: Guarded) {
        let title = format!("Enter the PIN to install {name}");
        let why = format!("{name} brings a new source of apps, which the PIN guards.");
        self.ask(ui, 2, &title, &why, waiting);
    }

    /// The same, where what installs it is here.
    pub(crate) fn begin_first(self: &Arc<Self>, ui: &AppWindow, first: First, page: String, then: Then) {
        let store = ui.global::<Store>();
        let app = then.app();
        let key = {
            // Asked for a second time: it is on its way, unless it was paused.
            let mut afters = self.afters.lock().unwrap();
            if let Some((key, id)) = afters.asked(&first.name, &page).map(|after| (after.key, after.id.clone())) {
                if !self.is_paused(&id) {
                    return;
                }
                afters.take(key);
            }
            afters.wait(&first.name, &page, app, then)
        };
        if self.installing.lock().unwrap().is_none() {
            store.set_install_progress(0.0);
        }
        // (Python may be here since: it is looked for among the Windows programs then too.)
        self.offer_windows_now(ui);
        // (A second press where Install was is no wish to cancel.)
        *self.install_started.lock().unwrap() = Some(std::time::Instant::now());
        self.show_first(&store);
        let wanted = first.clone();
        self.job(
            move |app| app.look_up(&wanted),
            move |app, ui, found| {
                // (A yes to what changed is for what was found this time, or for nothing.)
                let accepted = app.change_accepted.lock().unwrap().take();
                // Cancelled while it was looked up.
                if !app.afters.lock().unwrap().waits(key) {
                    return app.next_in_line(ui);
                }
                let Ready { waiting, owed, changed } = match found {
                    Ok(found) => found,
                    Err(mut told) => {
                        // Python, for a Windows program, where the person wants none here: it
                        // would be a password for nothing.
                        let for_windows = told.action == told::Action::Install(Helper::Python)
                            && app.platform.read().unwrap().needs_python_for_windows();
                        if for_windows && app.state().settings.hide_windows_apps {
                            *told = Told::new("Windows apps are switched off in Plugins.");
                        }
                        // It needs something itself: that goes in, and it is looked for again.
                        if let told::Action::Install(helper) = told.action {
                            let Some(after) = app.afters.lock().unwrap().take(key) else { return };
                            let then = Then::First(first, Box::new(after.then));
                            return app.put_in_source_first(ui, app.first_for(helper), after.page, then);
                        }
                        let gone = {
                            let mut afters = app.afters.lock().unwrap();
                            let first = afters.take(key);
                            let rest = first.as_ref().and_then(|after| after.app.clone());
                            let rest = rest.map(|id| afters.let_go(&id)).unwrap_or_default();
                            first.into_iter().chain(rest).collect()
                        };
                        app.first_failed(ui, gone, &first.name, *told, None);
                        return app.next_in_line(ui);
                    }
                };
                // Licences it accepts for the person: read and accepted first, as before
                // an install from its own page.
                if !owed.is_empty() {
                    let Some(after) = app.afters.lock().unwrap().take(key) else { return };
                    app.show_first(&ui.global::<Store>());
                    let name = waiting.name.clone();
                    app.when_answered(ui, move |app, ui| {
                        *app.first_asked.lock().unwrap() = Some((first, after.page, after.then));
                        app.ask_to_accept(ui, &name, &owed, Guarded::AcceptForFirst(owed.clone()));
                    });
                    return;
                }
                let id = waiting.details.summary.id.to_string();
                // It changed hands since it was last installed: never without a word.
                if !changed.is_empty() && !accepted.is_some_and(|yes| same(&yes, &id)) {
                    let Some(after) = app.afters.lock().unwrap().take(key) else { return };
                    app.show_first(&ui.global::<Store>());
                    let title = format!("{} has changed since you installed it", waiting.name);
                    app.when_answered(ui, move |app, ui| {
                        *app.first_asked.lock().unwrap() = Some((first, after.page, after.then));
                        app.ask_about_changes(ui, &title, &changed, Guarded::ChangedFirst(id));
                    });
                    return;
                }
                app.afters.lock().unwrap().found(key, &id, &waiting.name);
                app.start_install(ui, waiting, true);
                app.show_first(&ui.global::<Store>());
            },
        );
    }

    /// Find what to install for `first`, ready to be installed.
    fn look_up(&self, first: &First) -> Result<Ready, Box<Told>> {
        let catalog = self.catalog();
        let accepted = self.state().shared.accepted;
        let found = first::look_up(first, &catalog, &accepted, &|id, name, url| {
            self.pieces_put_in(&id.to_string(), name, url)
        })?;
        // An AppImage here needs FUSE as it would from its own page.
        let platform = self.platform.read().unwrap().clone();
        let need = (found.option.plan.action == Action::PlaceAppImage)
            .then(|| {
                let offered = |package: &AppId| catalog.source_summary(package).is_ok();
                needs::for_appimage(&platform, *self.fuse.read().unwrap(), None, &offered)
            })
            .flatten();
        let id = &found.details.summary.id;
        let seen = catalog.seen_now(&found.details.summary);
        let before = self.state().installed(&id.to_string()).and_then(|installed| installed.seen.clone());
        let changed = before.map(|before| crumpet_fetch::guard::changes(id.source, &before, &seen)).unwrap_or_default();
        let waiting = Waiting {
            option: found.option,
            version: found.version,
            index: 0,
            name: found.name,
            folder: None,
            lacks_fuse: need.is_some(),
            requirement: need.and_then(|need| need.package).filter(|_| self.layering.is_none()),
            seen: Some(seen),
            replaces: None,
            got: Vec::new(),
            unattended: false,
            only_first: true,
            updates: false,
            details: found.details,
        };
        Ok(Ready { waiting, owed: found.owed, changed })
    }

    /// An install has ended: what waited for it goes on when its turn comes
    /// (`next_in_line`), or says why it cannot. `ended` says whether it is there now, or an
    /// installer was only opened for the person. True where something waited.
    pub(crate) fn first_ended(self: &Arc<Self>, ui: &AppWindow, id: &AppId, ended: Result<bool, &Error>) -> bool {
        let whose = id.to_string();
        if !self.afters.lock().unwrap().wants(&whose) {
            return false;
        }
        match ended {
            Ok(false) => self.first_opened(ui, whose),
            Ok(true) => {
                let done = self.afters.lock().unwrap().done(&whose);
                match brings_a_source(&whose) {
                    Some(helper) => self.source_set_up(helper, done),
                    None => {
                        self.offer_windows_now(ui);
                        self.can_go_on.lock().unwrap().extend(done)
                    }
                }
            }
            // Paused: it waits as before.
            Err(Error::Cancelled) if self.pausing.load(Ordering::SeqCst) => {}
            Err(Error::Cancelled) => drop(self.afters.lock().unwrap().let_go(&whose)),
            Err(e) => {
                let gone = self.afters.lock().unwrap().let_go(&whose);
                let name = gone.first().map(|after| after.name.clone()).unwrap_or_default();
                self.first_failed(ui, gone, &name, e.told(&name), Some(id));
            }
        }
        self.show_first(&ui.global::<Store>());
        true
    }

    /// The installer of something needed first was opened, and is the person's to go through
    /// (a Mac's disk image): what waits goes on waiting, and has its turn once it is there.
    fn first_opened(self: &Arc<Self>, ui: &AppWindow, id: String) {
        let name = {
            let afters = self.afters.lock().unwrap();
            let name = afters.name_of(&id).unwrap_or_default();
            name.to_string()
        };
        self.toast_for(ui, &format!("{name}'s installer is open. The rest follows once it is done."), false, 20);
        let (weak, app) = (ui.as_weak(), self.clone());
        let timer = std::rc::Rc::new(slint::Timer::default());
        let (kept, since) = (timer.clone(), std::time::Instant::now());
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(3), move || {
            let Some(ui) = weak.upgrade() else { return kept.stop() };
            if !app.afters.lock().unwrap().wants(&id) {
                return kept.stop();
            }
            let here = app.is_there_now(&id, &name);
            if !here && since.elapsed() < std::time::Duration::from_secs(60 * 60) {
                return;
            }
            kept.stop();
            match here {
                true => {
                    let done = app.afters.lock().unwrap().done(&id);
                    app.can_go_on.lock().unwrap().extend(done);
                }
                false => drop(app.afters.lock().unwrap().let_go(&id)),
            }
            app.show_first(&ui.global::<Store>());
            // (Nothing is begun in the middle of another install.)
            if app.installing.lock().unwrap().is_none() {
                app.next_in_line(&ui);
            }
        });
    }

    /// Is what was opened to be installed there by now? By its own folder on a Mac, else by
    /// whether what waited for it still misses it.
    fn is_there_now(&self, id: &str, name: &str) -> bool {
        if self.platform.read().unwrap().os == crumpet_fetch::platform::Os::MacOs {
            let homes = std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join("Applications")); // (not shown)
            return homes
                .into_iter()
                .chain([std::path::PathBuf::from("/Applications")])
                .any(|folder| folder.join(format!("{name}.app")).is_dir());
        }
        let wanted = {
            let afters = self.afters.lock().unwrap();
            let then = afters.waiting_for(id).find_map(|after| match &after.then {
                Then::Install(waiting) => Some((waiting.details.summary.id.to_string(), waiting.option.clone())),
                _ => None,
            });
            then
        };
        wanted.is_some_and(|(app, option)| self.missing_for(&app, &option).is_none())
    }

    /// What waited for these is let go of: they are not to be installed after all.
    pub(crate) fn not_coming(&self, ui: &AppWindow, id: &str) {
        self.afters.lock().unwrap().let_go(id);
        self.show_first(&ui.global::<Store>());
    }

    /// `name` could not be put in: said on every page it was asked for from, with its
    /// reason, its log and the way on.
    fn first_failed(&self, ui: &AppWindow, gone: Vec<After>, name: &str, told: Told, id: Option<&AppId>) {
        self.show_first(&ui.global::<Store>());
        for (at, after) in gone.iter().enumerate() {
            // (Of one page's, the last is what was asked for to begin with.)
            if gone[at + 1..].iter().any(|later| later.page.eq_ignore_ascii_case(&after.page)) {
                continue;
            }
            self.first_failed_for(ui, after, name, told.clone(), id);
        }
    }

    fn first_failed_for(&self, ui: &AppWindow, last: &After, name: &str, told: Told, id: Option<&AppId>) {
        let store = ui.global::<Store>();
        let could_not = match name {
            "" => "What it needs could not be installed.".to_string(),
            name => format!("{name} could not be installed."),
        };
        if last.page.is_empty() || last.then.is_no_install_of_a_page() {
            return self.toast(
                ui,
                &format!("{} {}", crate::i18n::tr(&could_not), crate::i18n::tr(&told.summary)),
                true,
            );
        }
        let why = match told.detail.is_empty() {
            true => crate::i18n::tr(&told.summary),
            false => format!("{} {}", crate::i18n::tr(&told.summary), crate::i18n::tr(&told.detail)),
        };
        let mut said = Told::new(could_not).detail(why).action(told.action);
        // What the other install wrote down is what there is to read of this one.
        let page = AppId::parse(&last.page);
        if let Some((id, page)) = id.zip(page.as_ref()) {
            said.log = std::fs::copy(self.install_log_path(id), self.install_log_path(page)).is_ok();
        }
        let open = store.get_details_open() && !crate::installing::left_already(&store);
        if open && same(store.get_app().id.as_str(), &last.page) {
            store.set_install_index(last.then.install().map_or(0, |waiting| waiting.index));
            store.set_install_state(3);
            store.set_install_message(l(said.summary.as_str()));
            self.show_install_log(ui);
            self.show_problem(&store, Some(said));
            self.show_glance(&store);
            return;
        }
        let asked = last.then.install().map_or_else(|| name.to_string(), |waiting| waiting.name.clone());
        self.failed_away.lock().unwrap().insert(last.page.to_lowercase(), said);
        self.toast_about(ui, &format!("{asked} could not be installed."), &last.page);
    }

    /// What was waiting for something that is in by now has its turn.
    pub(crate) fn go_on(self: &Arc<Self>, ui: &AppWindow) {
        let ready: Vec<After> = std::mem::take(&mut *self.can_go_on.lock().unwrap());
        for after in ready {
            match after.then {
                Then::Nothing => {}
                Then::Install(waiting) => self.start_install(ui, *waiting, true),
                Then::Page => self.install_page(ui, &after.page),
                Then::Do(then) => then(self, ui),
                Then::First(first, then) => self.put_in_first(ui, first, after.page, *then),
            }
        }
    }

    /// Install the best file of a page that had none until now. Where it is open it is
    /// read again and asks what it has to ask; where it was left, that is only done if
    /// there is nothing to ask.
    fn install_page(self: &Arc<Self>, ui: &AppWindow, page: &str) {
        let store = ui.global::<Store>();
        let open = store.get_details_open() && !crate::installing::left_already(&store);
        if open && same(store.get_app().id.as_str(), page) {
            // (The PIN was given for this already.)
            *self.install_cleared.lock().unwrap() = Some(format!("install:{page}"));
            *self.install_when_loaded.lock().unwrap() = Some(page.to_string());
            return self.choose_source(ui, page);
        }
        let Some(id) = AppId::parse(page) else { return };
        let page = page.to_string();
        let first = First { any: vec![id.clone()], ..First::default() };
        self.job(
            move |app| app.look_up(&first),
            move |app, ui, found| {
                let asks = crumpet_fetch::safety::before_first_install(id.source, "").is_some();
                match found {
                    Ok(Ready { mut waiting, owed, changed }) if owed.is_empty() && changed.is_empty() && !asks => {
                        waiting.only_first = false;
                        app.start_install(ui, waiting, true)
                    }
                    Ok(Ready { waiting, .. }) => {
                        app.toast_about(ui, &format!("{} can be installed now.", waiting.name), &page)
                    }
                    Err(told) => app.toast_about(ui, &told.summary, &page),
                }
            },
        );
    }

    /// Flatpak or snapd is in. Flatpak gets Flathub added (it has no source of apps of
    /// its own on most systems); then, for either, the device is looked at again, the
    /// sources it now has are searched, and what waited goes on.
    fn source_set_up(self: &Arc<Self>, helper: Helper, done: Vec<After>) {
        let flatpak = helper == Helper::Flatpak;
        // It waits on until then, and its page says so (it had its Install button again,
        // under the system's question for a password). Cancelled meanwhile, it is let go of.
        let keys: Vec<u64> = {
            let mut afters = self.afters.lock().unwrap();
            done.into_iter().map(|a| afters.wait(name_of(helper), &a.page, a.app, a.then)).collect()
        };
        self.job(
            move |app| match flatpak {
                true => crumpet_fetch_install::install::add_flathub(&app.dirs),
                false => Ok(()),
            },
            move |app, ui, added| {
                let done: Vec<After> = {
                    let mut afters = app.afters.lock().unwrap();
                    keys.into_iter().filter_map(|key| afters.take(key)).collect()
                };
                app.show_first(&ui.global::<Store>());
                if let Err(e) = added {
                    app.first_failed(ui, done, name_of(helper), e.told(""), None);
                    return app.next_in_line(ui);
                }
                if let Some(linux) = app.platform.write().unwrap().linux.as_mut() {
                    match flatpak {
                        true => linux.flatpak = true,
                        false => linux.snap = true,
                    }
                }
                app.rebuild_catalog();
                app.collections.lock().unwrap().clear();
                app.giveaways.lock().unwrap().clear();
                app.load_collections(ui);
                app.refresh_settings(ui);
                app.refresh(ui);
                let said = match flatpak {
                    true => "Flatpak is set up. Apps from Flathub are searched now.",
                    false => "The Snap Store's apps are searched now: snapd is set up.",
                };
                app.toast(ui, said, false);
                app.can_go_on.lock().unwrap().extend(done);
                app.next_in_line(ui);
            },
        );
    }

    /// What waited for winget, which could not be set up.
    pub(crate) fn first_not_begun(self: &Arc<Self>, ui: &AppWindow, waited: Vec<(First, String, Then)>, told: &Told) {
        for (first, page, then) in waited {
            let app = then.app();
            let rest = app.as_ref().map(|id| self.afters.lock().unwrap().let_go(id)).unwrap_or_default();
            let after = After { id: String::new(), name: first.name.clone(), page, app, then, key: 0 };
            let gone = std::iter::once(after).chain(rest).collect();
            self.first_failed(ui, gone, &first.name, told.clone(), None);
        }
        self.next_in_line(ui);
    }

    /// Cancel was pressed on the open page while what it needs first is looked up, waits
    /// its turn or is being installed: all of it is let go of, but for what is wanted for
    /// something else too, which goes on. False where what is being installed is wanted for
    /// this page alone: it is stopped as any install is, and ends here through
    /// [`Self::first_ended`].
    pub(crate) fn cancel_first(self: &Arc<Self>, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        if !store.get_details_open() || !store.get_helper_going() {
            return false;
        }
        let page = store.get_app().id.to_string();
        let (ids, goes_on): (Vec<String>, Option<String>) = {
            let mut afters = self.afters.lock().unwrap();
            let running = afters.of_page(&page).filter(|after| self.installing_is(&after.id));
            let running = running.map(|after| (after.id.clone(), after.name.clone()));
            if let Some((id, _)) = &running {
                let only_first = self.installing_only_first.load(Ordering::SeqCst);
                if only_first && !afters.needed_elsewhere(id, &page) {
                    return false;
                }
            }
            let gone = afters.let_go_of_page(&page).into_iter().map(|after| after.id).collect();
            (gone, running.map(|(_, name)| name))
        };
        // (Nor what was asked for by itself.)
        let queued = |waiting: &Waiting| {
            waiting.only_first && ids.iter().any(|id| same(id, &waiting.details.summary.id.to_string()))
        };
        // (Not what another page waits for as well.)
        let wanted = |waiting: &Waiting| self.afters.lock().unwrap().wants(&waiting.details.summary.id.to_string());
        self.download_queue.lock().unwrap().retain(|waiting| !queued(waiting) || wanted(waiting));
        self.show_first(&store);
        self.show_activity(ui);
        match goes_on {
            Some(name) => {
                self.toast(ui, &format!("{name} is still being installed: it is wanted elsewhere too."), false)
            }
            None => self.toast(ui, "Download cancelled", false),
        }
        // (Its look-up may have been all that was going on.)
        self.next_in_line(ui);
        true
    }

    /// Put on the open page what it is waiting for, if it is: its name, and whether it is
    /// being installed yet.
    pub(crate) fn show_first(&self, store: &Store) {
        let page = store.get_app().id.to_string();
        let now = {
            let afters = self.afters.lock().unwrap();
            afters.of_page(&page).map(|after| (after.id.clone(), after.name.clone()))
        };
        let (id, name) = now.clone().unwrap_or_default();
        let running = self.installing_is(&id);
        store.set_helper_going(now.is_some());
        store.set_helper_now(name.into());
        let busy = self.installing.lock().unwrap().is_some();
        store.set_helper_queued(now.is_some() && !running && busy);
        store.set_helper_locked(running && self.install_changes_system.load(Ordering::SeqCst));
        // (The page of one of the person's own games has its buttons by this.)
        if store.get_game_open() {
            self.show_game(store);
        }
    }
}
