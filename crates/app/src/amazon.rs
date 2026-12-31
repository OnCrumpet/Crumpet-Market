//! The person's Amazon Games library: signing in to it, keeping it up to date, and
//! lending the sign-in to an install.
//!
//! What speaks to Amazon is Nile, a program of its own that Crumpet Fetch fetches and
//! runs (`crumpet_fetch_install::nile`). The key to the account stays in the keyring; here
//! is only the account's name and what it owns.
//!
//! [Tried with a stand-in for Nile. Nobody has signed in to a real account here yet.]

use crate::accounts::{close_signin_window, ViaBrowser, SIGNIN_WINDOW};
use crate::i18n::trn;
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::account::AmazonAccount;
use crumpet_fetch::library::{Library, Opened};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::amazon_account;
use crumpet_fetch_accounts::gog_account::HandedBack;
use crumpet_fetch_accounts::phone::What;
use crumpet_fetch_accounts::secrets::AMAZON;
use crumpet_fetch_accounts::window;
use crumpet_fetch_install::{nile, said};
use slint::ComponentHandle;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The file Crumpet Browser's answer comes back in (see `accounts::GOG_HAND_BACK`).
const HAND_BACK: &str = "amazon.json"; // (not shown)

/// How long what is owned is taken as known before Amazon is asked again.
const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

impl App {
    fn amazon_goes_on(&self, generation: u64) -> bool {
        self.amazon_generation.load(Ordering::SeqCst) == generation
    }

    /// The key to the account, from the keyring.
    fn amazon_kept(&self) -> crumpet_fetch::Result<String> {
        self.keeper.look(AMAZON).flatten().ok_or_else(said::sign_in_to_amazon)
    }

    /// Sign in to Amazon on Amazon's own page: in the store's small window, or on a TV in
    /// Crumpet Browser, which a remote can drive.
    pub fn amazon_signin(self: &Arc<Self>, ui: &AppWindow) {
        if !self.browser_goes_in_first(ui, |store| store.get_amazon_state(), App::amazon_signin) {
            self.amazon_signin_by(ui, false)
        }
    }

    /// The same on a TV, from another device (see [`App::gog_signin_phone`]).
    pub fn amazon_signin_phone(self: &Arc<Self>, ui: &AppWindow) {
        self.amazon_signin_by(ui, true)
    }

    fn amazon_signin_by(self: &Arc<Self>, ui: &AppWindow, phone: bool) {
        let generation = self.amazon_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let store = ui.global::<Store>();
        let via_browser = store.get_shell() == Shell::Tv;
        if phone {
            self.phone_sheet(ui);
        }
        store.set_amazon_state(if phone { 3 } else { 1 });
        self.forget_hand_back(HAND_BACK);
        let me = self.clone();
        let ask = move |app: &App| -> crumpet_fetch::Result<Option<(String, AmazonAccount)>> {
            let mut going = || app.amazon_goes_on(generation);
            let asked = match via_browser {
                _ if phone => match app.phones_answer(What::Amazon, &going)? {
                    Some(line) => {
                        // The codes have done their work; what follows takes a moment.
                        app.on_ui(|ui| {
                            let store = ui.global::<Store>();
                            // (Unless Back was pressed just now.)
                            if store.get_amazon_state() == 3 {
                                store.set_amazon_state(1);
                            }
                        });
                        ViaBrowser::Answered(HandedBack::Code(line))
                    }
                    None => return Ok(None),
                },
                true => app.ask_browser(HAND_BACK, &amazon_account::browser_args, &going),
                false => ViaBrowser::NotTried,
            };
            let line = match asked {
                ViaBrowser::Answered(HandedBack::Code(line)) => line,
                ViaBrowser::Answered(HandedBack::Declined) => return Ok(None),
                other => {
                    let why = match other {
                            ViaBrowser::Answered(_) => Some("The Crumpet Browser on this device is from before it could sign you in to Amazon. Update Crumpet Browser to sign in with the remote. The sign-in window is opening instead.".to_string()),
                            other => other.why_not(),
                        };
                    if let Some(why) = why {
                        let _ = app.ui.upgrade_in_event_loop(move |ui| me.toast(&ui, &why, false));
                    }
                    match (app.signin)(crate::accounts::AMAZON, &app.amazon_session())? {
                        Some(line) => line,
                        None => return Ok(None),
                    }
                }
            };
            let said = amazon_account::signed_in(&line).ok_or_else(said::sign_in_to_amazon_again)?;
            match nile::sign_in(app.catalog().http().as_ref(), &app.dirs, &said, &mut going) {
                Err(Error::Cancelled) => Ok(None),
                answer => answer.map(Some),
            }
        };
        self.job(
            // (No other Crumpet app takes the window's session for one left over meanwhile.)
            move |app| (window::signing_in(&app.amazon_session()), ask(app)),
            move |app, ui, (turn, result)| {
                app.record_fetched(ui);
                let going = app.amazon_goes_on(generation);
                if going {
                    ui.global::<Store>().set_amazon_state(0);
                }
                let signed_in = match result {
                    Ok(Some((key, account))) => {
                        let kept = going && app.keep_amazon_account(ui, &key, account);
                        if !kept {
                            // Called off, or nowhere to keep it: Amazon is told that this
                            // device is none of the account's after all.
                            app.tell_amazon_no_more(Some(key));
                        }
                        kept
                    }
                    // (Said also where it was called off: only the person can mend it.)
                    Err(e) if going || e.to_string() == nile::still_on_the_list().to_string() => {
                        app.toast(ui, &format!("Could not sign in to Amazon: {e}"), true);
                        false
                    }
                    // Closed or called off: nothing changes.
                    _ => false,
                };
                drop(turn);
                if !signed_in {
                    app.settle_amazon_sign_in(ui);
                }
            },
        );
    }

    /// The key goes to the keyring and what is owned to the library: both, or neither.
    fn keep_amazon_account(self: &Arc<Self>, ui: &AppWindow, key: &str, account: AmazonAccount) -> bool {
        let count = account.owned.len();
        // One from an earlier sign-in, or from another Crumpet app's meanwhile, is written over
        // here: Amazon is told, or that device would stay on the account's list for good.
        // (Quietly: it may have ended long ago.)
        if let Some(older) = self.amazon_kept().ok().filter(|older| older != key) {
            self.job(move |app| nile::signed_out(&app.dirs, Some(&older)), |_, _, _| {});
        }
        if let Err(e) = self.keeper.put(AMAZON, key) {
            // (As with Epic's: that it is to be forgotten is written with the next save.)
            self.keeper.forget(AMAZON);
            self.update_state(ui, |_| {});
            self.toast(ui, &format!("Could not sign in to Amazon: {e}"), true);
            return false;
        }
        // (Where it could not be saved, that is what is said.)
        if !self.take_amazon_account(ui, Some(account)) {
            self.keeper.forget(AMAZON);
            self.take_amazon_account(ui, None);
            return false;
        }
        let said = trn(
            "Signed in to Amazon. {n} game is in your library.",
            "Signed in to Amazon. {n} games are in your library.",
            count,
        );
        self.toast(ui, &said, false);
        true
    }

    /// As [`App::settle_epic_sign_in`], for Amazon and Nile.
    pub fn settle_amazon_sign_in(self: &Arc<Self>, ui: &AppWindow) {
        let nothing = !window::session_kept(&self.amazon_session()) && !nile::home(&self.dirs).exists();
        if nothing || ui.global::<Store>().get_amazon_state() != 0 || self.amazon.read().unwrap().is_some() {
            return;
        }
        let library = self.state_path.library.clone();
        let nobody = move || match Library::open(&library) {
            (library, Opened::Read | Opened::Fresh) => library.amazon.is_none(),
            _ => false,
        };
        self.job(
            move |app| {
                SIGNIN_WINDOW.came_to_nothing(crate::accounts::AMAZON, &app.amazon_session(), nobody, || {
                    app.forget_hand_back(HAND_BACK);
                    nile::signed_out(&app.dirs, None);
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
    pub fn amazon_cancel(&self, ui: &AppWindow) {
        self.amazon_generation.fetch_add(1, Ordering::SeqCst);
        self.forget_hand_back(HAND_BACK);
        close_signin_window();
        ui.global::<Store>().set_amazon_state(0);
    }

    /// Forget the account on this device, and take the device off the account's list. The
    /// games that are here stay.
    pub fn amazon_signout(self: &Arc<Self>, ui: &AppWindow) {
        self.amazon_generation.fetch_add(1, Ordering::SeqCst);
        self.forget_hand_back(HAND_BACK);
        let kept = self.amazon_kept().ok();
        let account = self.amazon.read().unwrap().clone();
        self.keeper.forget(AMAZON);
        // (Where it could not be saved, that is what is said.)
        if !self.take_amazon_account(ui, None) {
            // Still signed in, then, and the key is what a second try tells Amazon with.
            // Where it cannot be kept again, Amazon is told now or never.
            match kept {
                Some(key) if self.keeper.put(AMAZON, &key).is_err() => self.tell_amazon_no_more(Some(key)),
                _ => {
                    self.keeper.not_forgotten(AMAZON);
                    self.take_amazon_account(ui, account);
                }
            }
            return;
        }
        self.sign_window_out(crate::accounts::AMAZON, self.amazon_session());
        self.toast(ui, "Signed out of Amazon on this device", false);
        self.tell_amazon_no_more(kept);
    }

    /// Take this device off the account's own list of them, which is where the key ends.
    /// (Without a key, as when the keyring did not answer, Amazon cannot be told: that is said.)
    fn tell_amazon_no_more(self: &Arc<Self>, key: Option<String>) {
        self.job(
            move |app| nile::signed_out(&app.dirs, key.as_deref()),
            |app, ui, taken_off| {
                if !taken_off {
                    app.toast(ui, "Signed out of Amazon on this device, but Amazon could not be told. To end the sign-in there too, remove \"Amazon Games\" from the devices in your Amazon account.", false);
                }
            },
        );
    }

    /// Says whether it could be saved.
    fn take_amazon_account(&self, ui: &AppWindow, account: Option<AmazonAccount>) -> bool {
        *self.amazon.write().unwrap() = account.clone();
        *self.amazon_asked.lock().unwrap() = account.is_some().then(std::time::Instant::now);
        self.share_amazon_library();
        let saved = self.saved_state(ui, |state| state.amazon = account);
        self.refresh_settings(ui);
        self.refresh(ui);
        saved
    }

    /// Tell the catalog which games the person owns: they are all it has of Amazon's.
    pub(crate) fn share_amazon_library(&self) {
        let owned = self.amazon.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
        self.catalog().set_amazon_owned(owned, &self.state().shared.library);
    }

    /// Ask Amazon again what the person owns, a few times a day, so that a game claimed on
    /// its site is here to install. Quietly, whatever comes of it.
    pub(crate) fn refresh_amazon_quietly(self: &Arc<Self>) {
        if self.amazon.read().unwrap().is_none()
            || self.amazon_asked.lock().unwrap().is_some_and(|asked| asked.elapsed() < EVERY)
        {
            return;
        }
        *self.amazon_asked.lock().unwrap() = Some(std::time::Instant::now());
        let generation = self.amazon_generation.load(Ordering::SeqCst);
        self.job(
            move |app| {
                let mut going = || app.amazon_goes_on(generation);
                nile::library(app.catalog().http().as_ref(), &app.dirs, &app.amazon_kept()?, &mut going)
            },
            move |app, ui, result| match result {
                Ok(account) if app.amazon_goes_on(generation) => {
                    if app.amazon.read().unwrap().as_ref() != Some(&account) {
                        app.take_amazon_account(ui, Some(account));
                    }
                }
                Ok(_) => {}
                // Quiet, unless only the person can mend it.
                Err(e) if e.to_string() == said::sign_in_to_amazon_again().to_string() => {
                    app.toast(ui, &e.to_string(), true)
                }
                Err(e) => eprintln!("crumpet-market: Amazon did not say what is owned: {e}"),
            },
        );
    }

    /// Before a game from the person's Amazon library is installed: Fetch is lent the key.
    /// Whoever calls takes it back (`amazon_account::take_back`).
    pub(crate) fn lend_amazon(&self) -> crumpet_fetch::Result<()> {
        amazon_account::lend(self.amazon_kept()?);
        Ok(())
    }

    /// The games the account owns, as they are shown.
    pub(crate) fn amazon_owned(&self) -> Vec<AppSummary> {
        let account = self.amazon.read().unwrap();
        let mut games: Vec<AppSummary> = account
            .iter()
            .flat_map(|account| &account.owned)
            .map(|game| {
                let mut app = AppSummary::new(AppId::new(SourceKind::Amazon, &game.key), game.title.clone());
                app.categories = vec!["games"];
                app.icon_url = Some(game.icon.clone()).filter(|picture| !picture.is_empty());
                app
            })
            .collect();
        games.sort_by_key(|game| game.name.to_lowercase());
        games
    }

    /// Those that are not on this device: each opens its page, to install it from there.
    pub(crate) fn amazon_owned_cards(&self, state: &crate::state::State) -> Vec<AppCard> {
        self.not_here_yet(state, SourceKind::Amazon, self.amazon_owned())
    }
}
