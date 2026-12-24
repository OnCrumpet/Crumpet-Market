//! The person's Epic Games library: signing in to it, keeping it up to date, and
//! lending the sign-in to an install or a start.
//!
//! What speaks to Epic is Legendary, a program of its own that Crumpet Fetch fetches and
//! runs (`crumpet_fetch_install::legendary`). The session stays in the keyring; here is
//! only the account's name and what it owns.
//!
//! [Tried with a stand-in for Legendary, and the sign-in page opened for real. Nobody has
//! signed in to a real account here yet.]

use crate::accounts::{close_signin_window, ViaBrowser};
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::account::EpicAccount;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::epic_account::{self, Kept};
use crumpet_fetch_accounts::gog_account::HandedBack;
use crumpet_fetch_accounts::secrets::EPIC;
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
    fn keep(&self, session: &str) -> crumpet_fetch::Result<()> {
        self.keeper.keep(session)
    }
}

impl App {
    fn epic_goes_on(&self, generation: u64) -> bool {
        self.epic_generation.load(Ordering::SeqCst) == generation
    }

    /// Sign in to Epic on Epic's own page: in the store's small window, or on a TV in
    /// Crumpet Browser, which a remote can drive.
    pub fn epic_signin(self: &Arc<Self>, ui: &AppWindow) {
        let generation = self.epic_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let store = ui.global::<Store>();
        let via_browser = store.get_shell() == Shell::Tv;
        store.set_epic_state(1);
        self.forget_hand_back(HAND_BACK);
        let me = self.clone();
        self.job(
            move |app| -> crumpet_fetch::Result<Option<EpicAccount>> {
                let mut going = || app.epic_goes_on(generation);
                let asked = match via_browser {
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
                        match (app.signin)("epic", &app.dirs.config.join("epic-session"))? {
                            Some(line) => line,
                            None => return Ok(None),
                        }
                    }
                };
                match legendary::sign_in(app.catalog().http().as_ref(), &app.dirs, app, &code, &mut going) {
                    Err(Error::Cancelled) => Ok(None),
                    answer => answer.map(Some),
                }
            },
            move |app, ui, result| {
                app.record_fetched(ui);
                if !app.epic_goes_on(generation) {
                    return app.forget_half_an_epic_sign_in();
                }
                ui.global::<Store>().set_epic_state(0);
                match result {
                    Ok(Some(account)) => {
                        let count = account.owned.len();
                        app.take_epic_account(ui, Some(account));
                        app.toast(ui, &format!("Signed in to Epic. {count} games are in your library."), false);
                    }
                    // Closed or called off: nothing changes.
                    Ok(None) => app.forget_half_an_epic_sign_in(),
                    Err(e) => {
                        app.forget_half_an_epic_sign_in();
                        app.toast(ui, &format!("Could not sign in to Epic: {e}"), true);
                    }
                }
            },
        );
    }

    /// A sign-in that came to nothing leaves no session behind with nobody signed in.
    fn forget_half_an_epic_sign_in(&self) {
        if self.epic.read().unwrap().is_none() {
            self.keeper.forget(EPIC);
        }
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
        let _ = std::fs::remove_dir_all(self.dirs.config.join("epic-session"));
        // What Legendary noted of the account goes too, once it is not in use.
        self.job(|app| legendary::signed_out(&app.dirs), |_, _, ()| {});
        self.toast(ui, "Signed out of Epic on this device", false);
    }

    fn take_epic_account(&self, ui: &AppWindow, account: Option<EpicAccount>) {
        *self.epic.write().unwrap() = account.clone();
        *self.epic_asked.lock().unwrap() = account.is_some().then(std::time::Instant::now);
        self.share_epic_library();
        self.update_state(ui, |state| state.epic = account);
        self.refresh_settings(ui);
        self.refresh(ui);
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
