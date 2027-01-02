//! Sunshine's page, once it is installed on this computer: the same list of rows and the
//! same form as an app for a home server has (see `home_server`), so that every layout has
//! them.
//!
//! Sunshine sends this computer's games to Moonlight on the person's other devices. Its own
//! way is a page in a browser, where the person makes an account and types the digits
//! that Moonlight shows. Here it is set up while it is installed, its account is made up and
//! kept in the keyring, and a device that asks to be let in shows as a row to press.

use crate::gate::Guarded;
use crate::home_server::{put_form, row, Asked};
use crate::text::l;
use crate::{App, AppWindow, ServerPage, ServerRow, Store};
use crumpet_fetch::model::AppId;
use crumpet_fetch::servers::is_sunshine;
use crumpet_fetch::told::{Action, Told};
use crumpet_fetch::{Error, Result};
use crumpet_fetch_accounts::secrets::SUNSHINE_KEY;
use crumpet_fetch_install::servers::sunshine::{Host, Owner, State, Waiting};
use slint::{ComponentHandle, Model, SharedString};
use std::sync::{Arc, PoisonError};

/// What is known of it.
#[derive(Default)]
pub(crate) struct Sunshine {
    seen: Option<Seen>,
    /// What is being done, in words, and why the last thing did not work.
    doing: String,
    wrong: String,
    form: Option<Form>,
    /// The name and the password for its own page are shown.
    told: bool,
}

#[derive(Clone)]
struct Seen {
    state: State,
    /// Its owner's name and password, where they are known here and still right.
    owner: Option<Owner>,
    waiting: Vec<Waiting>,
    devices: Vec<String>,
}

#[derive(Clone, PartialEq)]
enum Form {
    /// The account someone made on its own page.
    SignIn,
    /// The digits this device shows.
    Digits(Waiting),
}

impl Form {
    fn says(&self) -> Asked {
        match self {
            Form::SignIn => (
                l("Sign in to Sunshine"),
                l("With the name and password you chose on its own page. They are kept on this computer."),
                l("Sign in"),
                vec![(l("Your name in Sunshine"), false), (l("Your password in Sunshine"), true)],
            ),
            Form::Digits(device) => (
                l(format!("Let {} in", called(device))),
                l("Type the four digits that Moonlight shows there. That device can then play this computer's games."),
                l("Let it in"),
                vec![(l("Four digits"), false)],
            ),
        }
    }
}

/// What a device that asks calls itself.
fn called(device: &Waiting) -> String {
    match device.name.trim() {
        "" => device.address.clone(),
        name => name.to_string(),
    }
}

fn rows_of(seen: &Seen, can_turn: bool, page: Option<&Owner>) -> Vec<ServerRow> {
    let mut rows = Vec::new();
    let always = l("It runs whenever this computer is on, so that your other devices find it.");
    match (seen.state, &seen.owner) {
        (State::Off, _) => {
            rows.push(ServerRow { button: l("Start it"), ..row("set-up", l("Start Sunshine"), always) });
            return rows;
        }
        (State::NoOwner, _) => {
            let note = l("So that your devices can be let in, and nobody else at home can take it over.");
            rows.push(ServerRow { button: l("Set it up"), ..row("set-up", l("Finish setting it up"), note) });
        }
        (State::Ready, None) => {
            let note = l("Someone made its account already. With it, your devices can be let in from here.");
            let asks = row("sign-in", l("Sign in to Sunshine"), note);
            rows.push(ServerRow { button: l("Sign in"), asks: true, ..asks });
        }
        (State::Ready, Some(_)) => {
            for device in &seen.waiting {
                let name = l(format!("{} wants to play here", called(device)));
                let note = l("It shows four digits. Type them here to let it in.");
                let asks = row(&format!("let:{}", device.id), name, note);
                rows.push(ServerRow { button: l("Let it in"), asks: true, ..asks });
            }
            if seen.waiting.is_empty() {
                let note = l("Open Moonlight on it and choose this computer. It shows four digits then, and this page asks for them.");
                rows.push(ServerRow { button: l("Look again"), ..row("look", l("Add a device"), note) });
            }
        }
    }
    if can_turn {
        rows.push(ServerRow { switch: true, on: true, ..row("turn", l("Runs by itself"), always) });
    }
    let note = match page {
        Some(owner) => l(format!("Sign in there as {} with the password {}", owner.name, owner.password)),
        None => l("For its other settings. Your browser warns about the page, because Sunshine vouches for it itself."),
    };
    rows.push(ServerRow { button: l("Open"), ..row("page", l("Sunshine's own page"), note) });
    rows
}

impl App {
    fn sun<T>(&self, with: impl FnOnce(&mut Sunshine) -> T) -> T {
        with(&mut self.sunshine_seen.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Is the open page Sunshine's, and is it on this computer?
    pub(crate) fn on_sunshine(&self, ui: &AppWindow) -> bool {
        let id = ui.global::<Store>().get_app().id;
        let is_it = AppId::parse(&id).is_some_and(|id| is_sunshine(&id));
        // (On its way off, it has nothing to press any more: that would set up again what was
        // just taken away.)
        is_it && self.sunshine.is_some() && self.state().installed(&id).is_some() && !self.is_leaving(&id)
    }

    /// Something is being done to it.
    pub(crate) fn sunshine_busy(&self) -> bool {
        self.sun(|sun| !sun.doing.is_empty())
    }

    /// Its page was left: the password is not to stand there for whoever comes next.
    pub(crate) fn forget_told(&self) {
        self.sun(|sun| (sun.told, sun.form) = (false, None));
    }

    pub(crate) fn show_sunshine(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let can_turn = self.sunshine.as_ref().is_some_and(|host| host.can_turn());
        let (page, asked, rows) = self.sun(|sun| {
            let (status, tone) = match &sun.seen {
                _ if !sun.wrong.is_empty() => (sun.wrong.as_str().into(), 3),
                _ if !sun.doing.is_empty() => (sun.doing.as_str().into(), 2),
                None => (SharedString::new(), 0),
                Some(seen) => match (seen.state, seen.devices.as_slice()) {
                    (State::Off, _) => (l("Stopped"), 0),
                    (State::NoOwner, _) => (l("Not set up yet."), 0),
                    (State::Ready, []) => (l("Running"), 1),
                    (State::Ready, devices) => (l(format!("Running. Let in so far: {}", devices.join(", "))), 1),
                },
            };
            let told = sun.seen.as_ref().and_then(|seen| seen.owner.as_ref()).filter(|_| sun.told);
            let mut rows = sun.seen.as_ref().map(|seen| rows_of(seen, can_turn, told)).unwrap_or_default();
            if !sun.doing.is_empty() {
                rows.iter_mut().for_each(|row| row.enabled = false);
            }
            let page = ServerPage {
                shown: true,
                here: true,
                status,
                tone,
                busy: !sun.doing.is_empty(),
                ..ServerPage::default()
            };
            (page, sun.form.as_ref().map(Form::says), rows)
        });
        store.set_server(put_form(&store, asked, page));
        // (Only what differs: it is looked at every few seconds, and a list made anew would
        // take the keyboard's focus with it each time.)
        if let Some(made) = crate::models::put(store.get_server_rows(), rows) {
            store.set_server_rows(made);
        }
    }

    /// Look at how it is doing, and who is waiting.
    pub(crate) fn look_at_sunshine(self: &Arc<Self>) {
        let Some(host) = self.sunshine.clone() else { return };
        self.job(
            move |app| {
                let state = host.state();
                let mut seen = Seen { state, owner: None, waiting: Vec::new(), devices: Vec::new() };
                if state == State::Ready {
                    let kept = app.keeper.look(SUNSHINE_KEY).flatten().and_then(|kept| Owner::from_kept(&kept));
                    seen.owner = kept.filter(|owner| host.is_owner(owner).unwrap_or(false));
                }
                if let Some(owner) = &seen.owner {
                    seen.waiting = host.waiting(owner).unwrap_or_default();
                    seen.devices = host.devices(owner).unwrap_or_default();
                }
                seen
            },
            |app, ui, seen| {
                app.sun(|sun| {
                    // (A device that gave up meanwhile has no digits any more.)
                    if matches!(&sun.form, Some(Form::Digits(device)) if !seen.waiting.contains(device)) {
                        sun.form = None;
                    }
                    sun.seen = Some(seen);
                });
                let store = ui.global::<Store>();
                if !store.get_details_open() || !app.on_sunshine(ui) {
                    return;
                }
                app.show_sunshine(ui);
                // A device may ask at any time: looked at again while the page is open.
                if !app.inline && !app.sunshine_watched.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let app = app.clone();
                    slint::Timer::single_shot(std::time::Duration::from_secs(3), move || {
                        app.sunshine_watched.store(false, std::sync::atomic::Ordering::SeqCst);
                        app.look_at_sunshine();
                    });
                }
            },
        );
    }

    fn change_sunshine(
        self: &Arc<Self>,
        ui: &AppWindow,
        doing: &str,
        work: impl FnOnce(&App, &dyn Host) -> Result<()> + Send + 'static,
    ) {
        let Some(host) = self.sunshine.clone() else { return };
        let busy = self.sun(|sun| {
            if !sun.doing.is_empty() {
                return true;
            }
            (sun.doing, sun.wrong) = (l(doing).into(), String::new());
            false
        });
        if busy {
            return;
        }
        self.show_sunshine(ui);
        self.keep_awake(ui);
        self.job(
            move |app| work(app, host.as_ref()),
            |app, ui, done| {
                app.sun(|sun| {
                    sun.doing.clear();
                    match done {
                        Ok(()) => sun.form = None,
                        Err(e) => sun.wrong = crate::home_server::in_words(&e, "Sunshine"),
                    }
                });
                if app.on_sunshine(ui) {
                    app.show_sunshine(ui);
                }
                app.look_at_sunshine();
                app.when_idle(ui);
            },
        );
    }

    /// Put the rest of it in place and make its account, as soon as it is installed. What
    /// goes wrong is said on its page, where it can be tried again: the app itself is there.
    pub(crate) fn set_up_sunshine(&self) {
        if let Some(host) = self.sunshine.clone() {
            let done = self.bring_up(host.as_ref());
            self.sun(|sun| {
                sun.wrong = done.err().map(|e| crate::home_server::in_words(&e, "Sunshine")).unwrap_or_default();
            });
        }
    }

    fn bring_up(&self, host: &dyn Host) -> Result<()> {
        // (The keyring is opened first, with the person's password where it is locked.)
        let _ = self.keeper.look(SUNSHINE_KEY);
        if host.set_up()? != State::NoOwner {
            return Ok(());
        }
        let owned = Owner::made_up().and_then(|owner| {
            // (Kept first: an account nobody knows the password of shuts the person out.)
            self.keeper.put(SUNSHINE_KEY, &owner.kept())?;
            host.make_owner(&owner)
        });
        // (Not left running without one: whoever at home opened its page could make it theirs.)
        if owned.is_err() {
            let _ = host.turn(false);
        }
        owned
    }

    /// Before it is taken off the computer.
    pub(crate) fn leave_sunshine(
        self: &Arc<Self>,
        ui: &AppWindow,
        then: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        let host = self.sunshine.clone();
        let name = "Sunshine";
        self.sun(|sun| (sun.doing, sun.form) = (l(format!("Uninstalling {name}…")).into(), None));
        self.show_server(ui);
        self.job(
            // (What does not stop is removed all the same.)
            move |_| host.map(|host| host.leave()),
            move |app, ui, _| {
                app.sun(|sun| *sun = Sunshine::default());
                then(app, ui);
                app.show_server(ui);
                app.when_idle(ui);
            },
        );
    }

    /// One of its rows was pressed.
    pub(crate) fn press_sunshine(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        // Where the PIN guards installing and removing apps, it guards what lets others in to
        // this computer too.
        let page = ui.global::<Store>().get_app().id;
        if !["stop", "away", "look"].contains(&key) && self.needs_pin_to_install(&format!("{page}:{key}")) {
            let why = "Installing and removing apps on this device needs the PIN.";
            return self.ask(ui, 2, "Enter the PIN", why, Guarded::ServerPress(page.into(), key.into()));
        }
        let seen = self.sun(|sun| sun.seen.clone());
        match key {
            "stop" | "away" => {
                self.sun(|sun| sun.form = None);
                self.show_sunshine(ui);
            }
            "look" => {
                self.sun(|sun| sun.wrong.clear());
                self.look_at_sunshine();
            }
            "set-up" => {
                let doing = "Setting it up. Your system may ask for your password…";
                self.change_sunshine(ui, doing, |app, host| app.bring_up(host));
            }
            "turn" => self.change_sunshine(ui, "Stopping…", |_, host| host.turn(false)),
            "sign-in" => self.ask_sunshine(ui, Form::SignIn),
            "page" => {
                self.sun(|sun| sun.told = true);
                self.show_sunshine(ui);
                if let Some(host) = &self.sunshine {
                    self.open_address(ui, &host.page());
                }
            }
            key => {
                let id = key.strip_prefix("let:");
                let device = seen.and_then(|seen| seen.waiting.into_iter().find(|one| Some(one.id.as_str()) == id));
                if let Some(device) = device {
                    self.ask_sunshine(ui, Form::Digits(device));
                }
            }
        }
    }

    fn ask_sunshine(&self, ui: &AppWindow, form: Form) {
        self.sun(|sun| {
            sun.wrong.clear();
            sun.form = if sun.form.as_ref() == Some(&form) { None } else { Some(form) };
        });
        self.show_sunshine(ui);
    }

    /// Its form is filled in.
    pub(crate) fn answer_sunshine(self: &Arc<Self>, ui: &AppWindow) {
        let (Some(form), seen) = self.sun(|sun| (sun.form.clone(), sun.seen.clone())) else { return };
        let given: Vec<String> = ui.global::<Store>().get_server_fields().iter().map(|one| one.value.into()).collect();
        match (form, given.as_slice()) {
            (Form::SignIn, [name, password]) => {
                let owner = Owner { name: name.trim().into(), password: password.clone() };
                self.change_sunshine(ui, "Signing in…", move |app, host| {
                    if !host.is_owner(&owner)? {
                        let told = Told::new("That name or password isn't right.");
                        let told = told.detail("They are the ones you chose for Sunshine.");
                        return Err(Error::from(told.action(Action::Password)));
                    }
                    app.keeper.put(SUNSHINE_KEY, &owner.kept())
                });
            }
            (Form::Digits(device), [digits]) => {
                let Some(owner) = seen.and_then(|seen| seen.owner) else { return };
                let digits = digits.clone();
                self.change_sunshine(ui, "Letting it in…", move |_, host| host.let_in(&owner, &device, &digits));
            }
            _ => {}
        }
    }
}
