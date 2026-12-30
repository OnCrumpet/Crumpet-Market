//! Signing in to other services, to raise a limit (GitHub) or to mark what the person
//! already owns. (To Steam, GOG and Epic: see `signing_in`.)

use crate::i18n::tr;
use crate::pictures::code_image;
use crate::{App, AppWindow, Shell, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::Error;
use crumpet_fetch_accounts::phone::{FromPhone, Sent, What};
use crumpet_fetch_accounts::window::{SignInWindow, Titles};
use crumpet_fetch_install::install;
use crumpet_fetch_install::sign_in::{Shop, Way};
use slint::{ComponentHandle, SharedString};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// A store's sign-in window (Crumpet Fetch opens it, and has it closed again from here).
pub(crate) static SIGNIN_WINDOW: SignInWindow = SignInWindow::new();

/// The window's name for a store, as it settles its session.
const STEAM: &str = "steam"; // (not shown)
const GOG: &str = "gog"; // (not shown)
pub(crate) const EPIC: &str = "epic"; // (not shown)
pub(crate) const AMAZON: &str = "amazon"; // (not shown)

/// The accounts a game's page can ask the person to sign in to, as `page-sign-in` has them.
const STEAM_PAGE: i32 = 3;
const GOG_PAGE: i32 = 4;
const EPIC_PAGE: i32 = 5;

/// Clear a session that was signed out of, if one is still there.
pub(crate) fn settle_session(site: &str, session: &std::path::Path) -> crumpet_fetch::Result<()> {
    SIGNIN_WINDOW.settle(site, session)
}

/// Close the sign-in window, if one is open.
pub(crate) fn close_signin_window() {
    SIGNIN_WINDOW.close();
}

/// Show a store's sign-in page (`steam`, `gog`, `epic`, `amazon`) in the store's own small window and
/// wait for it to hand back its answer, or to be closed.
pub(crate) fn signin_window(site: &str, data_dir: &std::path::Path) -> crumpet_fetch::Result<Option<String>> {
    SIGNIN_WINDOW.ask_titled(site, data_dir, &window_titles(site))
}

/// What the window that shows `site`'s page is called, in the person's language: the
/// window is a program of its own and knows only English.
fn window_titles(site: &str) -> Titles {
    let store = match site {
        _ if site.contains("gog") => SourceKind::Gog.label(),
        _ if site.contains("epic") => SourceKind::Epic.label(),
        // (The account is one for all of Amazon, not for its games alone.)
        _ if site.contains("amazon") => "Amazon", // (not shown)
        _ => SourceKind::Steam.label(),
    };
    let named = |words: &str| tr(words).replacen("{}", store, 1);
    let posting = site.starts_with("post-"); // (not shown)
    let window = match site {
        _ if posting => named("Posting your review on {}"),
        _ if site.starts_with("steam-key-") => tr("Your Steam Web API key"), // (not shown)
        _ => named("Sign in to {}"),
    };
    let sign_in_first = if posting { named("Sign in to {} to post your review") } else { String::new() };
    Titles { window, sign_in_first }
}

/// What the account owns and how long each was played, as one line of the kind a
/// sign-in's window hands back: so that both ways are taken the same way.
fn serde_line(account: &crumpet_fetch_accounts::steam_account::Account) -> String {
    let mut line = serde_json::json!({ "steamid": account.steamid, "owned": account.owned, "played": account.played });
    if let Some(wishlist) = &account.wishlist {
        line["wishlist"] = serde_json::json!(wishlist);
    }
    line.to_string()
}

/// How asking Crumpet Browser to sign the person in to Amazon went.
pub(crate) enum ViaBrowser {
    /// Not a TV: it was not asked.
    NotTried,
    /// It answered: a code, a no, or (never saying it was asked) that it is too old.
    Answered(crumpet_fetch_accounts::gog_account::HandedBack),
    /// It is not here, and installing it needs the PIN nobody was asked for.
    NeedsPin,
    /// It could not be fetched or started, and why.
    Failed(String),
}

impl ViaBrowser {
    /// Why the sign-in window opens instead, where Crumpet Browser could not be asked.
    pub(crate) fn why_not(&self) -> Option<String> {
        match self {
            ViaBrowser::NeedsPin => Some("Crumpet Browser, which a remote can drive, is not on this device, and installing it needs the device's PIN. The sign-in window is opening instead.".to_string()),
            ViaBrowser::Failed(e) => Some(format!("Crumpet Browser could not be used to sign in ({e}). The sign-in window is opening instead.")),
            ViaBrowser::NotTried | ViaBrowser::Answered(_) => None,
        }
    }
}

impl App {
    /// Sign in to GitHub with a code: show it, then wait for the person to enter it at
    /// GitHub. The token that comes back is kept exactly like a pasted one.
    /// The keyrings this system can install, its own desktop's first.
    pub(crate) fn keyrings_to_offer(&self) -> Vec<crumpet_fetch::model::AppSummary> {
        let catalog = self.catalog();
        let mut apps = crumpet_fetch_accounts::secrets::keyring_apps(
            &catalog.active_sources(),
            &self.platform.read().unwrap(),
            self.plasma,
        );
        // What each is, in the person's language.
        apps.iter_mut().for_each(|app| app.summary = crate::text::l(&app.summary).to_string());
        apps
    }

    /// From the note that sign-ins are kept in a file: the keyrings to choose from,
    /// shown as a search's results are.
    pub fn find_keyring(self: &Arc<Self>, ui: &AppWindow) {
        let apps = self.keyrings_to_offer();
        if apps.is_empty() {
            return;
        }
        let store = ui.global::<Store>();
        *self.pinned.lock().unwrap() = None;
        *self.kind_filter.lock().unwrap() = None;
        *self.result_filter.lock().unwrap() = None;
        *self.browsing.lock().unwrap() = None;
        self.search_generation.fetch_add(1, Ordering::SeqCst);
        self.close_details(ui);
        store.set_query(SharedString::new());
        store.set_search_error(SharedString::new());
        store.set_page(1);
        let outcome = crumpet_fetch::catalog::SearchOutcome { apps, ..Default::default() };
        self.show_search(ui, "", &outcome, false);
        store.set_search_note(crate::text::l(
            "Keyring apps for this system. Crumpet Market uses one the next time it starts.",
        ));
    }

    /// The same from wherever GitHub's limit was met (Home, an app's page): the code to
    /// enter is shown in Settings, so that is where the person is taken. Pressed again
    /// while a code waits, that code stays the one to enter.
    pub(crate) fn github_signin_shown(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_page() != 3 || store.get_details_open() {
            self.show_settings(ui, 4, 4);
        }
        if store.get_signin_state() == 0 {
            self.github_signin(ui);
        }
    }

    pub fn github_signin(self: &Arc<Self>, ui: &AppWindow) {
        self.github_signin_for(ui, false)
    }

    /// The same, asking GitHub also for leave to write in the person's name when
    /// `writes`: only ever at the moment they ask Crumpet Market to file something for them
    /// (see `same`), which is then sent as soon as the leave is given.
    pub(crate) fn github_signin_for(self: &Arc<Self>, ui: &AppWindow, writes: bool) {
        use crumpet_fetch_accounts::github_login::{self, Poll};
        let scope = if writes { github_login::WRITES } else { "" };
        let generation = self.signin_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let store = ui.global::<Store>();
        store.set_signin_code(SharedString::new());
        store.set_signin_state(1);
        self.job(
            move |app| github_login::start_for(app.catalog().http().as_ref(), scope),
            move |app, ui, started| {
                let store = ui.global::<Store>();
                if app.signin_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let code = match started {
                    Ok(code) => code,
                    Err(e) => {
                        store.set_signin_state(0);
                        app.toast(ui, &format!("Could not start signing in: {e}"), true);
                        return;
                    }
                };
                store.set_signin_code(code.user_code.as_str().into());
                store.set_signin_picture(code_image(&code.verification_uri));
                app.sign_in_shown();
                store.set_signin_state(2);
                app.job(
                    move |app| {
                        let http = app.catalog().http();
                        let started = std::time::Instant::now();
                        let mut interval = code.interval;
                        loop {
                            // Wait in short steps, so cancelling is noticed promptly.
                            let wait_until = std::time::Instant::now() + std::time::Duration::from_secs(interval);
                            while std::time::Instant::now() < wait_until {
                                if app.signin_generation.load(Ordering::SeqCst) != generation {
                                    return Ok(None);
                                }
                                std::thread::sleep(std::time::Duration::from_millis(200));
                            }
                            if app.signin_generation.load(Ordering::SeqCst) != generation {
                                return Ok(None);
                            }
                            match github_login::poll(http.as_ref(), &code)? {
                                Poll::Done(token) => return Ok(Some(token)),
                                Poll::Pending => {}
                                Poll::SlowDown(seconds) => interval = seconds,
                                Poll::Denied => {
                                    return Err(Error::Unsupported("Signing in was declined at GitHub.".into()))
                                }
                                Poll::Expired => {
                                    return Err(Error::Unsupported(
                                        "The code ran out before it was entered. Try again.".into(),
                                    ))
                                }
                            }
                            if started.elapsed().as_secs() > code.expires_in.max(60) {
                                return Err(Error::Unsupported(
                                    "The code ran out before it was entered. Try again.".into(),
                                ));
                            }
                        }
                    },
                    move |app, ui, outcome: crumpet_fetch::Result<Option<String>>| {
                        if app.signin_generation.load(Ordering::SeqCst) != generation {
                            return;
                        }
                        let store = ui.global::<Store>();
                        store.set_signin_state(0);
                        store.set_signin_code(SharedString::new());
                        match outcome {
                            Ok(Some(token)) => {
                                app.update_state(ui, |state| {
                                    state.sign_ins.github_token = token;
                                    state.settings.github_writes = writes;
                                });
                                app.rebuild_catalog();
                                app.refresh_settings(ui);
                                app.toast(ui, "Signed in to GitHub", false);
                                // What the person was sending when they were asked.
                                if writes && store.get_same_state() == crate::same::ASKING {
                                    app.same_send(ui);
                                }
                                if writes && store.get_vote_state() == crate::recipes::ASKING_LEAVE {
                                    app.vote(ui, store.get_vote_works());
                                }
                            }
                            Ok(None) => {}
                            Err(e) => app.toast(ui, &e.to_string(), true),
                        }
                    },
                );
            },
        );
    }

    /// Does the signed-in Steam account own this app?
    pub fn owns(&self, id: &AppId) -> bool {
        match id.source {
            SourceKind::Steam => self.steam.read().unwrap().as_ref().is_some_and(|account| account.owns_key(&id.key)),
            SourceKind::Gog => self.gog.read().unwrap().as_ref().is_some_and(|account| account.owns_key(&id.key)),
            SourceKind::Epic => self.epic.read().unwrap().as_ref().is_some_and(|account| account.owns_key(&id.key)),
            SourceKind::Amazon => self.amazon.read().unwrap().as_ref().is_some_and(|account| account.owns_key(&id.key)),
            _ => false,
        }
    }

    /// Is this store's sign-in offered on this device, and nobody signed in to it?
    fn asks_to_sign_in(&self, store: &Store, kind: SourceKind) -> bool {
        match kind {
            SourceKind::Steam => !self.lacks_steam() && self.steam.read().unwrap().is_none(),
            SourceKind::Gog => store.get_gog_available() && self.gog.read().unwrap().is_none(),
            SourceKind::Epic => store.get_epic_available() && self.epic.read().unwrap().is_none(),
            _ => false,
        }
    }

    /// Which account a game's page asks the person to sign in to (`page-sign-in`). Whether
    /// they own it is known only through that: "Get it on GOG · $8.99" could be a game they
    /// have had for years, and signed in, GOG's and Epic's are installed from the page.
    pub fn sign_in_for(&self, store: &Store, details: &crumpet_fetch::model::AppDetails) -> i32 {
        let app = &details.summary;
        let page = match app.id.source {
            // (One that costs nothing is installed through Steam by whoever asks.)
            SourceKind::Steam if app.price.as_deref().is_some_and(|p| p.chars().any(|c| c.is_ascii_digit())) => {
                STEAM_PAGE
            }
            SourceKind::Gog => GOG_PAGE,
            SourceKind::Epic => EPIC_PAGE,
            _ => return 0,
        };
        // Here already, or nothing of it runs here: owning it would change nothing.
        let here = !store.get_installed_version().is_empty() || store.get_can_open();
        let runs = details.release.as_ref().is_some_and(|release| !release.options.is_empty());
        if runs && !here && self.asks_to_sign_in(store, app.id.source) {
            page
        } else {
            0
        }
    }

    /// Sign in to the store the open page is of; or, while that is waited for, stop.
    /// The page stays where it is, and is looked up again once somebody is signed in.
    pub fn page_sign_in(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let waiting = store.get_page_sign_in_state() != 0;
        // "Stop waiting" takes the place of "Sign in", and the other way round: the second
        // press of a double one was for the first, and undid it unseen.
        if self.sign_in_just_asked() {
            return;
        }
        self.sign_in_asked();
        // On a TV, the screen with every way there is to sign in.
        let tv = store.get_shell() == Shell::Tv;
        match store.get_page_sign_in() {
            // (Elsewhere there are two ways, and what each reads: Settings has them.)
            STEAM_PAGE if !tv => self.show_settings(ui, 4, 9),
            page => {
                let shop = match page {
                    STEAM_PAGE => Shop::Steam,
                    GOG_PAGE => Shop::Gog,
                    EPIC_PAGE => Shop::Epic,
                    _ => return,
                };
                match waiting {
                    true => self.stop_sign_in(ui, shop),
                    false => self.sign_in_to(ui, shop.kind()),
                }
            }
        }
    }

    /// Somebody has just signed in to this store: an open page of one of its games, which
    /// was looked up for nobody, is looked up again. A game they own can now be installed.
    pub(crate) fn page_after_sign_in(self: &Arc<Self>, ui: &AppWindow, kind: SourceKind) {
        let store = ui.global::<Store>();
        if !store.get_details_open() || (store.get_page_sign_in() == 0 && !store.get_details_loading()) {
            return;
        }
        let id = self.current.lock().unwrap().id.clone();
        if AppId::parse(&id).is_some_and(|id| id.source == kind) {
            self.switch_source(ui, &id);
        }
    }

    /// Learn the names of what the GOG account owns, for the Library's list of the
    /// person's games that are not installed yet. Asked of GOG's public listing,
    /// without the person's sign-in, and kept in the cache: asked once per game.
    pub(crate) fn name_gog_games(self: &Arc<Self>) {
        let Some(owned) = self.gog.read().unwrap().as_ref().map(|account| account.owned.clone()) else { return };
        let generation = self.gog_play.keys.sign_in();
        self.job(
            move |app| {
                let kept = app.dirs.cache.join("gog-owned.json");
                let still = || app.gog_play.keys.sign_in() == generation;
                crumpet_fetch::gog_titles::of(app.catalog().http().as_ref(), &kept, &owned, &still)
            },
            move |app, ui, titles| {
                // Signed out, or in as someone else, meanwhile: not theirs to show.
                if app.gog_play.keys.sign_in() != generation || app.gog.read().unwrap().is_none() {
                    return;
                }
                *app.gog_titles.lock().unwrap() = titles;
                app.refresh(ui);
                app.load_pictures(ui);
            },
        );
    }

    /// The whole screen is about to show a sign-in's codes: none yet.
    pub(crate) fn phone_sheet(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_phone_picture(slint::Image::default());
        store.set_phone_code(SharedString::new());
        store.set_phone_page(
            crumpet_fetch_accounts::sealed::PAGE.trim_start_matches("https://").trim_end_matches('/').into(),
        ); // (not shown)
        store.set_phone_unreachable(false);
        self.sign_in_shown();
    }

    /// Wait for a sign-in done on another device, showing its codes meanwhile. `None` where
    /// it was called off (`going` says no). Called off the interface's thread.
    pub(crate) fn phones_answer(&self, what: What, going: &dyn Fn() -> bool) -> crumpet_fetch::Result<Option<String>> {
        let waiting = self.phone_codes(what, going);
        let started = std::time::Instant::now();
        // Only what this TV's own key sealed is taken for an answer. Anything else that
        // arrives (made up by someone who saw the address go by) is passed over, a few
        // times, and the real one waited for.
        let mut made_up = 0;
        while going() {
            match waiting.as_ref().and_then(FromPhone::take) {
                Some(Sent::Answer(answer)) => return Ok(Some(answer)),
                Some(Sent::MadeUp) => {
                    made_up += 1;
                    if made_up >= 20 {
                        return Err(Error::Unsupported(
                            "What came from your phone was not sealed for this device. Scan the code again.".into(),
                        ));
                    }
                    continue;
                }
                None => {}
            }
            // The page answers for ten minutes; so long is waited, unless the person stops
            // it first. (Under test a stand-in plays the phone, and is given a moment.)
            let patience = std::time::Duration::from_secs(if self.inline { 5 } else { 600 });
            if started.elapsed() > patience {
                return Err(Error::Unsupported("Nothing came from your phone. Try again.".into()));
            }
            std::thread::sleep(std::time::Duration::from_millis(if self.inline { 20 } else { 300 }));
        }
        Ok(None)
    }

    /// Start answering another device, and show the codes that lead to it. `None` where
    /// none could: that is said on screen, where signing in on the TV itself is still offered.
    fn phone_codes(&self, what: What, going: &dyn Fn() -> bool) -> Option<FromPhone> {
        // The page the TV answers with itself says only where to look and that it worked.
        let look = crate::i18n::tr("Scan the code on your TV to sign in.");
        let done = crate::i18n::tr("Sent. Look at your TV.");
        let waiting = FromPhone::start(what, crate::i18n::language(), &look, &done).ok();
        if !going() {
            return None;
        }
        let address = waiting.as_ref().map(|waiting| waiting.address().to_string()).unwrap_or_default();
        let code = waiting.as_ref().and_then(|waiting| waiting.code()).unwrap_or_default().to_string();
        let (shown, unreachable) = (address.clone(), waiting.is_none());
        self.on_ui(move |ui| {
            let store = ui.global::<Store>();
            store.set_phone_code(code.as_str().into());
            store.set_phone_unreachable(unreachable);
            if !shown.is_empty() {
                store.set_phone_picture(code_image(&shown));
            }
        });
        if let Some(scanned) = self.scanned.as_ref().filter(|_| !address.is_empty()) {
            scanned(&address);
        }
        waiting
    }

    /// Do this on the interface's thread, soon (at once where there is only that one).
    pub(crate) fn on_ui(&self, what: impl FnOnce(&AppWindow) + Send + 'static) {
        match self.inline {
            true => {
                if let Some(ui) = self.ui.upgrade() {
                    what(&ui);
                }
            }
            false => {
                let _ = self.ui.upgrade_in_event_loop(move |ui| what(&ui));
            }
        }
    }

    /// A sign-in fills the TV's screen from now on.
    pub(crate) fn sign_in_shown(&self) {
        self.sign_in_asked();
        self.let_go_of_browser();
    }

    /// The browser that an earlier sign-in was being fetched for is waited for no more: a
    /// download that hangs must not hold up the next sign-in.
    fn let_go_of_browser(&self) {
        self.browser_turn.fetch_add(1, Ordering::SeqCst);
        self.on_ui(|ui| ui.global::<Store>().set_sign_in_fetching(false));
    }

    /// What a press does to a sign-in has just changed.
    pub(crate) fn sign_in_asked(&self) {
        *self.sign_in_since.lock().unwrap() = Some(std::time::Instant::now());
    }

    /// Was a sign-in asked for so short a time ago that this press may still be of that one?
    fn sign_in_just_asked(&self) -> bool {
        self.sign_in_since.lock().unwrap().is_some_and(|since| since.elapsed().as_millis() < 700)
    }

    /// "Sign in on this TV", from the screen with the codes: the same store's sign-in in
    /// Crumpet Browser, which a remote can drive. GitHub's and an added store's codes stay
    /// good there; the others' are let go of.
    pub fn sign_in_here(self: &Arc<Self>, ui: &AppWindow) {
        // The press that brought the screen up, held a little long, is not an answer to it.
        if !self.inline && self.sign_in_just_asked() {
            return;
        }
        // (And a second one here is not for the page that comes back from under it.)
        self.sign_in_asked();
        let store = ui.global::<Store>();
        if store.get_signin_state() == 2 {
            self.open_on_tv(ui, "https://github.com/login/device".into());
        } else if store.get_store_signin_state() == 2 {
            self.open_on_tv(ui, store.get_store_signin_whole().into());
        } else if let Some(shop) = self.shop_with_codes(ui) {
            self.sign_in_on_page(ui, shop);
        } else if store.get_amazon_state() == 3 {
            self.amazon_signin(ui);
        }
    }

    /// Back, on that screen.
    pub fn sign_in_stop(self: &Arc<Self>, ui: &AppWindow) {
        self.let_go_of_browser();
        let store = ui.global::<Store>();
        // (Also while GitHub is still being asked for its code.)
        if store.get_signin_state() != 0 {
            self.github_cancel(ui);
        } else if store.get_store_signin_state() == 2 {
            self.stop_store_signin(ui);
        } else if let Some(shop) = self.shop_with_codes(ui) {
            self.stop_sign_in(ui, shop);
        } else if store.get_amazon_state() == 3 {
            self.amazon_cancel(ui);
        }
    }

    /// Open a page a remote can be used on: in Crumpet Browser, fetched first where it is
    /// not here, on a TV that runs it; elsewhere in what opens pages there.
    fn open_on_tv(self: &Arc<Self>, ui: &AppWindow, url: String) {
        let store = ui.global::<Store>();
        if store.get_sign_in_fetching() {
            return;
        }
        let there = install::find_tv_browser(&self.dirs).is_some();
        if there || !self.opens_sites_in_browser() {
            return self.open_address(ui, &url);
        }
        // Installing is behind the PIN where one is set, and nobody was asked for it here.
        if self.needs_pin_to_install("") {
            return self.toast(ui, "On a TV this opens in Crumpet Browser, a browser for TVs. Installing it needs this device's PIN: open Crumpet Browser's page and install it there, or use your phone.", true);
        }
        // Back ends the sign-in, and with it this download and what would open after it.
        let turn = self.browser_turn.fetch_add(1, Ordering::SeqCst) + 1;
        store.set_sign_in_fetching(true);
        self.job(
            move |app| {
                let going = || app.browser_turn.load(Ordering::SeqCst) == turn;
                let begun = std::time::Instant::now();
                loop {
                    let fetched = app.ensure_browser(&mut |_, _| going()).map(|_| ());
                    // One stopped a moment ago holds the file until its last question to the
                    // network ends (half a minute at most): waited for, not taken for another
                    // app's.
                    let held =
                        matches!(&fetched, Err(e) if e.to_string().contains(crumpet_fetch::http::ALREADY_COMING));
                    if !held || !going() || begun.elapsed().as_secs() > 40 {
                        return fetched;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            },
            move |app, ui, fetched| {
                app.record_fetched(ui);
                if app.browser_turn.load(Ordering::SeqCst) != turn {
                    return;
                }
                let store = ui.global::<Store>();
                store.set_sign_in_fetching(false);
                // (Done meanwhile from another device.)
                let waiting = store.get_signin_state() == 2 || store.get_store_signin_state() == 2;
                if !waiting {
                    return;
                }
                match fetched {
                    Ok(()) => app.open_address(ui, &url),
                    Err(e) => app.toast(ui, &e.to_string(), true),
                }
            },
        );
    }

    /// Sign in to a store the way this layout does it: with the codes on a TV, in a window
    /// of the store's elsewhere.
    pub(crate) fn sign_in_to(self: &Arc<Self>, ui: &AppWindow, kind: SourceKind) {
        let on_tv = ui.global::<Store>().get_shell() == Shell::Tv;
        match (kind, on_tv) {
            (SourceKind::GitHub, _) => self.github_signin_shown(ui),
            (SourceKind::Amazon, true) => self.amazon_signin_phone(ui),
            (SourceKind::Amazon, false) => self.amazon_signin(ui),
            (kind, on_tv) => match Shop::of(kind) {
                Some(shop) if on_tv => self.sign_in(ui, shop, Way::Elsewhere),
                Some(shop) => self.sign_in_on_page(ui, shop),
                None => {}
            },
        }
    }

    /// Tell the catalog which GOG games the person owns, so that it offers their
    /// installers: after signing in or out, at the start, and whenever the catalog is
    /// made anew.
    pub(crate) fn share_gog_library(&self) {
        let owned = self.gog.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
        self.catalog().set_gog_owned(owned);
    }

    /// Before a game from the person's GOG library is installed: GOG's lasting key is
    /// swapped for a working one, the new lasting key is kept in place of the old
    /// (GOG gives a new one each time, and the old stops working), and the working
    /// one is lent to the install. Whoever calls takes it back when the install is
    /// over (`gog_account::take_back`).
    pub(crate) fn lend_gog_key(&self) -> crumpet_fetch::Result<()> {
        if self.gog.read().unwrap().is_none() {
            return Err(crumpet_fetch_install::said::sign_in_to_gog());
        }
        // An install may go on for most of the hour a key is good for: it gets one
        // that is new, or nearly.
        let access = self.gog_working_key(std::time::Duration::from_secs(5 * 60), true)?;
        crumpet_fetch_accounts::gog_account::lend(&access);
        Ok(())
    }

    /// GOG's working key for the account, good for an hour: the one had no longer
    /// ago than `no_older_than`, or else a new one (see `GogPlay::working`).
    pub(crate) fn gog_working_key(
        &self,
        no_older_than: std::time::Duration,
        for_an_install: bool,
    ) -> crumpet_fetch::Result<String> {
        let working = self.gog_play.working(self, no_older_than)?;
        // Where the lasting key that came with it could not be kept, the person is in
        // truth signed out: the install they asked for goes ahead with the working key
        // in hand, and they are told, not left to find out.
        if let Some(e) = working.not_kept.filter(|_| for_an_install) {
            crumpet_fetch_install::install::journal::note(format!(
                "Your GOG sign-in could not be kept ({e}). This install goes on; sign in to GOG again in Settings before the next."
            ));
        }
        Ok(working.access)
    }

    /// Ask Crumpet Browser to sign the person in to a store (which one, `args` says) and
    /// hand back the one-time code the store's page ends with, in the file `name`. Crumpet Browser asks the person first, in its own words. That
    /// Crumpet Browser cannot be had or used (no such thing on this system, nothing to
    /// fetch it with, an error starting it) is an answer too, not a failed sign-in.
    pub(crate) fn ask_browser(
        &self,
        name: &str,
        args: &dyn Fn(&std::path::Path) -> Vec<String>,
        going: &dyn Fn() -> bool,
    ) -> ViaBrowser {
        use crumpet_fetch_accounts::gog_account;
        // Installing is behind the PIN where one is set, and nobody was asked for it here.
        if install::find_tv_browser(&self.dirs).is_none() && self.needs_pin_to_install("") {
            return ViaBrowser::NeedsPin;
        }
        let asked = (|| -> crumpet_fetch::Result<gog_account::HandedBack> {
            let browser = self.ensure_browser(&mut |_, _| going())?;
            // The answer comes back as a file only this user can read, removed once read.
            let dir = self.dirs.cache.join("hand-back");
            std::fs::create_dir_all(&dir)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
            }
            let file = dir.join(name);
            self.forget_hand_back(name);
            (self.runner)(&browser.program, &browser.args_writing(&args(&file), &dir))?;
            // A Crumpet Browser that knows the request says so as soon as it has started.
            // (Under test nothing is started, and nothing is waited for.)
            let understood_within = std::time::Duration::from_millis(if self.inline { 150 } else { 25_000 });
            gog_account::await_hand_back(&file, understood_within, std::time::Duration::from_secs(600), going)
        })();
        self.forget_hand_back(name);
        match asked {
            Ok(answer) => ViaBrowser::Answered(answer),
            // Stopped by the person while Crumpet Browser was being fetched: a no.
            Err(Error::Cancelled) => ViaBrowser::Answered(gog_account::HandedBack::Declined),
            Err(e) => ViaBrowser::Failed(e.to_string()),
        }
    }

    /// Remove what a hand-back from Crumpet Browser may have left: its answer (a
    /// one-time code) and the mark that said it was asked. Done before asking, after
    /// the answer is read, when the person stops waiting, and on signing out: a
    /// Crumpet Browser that answers late, to nobody, must not leave a code lying there.
    pub(crate) fn forget_hand_back(&self, name: &str) {
        let dir = self.dirs.cache.join("hand-back");
        let _ = std::fs::remove_file(dir.join(name));
        let _ = std::fs::remove_file(dir.join(format!("{name}.asked")));
    }

    /// Where the sign-in window keeps its session with Steam, and with GOG.
    pub(crate) fn steam_session(&self) -> std::path::PathBuf {
        self.dirs.config.join("steam-session") // (not shown)
    }

    pub(crate) fn gog_session(&self) -> std::path::PathBuf {
        self.dirs.config.join("gog-session") // (not shown)
    }

    pub(crate) fn epic_session(&self) -> std::path::PathBuf {
        self.dirs.config.join("epic-session") // (not shown)
    }

    pub(crate) fn amazon_session(&self) -> std::path::PathBuf {
        self.dirs.config.join("amazon-session") // (not shown)
    }

    /// Signed out of a store: the window's own session with it goes too. Noted at once,
    /// so that nobody is shown it again, and cleared in a job of its own: on Windows the
    /// window's web engine holds its files for a moment after it is gone, and on a Mac
    /// they are not in the folder at all.
    pub(crate) fn sign_window_out(self: &Arc<Self>, site: &'static str, session: std::path::PathBuf) {
        SIGNIN_WINDOW.sign_out(&session);
        self.settle_window(site, session);
    }

    fn settle_window(self: &Arc<Self>, site: &'static str, session: std::path::PathBuf) {
        self.job(
            move |_| settle_session(site, &session),
            |app, ui, settled| {
                if let Err(e) = settled {
                    app.toast(ui, &e.to_string(), true);
                }
                app.refresh_settings(ui);
            },
        );
    }

    /// Steam's session, as [`App::remove_steam_key`] is done with it.
    pub(crate) fn sign_steam_window_out(self: &Arc<Self>) {
        self.sign_window_out(STEAM, self.steam_session());
    }

    /// At start: what an earlier signing out could not finish before the app was closed.
    pub(crate) fn settle_signed_out(self: &Arc<Self>, ui: &AppWindow) {
        let sessions = [
            (STEAM, self.steam_session()),
            (GOG, self.gog_session()),
            (EPIC, self.epic_session()),
            (AMAZON, self.amazon_session()),
        ];
        for (site, session) in sessions {
            self.settle_window(site, session);
        }
        self.settle_owed_revoke(ui);
    }

    /// What Steam said of the account, asked again unseen: what it owns, kept with the
    /// settings, and how long each game was played, kept apart, in a file of its own on this
    /// device. Where Steam was slow to answer that part, the times there were stay.
    fn take_steam_account(self: &Arc<Self>, ui: &AppWindow, account: crumpet_fetch_accounts::steam_account::Account) {
        if !account.played.is_empty() {
            let _ = crumpet_fetch_accounts::steam_played::keep(&self.steam_played_file(), &account.played);
        }
        self.store_played.lock().unwrap().retain(|id, _| !id.starts_with("steam:"));
        self.read_steam_playtime();
        let wishlist = account.wishlist.clone();
        *self.steam.write().unwrap() = Some(account.clone());
        self.update_state(ui, |state| state.steam = Some(account));
        self.refresh_settings(ui);
        self.refresh(ui);
        // What is new on the wishlist, where Steam said (after what is owned is known,
        // so that a game bought is not brought).
        if let Some(wishlist) = wishlist {
            self.bring_in_wishlist(SourceKind::Steam, wishlist.iter().map(u32::to_string).collect());
        }
    }

    /// Where it is noted when Steam was last asked again unseen, and what came of it:
    /// "ok", "nobody" (Steam no longer knew the sign-in), or "asked" (no answer).
    pub(crate) fn steam_refreshed_file(&self) -> std::path::PathBuf {
        self.dirs.config.join("steam-refreshed")
    }

    pub(crate) fn note_steam_refreshed(&self, at: u64, outcome: &str) {
        let _ = std::fs::write(self.steam_refreshed_file(), format!("{at} {outcome}"));
    }

    pub(crate) fn steam_refreshed(&self) -> Option<(u64, String)> {
        let text = std::fs::read_to_string(self.steam_refreshed_file()).ok()?;
        let (at, outcome) = text.trim().split_once(' ')?;
        Some((at.parse().ok()?, outcome.to_string()))
    }

    /// Ask Steam again, with nothing on screen, for what the account owns and how
    /// long each game was played: as the browser sign-in did, in the same window, now
    /// unseen and still signed in. About once a day, and only where the person signed
    /// in that way on this device (the window keeps Steam's session in its own
    /// folder). No key reaches Crumpet Market: the window asks, and hands on numbers.
    ///
    /// Where Steam no longer knows the sign-in, Settings says so, and nothing else is
    /// shown: the hours stay as they were.
    pub fn refresh_steam_quietly(self: &Arc<Self>, ui: &AppWindow) {
        const EVERY: u64 = 20 * 60 * 60;
        let session = self.steam_session();
        let Some(steamid) = self.steam.read().unwrap().as_ref().map(|account| account.steamid.clone()) else { return };
        // With a key kept, Steam is asked with it (see `steam_key`); else, the window's
        // own session, where the person signed in that way.
        let keyed = self.steam_key_kept().is_some() && self.steam_key_account().as_deref() == Some(steamid.as_str());
        if !(keyed || session.is_dir()) || ui.global::<Store>().get_steam_state() != 0 {
            return;
        }
        let now = crate::state::now_unix();
        if self.steam_refreshed().is_some_and(|(at, _)| now.saturating_sub(at) < EVERY) {
            return;
        }
        // Noted before asking: a window that cannot be made is not tried again
        // every quarter of an hour.
        self.note_steam_refreshed(now, "asked");
        let generation = self.steam_generation.load(Ordering::SeqCst);
        self.job(
            {
                let steamid = steamid.clone();
                move |app| {
                    if keyed {
                        if let Some(key) = app.keeper.take(crumpet_fetch_accounts::secrets::STEAM_KEY) {
                            let http = app.catalog().http();
                            match crumpet_fetch_accounts::steam_qr::owned_with_key(http.as_ref(), &key, &steamid) {
                                Ok(account) => {
                                    let before = app.steam.read().unwrap().clone();
                                    return Ok(Some(serde_line(&account.keeping_what_was_owned(before.as_ref()))));
                                }
                                // Steam no longer takes the key (taken away on its page, say):
                                // the window's way, where there is one, and said in Settings.
                                Err(Error::Status { code: 401 | 403, .. }) => {
                                    app.key_refused.store(true, Ordering::SeqCst);
                                }
                                Err(e) => return Err(e),
                            }
                        }
                    }
                    if !session.is_dir() {
                        return Err(Error::Cancelled);
                    }
                    (app.signin)("steam-refresh", &session)
                }
            },
            move |app, ui, answer: crumpet_fetch::Result<Option<String>>| {
                // Signed out, or in again, meanwhile: this answer is not theirs.
                if app.steam_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                // Steam no longer took the key: forgotten and said, however the window's
                // way went (or whether there was one).
                if app.key_refused.swap(false, Ordering::SeqCst) {
                    app.say_key_refused(ui);
                }
                match answer {
                    Ok(Some(line)) => {
                        // Only the same account's word: the window's session could be
                        // someone else's after a sign-in another way.
                        let Some(account) =
                            crumpet_fetch_accounts::steam_account::parse(&line).filter(|a| a.steamid == steamid)
                        else {
                            return;
                        };
                        app.note_steam_refreshed(now, "ok");
                        app.take_steam_account(ui, account);
                    }
                    Ok(None) => {
                        app.note_steam_refreshed(now, "nobody");
                        app.refresh_settings(ui);
                    }
                    // Started a sign-in meanwhile, or no window could be made: another time.
                    Err(Error::Cancelled) => {
                        let _ = std::fs::remove_file(app.steam_refreshed_file());
                    }
                    Err(_) => {}
                }
            },
        );
    }

    /// Steam no longer took the key kept: said in Settings, and the key forgotten.
    fn say_key_refused(self: &Arc<Self>, ui: &AppWindow) {
        self.keeper.forget(crumpet_fetch_accounts::secrets::STEAM_KEY);
        let _ = std::fs::remove_file(self.steam_key_marker());
        let store = ui.global::<Store>();
        store.set_steam_key_state(5);
        store.set_steam_key_note(crate::text::l("Steam no longer takes the key Crumpet Market kept, so it is forgotten. Your hours are still brought up to date each day while Steam keeps you signed in here."));
    }

    /// Stop waiting for a sign-in.
    pub fn github_cancel(&self, ui: &AppWindow) {
        self.signin_generation.fetch_add(1, Ordering::SeqCst);
        let store = ui.global::<Store>();
        store.set_signin_state(0);
        store.set_signin_code(SharedString::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title is all that says whose page the window shows, so it never names another store.
    #[test]
    fn a_sign_in_window_is_named_after_its_own_store() {
        for (site, store) in [("steam", "Steam"), ("gog", "GOG"), ("epic", "Epic Games"), ("amazon", "Amazon")] {
            assert!(window_titles(site).window.contains(store), "{site}: {}", window_titles(site).window);
        }
    }
}
