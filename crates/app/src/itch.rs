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
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long what is owned is taken as known before itch.io is asked again.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// What is kept of the account while the app runs.
#[derive(Default)]
pub(crate) struct Itch {
    /// What itch.io calls this app, or `None` where nobody can sign in, and nothing offers it.
    pub(crate) client: Option<String>,
    /// Who is signed in, and what they own; and how a game's files are asked for as them.
    account: std::sync::RwLock<Option<ItchAccount>>,
    files: std::sync::RwLock<Option<Arc<dyn ItchFiles>>>,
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
                    Err(Error::Cancelled) => Ok(None),
                    answer => answer.map(|account| Some((key, account))),
                }
            },
            move |app, ui, result| {
                app.record_fetched(ui);
                if !app.itch_goes_on(generation) {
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
            return self.toast(ui, &format!("Could not sign in to itch.io: {e}"), true);
        }
        *self.itch.files.write().unwrap() = Some(self.itch_files(key));
        // (Where it could not be saved, that is what is said.)
        if !self.take_itch_account(ui, Some(account)) {
            self.keeper.forget(ITCH);
            *self.itch.files.write().unwrap() = None;
            self.take_itch_account(ui, None);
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
        let key = self.keeper.look(ITCH).flatten();
        self.keeper.forget(ITCH);
        crumpet_fetch_accounts::my_games::forget(&self.dirs.cache, SourceKind::Itch);
        *self.itch.files.write().unwrap() = None;
        self.take_itch_account(ui, None);
        if let (Some(key), Some(client)) = (key, self.itch.client.clone()) {
            // (Signed out here whatever comes of it.)
            self.job(
                move |app| itch_account::sign_out(app.catalog().http().as_ref(), &client, &key),
                |_, _, told| {
                    if let Err(e) = told {
                        eprintln!("crumpet-market: itch.io was not told of the sign-out: {e}");
                        // (not shown)
                    }
                },
            );
        }
        self.toast(ui, "Signed out of itch.io on this device", false);
        self.itch_page_anew(ui);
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
                false => app.keeper.look(ITCH).flatten(),
            },
            move |app, _, key| {
                if let Some(key) = key.filter(|_| app.itch_goes_on(generation)) {
                    *app.itch.files.write().unwrap() = Some(app.itch_files(key));
                    app.share_itch_library();
                }
            },
        );
    }

    /// Ask itch.io again what the person owns, a few times a day, so that a game got on its
    /// site is here to install. Quietly, whatever comes of it.
    pub(crate) fn refresh_itch_quietly(self: &Arc<Self>) {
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
                let key = app.keeper.look(ITCH).flatten().ok_or_else(itch_account::sign_in_first)?;
                itch_account::account(app.catalog().http().as_ref(), &key, &|| app.itch_goes_on(generation))
            },
            move |app, ui, result| match result {
                Ok(account) if app.itch_goes_on(generation) => {
                    if app.itch_account().as_ref() != Some(&account) {
                        app.take_itch_account(ui, Some(account));
                    }
                }
                Ok(_) => {}
                // Quiet, unless only the person can mend it.
                Err(e) if e.to_string() == itch_account::sign_in_first().to_string() => {
                    app.toast(ui, "Sign in to itch.io again to see your games there.", true)
                }
                Err(e) => eprintln!("crumpet-market: itch.io did not say what is owned: {e}"), // (not shown)
            },
        );
    }

    /// Before a game of itch.io's is installed or updated: Fetch is lent the key. Whoever
    /// calls takes it back (`itch_account::take_back`). Without one the install says itself
    /// that a sign-in is missing.
    pub(crate) fn lend_itch(&self) {
        if let Some(key) = self.keeper.look(ITCH).flatten().filter(|_| self.itch_account().is_some()) {
            itch_account::lend(key);
        }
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
        self.not_here_yet(state, SourceKind::Itch, self.itch_owned())
    }
}
