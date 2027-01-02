//! Installing Crumpet OS beside the system in use, from its page: the window that leads
//! through it once its file is here. Crumpet Fetch decides everything
//! (`crumpet_fetch_install::new_system`): what can be done with this computer's disks, what
//! is asked of Crumpet OS's own installer, and what is said at the end. Here are the steps.
//!
//! The password is asked for when the person goes on, never by itself, and nothing is written
//! before they have seen what will happen and said yes. From then on it goes on by itself:
//! the window can be closed, and its page finds it again.

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppWindow, NewSystemButton, NewSystemChoice, Store};
use crumpet_fetch::crumpet_os::{self, Image};
use crumpet_fetch::model::{human_size, AppId};
use crumpet_fetch_install::install::Action;
use crumpet_fetch_install::new_system::{self, Doing, End, How, Installer, Look, Session, State, There, Way, Work};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// Where the person is in it.
#[derive(Default)]
enum Step {
    #[default]
    Closed,
    /// Its file is here: the password comes next.
    Ready,
    Opening(u8),
    Choose,
    /// Asked once more, before anything is written.
    Sure,
    /// It is on a disk already. Whether the computer would start it (Secure Boot).
    There(There, bool),
    SureToRemove(There),
    /// It can't go on: a line, and the rest.
    Stuck(String, String),
    /// What is going on or how it ended, by what Fetch says of it.
    Under(State),
}

#[derive(Default)]
pub(crate) struct Setup {
    step: Step,
    file: Option<(PathBuf, Image)>,
    /// It is on a disk here already.
    there: bool,
    session: Option<Session>,
    ways: Vec<Way>,
    way: usize,
    smaller: u64,
    passphrase: String,
    installer: Option<Arc<Installer>>,
    /// Whoever keeps the PIN said yes, in this window. (Where none is set, nobody asks.)
    allowed: bool,
    /// Counts the windows, so that what comes back for one that was closed is left alone.
    window: u64,
    /// It is being looked at again and again.
    watched: bool,
}

/// What the buttons and choices are called among themselves.
mod key {
    pub const GO_ON: &str = "go-on"; // (not shown)
    pub const CLOSE: &str = "close"; // (not shown)
    pub const CHANGE: &str = "change"; // (not shown)
    pub const INSTALL: &str = "install"; // (not shown)
    pub const NEXT: &str = "next"; // (not shown)
    pub const REMOVE: &str = "remove"; // (not shown)
    pub const REMOVE_NOW: &str = "remove-now"; // (not shown)
    pub const RESTART: &str = "restart"; // (not shown)
}

/// `NewSystemChoice::kind`.
const WAY: i32 = 0;
const ROOM: i32 = 1;
const PASSPHRASE: i32 = 2;

/// What is on the window.
#[derive(Default)]
struct Shown {
    title: String,
    text: String,
    choices: Vec<NewSystemChoice>,
    buttons: Vec<NewSystemButton>,
    /// Below 0: none.
    progress: f32,
    /// Which of them the remote is on first.
    at: usize,
}

fn button(key: &str, text: &str, primary: bool) -> NewSystemButton {
    NewSystemButton { key: key.into(), text: l(text), primary, danger: key == key::REMOVE_NOW }
}

impl Setup {
    fn shown(&self) -> Shown {
        let text = |text: &str| crate::i18n::tr(text);
        let not_now = || button(key::CLOSE, "Not now", false);
        let mut shown = Shown { progress: -1.0, ..Shown::default() };
        match &self.step {
            Step::Closed => {}
            Step::Ready => {
                shown.title = text(match self.there {
                    true => "Crumpet OS is on this computer.",
                    false => "Crumpet OS is downloaded",
                });
                shown.text = text(
                    "Next, your system asks for your password, so that the disks can be looked at. Nothing is changed before you have seen what will happen and said yes.",
                );
                shown.buttons = vec![button(key::GO_ON, "Continue", true), not_now()];
            }
            Step::Opening(percent) => {
                shown.title = text("Opening Crumpet OS's installer…");
                shown.text = text("This takes a minute or more. Nothing is changed yet.");
                shown.progress = f32::from(*percent) / 100.0;
                shown.buttons = vec![button(key::CLOSE, "Cancel", false)];
            }
            Step::Choose => {
                shown.title = text("Where Crumpet OS goes");
                shown.text = text("The system you use now stays, with its files. Once Crumpet OS is set up, it is the one that starts.");
                shown.choices = self.choices();
                shown.buttons = vec![button(key::GO_ON, "Continue", true), not_now()];
                shown.at = shown.choices.len();
            }
            Step::Sure => {
                (shown.title, shown.text) = self.about_to();
                shown.buttons =
                    vec![not_now(), button(key::CHANGE, "Back", false), button(key::INSTALL, "Install", true)];
            }
            Step::There(there, starts) => {
                shown.title = text("Crumpet OS is on this computer.");
                let mut lines = vec![text(match starts {
                    true => "This computer can start it once more at the next restart.",
                    false => {
                        "It can't start while Secure Boot is on. That is turned off in this computer's UEFI settings."
                    }
                })];
                if there.back == 0 {
                    lines.push(text("It can only be removed from here where this system got smaller for it."));
                }
                shown.text = lines.join("\n");
                if *starts {
                    shown.buttons.push(button(key::NEXT, "Start it at the next restart", true));
                }
                if there.back > 0 {
                    shown.buttons.push(button(key::REMOVE, "Remove Crumpet OS", false));
                }
                shown.buttons.push(button(key::CLOSE, "Close", !starts));
            }
            Step::SureToRemove(there) => {
                shown.title = text("Remove Crumpet OS?");
                shown.text = text(&format!(
                    "Everything in Crumpet OS is deleted, your files there too. The system you use now gets {} GB back.",
                    there.back
                ));
                shown.buttons = vec![not_now(), button(key::REMOVE_NOW, "Remove", false)];
            }
            Step::Stuck(title, more) => {
                shown.title = text(title);
                shown.text = text(more);
                let again = self.file.is_some();
                shown.buttons = vec![button(key::CLOSE, "Close", !again)];
                if again {
                    shown.buttons.insert(0, button(key::GO_ON, "Try again", true));
                }
            }
            Step::Under(State::Working { doing, at, percent }) => {
                shown.title = text(match doing {
                    Doing::Install => "Installing Crumpet OS",
                    Doing::Next => "Setting up the next start…",
                    Doing::Back => "Removing Crumpet OS",
                });
                let part = text(at.label());
                let rest = text("Leave the computer on. You can close this window: it goes on by itself.");
                shown.text = format!("{part}\n{rest}");
                shown.progress = f32::from(*percent) / 100.0;
                shown.buttons = vec![button(key::CLOSE, "Close", false)];
            }
            Step::Under(State::Ended { doing, end }) => {
                let (title, more) = new_system::says(*doing, end);
                (shown.title, shown.text) = (text(title), text(more));
                let went_well = matches!(end, End::Done { .. });
                if went_well && *doing != Doing::Back {
                    // (In this order: "Close" stood first until now, and may just be pressed.)
                    shown.buttons =
                        vec![button(key::CLOSE, "Restart later", false), button(key::RESTART, "Restart now", true)];
                    return shown;
                }
                if let End::Failed { detail, .. } = end {
                    // (The installer's own words, in English.)
                    shown.text = [shown.text.as_str(), detail].join("\n").trim().to_string();
                }
                if self.file.is_some() {
                    shown.buttons.push(button(key::GO_ON, "Look again", !went_well));
                }
                shown.buttons.push(button(key::CLOSE, "Close", went_well || self.file.is_none()));
            }
        }
        shown
    }

    fn choices(&self) -> Vec<NewSystemChoice> {
        let text = |text: String| SharedString::from(crate::i18n::tr(&text));
        let row = |way: &Way| {
            let (name, size) = (&way.name, human_size(way.size));
            match &way.how {
                How::Smaller { system, .. } => {
                    (format!("Beside {system}"), format!("It gets smaller to make room, on {name} ({size})."))
                }
                How::Room { free } => {
                    (format!("In free room on {name}"), format!("{free} GB there belong to no system."))
                }
                How::Empty => {
                    (format!("On the empty disk {name}"), format!("All of this disk ({size}). Nothing is on it."))
                }
            }
        };
        let ways = self.ways.iter().enumerate().map(|(n, way)| {
            let (title, note) = row(way);
            let (title, note) = (text(title), text(note));
            NewSystemChoice { kind: WAY, title, note, on: n == self.way, ..Default::default() }
        });
        let mut choices: Vec<NewSystemChoice> = ways.collect();
        let Some(way) = self.ways.get(self.way) else { return choices };
        let mut encrypted = false;
        if let How::Smaller { least, most, encrypted: kept_safe, .. } = way.how {
            encrypted = kept_safe;
            choices.push(NewSystemChoice {
                kind: ROOM,
                title: text(format!("{} GB for Crumpet OS", self.smaller)),
                note: text(format!("From {least} to {most} GB. This is all the room your files have there.")),
                amount: self.smaller as i32,
                least: least as i32,
                most: most as i32,
                ..Default::default()
            });
        }
        // Somebody whose files were safe if the computer was stolen is to have that again.
        if encrypted {
            let wrong = new_system::passphrase_wrong(&self.passphrase);
            let note = wrong.unwrap_or(
                "Your files here are encrypted. With a passphrase they are in Crumpet OS too. It asks for it at every start, and you need a keyboard for that.",
            );
            choices.push(NewSystemChoice {
                kind: PASSPHRASE,
                title: text("Passphrase for Crumpet OS (optional)".into()),
                note: text(note.into()),
                typed: self.passphrase.as_str().into(),
                wrong: wrong.is_some(),
                ..Default::default()
            });
        }
        choices
    }

    /// The last question: what will happen, in words.
    fn about_to(&self) -> (String, String) {
        let Some(way) = self.ways.get(self.way) else { return Default::default() };
        let what = match &way.how {
            How::Smaller { system, .. } => {
                format!(
                    "{system} gets {} GB smaller and keeps its files. Crumpet OS goes into that room.",
                    self.smaller
                )
            }
            How::Room { .. } => {
                format!("Crumpet OS goes into the free room on {}. What is on that disk stays.", way.name)
            }
            How::Empty => format!("Crumpet OS takes all of {}, which has nothing on it.", way.name),
        };
        let tr = crate::i18n::tr;
        let more = [
            tr(&what),
            tr("Once it has begun it can't be stopped. It takes several minutes. Keep a copy of files you can't lose somewhere else."),
        ];
        (tr("Install Crumpet OS now?"), more.join("\n"))
    }

    fn work(&self, language: String) -> Option<Work> {
        let way = self.ways.get(self.way)?.clone();
        // (Only where it was asked for: another way could have been chosen since.)
        let asked = matches!(way.how, How::Smaller { encrypted: true, .. });
        let passphrase = if asked { self.passphrase.clone() } else { String::new() };
        Some(Work::Install { way, smaller: self.smaller, language, passphrase })
    }

    fn take_look(&mut self, look: &Look) {
        if let Some(there) = look.there() {
            (self.there, self.step) = (true, Step::There(there, !look.secure_boot));
            return;
        }
        self.there = false;
        self.ways = look.ways();
        self.step = match self.ways.is_empty() {
            true => Step::Stuck(look.why_none().into(), "Crumpet OS can still be installed from a USB stick.".into()),
            false => Step::Choose,
        };
        self.take_way(0);
    }

    /// (Pressed once more, the one that is chosen keeps the room that was set for it.)
    fn choose(&mut self, way: usize) {
        if way != self.way {
            self.take_way(way);
        }
    }

    fn take_way(&mut self, way: usize) {
        self.way = way;
        if let Some(Way { how: How::Smaller { suggested, .. }, .. }) = self.ways.get(way) {
            self.smaller = *suggested;
        }
    }
}

/// `Store::new-system-state`: what its page says of it.
mod state {
    pub const NOTHING: i32 = 0;
    pub const FETCHED: i32 = 1;
    pub const WORKING: i32 = 2;
    pub const ENDED: i32 = 3;
    pub const THERE: i32 = 4;
}

fn is_its_page(page: &str) -> bool {
    page.strip_prefix("recipe:") == Some(crumpet_os::ID)
}

/// Was it removed, or did it not work? Then the next installation begins anew.
fn is_over(state: &State) -> bool {
    matches!(state, State::Ended { doing: Doing::Back, .. } | State::Ended { end: End::Failed { .. }, .. })
}

impl App {
    fn setup(&self) -> std::sync::MutexGuard<'_, Setup> {
        self.new_system.lock().unwrap()
    }

    fn installer(&self) -> Arc<Installer> {
        // (Never the real one where nothing real is on offer.)
        let made_up = self.catalog().crumpet_os().is_none_or(|offer| offer.is_made_up());
        // (On a TV, what asks for the password is the store itself: see `askpass`.)
        let make = || Arc::new(if made_up { Installer::made_up() } else { Installer::here(&self.dirs.elevate) });
        self.setup().installer.get_or_insert_with(make).clone()
    }

    /// The page that is open has its details: say how far Crumpet OS is, if it is its.
    pub(crate) fn load_new_system(self: &Arc<Self>, ui: &AppWindow, generation: u64) {
        let store = ui.global::<Store>();
        store.set_new_system_state(state::NOTHING);
        let page = store.get_app().id.to_string();
        if !is_its_page(&page) {
            return;
        }
        self.job(
            |app| {
                let offer = app.catalog().crumpet_os().cloned()?;
                let images = offer.images().ok()?;
                let file =
                    images.iter().find_map(|image| Some((new_system::fetched(&app.dirs.cache, image)?, image.clone())));
                Some((file, offer.ground().there))
            },
            move |app, ui, found| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let Some((file, there)) = found else { return };
                {
                    let mut setup = app.setup();
                    setup.there = there;
                    // (What is open just now keeps what it was opened with.)
                    if matches!(setup.step, Step::Closed) {
                        setup.file = file;
                    }
                }
                app.show_new_system_state(ui);
            },
        );
    }

    fn show_new_system_state(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if !is_its_page(store.get_app().id.as_str()) {
            return;
        }
        let (fetched, there) = {
            let setup = self.setup();
            (setup.file.is_some(), setup.there)
        };
        // (Downloaded once more since it was removed, it is as if it had never been here.)
        let removed = |state: &State| matches!(state, State::Ended { doing: Doing::Back, end: End::Done { .. } });
        let (now, said) = match self.installer().state().filter(|state| !(fetched && !there && removed(state))) {
            Some(State::Working { .. }) => (state::WORKING, "Crumpet OS is being installed or changed."),
            Some(State::Ended { doing, end }) => (state::ENDED, new_system::says(doing, &end).0),
            None if there && fetched => {
                (state::THERE, "It is on this computer. Continue to start it again, or to see what else can be done.")
            }
            None if fetched => (state::FETCHED, "It is downloaded. Nothing of this computer is changed yet."),
            None => (state::NOTHING, ""),
        };
        store.set_new_system_state(now);
        store.set_new_system_note(l(said));
        if now == state::WORKING {
            self.watch_new_system(ui);
        }
    }

    /// Install was pressed and its file is here already: on to the rest of it.
    pub(crate) fn goes_on_with_new_system(self: &Arc<Self>, ui: &AppWindow, index: i32) -> bool {
        let wanted = {
            let current = self.current.lock().unwrap();
            let option = current.release().and_then(|release| release.options.get(index.max(0) as usize));
            option.filter(|option| option.plan.action == Action::NewSystem).map(|option| option.asset.name.clone())
        };
        // (Gone since, such as with a cleared cache, it is fetched again.)
        let file = self.setup().file.clone().filter(|(path, _)| path.is_file());
        let fetched = file.map(|(_, image)| image.file);
        let here = wanted.is_some() && wanted == fetched;
        if here {
            self.forget_answers();
            self.begin_new_system(ui);
            // (Where it is asked for before every install, it was as Install was pressed. Not
            // so once it had to be fetched: by then somebody else can sit here.)
            self.setup().allowed = self.asks_pin_to_install();
        }
        here
    }

    /// Its file has just come. Where its page is open still, what comes next is said there.
    pub(crate) fn new_system_fetched(self: &Arc<Self>, ui: &AppWindow, name: &str) {
        let offer = self.catalog().crumpet_os().cloned();
        let image = offer.and_then(|offer| offer.image(name));
        let file = image.and_then(|image| Some((new_system::fetched(&self.dirs.cache, &image)?, image)));
        self.setup().file = file;
        self.show_new_system_state(ui);
        let store = ui.global::<Store>();
        if store.get_details_open() && is_its_page(store.get_app().id.as_str()) {
            self.when_answered(ui, |app, ui| app.begin_new_system(ui));
        }
    }

    /// Opens the window: at what is under way or how it ended, or at its beginning.
    pub fn open_new_system(self: &Arc<Self>, ui: &AppWindow) {
        self.open_new_system_at(ui, self.installer().state());
    }

    /// The same for somebody who asked to install it: how it was removed, or did not work,
    /// before this is not their answer.
    fn begin_new_system(self: &Arc<Self>, ui: &AppWindow) {
        self.open_new_system_at(ui, self.installer().state().filter(|state| !is_over(state)));
    }

    fn open_new_system_at(self: &Arc<Self>, ui: &AppWindow, now: Option<State>) {
        {
            let mut setup = self.setup();
            setup.window += 1;
            setup.allowed = false;
            setup.step = match now {
                Some(state) => Step::Under(state),
                None if setup.file.is_some() => Step::Ready,
                None => return,
            };
        }
        self.show_setup(ui, true);
        self.watch_new_system(ui);
    }

    fn show_setup(&self, ui: &AppWindow, anew: bool) {
        let store = ui.global::<Store>();
        let setup = self.setup();
        let open = !matches!(setup.step, Step::Closed);
        let shown = setup.shown();
        drop(setup);
        if open {
            store.set_new_system_title(shown.title.into());
            store.set_new_system_text(shown.text.into());
            store.set_new_system_progress(shown.progress);
            let (choices, buttons) = (shown.choices.len(), shown.buttons.len());
            rows(&store.get_new_system_choices(), shown.choices, |model| store.set_new_system_choices(model));
            rows(&store.get_new_system_buttons(), shown.buttons, |model| store.set_new_system_buttons(model));
            let at = if anew { shown.at } else { store.get_new_system_at().max(0) as usize };
            store.set_new_system_at(at.min((choices + buttons).saturating_sub(1)) as i32);
        }
        store.set_new_system_open(open);
    }

    fn set_step(&self, ui: &AppWindow, step: Step) {
        self.setup().step = step;
        self.show_setup(ui, true);
    }

    /// Looks every moment how far it is, for as long as it is at work.
    fn watch_new_system(self: &Arc<Self>, ui: &AppWindow) {
        let state = self.installer().state();
        let working = matches!(state, Some(State::Working { .. }));
        {
            let mut setup = self.setup();
            if !working || setup.watched {
                return;
            }
            setup.watched = true;
        }
        let (app, weak) = (self.clone(), ui.as_weak());
        slint::Timer::single_shot(Duration::from_millis(500), move || {
            let Some(ui) = weak.upgrade() else { return };
            let now = app.installer().state();
            let ended = !matches!(now, Some(State::Working { .. }));
            let mut removed_unseen = false;
            {
                let mut setup = app.setup();
                setup.watched = false;
                if now.as_ref().is_some_and(new_system::is_done_with) {
                    (setup.there, setup.file) = (false, None);
                    new_system::forget(&app.dirs.cache);
                    removed_unseen = matches!(setup.step, Step::Closed);
                }
                if matches!(&now, Some(State::Ended { doing: Doing::Install, end: End::Done { .. } })) {
                    setup.there = true;
                }
                if let (Step::Under(_), Some(now)) = (&setup.step, now) {
                    setup.step = Step::Under(now);
                }
            }
            app.show_setup(&ui, ended);
            app.show_new_system_state(&ui);
            if removed_unseen {
                app.read_its_page_again(&ui);
            }
            app.watch_new_system(&ui);
        });
    }

    /// Something in the window was pressed: one of its choices, then one of its buttons.
    pub fn press_new_system(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let shown = self.setup().shown();
        let at = at.max(0) as usize;
        if let Some(choice) = shown.choices.get(at) {
            if choice.kind == WAY {
                self.setup().choose(at);
                self.show_setup(ui, false);
            }
            return;
        }
        let Some(button) = shown.buttons.get(at - shown.choices.len()) else { return };
        match button.key.as_str() {
            key::GO_ON => self.new_system_goes_on(ui),
            key::CHANGE => self.set_step(ui, Step::Choose),
            key::INSTALL => {
                let language = crumpet_kit::i18n::language().to_string();
                let work = self.setup().work(language);
                if let Some(work) = work {
                    self.begin(ui, work);
                }
            }
            key::NEXT => self.with_there(ui, Work::Next),
            key::REMOVE => {
                let step = std::mem::take(&mut self.setup().step);
                self.set_step(ui, if let Step::There(there, _) = step { Step::SureToRemove(there) } else { step });
            }
            key::REMOVE_NOW => self.with_there(ui, Work::Back),
            key::RESTART => {
                // (A demo does not restart the computer. It goes on as though it had.)
                let demo = self.installer().starts_anew();
                self.close_new_system(ui);
                if !demo {
                    self.restart_now(ui);
                }
            }
            _ => self.close_new_system(ui),
        }
    }

    fn with_there(self: &Arc<Self>, ui: &AppWindow, work: fn(There) -> Work) {
        let there = match &self.setup().step {
            Step::There(there, _) | Step::SureToRemove(there) => there.clone(),
            _ => return,
        };
        self.begin(ui, work(there));
    }

    fn new_system_goes_on(self: &Arc<Self>, ui: &AppWindow) {
        let choosing = {
            let setup = self.setup();
            matches!(setup.step, Step::Choose).then(|| {
                let asked = setup.choices().iter().any(|choice| choice.kind == PASSPHRASE);
                asked && new_system::passphrase_wrong(&setup.passphrase).is_some()
            })
        };
        match choosing {
            // (What is wrong with it stands under it. It is the last of them.)
            Some(true) => {
                let store = ui.global::<Store>();
                store.set_new_system_at(self.setup().choices().len().saturating_sub(1) as i32);
            }
            Some(false) => self.set_step(ui, Step::Sure),
            None => self.look_at_disks(ui),
        }
    }

    /// Is the window of that time open still?
    fn same_window(&self, window: u64) -> bool {
        self.setup().window == window
    }

    /// Is the PIN asked for before the disks? Family mode, where there is one, needs it here
    /// also where it doesn't for an app: this changes the computer for everyone.
    fn asks_pin_for_new_system(&self) -> bool {
        let settings = self.state().settings;
        self.asks_pin_to_install() || (settings.family_mode && !settings.pin_hash.is_empty())
    }

    /// The PIN was given.
    pub(crate) fn new_system_allowed(self: &Arc<Self>, ui: &AppWindow) {
        self.setup().allowed = true;
        self.look_at_disks(ui);
    }

    /// Opens the installer, with the person's password, unless it is open still, and asks
    /// it what can be done here.
    fn look_at_disks(self: &Arc<Self>, ui: &AppWindow) {
        // Installing and removing it both come after this, however somebody got here.
        if self.asks_pin_for_new_system() && !self.setup().allowed {
            let why = "Installing or removing a system changes this computer for everyone.";
            return self.ask(ui, 2, "Enter the PIN to change the system", why, Guarded::NewSystem);
        }
        let (file, session) = {
            let mut setup = self.setup();
            (setup.file.clone(), setup.session.take())
        };
        let Some((file, image)) = file else { return };
        self.set_step(ui, Step::Opening(0));
        let window = self.setup().window;
        let (installer, me) = (self.installer(), self.clone());
        // (Most of its minute passes here, off the thread that draws.)
        self.job(
            move |app| {
                let mut before = 0;
                let mut tell = |percent: u8| {
                    if percent != std::mem::replace(&mut before, percent) && app.same_window(window) {
                        let me = me.clone();
                        app.on_ui(move |ui| {
                            if matches!(me.setup().step, Step::Opening(_)) {
                                me.setup().step = Step::Opening(percent);
                                me.show_setup(ui, false);
                            }
                        });
                    }
                    app.same_window(window)
                };
                let mut session = match session {
                    Some(session) => session,
                    None => installer.open(&file, &image, &mut tell)?,
                };
                let look = session.look()?;
                Ok::<_, crumpet_fetch::Error>((session, look))
            },
            move |app, ui, found| {
                // (Closed meanwhile: the session goes, and takes its files with it.)
                if !app.same_window(window) {
                    return;
                }
                match found {
                    Ok((session, look)) => {
                        let mut setup = app.setup();
                        setup.session = Some(session);
                        setup.take_look(&look);
                        drop(setup);
                        app.show_setup(ui, true);
                    }
                    Err(e) => {
                        // (One that is not what its makers published is gone by now.)
                        app.setup().file.take_if(|(path, _)| !path.is_file());
                        let told = e.told(crumpet_os::NAME);
                        app.set_step(ui, Step::Stuck(told.summary, told.detail));
                        app.show_new_system_state(ui);
                    }
                }
            },
        );
    }

    fn begin(self: &Arc<Self>, ui: &AppWindow, work: Work) {
        let Some(mut session) = self.setup().session.take() else { return self.look_at_disks(ui) };
        // (No second press while it is on its way.)
        let at = new_system::At::Working;
        self.set_step(ui, Step::Under(State::Working { doing: work.doing(), at, percent: 0 }));
        let window = self.setup().window;
        self.job(
            move |_| {
                let begun = session.start(&work);
                (session, begun)
            },
            move |app, ui, (session, begun)| {
                // (Closed meanwhile, it goes on, and nothing more is asked of it.)
                let still = app.same_window(window);
                if still {
                    let mut setup = app.setup();
                    // (Written to the installer by now, and kept nowhere.)
                    setup.passphrase = String::new();
                    setup.session = begun.is_ok().then_some(session);
                }
                match begun {
                    Ok(()) => app.watch_new_system(ui),
                    Err(_) if !still => {}
                    Err(e) => {
                        let told = e.told(crumpet_os::NAME);
                        app.set_step(ui, Step::Stuck(told.summary, told.detail));
                    }
                }
                app.show_new_system_state(ui);
            },
        );
    }

    /// More or less room for it, by one step, or to a place between the two (`to`).
    pub fn size_new_system(&self, ui: &AppWindow, by: i32, to: i32) {
        {
            let mut setup = self.setup();
            let Some(Way { how: How::Smaller { least, most, .. }, .. }) = setup.ways.get(setup.way) else { return };
            let (least, most) = (*least as i64, *most as i64);
            let step = ((most - least) / 20).max(1);
            let wanted = if by == 0 { i64::from(to) } else { setup.smaller as i64 + i64::from(by) * step };
            setup.smaller = wanted.clamp(least, most) as u64;
        }
        self.show_setup(ui, false);
    }

    /// What is in the field for the passphrase.
    pub fn type_new_system(&self, ui: &AppWindow, text: &str) {
        self.setup().passphrase = text.to_string();
        self.show_setup(ui, false);
    }

    /// A key of a remote or a keyboard, in the TV layout: up, down, left, right, OK, Back,
    /// and what was typed.
    pub fn key_new_system(self: &Arc<Self>, ui: &AppWindow, key: i32, typed: &str) {
        let store = ui.global::<Store>();
        let (choices, buttons) = {
            let shown = self.setup().shown();
            (shown.choices, shown.buttons.len())
        };
        let (at, all) = (store.get_new_system_at().max(0) as usize, choices.len() + buttons);
        let here = choices.get(at).map(|choice| choice.kind);
        // The buttons stand side by side below the choices.
        let on_buttons = at >= choices.len();
        let go = |to: usize| store.set_new_system_at(to.min(all.saturating_sub(1)) as i32);
        match key {
            0 if on_buttons => go(choices.len().saturating_sub(1).min(at)),
            0 => go(at.saturating_sub(1)),
            1 if !on_buttons => go(at + 1),
            2 | 3 if here == Some(ROOM) => self.size_new_system(ui, if key == 2 { -1 } else { 1 }, 0),
            2 if on_buttons => go(at.saturating_sub(1).max(choices.len())),
            3 if on_buttons => go(at + 1),
            4 => self.press_new_system(ui, at as i32),
            5 => self.close_new_system(ui),
            6 if here == Some(PASSPHRASE) => {
                let mut now = self.setup().passphrase.clone();
                // (Keys without a sign, such as Delete, Home and F5, come as these.)
                let no_sign = |c: char| c.is_control() || ('\u{f700}'..='\u{f7ff}').contains(&c);
                match typed {
                    "" => drop(now.pop()),
                    typed if typed.contains(no_sign) => {}
                    typed => now.push_str(typed),
                }
                self.type_new_system(ui, &now);
            }
            _ => {}
        }
    }

    /// Closes the window. What only looked is ended with it, and what has begun goes on.
    pub fn close_new_system(self: &Arc<Self>, ui: &AppWindow) {
        let (session, removed) = {
            let mut setup = self.setup();
            setup.window += 1;
            let removed = matches!(&setup.step, Step::Under(state) if new_system::is_done_with(state));
            (setup.step, setup.passphrase, setup.allowed) = (Step::Closed, String::new(), false);
            (setup.session.take(), removed)
        };
        drop(session);
        ui.global::<Store>().set_new_system_open(false);
        self.show_new_system_state(ui);
        if removed {
            self.read_its_page_again(ui);
        }
    }

    /// After a removal: what its page says was from before, that it is here and was fetched.
    fn read_its_page_again(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let page = store.get_app().id.to_string();
        if let Some(id) = AppId::parse(&page).filter(|_| store.get_details_open() && is_its_page(&page)) {
            store.set_install_state(0);
            store.set_install_message(SharedString::new());
            store.set_install_log(SharedString::new());
            let _ = std::fs::remove_file(self.install_log_path(&id));
            self.open_again(ui, &page);
        }
    }
}

/// So that an idle list costs nothing and a field keeps the keyboard as it is typed in: the
/// rows that are there are changed in place.
pub(crate) fn rows<T: Clone + PartialEq + 'static>(now: &ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    use slint::Model;
    match now.as_any().downcast_ref::<VecModel<T>>().filter(|model| model.row_count() == rows.len()) {
        Some(model) => rows.into_iter().enumerate().for_each(|(at, row)| {
            if model.row_data(at).as_ref() != Some(&row) {
                model.set_row_data(at, row);
            }
        }),
        None => set(ModelRc::new(VecModel::from(rows))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(look: serde_json::Value) -> Setup {
        let mut setup = Setup::default();
        setup.take_look(&serde_json::from_value(look).unwrap());
        setup
    }

    fn keys(setup: &Setup) -> Vec<String> {
        setup.shown().buttons.iter().map(|button| button.key.to_string()).collect()
    }

    #[test]
    fn with_secure_boot_on_it_can_only_be_removed() {
        let look = |secure: bool| {
            let running = serde_json::json!({ "name": "Linux", "back": 40u64 << 30 });
            let disk = serde_json::json!({ "id": "/dev/sda", "has": ["Linux", "Crumpet OS"], "running": running });
            serde_json::json!({ "secure_boot": secure, "disks": [disk] })
        };
        assert_eq!(keys(&setup(look(false))), ["next", "remove", "close"]);
        let secure = setup(look(true));
        assert_eq!(keys(&secure), ["remove", "close"]);
        assert!(secure.shown().text.contains("Secure Boot"));
    }

    /// On a disk of its own it did not take its room from this system.
    #[test]
    fn what_can_not_be_removed_from_here_says_so() {
        let disk = serde_json::json!({ "id": "/dev/sdb", "has": ["Crumpet OS"] });
        let setup = setup(serde_json::json!({ "disks": [disk] }));
        assert_eq!(keys(&setup), ["next", "close"]);
        assert!(setup.shown().text.contains("only be removed from here where"));
    }

    #[test]
    fn an_installation_begins_anew_after_a_removal_or_a_failure_and_not_over_a_finished_one() {
        let done = || End::Done { notes: Vec::new() };
        let failed = || End::Failed { why: String::new(), detail: String::new() };
        assert!(is_over(&State::Ended { doing: Doing::Back, end: done() }));
        assert!(is_over(&State::Ended { doing: Doing::Install, end: failed() }));
        assert!(!is_over(&State::Ended { doing: Doing::Install, end: done() }));
        let at = new_system::At::Working;
        assert!(!is_over(&State::Working { doing: Doing::Back, at, percent: 0 }));
    }
}
