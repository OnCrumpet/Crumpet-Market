//! The person's itch.io account: signing in to it, keeping up to date what it owns, and
//! lending the sign-in to an install.
//!
//! itch.io has a sign-in made for apps such as this one: its own page in the person's own
//! browser, which sends the browser back to this device with a one-time code. A TV shows a
//! code to scan and an address to type besides, whose page (this TV's own) leads to itch.io
//! and takes the code from there. The key to the account stays where sign-ins are kept; here
//! are only the account's name and what it owns.
//!
//! [Written from itch.io's documentation, and tried with a stand-in for it: no real account
//! has been signed in to.]

use crate::i18n::trn;
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::account::{ItchAccount, ItchFiles};
use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::itch_account::{self, Came, InBrowser, OnPhone, PhoneWords};
use crumpet_fetch_accounts::secrets::ITCH;
use crumpet_fetch_install::install;
use slint::ComponentHandle;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long what is owned is taken as known before itch.io is asked again.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The keys itch.io is still to be asked to forget, since it could not be told of a sign-out:
/// each on a line, after when that was (in seconds since 1970). It is kept with the sign-ins,
/// for each is as good as one until itch.io has forgotten it.
const TO_FORGET: &str = "itch-to-forget"; // (not shown)
/// The file in the settings folder that says there are any: without it the keyring is not
/// asked for them at each start.
const SOME_TO_FORGET: &str = "itch-sign-out"; // (not shown)
/// How long itch.io is asked again at each start. A key is not kept for longer than that by an
/// app that has no use for it. (As Crumpet Fetch does with Amazon's.)
const LONGEST: u64 = 7 * 24 * 60 * 60;

/// What came of asking itch.io to forget keys: the worst of it, where there were several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Told {
    Done,
    /// It could not be reached. It is asked again at the next start.
    Later,
    /// It did not take what it was asked, or could not be reached for a week, or there is
    /// nothing to ask it with. Only the person can take the key back.
    Never,
}

/// What an answer to that says.
fn told(answer: crumpet_fetch::Result<()>, made_up: bool) -> Told {
    match answer {
        Ok(()) => Told::Done,
        // (The demo has no itch.io that could be told.)
        Err(_) if made_up => Told::Done,
        // (Not 408 or 429, which are about the moment and not about the key.)
        Err(Error::Status { code: 400 | 401 | 403 | 404, .. }) => Told::Never,
        Err(_) => Told::Later,
    }
}

/// What is kept of the account while the app runs.
#[derive(Default)]
pub(crate) struct Itch {
    /// What itch.io calls this app, or `None` where nobody can sign in, and nothing offers it.
    pub(crate) client: Option<String>,
    /// Who is signed in, and what they own; and how a game's files are asked for as them.
    account: std::sync::RwLock<Option<ItchAccount>>,
    files: std::sync::RwLock<Option<Arc<dyn ItchFiles>>>,
    /// The key those are asked for with, for when the keyring does not answer.
    key: Mutex<Option<String>>,
    /// Held while itch.io is told to forget keys: one at a time writes down which are left.
    telling: Mutex<()>,
    asked: Mutex<Option<Instant>>,
    /// Which sign-in this is: what an earlier one comes to is not taken for this one's.
    generation: std::sync::atomic::AtomicU64,
    /// The sign-in in this device's own browser that is waited for.
    in_browser: Mutex<Option<InBrowser>>,
}

impl Itch {
    pub(crate) fn named(client: Option<String>) -> Itch {
        Itch { client, ..Default::default() }
    }
}

/// A line of those kept to be forgotten: since when, and the key.
fn a_key_to_forget(line: &str) -> Option<(u64, String)> {
    let (since, key) = line.split_once(' ')?;
    Some((since.parse().ok()?, key.to_string())).filter(|(_, key)| !key.is_empty())
}

fn no_answer() -> Error {
    Error::Unsupported("The system's keyring did not answer.".into())
}

/// Where the one-time code came from: the sign-in it is good for.
enum From {
    Browser(InBrowser),
    Phone(OnPhone),
}

impl App {
    fn itch_goes_on(&self, generation: u64) -> bool {
        self.itch.generation.load(Ordering::SeqCst) == generation
    }

    pub(crate) fn itch_account(&self) -> Option<ItchAccount> {
        self.itch.account.read().unwrap().clone()
    }

    /// Sign in to itch.io on its own page, in this device's browser. On a TV, where the
    /// codes for another device fill the screen, those stay good meanwhile.
    pub fn itch_signin(self: &Arc<Self>, ui: &AppWindow) {
        let Some(client) = self.itch.client.clone() else { return };
        let store = ui.global::<Store>();
        let on_tv = store.get_shell() == Shell::Tv;
        if on_tv && store.get_itch_state() != 3 {
            return self.itch_signin_phone(ui);
        }
        let done = crate::i18n::tr("Signed in. You can close this page and go back to Crumpet Market.");
        let refused = crate::i18n::tr("Not signed in. You can close this page.");
        let waiting = match InBrowser::start(&client, &done, &refused) {
            Ok(waiting) => waiting,
            Err(e) => return self.toast(ui, &format!("Could not start signing in: {e}"), true),
        };
        let page = waiting.address();
        *self.itch.in_browser.lock().unwrap() = Some(waiting);
        if on_tv {
            return self.open_on_tv(ui, page);
        }
        store.set_itch_state(1);
        self.open_address(ui, &page);
        self.itch_wait(None);
    }

    /// The same on a TV: a code to scan, an address to type on any other device, and the
    /// button to sign in on the TV itself.
    pub fn itch_signin_phone(self: &Arc<Self>, ui: &AppWindow) {
        let Some(client) = self.itch.client.clone() else { return };
        *self.itch.in_browser.lock().unwrap() = None;
        self.phone_sheet(ui);
        let words = PhoneWords {
            what: crate::i18n::tr("Sign in to itch.io, copy the code it shows, and paste it here."),
            link: crate::i18n::tr("Open itch.io"),
            send: crate::i18n::tr("Send to the TV"),
            done: crate::i18n::tr("Sent. Look at your TV."),
            not_it: crate::i18n::tr("That is not the code. Copy the one itch.io shows, and paste it here."),
        };
        let phone = OnPhone::start(&client, words).ok();
        let store = ui.global::<Store>();
        store.set_itch_state(3);
        store.set_phone_unreachable(phone.is_none());
        if let Some(address) = phone.as_ref().map(OnPhone::address) {
            store.set_phone_page(address.trim_start_matches("http://").into()); // (not shown)
            store.set_phone_picture(crate::pictures::code_image(address));
            if let Some(scanned) = &self.scanned {
                scanned(address);
            }
        }
        self.itch_wait(phone);
    }

    /// Wait for the code, from this device's browser or the phone, and sign in with it.
    fn itch_wait(self: &Arc<Self>, phone: Option<OnPhone>) {
        let generation = self.itch.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.job(
            move |app| -> crumpet_fetch::Result<Option<(String, ItchAccount)>> {
                let going = || app.itch_goes_on(generation);
                let Some((from, code)) = app.itch_code(phone, &going)? else { return Ok(None) };
                // The codes have done their work; what follows takes a moment.
                app.on_ui(|ui| {
                    let store = ui.global::<Store>();
                    // (Unless Back was pressed just now.)
                    if store.get_itch_state() == 3 {
                        store.set_itch_state(1);
                    }
                });
                let catalog = app.catalog();
                // (The demo's itch.io has an account of its own, and no key to give.)
                if catalog.is_made_up() {
                    return Ok(Some((code, crumpet_fetch::demo::games::itch_account())));
                }
                let http = catalog.http();
                let key = match &from {
                    From::Browser(asked) => asked.key(http.as_ref(), &code),
                    From::Phone(asked) => asked.key(http.as_ref(), &code),
                }?;
                match itch_account::account(http.as_ref(), &key, &going) {
                    Ok(account) => Ok(Some((key, account))),
                    // Called off, or it went wrong: a key nobody has a use for is not left good.
                    Err(e) => {
                        app.tell_itch_to_forget(Some(key));
                        if matches!(e, Error::Cancelled) {
                            Ok(None)
                        } else {
                            Err(e)
                        }
                    }
                }
            },
            move |app, ui, result| {
                app.record_fetched(ui);
                if !app.itch_goes_on(generation) {
                    if let Ok(Some((key, _))) = result {
                        app.itch_key_unused(key);
                    }
                    return;
                }
                ui.global::<Store>().set_itch_state(0);
                match result {
                    Ok(Some((key, account))) => app.keep_itch_account(ui, key, account),
                    Err(e) => app.toast(ui, &format!("Could not sign in to itch.io: {e}"), true),
                    // Refused there: nothing changes.
                    Ok(None) => {}
                }
            },
        );
    }

    /// The one-time code, once there is one; `None` where the person said no or called it off.
    fn itch_code(
        &self,
        phone: Option<OnPhone>,
        going: &dyn Fn() -> bool,
    ) -> crumpet_fetch::Result<Option<(From, String)>> {
        let started = Instant::now();
        while going() {
            if let Some(code) = phone.as_ref().and_then(OnPhone::take) {
                return Ok(phone.map(|phone| (From::Phone(phone), code)));
            }
            let mut ran_out = phone.as_ref().is_none_or(OnPhone::ran_out);
            let mut browser = self.itch.in_browser.lock().unwrap();
            match browser.as_ref().and_then(InBrowser::take) {
                Some(Came::Code(code)) => return Ok(browser.take().map(|asked| (From::Browser(asked), code))),
                Some(Came::Refused) => return Ok(None),
                None => ran_out &= browser.as_ref().is_none_or(InBrowser::ran_out),
            }
            // (On a TV no phone can reach, its own browser may not have been chosen yet: the
            // screen stays until Back.)
            let nobody_asked = phone.is_none() && browser.is_none();
            drop(browser);
            // (Under test a stand-in plays the browser or the phone, and is given a moment.)
            let patience = Duration::from_secs(5);
            if (ran_out && !nobody_asked) || (self.inline && started.elapsed() > patience) {
                return Err(Error::Unsupported("The time for signing in is over. Try again.".into()));
            }
            std::thread::sleep(Duration::from_millis(if self.inline { 20 } else { 300 }));
        }
        Ok(None)
    }

    /// The key goes where sign-ins are kept and what is owned to the library: both, or neither.
    fn keep_itch_account(self: &Arc<Self>, ui: &AppWindow, key: String, account: ItchAccount) {
        let count = account.owned.len();
        let name = account.name.clone();
        if let Err(e) = self.keeper.put(ITCH, &key) {
            // (See `keep_epic_account`.)
            self.keeper.forget(ITCH);
            self.update_state(ui, |_| {});
            self.itch_key_unused(key);
            return self.toast(ui, &format!("Could not sign in to itch.io: {e}"), true);
        }
        self.take_itch_key(Some(key.clone()));
        // (Where it could not be saved, that is what is said.)
        if !self.take_itch_account(ui, Some(account)) {
            self.keeper.forget(ITCH);
            self.take_itch_key(None);
            self.take_itch_account(ui, None);
            self.itch_key_unused(key);
            return;
        }
        // By name: whoever reads along on the home network could have sent the code of an
        // account of their own.
        let who = crate::i18n::tr(&format!("Signed in to itch.io as {name}."));
        let games = trn("{n} game is in your library.", "{n} games are in your library.", count);
        self.toast(ui, &format!("{who} {games}"), false);
        self.itch_page_anew(ui);
    }

    /// Signed in to the demo's itch.io, for a picture of it (see `script`).
    pub(crate) fn itch_demo_account(self: &Arc<Self>, ui: &AppWindow) {
        if self.catalog().is_made_up() {
            self.keep_itch_account(ui, "demo".into(), crumpet_fetch::demo::games::itch_account());
            // (not shown)
        }
    }

    /// How a game's files are asked for with this key.
    fn itch_files(&self, key: String) -> Arc<dyn ItchFiles> {
        let catalog = self.catalog();
        match catalog.is_made_up() {
            true => crumpet_fetch::demo::games::itch_files(),
            false => Arc::new(itch_account::Files::new(catalog.http(), key)),
        }
    }

    /// The key that is used from now on, or that there is none.
    fn take_itch_key(&self, key: Option<String>) {
        *self.itch.files.write().unwrap() = key.clone().map(|key| self.itch_files(key));
        *self.itch.key.lock().unwrap() = key;
    }

    /// The key to the account, as `Keeper::look` gives it: `Some(None)` is that there is none,
    /// and `None` that the keyring did not answer and it is not known here either.
    fn itch_key(&self) -> Option<Option<String>> {
        self.keeper.look(ITCH).or_else(|| self.itch.key.lock().unwrap().clone().map(Some))
    }

    /// Have itch.io forget `key`, and those it could not be told of before. They are written
    /// down first, so that the app can be closed meanwhile. `None` where there was nothing to
    /// tell. Asks the keyring and the network: call it away from the interface.
    ///
    /// [Where the keyring is locked and there are some from before that it holds, `key` alone
    /// is seen to, and what is written down for it can take the place of those.]
    fn tell_itch_to_forget(&self, key: Option<String>) -> Option<Told> {
        let some = self.dirs.config.join(SOME_TO_FORGET);
        let _turn = self.itch.telling.lock().unwrap();
        let from_before = some.exists();
        let client = match (&self.itch.client, &key) {
            (Some(client), _) => client,
            (None, Some(_)) => return Some(Told::Never),
            (None, None) => return None,
        };
        let now = crumpet_fetch::library::now_unix();
        let kept = if from_before { self.keeper.look(TO_FORGET) } else { Some(None) };
        let mut left: Vec<(u64, String)> = match (kept, &key) {
            (Some(kept), _) => kept.iter().flat_map(|kept| kept.lines()).filter_map(a_key_to_forget).collect(),
            (None, Some(_)) => Vec::new(),
            // (Until it is open again: it is what holds them.)
            (None, None) => return Some(Told::Later),
        };
        left.extend(key.map(|key| (now, key)));
        if left.is_empty() {
            let _ = std::fs::remove_file(&some);
            // (Written down once, and gone.)
            return from_before.then_some(Told::Never);
        }
        let write_down = |left: &[(u64, String)]| {
            let text: Vec<String> = left.iter().map(|(since, key)| format!("{since} {key}")).collect(); // (not shown)
            let _ = some.parent().map(std::fs::create_dir_all);
            self.keeper.put(TO_FORGET, &text.join("\n")).is_ok() && std::fs::write(&some, "").is_ok()
        };
        let written = write_down(&left);
        let catalog = self.catalog();
        let (before, mut worst) = (left.len(), Told::Done);
        left.retain(|(since, key)| {
            let answer = itch_account::sign_out(catalog.http().as_ref(), client, key);
            if let Err(e) = &answer {
                eprintln!("crumpet-market: itch.io was not told of a sign-out: {e}");
                // (not shown)
            }
            // (One from what the clock calls the future would never be long ago.)
            let long_enough = !written || now.checked_sub(*since).is_none_or(|passed| passed >= LONGEST);
            let came_to = match told(answer, catalog.is_made_up()) {
                Told::Later if long_enough => Told::Never,
                other => other,
            };
            worst = worst.max(came_to);
            came_to == Told::Later
        });
        if left.is_empty() {
            self.keeper.forget(TO_FORGET);
            let _ = std::fs::remove_file(&some);
        } else if left.len() < before {
            write_down(&left);
        }
        Some(worst)
    }

    /// A key that was got and is not to be used: itch.io forgets it again.
    fn itch_key_unused(self: &Arc<Self>, key: String) {
        self.job(move |app| app.tell_itch_to_forget(Some(key)), |_, _, _| {});
    }

    /// At every start: what itch.io could not be told of is tried again. Nothing is said of it
    /// but that it came to nothing.
    pub fn settle_itch_sign_out(self: &Arc<Self>) {
        self.job(
            |app| app.tell_itch_to_forget(None),
            |app, ui, told| {
                if told == Some(Told::Never) {
                    app.say_itch_was_not_told(ui);
                }
            },
        );
    }

    /// (For as long as it takes to read: nothing else says it, and it is said once.)
    fn say_itch_was_not_told(&self, ui: &AppWindow) {
        let said = "itch.io could not be told that you signed out. To end the sign-in there too, remove Crumpet Market under API keys in your settings on itch.io.";
        self.toast_for(ui, said, true, 15);
    }

    /// Stop waiting for a sign-in.
    pub fn itch_cancel(&self, ui: &AppWindow) {
        self.itch.generation.fetch_add(1, Ordering::SeqCst);
        *self.itch.in_browser.lock().unwrap() = None;
        ui.global::<Store>().set_itch_state(0);
    }

    /// Forget the account on this device, and have itch.io forget the key. The games that
    /// are here stay.
    pub fn itch_signout(self: &Arc<Self>, ui: &AppWindow) {
        self.itch_cancel(ui);
        let signed_in = self.itch_account().is_some();
        let key = self.itch_key().flatten();
        self.keeper.forget(ITCH);
        crumpet_fetch_accounts::my_games::forget(&self.dirs.cache, SourceKind::Itch);
        self.take_itch_key(None);
        self.take_itch_account(ui, None);
        self.toast(ui, "Signed out of itch.io on this device", false);
        self.itch_page_anew(ui);
        let Some(key) = key else {
            // (The keyring did not give it: there is nothing to tell itch.io with.)
            if signed_in {
                self.say_itch_was_not_told(ui);
            }
            return;
        };
        // (Signed out here whatever comes of it.)
        self.job(
            move |app| app.tell_itch_to_forget(Some(key)),
            |app, ui, told| match told {
                Some(Told::Later) => {
                    let said = "itch.io could not be told that you signed out. That is tried again when Crumpet Market next opens.";
                    app.toast(ui, said, true);
                }
                Some(Told::Never) => app.say_itch_was_not_told(ui),
                Some(Told::Done) | None => {}
            },
        );
    }

    /// Says whether it could be saved.
    fn take_itch_account(&self, ui: &AppWindow, account: Option<ItchAccount>) -> bool {
        *self.itch.account.write().unwrap() = account.clone();
        *self.itch.asked.lock().unwrap() = account.is_some().then(Instant::now);
        self.share_itch_library();
        let saved = self.saved_state(ui, |state| state.itch = account);
        self.refresh_settings(ui);
        self.refresh(ui);
        saved
    }

    /// Tell the catalog what the person owns there, and how to ask for its files.
    pub(crate) fn share_itch_library(&self) {
        let owned = self.itch_account().map(|account| account.owned).unwrap_or_default();
        self.catalog().set_itch(owned, self.itch.files.read().unwrap().clone());
    }

    /// At every start: who is signed in is in the library, and the key where sign-ins are
    /// kept, which may take its time to answer.
    pub(crate) fn itch_at_start(self: &Arc<Self>) {
        *self.itch.account.write().unwrap() = self.state().shared.itch;
        self.share_itch_library();
        if self.itch_account().is_none() {
            return;
        }
        let made_up = self.catalog().is_made_up();
        let generation = self.itch.generation.load(Ordering::SeqCst);
        self.job(
            move |app| match made_up {
                true => Some(String::new()),
                // (Where the keyring did not answer, the next look at what is owned asks it again.)
                false => app.itch_key().flatten(),
            },
            move |app, _, key| {
                if key.is_some() && app.itch_goes_on(generation) {
                    app.take_itch_key(key);
                    app.share_itch_library();
                }
            },
        );
    }

    /// Ask itch.io again what the person owns, a few times a day, so that a game got on its
    /// site is here to install. Quietly, whatever comes of it.
    pub fn refresh_itch_quietly(self: &Arc<Self>) {
        if self.itch_account().is_none()
            || self.catalog().is_made_up()
            || self.itch.asked.lock().unwrap().is_some_and(|asked| asked.elapsed() < EVERY)
        {
            return;
        }
        *self.itch.asked.lock().unwrap() = Some(Instant::now());
        let generation = self.itch.generation.load(Ordering::SeqCst);
        self.job(
            move |app| {
                // (A keyring that does not answer says nothing of the sign-in.)
                let key = app.itch_key().ok_or_else(no_answer)?.ok_or_else(itch_account::sign_in_first)?;
                let http = app.catalog().http();
                itch_account::account(http.as_ref(), &key, &|| app.itch_goes_on(generation))
                    .map(|account| (key, account))
            },
            move |app, ui, result| match result {
                Ok((key, account)) if app.itch_goes_on(generation) => {
                    if app.itch.files.read().unwrap().is_none() {
                        app.take_itch_key(Some(key));
                        app.share_itch_library();
                    }
                    if app.itch_account().as_ref() != Some(&account) {
                        app.take_itch_account(ui, Some(account));
                    }
                }
                Ok(_) => {}
                // Quiet, unless only the person can mend it.
                Err(e) if e.to_string() == itch_account::sign_in_first().to_string() => {
                    app.toast(ui, "Sign in to itch.io again to see your games there.", true)
                }
                Err(e) => {
                    // (Of a keyring that did not answer, itch.io was not asked at all: soon again.)
                    if e.to_string() == no_answer().to_string() {
                        *app.itch.asked.lock().unwrap() = None;
                    }
                    eprintln!("crumpet-market: itch.io did not say what is owned: {e}");
                    // (not shown)
                }
            },
        );
    }

    /// Before a game of itch.io's is installed or updated: Fetch is lent the key. Whoever
    /// calls takes it back (`itch_account::take_back`). Without one the install says itself
    /// that a sign-in is missing; an error where there is one and the keyring did not answer.
    pub(crate) fn lend_itch(&self) -> crumpet_fetch::Result<()> {
        if self.itch_account().is_some() {
            if let Some(key) = self.itch_key().ok_or_else(no_answer)? {
                itch_account::lend(key);
            }
        }
        Ok(())
    }

    /// Take a game of itch.io's off the device. It leaves the library once it is gone: while it
    /// is being installed or updated, by another Crumpet app too, nothing of it is removed, and
    /// without its entry nothing would lead to it any more.
    pub(crate) fn uninstall_from_itch(self: &Arc<Self>, ui: &AppWindow, entry: InstalledApp) {
        if self.is_on_its_way(ui, &entry.id) {
            return self.toast(ui, &crate::library::wait_to_remove(&entry.name), true);
        }
        let removed = entry.clone();
        self.job(
            move |app| {
                let gone = install::remove_app(&app.dirs, &app.state(), &removed);
                (gone, !gone && install::itch::is_still_here(&app.dirs, &removed))
            },
            move |app, ui, (gone, still_here)| match still_here {
                true => app.toast(ui, &format!("{} could not be uninstalled.", entry.name), true),
                false => app.forget_entry(ui, &entry.id, gone),
            },
        );
    }

    /// The page of a game of itch.io's that is open is made anew: what can be installed from
    /// it goes by who is signed in.
    fn itch_page_anew(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let shown = store.get_app().id.to_string();
        if store.get_details_open() && shown.starts_with("itch:") {
            self.open_again(ui, &shown);
        }
    }

    /// The games the account owns, as they are shown. (It may own tools and books besides:
    /// those are found by a search.)
    pub(crate) fn itch_owned(&self) -> Vec<AppSummary> {
        let account = self.itch.account.read().unwrap();
        let mut games: Vec<AppSummary> = account
            .iter()
            .flat_map(|account| &account.owned)
            .filter(|owned| owned.kind.is_empty() || owned.kind == "game")
            .map(|game| {
                let mut app = AppSummary::new(AppId::new(SourceKind::Itch, &game.key), game.title.clone());
                app.categories = vec!["games"];
                app.summary = game.about.clone();
                app.author = game.maker.clone();
                app.icon_url = Some(game.cover.clone()).filter(|picture| !picture.is_empty());
                app
            })
            .collect();
        games.sort_by_key(|game| game.name.to_lowercase());
        games
    }

    /// Those that are not on this device: each opens its page, to install it from there.
    pub(crate) fn itch_owned_cards(&self, state: &crate::state::State) -> Vec<AppCard> {
        let mut owned = self.itch_owned();
        if state.settings.family_mode {
            // Which of them are not for adults their pages have said, and only those are in the
            // list of all games.
            let all = self.games_now();
            let harmless: HashSet<&AppId> = all
                .games
                .iter()
                .flat_map(|game| &game.copies)
                .filter(|copy| !copy.installed)
                .map(|copy| &copy.id)
                .collect();
            owned.retain(|game| harmless.contains(&game.id));
        }
        self.not_here_yet(state, SourceKind::Itch, owned)
    }
}
