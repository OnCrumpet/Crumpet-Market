//! Sunshine's page, once it is installed on this computer: the same list of rows and the
//! same form as an app for a home server has (see `home_server`), so that every layout has
//! them.
//!
//! Sunshine sends this computer's games to Moonlight on the person's other devices. Its own
//! way is a page in a browser, where the person makes an account and types the digits
//! that Moonlight shows. Here it is set up while it is installed, its account is made up and
//! kept in the keyring, and a device that asks to be let in shows as a row to press.
//!
//! Moonshine, which does the same on Linux in another way, has the same page. It has no
//! account, and devices can ask to be let in only from the press on "Add a device" on.

use crate::gate::Guarded;
use crate::home_server::{put_form, row, Asked};
use crate::text::l;
use crate::{App, AppWindow, ServerPage, ServerRow, Store};
use crumpet_fetch::model::AppId;
use crumpet_fetch::servers::{is_moonshine, is_sunshine};
use crumpet_fetch::told::{Action, Told};
use crumpet_fetch::{Error, Result};
use crumpet_fetch_accounts::secrets::SUNSHINE_KEY;
use crumpet_fetch_install::servers::sunshine::{Device, Host, Owner, State, Waiting, OPEN_FOR};
use slint::{ComponentHandle, Model, SharedString};
use std::sync::{Arc, PoisonError};
use std::time::Instant;

/// Which of the two it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sender {
    Sunshine,
    Moonshine,
}

impl Sender {
    pub(crate) fn of(id: &AppId) -> Option<Sender> {
        match () {
            _ if is_sunshine(id) => Some(Sender::Sunshine),
            _ if is_moonshine(id) => Some(Sender::Moonshine),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Sender::Sunshine => "Sunshine",
            Sender::Moonshine => "Moonshine",
        }
    }
}

const BOTH: [Sender; 2] = [Sender::Sunshine, Sender::Moonshine];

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
    /// The device whose "Remove" was pressed once: the second press does it.
    sure: Option<String>,
    /// New devices may ask until then, where that is not always so.
    open: Option<Instant>,
    /// They could, at some time since Market was opened.
    was_open: bool,
    /// Why they still can, though they should not.
    stuck: String,
}

#[derive(Clone)]
struct Seen {
    state: State,
    /// Its owner's name and password, where they are known here and still right.
    owner: Option<Owner>,
    waiting: Vec<Waiting>,
    devices: Vec<Device>,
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
                l("Type the four digits that Moonlight shows there. That device can then open this computer's apps and games, and through them its files."),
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

fn named(device: &Device) -> String {
    match device.name.trim() {
        "" => l("A device without a name").into(),
        name => name.to_string(),
    }
}

/// `open`: may new devices ask now? Nothing where they always may.
fn rows_of(
    sender: Sender,
    seen: &Seen,
    can_turn: bool,
    page: Option<&Owner>,
    open: Option<bool>,
    sure: Option<&str>,
) -> Vec<ServerRow> {
    let (name, mut rows) = (sender.name(), Vec::new());
    let always = l("It runs whenever this computer is on, so that your other devices find it.");
    match (seen.state, &seen.owner) {
        (State::Off, _) => {
            rows.push(ServerRow { button: l("Start it"), ..row("set-up", l(format!("Start {name}")), always) });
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
                // (A device may call itself what it likes.)
                let note =
                    l(format!("It shows four digits. Type them here to let it in. Its address is {}.", device.address));
                let asks = row(&format!("let:{}", device.id), name, note);
                rows.push(ServerRow { button: l("Let it in"), asks: true, ..asks });
            }
            if open == Some(false) {
                let note = l("For three minutes, devices on your network can then ask to be let in. Do it at home, and not on a network you share with strangers: one of theirs could get in too.");
                rows.push(ServerRow { button: l("Add a device"), ..row("open", l("Add a device"), note) });
            } else if seen.waiting.is_empty() {
                let note = l("Open Moonlight on it and choose this computer. It shows four digits then, and this page asks for them.");
                rows.push(ServerRow { button: l("Look again"), ..row("look", l("Add a device"), note) });
            }
            for device in &seen.devices {
                let (button, note) = if sure == Some(device.id.as_str()) {
                    (l("Remove it"), l("It can't open this computer's apps any more then, until you let it in again."))
                } else if device.stranger {
                    (
                        l("Remove"),
                        l("It may not be one that you let in from this page. Remove it if you don't know it."),
                    )
                } else {
                    (l("Remove"), l("It can open this computer's apps."))
                };
                let this = row(&format!("out:{}", device.id), named(device).into(), note);
                rows.push(ServerRow { button, ..this });
            }
        }
    }
    if can_turn {
        rows.push(ServerRow { switch: true, on: true, ..row("turn", l("Runs by itself"), always) });
    }
    let note = match page {
        _ if sender == Sender::Moonshine => l("For its other settings."),
        Some(owner) => l(format!("Sign in there as {} with the password {}", owner.name, owner.password)),
        None => l("For its other settings. Your browser warns about the page, because Sunshine vouches for it itself."),
    };
    rows.push(ServerRow { button: l("Open"), ..row("page", l(format!("{name}'s own page")), note) });
    rows
}

impl App {
    fn sun<T>(&self, sender: Sender, with: impl FnOnce(&mut Sunshine) -> T) -> T {
        with(&mut self.senders_seen[sender as usize].lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn host(&self, sender: Sender) -> Option<Arc<dyn Host>> {
        match sender {
            Sender::Sunshine => self.sunshine.clone(),
            Sender::Moonshine => self.moonshine.clone(),
        }
    }

    /// Is the open page Sunshine's or Moonshine's, and is it on this computer?
    pub(crate) fn on_sender(&self, ui: &AppWindow) -> Option<Sender> {
        let id = ui.global::<Store>().get_app().id;
        let sender = Sender::of(&AppId::parse(&id)?)?;
        // (On its way off, it has nothing to press any more: that would set up again what was
        // just taken away.)
        let here = self.host(sender).is_some() && self.state().installed(&id).is_some() && !self.is_leaving(&id);
        here.then_some(sender)
    }

    /// Something is being done to one of them.
    pub(crate) fn senders_busy(&self) -> bool {
        BOTH.into_iter().any(|sender| self.sun(sender, |sun| !sun.doing.is_empty()))
    }

    /// Its page was left: the password is not to stand there for whoever comes next, and no
    /// device can ask any more.
    pub(crate) fn forget_told(self: &Arc<Self>) {
        for sender in BOTH {
            let open = self.sun(sender, |sun| {
                (sun.told, sun.form, sun.sure) = (false, None, None);
                sun.open.take().is_some()
            });
            if let Some(host) = self.host(sender).filter(|_| open) {
                self.job(move |app| app.agree(sender, host.as_ref(), false), |_, _, _| {});
            }
        }
    }

    /// Market was cut off while devices could ask: they no longer can.
    pub(crate) fn close_senders(self: &Arc<Self>) {
        let here = self.state().library.iter().any(|app| AppId::parse(&app.id).is_some_and(|id| is_moonshine(&id)));
        if let Some(host) = self.moonshine.clone().filter(|_| here) {
            self.job(move |app| app.agree(Sender::Moonshine, host.as_ref(), false), |_, _, _| {});
        }
    }

    /// Market ends: so does what it opened.
    pub(crate) fn end_senders(&self) {
        for sender in BOTH {
            let was = self.sun(sender, |sun| (sun.open.take(), sun.was_open).1);
            if let Some(host) = self.host(sender).filter(|_| was) {
                let _ = self.agree(sender, host.as_ref(), false);
            }
        }
    }

    /// Devices can ask now if its page says so, and else none can, whoever opened it. One
    /// after the other, so that an opening that is slow does not come after the closing.
    /// (`anew`: its time begins now, also where it was open already.)
    fn agree(&self, sender: Sender, host: &dyn Host, anew: bool) -> Result<()> {
        if host.has_owner() {
            return Ok(());
        }
        let _one = self.letting_in.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = self.sun(sender, |sun| {
            sun.open.take_if(|until| Instant::now() > *until);
            sun.open.is_some()
        });
        if (anew && wanted) || host.is_open()? != wanted {
            host.open(wanted)?;
        }
        Ok(())
    }

    pub(crate) fn show_sunshine(&self, ui: &AppWindow, sender: Sender) {
        let store = ui.global::<Store>();
        let host = self.host(sender);
        let can_turn = host.as_ref().is_some_and(|host| host.can_turn());
        let always_open = host.as_ref().is_none_or(|host| host.has_owner());
        let (page, asked, rows) = self.sun(sender, |sun| {
            let (status, tone) = match &sun.seen {
                _ if !sun.wrong.is_empty() => (sun.wrong.as_str().into(), 3),
                _ if !sun.stuck.is_empty() => (sun.stuck.as_str().into(), 3),
                _ if !sun.doing.is_empty() => (sun.doing.as_str().into(), 2),
                None => (SharedString::new(), 0),
                Some(seen) => match (seen.state, seen.devices.as_slice()) {
                    (State::Off, _) => (l("Stopped"), 0),
                    (State::NoOwner, _) => (l("Not set up yet."), 0),
                    (State::Ready, []) => (l("Running"), 1),
                    (State::Ready, devices) => {
                        let names: Vec<String> = devices.iter().map(named).collect();
                        (l(format!("Running. Let in so far: {}", names.join(", "))), 1)
                    }
                },
            };
            let open = (!always_open).then_some(sun.open.is_some());
            let told = sun.seen.as_ref().and_then(|seen| seen.owner.as_ref()).filter(|_| sun.told);
            let mut rows = sun
                .seen
                .as_ref()
                .map(|seen| rows_of(sender, seen, can_turn, told, open, sun.sure.as_deref()))
                .unwrap_or_default();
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
    pub(crate) fn look_at_sunshine(self: &Arc<Self>, sender: Sender) {
        let Some(host) = self.host(sender) else { return };
        let before = self.sun(sender, |sun| sun.seen.clone());
        self.job(
            move |app| {
                let state = host.state();
                let stuck = match state {
                    State::Ready => app.agree(sender, host.as_ref(), false).err(),
                    _ => None,
                };
                let stuck = stuck.map(|e| crate::home_server::in_words(&e, sender.name())).unwrap_or_default();
                let mut seen = Seen { state, owner: None, waiting: Vec::new(), devices: Vec::new() };
                if state == State::Ready && !host.has_owner() {
                    seen.owner = Some(Owner { name: String::new(), password: String::new() });
                } else if state == State::Ready {
                    let kept = app.keeper.look(SUNSHINE_KEY).flatten().and_then(|kept| Owner::from_kept(&kept));
                    seen.owner = kept.filter(|owner| host.is_owner(owner).unwrap_or(false));
                }
                if let Some(owner) = &seen.owner {
                    seen.waiting = host.waiting(owner).unwrap_or_default();
                    // (No answer is not "nobody".)
                    let before = || before.map(|before| before.devices).unwrap_or_default();
                    seen.devices = host.devices(owner).unwrap_or_else(|_| before());
                }
                (seen, stuck)
            },
            move |app, ui, (seen, stuck)| {
                app.sun(sender, |sun| {
                    // (A device that gave up meanwhile has no digits any more.)
                    if matches!(&sun.form, Some(Form::Digits(device)) if !seen.waiting.contains(device)) {
                        sun.form = None;
                    }
                    (sun.seen, sun.stuck) = (Some(seen), stuck);
                });
                let store = ui.global::<Store>();
                if !store.get_details_open() || app.on_sender(ui) != Some(sender) {
                    return;
                }
                app.show_sunshine(ui, sender);
                // A device may ask at any time: looked at again while the page is open.
                if !app.inline && !app.sunshine_watched.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let app = app.clone();
                    slint::Timer::single_shot(std::time::Duration::from_secs(3), move || {
                        app.sunshine_watched.store(false, std::sync::atomic::Ordering::SeqCst);
                        app.look_at_sunshine(sender);
                    });
                }
            },
        );
    }

    fn change_sunshine(
        self: &Arc<Self>,
        ui: &AppWindow,
        sender: Sender,
        doing: &str,
        work: impl FnOnce(&App, &dyn Host) -> Result<()> + Send + 'static,
    ) {
        let Some(host) = self.host(sender) else { return };
        let busy = self.sun(sender, |sun| {
            if !sun.doing.is_empty() {
                return true;
            }
            (sun.doing, sun.wrong) = (l(doing).into(), String::new());
            false
        });
        if busy {
            return;
        }
        self.show_sunshine(ui, sender);
        self.keep_awake(ui);
        self.job(
            move |app| work(app, host.as_ref()),
            move |app, ui, done| {
                app.sun(sender, |sun| {
                    sun.doing.clear();
                    match done {
                        Ok(()) => sun.form = None,
                        Err(e) => sun.wrong = crate::home_server::in_words(&e, sender.name()),
                    }
                });
                if app.on_sender(ui) == Some(sender) {
                    app.show_sunshine(ui, sender);
                }
                app.look_at_sunshine(sender);
                app.when_idle(ui);
            },
        );
    }

    /// Put the rest of it in place and make its account, as soon as it is installed. What
    /// goes wrong is said on its page, where it can be tried again: the app itself is there.
    pub(crate) fn set_up_sunshine(&self, sender: Sender) {
        if let Some(host) = self.host(sender) {
            let done = self.bring_up(host.as_ref());
            self.sun(sender, |sun| {
                sun.wrong = done.err().map(|e| crate::home_server::in_words(&e, sender.name())).unwrap_or_default();
            });
        }
    }

    fn bring_up(&self, host: &dyn Host) -> Result<()> {
        if !host.has_owner() {
            return host.set_up().map(drop);
        }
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
        sender: Sender,
        then: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        let (host, name) = (self.host(sender), sender.name());
        self.sun(sender, |sun| {
            (sun.doing, sun.form, sun.open) = (l(format!("Uninstalling {name}…")).into(), None, None)
        });
        self.show_server(ui);
        self.job(
            move |_| host.map_or(Ok(()), |host| host.leave()),
            move |app, ui, left| {
                // (Moonshine's package leaves it running: it would go on letting devices in
                // while the Library says that it is gone. What is left of Sunshine does not.)
                if let (Sender::Moonshine, Err(e)) = (sender, &left) {
                    let wrong = crate::home_server::in_words(e, sender.name());
                    app.sun(sender, |sun| (sun.doing, sun.wrong) = (String::new(), wrong.clone()));
                    app.toast(ui, &wrong, true);
                    app.show_server(ui);
                    return app.when_idle(ui);
                }
                app.sun(sender, |sun| *sun = Sunshine::default());
                then(app, ui);
                app.show_server(ui);
                app.when_idle(ui);
            },
        );
    }

    /// One of its rows was pressed.
    pub(crate) fn press_sunshine(self: &Arc<Self>, ui: &AppWindow, sender: Sender, key: &str) {
        // Where the PIN guards installing and removing apps, it guards what lets others in to
        // this computer too.
        let page = ui.global::<Store>().get_app().id;
        if !["stop", "away", "look"].contains(&key) && self.needs_pin_to_install(&format!("{page}:{key}")) {
            let why = "Installing and removing apps on this device needs the PIN.";
            return self.ask(ui, 2, "Enter the PIN", why, Guarded::ServerPress(page.into(), key.into()));
        }
        let seen = self.sun(sender, |sun| sun.seen.clone());
        match key {
            "stop" | "away" => {
                self.sun(sender, |sun| sun.form = None);
                self.show_sunshine(ui, sender);
            }
            "look" => {
                self.sun(sender, |sun| sun.wrong.clear());
                self.look_at_sunshine(sender);
            }
            "set-up" => {
                self.sun(sender, |sun| sun.open = None);
                let doing = "Setting it up. Your system may ask for your password…";
                self.change_sunshine(ui, sender, doing, |app, host| app.bring_up(host));
            }
            "turn" => {
                self.sun(sender, |sun| sun.open = None);
                self.change_sunshine(ui, sender, "Stopping…", |_, host| host.turn(false));
            }
            "sign-in" => self.ask_sunshine(ui, sender, Form::SignIn),
            "page" => {
                self.sun(sender, |sun| sun.told = true);
                self.show_sunshine(ui, sender);
                if let Some(host) = self.host(sender) {
                    self.open_address(ui, &host.page());
                }
            }
            "open" => {
                self.sun(sender, |sun| (sun.open, sun.was_open) = (Some(Instant::now() + OPEN_FOR), true));
                self.change_sunshine(ui, sender, "Listening for your device…", move |app, host| {
                    app.agree(sender, host, true).inspect_err(|_| app.sun(sender, |sun| sun.open = None))
                });
            }
            key if key.starts_with("out:") => {
                let Some(Seen { owner, devices, .. }) = seen else { return };
                let device = devices.into_iter().find(|one| key[4..] == one.id);
                let Some((device, owner)) = device.zip(owner) else { return };
                if self.sun(sender, |sun| sun.sure.replace(device.id.clone())).as_ref() != Some(&device.id) {
                    return self.show_sunshine(ui, sender);
                }
                self.sun(sender, |sun| sun.sure = None);
                self.change_sunshine(ui, sender, "Removing it…", move |_, host| host.shut_out(&owner, &device));
            }
            key => {
                let id = key.strip_prefix("let:");
                let device = seen.and_then(|seen| seen.waiting.into_iter().find(|one| Some(one.id.as_str()) == id));
                if let Some(device) = device {
                    self.ask_sunshine(ui, sender, Form::Digits(device));
                }
            }
        }
    }

    fn ask_sunshine(&self, ui: &AppWindow, sender: Sender, form: Form) {
        self.sun(sender, |sun| {
            sun.wrong.clear();
            sun.form = if sun.form.as_ref() == Some(&form) { None } else { Some(form) };
        });
        self.show_sunshine(ui, sender);
    }

    /// Its form is filled in.
    pub(crate) fn answer_sunshine(self: &Arc<Self>, ui: &AppWindow, sender: Sender) {
        let (Some(form), seen) = self.sun(sender, |sun| (sun.form.clone(), sun.seen.clone())) else { return };
        let given: Vec<String> = ui.global::<Store>().get_server_fields().iter().map(|one| one.value.into()).collect();
        match (form, given.as_slice()) {
            (Form::SignIn, [name, password]) => {
                let owner = Owner { name: name.trim().into(), password: password.clone() };
                self.change_sunshine(ui, sender, "Signing in…", move |app, host| {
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
                self.change_sunshine(ui, sender, "Letting it in…", move |app, host| {
                    let _one = app.letting_in.lock().unwrap_or_else(PoisonError::into_inner);
                    let done = host.let_in(&owner, &device, &digits);
                    // (One that is open for a while only has closed itself.)
                    if done.is_ok() || host.is_open().is_ok_and(|open| !open) {
                        app.sun(sender, |sun| sun.open = None);
                    }
                    done
                });
            }
            _ => {}
        }
    }
}
