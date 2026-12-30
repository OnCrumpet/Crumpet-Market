//! Signing in to Steam, GOG and Epic, and out again. Crumpet Fetch does it, the same way in
//! every Crumpet app (`crumpet_fetch_install::sign_in`): this lends it the window and Crumpet
//! Browser, shows how far it has got, and shows what the person owns afterwards.

use crate::accounts::{close_signin_window, SIGNIN_WINDOW};
use crate::i18n::trn;
use crate::pictures::code_image;
use crate::{App, AppWindow, Shell, Store};
use crumpet_fetch::http::Http;
use crumpet_fetch::library::Library;
use crumpet_fetch::model::SourceKind;
use crumpet_fetch::Error;
use crumpet_fetch_accounts::steam_account;
use crumpet_fetch_install::install::{self, Dirs, TvBrowser};
use crumpet_fetch_install::sign_in::{self, Account, Asked, Asks, Shop, SignedIn, Step, Waits, Way};
use slint::ComponentHandle;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// How a sign-in goes on, as `steam-state`, `gog-state` and `epic-state` have it.
const NONE: i32 = 0;
/// In the sign-in window, or with nothing left to show but the wait.
const WINDOW: i32 = 1;
/// Steam's page in Crumpet Browser, where the person is told to share the library too.
const BROWSER: i32 = 2;
/// With the codes for another device.
const CODES: i32 = 3;

/// What a sign-in borrows of this app.
struct Asking {
    app: Arc<App>,
    shop: Shop,
    /// Which sign-in it is, by [`App::sign_in_turn`].
    turn: u64,
}

impl Asking {
    /// Change what is on screen, unless this sign-in is over by then.
    fn show(&self, change: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static) {
        let (app, shop, turn) = (self.app.clone(), self.shop, self.turn);
        self.app.on_ui(move |ui| {
            if app.sign_in_turn(shop) == turn {
                change(&app, ui);
            }
        });
    }
}

impl Asks for Asking {
    fn app(&self) -> &str {
        "Crumpet Market"
    }
    fn http(&self) -> Arc<dyn Http> {
        self.app.catalog().http()
    }
    fn dirs(&self) -> &Dirs {
        &self.app.dirs
    }
    fn going(&self) -> bool {
        self.app.sign_in_turn(self.shop) == self.turn
    }
    fn step(&self, step: Step) {
        // (Steam's own code is for the Steam app, not for the page on the web.)
        let scanned = match &step {
            Step::Codes { address, .. } if self.shop != Shop::Steam => Some(address.clone()),
            _ => None,
        };
        let shop = self.shop;
        self.show(move |app, ui| app.sign_in_step(ui, shop, step));
        if let (Some(told), Some(address)) = (&self.app.scanned, scanned) {
            told(&address);
        }
    }
    fn translated(&self, words: &str) -> String {
        crate::i18n::tr(words)
    }
    fn language(&self) -> String {
        crate::i18n::language().to_string()
    }
    fn window(&self, site: &str, folder: &Path) -> crumpet_fetch::Result<Option<String>> {
        (self.app.signin)(site, folder)
    }
    fn browser(&self) -> Result<TvBrowser, String> {
        // Installing is behind the PIN where one is set, and nobody was asked for it here.
        if install::find_tv_browser(&self.app.dirs).is_none() && self.app.needs_pin_to_install("") {
            return Err(sign_in::browser_needs_pin());
        }
        // (Not there yet: fetched first, without the person having to go and get it.)
        self.app.ensure_browser(&mut |_, _| self.going()).map_err(|why| sign_in::browser_failed(&why))
    }
    fn start(&self, program: &Path, args: &[String]) -> crumpet_fetch::Result<()> {
        (self.app.runner)(program, args)
    }
    fn waits(&self) -> Waits {
        // (Under test nothing is started, and a stand-in plays the phone.)
        match self.app.inline {
            true => Waits { starts_within: Duration::from_millis(150), answers_within: Duration::from_secs(5) },
            false => Waits::default(),
        }
    }
}

impl App {
    /// Counts up as somebody signs in, stops that, or signs out: what an earlier sign-in still
    /// has to say is then for nobody.
    fn sign_in_turn(&self, shop: Shop) -> u64 {
        match shop {
            Shop::Steam => self.steam_generation.load(Ordering::SeqCst),
            Shop::Gog => self.gog_play.keys.sign_in(),
            Shop::Epic => self.epic_generation.load(Ordering::SeqCst),
        }
    }

    fn next_sign_in(&self, shop: Shop) -> u64 {
        match shop {
            Shop::Steam => self.steam_generation.fetch_add(1, Ordering::SeqCst) + 1,
            Shop::Gog => self.gog_play.keys.changed(),
            Shop::Epic => self.epic_generation.fetch_add(1, Ordering::SeqCst) + 1,
        }
    }

    pub(crate) fn sign_in_state(&self, ui: &AppWindow, shop: Shop) -> i32 {
        let store = ui.global::<Store>();
        match shop {
            Shop::Steam => store.get_steam_state(),
            Shop::Gog => store.get_gog_state(),
            Shop::Epic => store.get_epic_state(),
        }
    }

    fn set_sign_in_state(&self, ui: &AppWindow, shop: Shop, state: i32) {
        let store = ui.global::<Store>();
        match shop {
            Shop::Steam => {
                store.set_steam_state(state);
                if state != CODES {
                    store.set_steam_qr(slint::Image::default());
                }
            }
            Shop::Gog => store.set_gog_state(state),
            Shop::Epic => store.set_epic_state(state),
        }
    }

    /// The store whose codes for another device are on screen.
    pub(crate) fn shop_with_codes(&self, ui: &AppWindow) -> Option<Shop> {
        Shop::ALL.into_iter().find(|shop| self.sign_in_state(ui, *shop) == CODES)
    }

    /// Sign in on the store's own page: in the small window, or on a TV in Crumpet Browser,
    /// which a remote can drive.
    pub fn sign_in_on_page(self: &Arc<Self>, ui: &AppWindow, shop: Shop) {
        let way = match ui.global::<Store>().get_shell() {
            Shell::Tv => Way::Browser,
            _ => Way::Window,
        };
        self.sign_in(ui, shop, way);
    }

    /// Sign in to a store, and learn what the person owns there.
    pub fn sign_in(self: &Arc<Self>, ui: &AppWindow, shop: Shop, way: Way) {
        let turn = self.next_sign_in(shop);
        if way == Way::Elsewhere {
            let store = ui.global::<Store>();
            store.set_steam_qr(slint::Image::default());
            store.set_steam_qr_scanned(false);
            self.phone_sheet(ui);
        }
        self.set_sign_in_state(
            ui,
            shop,
            match way {
                Way::Elsewhere => CODES,
                Way::Browser if shop == Shop::Steam => BROWSER,
                Way::Browser | Way::Window => WINDOW,
            },
        );
        let asking = Asking { app: self.clone(), shop, turn };
        self.job(
            move |_| sign_in::ask(shop, way, &asking),
            move |app, ui, asked| {
                let Asked { answer, turn: held } = asked;
                // A Crumpet Browser fetched for this is the person's now, in their library.
                app.record_fetched(ui);
                let going = app.sign_in_turn(shop) == turn;
                if going {
                    app.set_sign_in_state(ui, shop, NONE);
                }
                let signed_in = match answer {
                    Ok(Some(new)) if going => app.keep_sign_in(ui, way, new),
                    Err(why) if going => {
                        app.toast(ui, &shop.could_not(&why), true);
                        false
                    }
                    // Closed or called off: nothing changes.
                    _ => false,
                };
                drop(held);
                if !signed_in {
                    app.settle_sign_in(ui, shop);
                }
            },
        );
    }

    /// Show how far a sign-in has got.
    fn sign_in_step(self: &Arc<Self>, ui: &AppWindow, shop: Shop, step: Step) {
        let store = ui.global::<Store>();
        match step {
            Step::Codes { address, letters } => {
                store.set_phone_code(letters.unwrap_or_default().into());
                match shop {
                    Shop::Steam => store.set_steam_qr(code_image(&address)),
                    Shop::Gog | Shop::Epic => store.set_phone_picture(code_image(&address)),
                }
            }
            Step::NoOtherDevice => store.set_phone_unreachable(true),
            Step::Scanned(scanned) => store.set_steam_qr_scanned(scanned),
            Step::Answered => {
                // The codes have done their work; what follows takes a moment.
                self.sign_in_asked();
                self.set_sign_in_state(ui, shop, WINDOW);
            }
            Step::WindowInstead(why) => {
                self.toast(ui, &why, false);
                self.set_sign_in_state(ui, shop, WINDOW);
            }
        }
    }

    /// Stop waiting for a sign-in, closing the sign-in window if it is open.
    pub fn stop_sign_in(&self, ui: &AppWindow, shop: Shop) {
        self.next_sign_in(shop);
        sign_in::forget_hand_back(&self.dirs, shop);
        close_signin_window();
        self.set_sign_in_state(ui, shop, NONE);
    }

    /// Change what every Crumpet app shares, for a sign-in, and say why it could not be kept.
    fn save_shared(&self, ui: &AppWindow, change: &mut dyn FnMut(&mut Library)) -> crumpet_fetch::Result<()> {
        self.write_state(ui, |state| change(&mut state.shared)).map_err(Error::Unsupported)
    }

    /// Who is signed in, as the library now has it, wherever that is shown.
    fn show_who_is_signed_in(self: &Arc<Self>, ui: &AppWindow) {
        let shared = self.state().shared;
        *self.steam.write().unwrap() = shared.steam;
        *self.gog.write().unwrap() = shared.gog;
        *self.epic.write().unwrap() = shared.epic;
        self.share_gog_library();
        self.share_epic_library();
        self.refresh_settings(ui);
        self.refresh(ui);
    }

    /// What a finished sign-in leaves behind. Says whether somebody is signed in now.
    pub fn keep_sign_in(self: &Arc<Self>, ui: &AppWindow, way: Way, new: SignedIn) -> bool {
        let account = new.account.clone();
        let (shop, owned) = (account.shop(), account.owned());
        let had_key = self.steam_key_kept().is_some();
        let kept = match sign_in::keep(new, &self.dirs, &self.keeper, &|change| self.save_shared(ui, change)) {
            Ok(kept) => kept,
            Err(why) => {
                self.show_who_is_signed_in(ui);
                self.toast(ui, &shop.could_not(&why), true);
                return false;
            }
        };
        let site = format!("{}:", shop.site()); // (not shown)
        self.store_played.lock().unwrap().retain(|id, _| !id.starts_with(&site));
        let said = match shop {
            Shop::Steam => {
                // The key kept was another account's. Said in Settings, beside the sign-in,
                // where it stays to be read (the sign-in's own word takes the place of a
                // passing one).
                if kept.key_stays {
                    self.say_steam_key(ui, 5, "The Steam Web API key Crumpet Market made for the account signed in before is forgotten here. You can remove it on that account's Steam page for it.");
                } else if had_key && self.steam_key_kept().is_none() {
                    self.say_steam_key(ui, 0, "");
                }
                // Signed in just now: the next quiet look is a day away, and nothing is owed.
                self.note_steam_refreshed(crate::state::now_unix(), "ok");
                self.read_steam_playtime();
                trn(
                    "Signed in to Steam. {n} game or tool is in your library.",
                    "Signed in to Steam. {n} games and tools are in your library.",
                    owned,
                )
            }
            Shop::Gog => trn(
                "Signed in to GOG. {n} game is in your library.",
                "Signed in to GOG. {n} games are in your library.",
                owned,
            ),
            Shop::Epic => {
                *self.epic_asked.lock().unwrap() = Some(std::time::Instant::now());
                trn(
                    "Signed in to Epic. {n} game is in your library.",
                    "Signed in to Epic. {n} games are in your library.",
                    owned,
                )
            }
        };
        self.show_who_is_signed_in(ui);
        match account {
            Account::Steam(steam_account::Account { wishlist: Some(wishlist), .. }) => {
                self.bring_in_wishlist(SourceKind::Steam, wishlist.iter().map(u32::to_string).collect());
            }
            Account::Gog(_) => {
                self.name_gog_games();
                self.tell_gog_playtime();
            }
            Account::Steam(_) | Account::Epic(_) => {}
        }
        self.toast(ui, &said, false);
        self.page_after_sign_in(ui, shop.kind());
        match shop {
            // In Crumpet Market's own window: a key to keep the hours up to date can be had
            // from Steam's page there, on the person's word.
            Shop::Steam if way == Way::Window => self.offer_steam_key(ui),
            // What is on the wishlist there, now rather than at the next look.
            Shop::Gog => self.look_at_wishlists_now(),
            Shop::Steam | Shop::Epic => {}
        }
        true
    }

    /// After a sign-in that came to nothing, and at the start, for one Crumpet Market was
    /// closed in the middle of. (Another one that has begun since clears up after itself.)
    pub fn settle_sign_in(self: &Arc<Self>, ui: &AppWindow, shop: Shop) {
        if self.sign_in_state(ui, shop) != NONE || shop.signed_in(&self.state().shared) {
            return;
        }
        self.job(
            move |app| sign_in::came_to_nothing(shop, &app.dirs, &app.state_path.library, &SIGNIN_WINDOW),
            |app, ui, settled| {
                if let Err(why) = settled {
                    app.toast(ui, &why.to_string(), true);
                }
            },
        );
    }

    /// Forget an account on this device. The games that are here stay.
    pub fn sign_out(self: &Arc<Self>, ui: &AppWindow, shop: Shop) {
        self.next_sign_in(shop);
        if shop == Shop::Gog {
            self.gog_play.signed_out(&**self);
        }
        let save: sign_in::Save = &|change| self.save_shared(ui, change);
        let signed_out = match sign_in::sign_out(shop, &self.dirs, &self.keeper, &SIGNIN_WINDOW, save) {
            Ok(signed_out) => signed_out,
            Err(why) => {
                self.show_who_is_signed_in(ui);
                return self.toast(ui, &format!("Could not sign out: {why}"), true);
            }
        };
        // What the store said of the person's playing is let go of.
        let site = format!("{}:", shop.site()); // (not shown)
        self.store_played.lock().unwrap().retain(|id, _| !id.starts_with(&site));
        crate::achievements::clear_achievements_of(ui, &site);
        match shop {
            Shop::Steam => {
                let _ = std::fs::remove_file(self.dirs.config.join("steam-key-declined")); // (not shown)
                let _ = std::fs::remove_file(self.steam_refreshed_file());
                self.say_steam_key(ui, 0, "");
                // What the Steam app's own files on this device say is no sign-in's: read again.
                ui.global::<Store>().set_played(self.played_text(ui.global::<Store>().get_app().id.as_str()));
                self.read_steam_playtime();
            }
            Shop::Gog => self.gog_titles.lock().unwrap().clear(),
            Shop::Epic => *self.epic_asked.lock().unwrap() = None,
        }
        self.show_who_is_signed_in(ui);
        self.toast(ui, shop.signed_out_said(), false);
        // A key Crumpet Market had Steam make is taken away there, in the window, before the
        // window's session goes.
        if signed_out.revoke {
            self.revoke_steam_key(true);
        }
        self.job(
            move |app| sign_in::after_sign_out(signed_out, &app.dirs, &SIGNIN_WINDOW),
            |app, ui, cleared| {
                if let Err(why) = cleared {
                    app.toast(ui, &why.to_string(), true);
                }
                app.refresh_settings(ui);
            },
        );
    }

    /// Ask Epic again what the person owns, a few times a day: a game got on its site, this
    /// week's free one say, is then here to install. Quietly, whatever comes of it.
    pub(crate) fn ask_again_what_is_owned(self: &Arc<Self>) {
        let shop = Shop::Epic;
        if self.epic.read().unwrap().is_none()
            || self.epic_asked.lock().unwrap().is_some_and(|asked| asked.elapsed() < sign_in::OWNED_FOR)
        {
            return;
        }
        *self.epic_asked.lock().unwrap() = Some(std::time::Instant::now());
        let turn = self.sign_in_turn(shop);
        self.job(
            move |app| {
                let mut going = || app.sign_in_turn(shop) == turn;
                sign_in::owned_again(shop, app.catalog().http().as_ref(), &app.dirs, &app.keeper, &mut going)
            },
            move |app, ui, owned| match owned {
                Ok(Some(account)) if app.sign_in_turn(shop) == turn => {
                    let save: sign_in::Save = &|change| app.save_shared(ui, change);
                    if sign_in::keep_owned(account, save).unwrap_or(false) {
                        app.show_who_is_signed_in(ui);
                    }
                }
                Ok(_) => {}
                // Quiet, unless only the person can mend it.
                Err(why) if sign_in::sign_in_again(&why) => app.toast(ui, &why.to_string(), true),
                Err(why) => eprintln!("crumpet-market: Epic did not say what is owned: {why}"),
            },
        );
    }
}
