//! The person's Epic Games library: signing in to it, keeping it up to date, and
//! lending the sign-in to an install or a start.
//!
//! What speaks to Epic is Legendary, a program of its own that Crumpet Fetch fetches and
//! runs (`crumpet_fetch_install::legendary`). The session stays in the keyring; here is
//! only the account's name and what it owns.
//!
//! [Tried with a real account on Arch: signing in, the list, one small game, signing out.
//! Not with one on Windows, macOS or a TV.]

use crate::accounts::{close_signin_window, ViaBrowser, READING, SIGNIN_WINDOW};
use crate::i18n::trn;
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::account::EpicAccount;
use crumpet_fetch::library::{Library, Opened};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::epic_account::{self, Kept};
use crumpet_fetch_accounts::gog_account::HandedBack;
use crumpet_fetch_accounts::phone::What;
use crumpet_fetch_accounts::secrets::EPIC;
use crumpet_fetch_accounts::window;
use crumpet_fetch_install::legendary;
use slint::ComponentHandle;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The file Crumpet Browser's answer comes back in (see `accounts::GOG_HAND_BACK`).
const HAND_BACK: &str = "epic.json"; // (not shown)

/// How long what is owned is taken as known before Epic is asked again.
const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// The keyring, as Fetch is lent it.
impl Kept for App {
    fn session(&self) -> crumpet_fetch::Result<Option<String>> {
        self.keeper.session()
    }
    fn sign_outs(&self) -> u32 {
        Kept::sign_outs(self.keeper.as_ref())
    }
    fn keep(&self, session: &str, sign_outs: u32) -> crumpet_fetch::Result<()> {
        self.keeper.keep(session, sign_outs)
    }
}

impl App {
    fn epic_goes_on(&self, generation: u64) -> bool {
        self.epic_generation.load(Ordering::SeqCst) == generation
    }

    /// Sign in to Epic on Epic's own page: in the store's small window, or on a TV in
    /// Crumpet Browser, which a remote can drive.
    pub fn epic_signin(self: &Arc<Self>, ui: &AppWindow) {
        if !self.browser_goes_in_first(ui, |store| store.get_epic_state(), App::epic_signin) {
            self.epic_signin_by(ui, false)
        }
    }

    /// The same on a TV, from another device (see [`App::gog_signin_phone`]).
    pub fn epic_signin_phone(self: &Arc<Self>, ui: &AppWindow) {
        self.epic_signin_by(ui, true)
    }

    fn epic_signin_by(self: &Arc<Self>, ui: &AppWindow, phone: bool) {
        let generation = self.epic_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let store = ui.global::<Store>();
        let via_browser = store.get_shell() == Shell::Tv;
        if phone {
            self.phone_sheet(ui);
        }
        store.set_epic_state(if phone { 3 } else { 1 });
        self.forget_hand_back(HAND_BACK);
        let (me, reader) = (self.clone(), self.clone());
        let ask = move |app: &App| -> crumpet_fetch::Result<Option<(String, EpicAccount)>> {
            let going = || app.epic_goes_on(generation);
            let asked = match via_browser {
                _ if phone => match app.phones_answer(What::Epic, &going)? {
                    Some(code) => ViaBrowser::Answered(HandedBack::Code(code)),
                    None => return Ok(None),
                },
                true => app.ask_browser(HAND_BACK, &epic_account::browser_args, &going),
                false => ViaBrowser::NotTried,
            };
            let code = match asked {
                ViaBrowser::Answered(HandedBack::Code(code)) => code,
                ViaBrowser::Answered(HandedBack::Declined) => return Ok(None),
                other => {
                    let why = match other {
                            ViaBrowser::Answered(_) => Some("The Crumpet Browser on this device is from before it could sign you in to Epic. Update Crumpet Browser to sign in with the remote. The sign-in window is opening instead.".to_string()),
                            other => other.why_not(),
                        };
                    if let Some(why) = why {
                        let _ = app.ui.upgrade_in_event_loop(move |ui| me.toast(&ui, &why, false));
                    }
                    match (app.signin)(crate::accounts::EPIC, &app.epic_session())? {
                        Some(line) => line,
                        None => return Ok(None),
                    }
                }
            };
            app.reading(
                move |app| app.epic_goes_on(generation),
                |store| {
                    store.set_reading_count(0);
                    store.set_epic_reading_behind(false);
                    store.set_epic_state(READING);
                },
            );
            // (A large library takes minutes: how much of it has come is shown as it comes.)
            let mut shown = 0;
            let mut going = || {
                let read = legendary::read_so_far(&app.dirs);
                if read != shown {
                    shown = read;
                    let app = reader.clone();
                    reader.on_ui(move |ui| {
                        if app.epic_goes_on(generation) {
                            ui.global::<Store>().set_reading_count(read as i32);
                        }
                    });
                }
                app.epic_goes_on(generation)
            };
            match legendary::sign_in(app.catalog().http().as_ref(), &app.dirs, &code, &mut going) {
                Err(Error::Cancelled) => Ok(None),
                answer => answer.map(Some),
            }
        };
        self.job(
            // (No other Crumpet app takes the window's session for one left over meanwhile.)
            move |app| (window::signing_in(&app.epic_session()), ask(app)),
            move |app, ui, (turn, result)| {
                app.record_fetched(ui);
                let going = app.epic_goes_on(generation);
                if going {
                    ui.global::<Store>().set_epic_state(0);
                }
                let signed_in = match result {
                    Ok(Some((session, account))) if going => app.keep_epic_account(ui, &session, account),
                    Err(e) if going => {
                        app.toast(ui, &format!("Could not sign in to Epic: {e}"), true);
                        false
                    }
                    // Closed or called off: nothing changes.
                    _ => false,
                };
                drop(turn);
                if !signed_in {
                    app.settle_epic_sign_in(ui);
                }
            },
        );
    }

    /// The session goes to the keyring and what is owned to the library: both, or neither.
    fn keep_epic_account(self: &Arc<Self>, ui: &AppWindow, session: &str, account: EpicAccount) -> bool {
        let count = account.owned.len();
        if let Err(e) = self.keeper.put(EPIC, session) {
            // (A keyring that did not answer may yet take it: that it is to be forgotten is
            // written down with the next save.)
            self.keeper.forget(EPIC);
            self.update_state(ui, |_| {});
            self.toast(ui, &format!("Could not sign in to Epic: {e}"), true);
            return false;
        }
        // (Where it could not be saved, that is what is said.)
        if !self.take_epic_account(ui, Some(account)) {
            self.keeper.forget(EPIC);
            self.take_epic_account(ui, None);
            return false;
        }
        let said = trn(
            "Signed in to Epic. {n} game is in your library.",
            "Signed in to Epic. {n} games are in your library.",
            count,
        );
        self.toast(ui, &said, false);
        self.page_after_sign_in(ui, SourceKind::Epic);
        true
    }

    /// After a sign-in that came to nothing, and at the start, for one Crumpet Market was
    /// closed in the middle of: with nobody signed in, neither the window's own session nor
    /// what Legendary noted of the account stays, or the next person to press "Sign in"
    /// would come in as the one before.
    pub fn settle_epic_sign_in(self: &Arc<Self>, ui: &AppWindow) {
        // (Another sign-in that has begun since clears up after itself.)
        let nothing = !window::session_kept(&self.epic_session()) && !legendary::home(&self.dirs).exists();
        if nothing || ui.global::<Store>().get_epic_state() != 0 || self.epic.read().unwrap().is_some() {
            return;
        }
        // Another Crumpet app may have signed in: the library they share says so.
        let library = self.state_path.library.clone();
        let nobody = move || match Library::open(&library) {
            (library, Opened::Read | Opened::Fresh) => library.epic.is_none(),
            _ => false,
        };
        self.job(
            move |app| {
                SIGNIN_WINDOW.came_to_nothing(crate::accounts::EPIC, &app.epic_session(), nobody, || {
                    app.forget_hand_back(HAND_BACK);
                    legendary::signed_out(&app.dirs);
                })
            },
            |app, ui, settled| {
                if let Err(e) = settled {
                    app.toast(ui, &e.to_string(), true);
                }
            },
        );
    }

    /// Stop waiting for a sign-in.
    pub fn epic_cancel(&self, ui: &AppWindow) {
        self.epic_generation.fetch_add(1, Ordering::SeqCst);
        self.forget_hand_back(HAND_BACK);
        close_signin_window();
        ui.global::<Store>().set_epic_state(0);
    }

    /// Forget the account on this device. The games that are here stay.
    pub fn epic_signout(self: &Arc<Self>, ui: &AppWindow) {
        self.epic_generation.fetch_add(1, Ordering::SeqCst);
        self.forget_hand_back(HAND_BACK);
        self.keeper.forget(EPIC);
        self.take_epic_account(ui, None);
        self.sign_window_out(crate::accounts::EPIC, self.epic_session());
        // What Legendary noted of the account goes too, once it is not in use.
        self.job(|app| legendary::signed_out(&app.dirs), |_, _, ()| {});
        self.toast(ui, "Signed out of Epic on this device", false);
    }

    /// Says whether it could be saved.
    fn take_epic_account(&self, ui: &AppWindow, account: Option<EpicAccount>) -> bool {
        *self.epic.write().unwrap() = account.clone();
        *self.epic_asked.lock().unwrap() = account.is_some().then(std::time::Instant::now);
        self.share_epic_library();
        let saved = self.saved_state(ui, |state| state.epic = account);
        self.refresh_settings(ui);
        self.refresh(ui);
        saved
    }

    /// Tell the catalog which games the person owns, so that it offers to install them.
    pub(crate) fn share_epic_library(&self) {
        let owned = self.epic.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
        self.catalog().set_epic_owned(owned);
    }

    /// Ask Epic again what the person owns, a few times a day: a game got on its site,
    /// this week's free one say, is then here to install. Quietly, whatever comes of it.
    pub(crate) fn refresh_epic_quietly(self: &Arc<Self>) {
        if self.epic.read().unwrap().is_none()
            || self.epic_asked.lock().unwrap().is_some_and(|asked| asked.elapsed() < EVERY)
        {
            return;
        }
        *self.epic_asked.lock().unwrap() = Some(std::time::Instant::now());
        let generation = self.epic_generation.load(Ordering::SeqCst);
        self.job(
            move |app| {
                let mut going = || app.epic_goes_on(generation);
                legendary::library(app.catalog().http().as_ref(), &app.dirs, app, &mut going)
            },
            move |app, ui, result| match result {
                Ok(account) if app.epic_goes_on(generation) => {
                    if app.epic.read().unwrap().as_ref() != Some(&account) {
                        app.take_epic_account(ui, Some(account));
                    }
                }
                Ok(_) => {}
                // Quiet, unless only the person can mend it.
                Err(e) if e.to_string() == crumpet_fetch_install::said::sign_in_to_epic_again().to_string() => {
                    app.toast(ui, &e.to_string(), true)
                }
                Err(e) => eprintln!("crumpet-market: Epic did not say what is owned: {e}"),
            },
        );
    }

    /// Before a game from the person's Epic library is installed: Fetch is lent the
    /// keyring's one entry for it. Whoever calls takes it back (`epic_account::take_back`).
    pub(crate) fn lend_epic(&self) -> crumpet_fetch::Result<()> {
        let me = self.me.get().and_then(std::sync::Weak::upgrade).filter(|_| self.epic.read().unwrap().is_some());
        epic_account::lend(me.ok_or_else(crumpet_fetch_install::said::sign_in_to_epic)?);
        Ok(())
    }

    /// What an Epic game is told when it starts, so that it starts signed in; nothing for
    /// any other app.
    pub fn epic_words(&self, id: &str, program: &std::path::Path) -> Vec<String> {
        match id.starts_with("epic:") {
            true => crumpet_fetch_install::install::epic::words_for(&self.dirs, self, program),
            false => Vec::new(),
        }
    }

    /// The games the account owns, as they are shown.
    pub(crate) fn epic_owned(&self) -> Vec<AppSummary> {
        let account = self.epic.read().unwrap();
        let mut games: Vec<AppSummary> = account
            .iter()
            .flat_map(|account| &account.owned)
            .map(|game| {
                let mut app = AppSummary::new(AppId::new(SourceKind::Epic, &game.namespace), game.title.clone());
                app.categories = vec!["games"];
                app.icon_url = Some(game.picture.clone()).filter(|picture| !picture.is_empty());
                app
            })
            .collect();
        games.sort_by_key(|game| game.name.to_lowercase());
        // (A few games are several downloads under one page.)
        let mut seen = std::collections::HashSet::new();
        games.retain(|game| seen.insert(game.id.clone()));
        games
    }

    /// Those that are not on this device: each opens its page, to install it from there.
    pub(crate) fn epic_owned_cards(&self, state: &crate::state::State) -> Vec<AppCard> {
        self.not_here_yet(state, SourceKind::Epic, self.epic_owned())
    }
}
