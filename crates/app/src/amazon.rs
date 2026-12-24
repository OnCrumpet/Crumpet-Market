//! The person's Amazon Games library: signing in to it, keeping it up to date, and
//! lending the sign-in to an install.
//!
//! What speaks to Amazon is Nile, a program of its own that Crumpet Fetch fetches and
//! runs (`crumpet_fetch_install::nile`). The key to the account stays in the keyring; here
//! is only the account's name and what it owns.
//!
//! [Tried with a stand-in for Nile. Nobody has signed in to a real account here yet.]

use crate::accounts::{close_signin_window, ViaBrowser};
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::account::AmazonAccount;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::amazon_account;
use crumpet_fetch_accounts::gog_account::HandedBack;
use crumpet_fetch_accounts::secrets::AMAZON;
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
        let generation = self.amazon_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let store = ui.global::<Store>();
        let via_browser = store.get_shell() == Shell::Tv;
        store.set_amazon_state(1);
        self.forget_hand_back(HAND_BACK);
        let me = self.clone();
        self.job(
            move |app| -> crumpet_fetch::Result<Option<(String, AmazonAccount)>> {
                let mut going = || app.amazon_goes_on(generation);
                let asked = match via_browser {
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
                        match (app.signin)("amazon", &app.dirs.config.join("amazon-session"))? {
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
            },
            move |app, ui, result| {
                app.record_fetched(ui);
                let going = app.amazon_goes_on(generation);
                if going {
                    ui.global::<Store>().set_amazon_state(0);
                }
                match result {
                    Ok(Some((kept, account))) => {
                        let stored = if going { app.keeper.put(AMAZON, &kept) } else { Err(Error::Cancelled) };
                        if let Err(e) = stored {
                            // Called off, or nowhere to keep it: Amazon is told that this
                            // device is none of the account's after all.
                            app.job(move |app| nile::signed_out(&app.dirs, Some(&kept)), |_, _, _| {});
                            if going {
                                app.toast(ui, &format!("Could not sign in to Amazon: {e}"), true);
                            }
                            return;
                        }
                        let count = account.owned.len();
                        app.take_amazon_account(ui, Some(account));
                        app.toast(ui, &format!("Signed in to Amazon. {count} games are in your library."), false);
                    }
                    Err(e) if going => app.toast(ui, &format!("Could not sign in to Amazon: {e}"), true),
                    // Closed or called off: nothing changes.
                    _ => {}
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
        self.keeper.forget(AMAZON);
        self.take_amazon_account(ui, None);
        let _ = std::fs::remove_dir_all(self.dirs.config.join("amazon-session"));
        self.toast(ui, "Signed out of Amazon on this device", false);
        self.job(
            move |app| nile::signed_out(&app.dirs, kept.as_deref()),
            |app, ui, taken_off| {
                if !taken_off {
                    app.toast(ui, "Signed out of Amazon on this device, but Amazon could not be told. To end the sign-in there too, remove \"Amazon Games\" from the devices in your Amazon account.", false);
                }
            },
        );
    }

    fn take_amazon_account(&self, ui: &AppWindow, account: Option<AmazonAccount>) {
        *self.amazon.write().unwrap() = account.clone();
        *self.amazon_asked.lock().unwrap() = account.is_some().then(std::time::Instant::now);
        self.share_amazon_library();
        self.update_state(ui, |state| state.amazon = account);
        self.refresh_settings(ui);
        self.refresh(ui);
    }

    /// Tell the catalog which games the person owns: they are all it has of Amazon's.
    pub(crate) fn share_amazon_library(&self) {
        let owned = self.amazon.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
        self.catalog().set_amazon_owned(owned);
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
