//! Stores the person adds: one box takes the address of any kind there is, says what
//! was found there and asks, and one list has them all. What each kind is and how it is
//! checked is Crumpet Fetch's (`crumpet_fetch::stores`); this shows it.

use crate::gate::{AfterPlainHttp, Guarded};
use crate::i18n;
use crate::pictures::code_image;
use crate::state::{AddedRepository, FlatpakStore, OwnSource};
use crate::text::l;
use crate::{App, AppWindow, LinkRow, Store, StoreRow};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::source::live::AddedStore;
use crumpet_fetch::stores::{Accepted, Have, Offer};
use crumpet_fetch::told::Told;
use crumpet_fetch::{source, Error, Result};
use crumpet_fetch_accounts::store_account;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What tells a Flatpak store's row from the others, whose id is their address.
pub(crate) const FLATPAK: &str = "flatpak:"; // (not shown)

/// An added store that has accounts, and the person's there.
#[derive(Clone)]
pub struct Account {
    store: AddedStore,
    signed_in: bool,
    /// What the store calls the person, where it says.
    who: String,
    /// The apps they bought there.
    owned: BTreeSet<String>,
}

impl App {
    pub(crate) fn stores_had(&self) -> Have {
        let settings = self.state().settings;
        Have {
            lists: settings.own_sources.iter().map(OwnSource::for_fetch).collect(),
            flatpaks: settings.flatpak_stores.iter().map(FlatpakStore::for_fetch).collect(),
        }
    }

    /// The person pasted a store's address: fetch and check what is there, and ask
    /// whether to add it. A reason not to is shown under the box, and stays there.
    pub fn look_at_store(self: &Arc<Self>, ui: &AppWindow, text: &str) {
        let (text, have) = (text.trim().to_string(), self.stores_had());
        let store = ui.global::<Store>();
        if text.is_empty() || store.get_store_looking() {
            return;
        }
        store.set_store_refused(SharedString::new());
        store.set_store_looking(true);
        let address = text.clone();
        self.job(
            move |app| app.catalog().look_at_store(&address, &have),
            move |app, ui, looked| {
                ui.global::<Store>().set_store_looking(false);
                match looked {
                    Ok(offer) => app.when_answered(ui, move |app, ui| app.offer_store(ui, offer)),
                    Err(Error::PlainHttp { url, host }) => {
                        let then = AfterPlainHttp::Store(text.clone());
                        app.when_answered(ui, move |app, ui| app.ask_plain_http(ui, &url, &host, None, then))
                    }
                    Err(e) => {
                        let text = text.clone();
                        app.store_needs(ui, &e, move |app, ui| app.look_at_store(ui, &text));
                    }
                }
            },
        );
    }

    /// A store could not be added. Where that is for want of Flatpak, Flatpak goes in and
    /// it is tried again; else the reason is said.
    fn store_needs(
        self: &Arc<Self>,
        ui: &AppWindow,
        e: &Error,
        again: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        use crumpet_fetch::told::{Action, Helper};
        let first = match e {
            Error::Told(told) if told.action == Action::Install(Helper::Flatpak) => self.first_for(Helper::Flatpak),
            _ => return self.refuse_store(ui, e),
        };
        if first.any.is_empty() {
            return self.refuse_store(ui, e);
        }
        // (The PIN was given for adding a store, which this is part of. But nobody has seen
        // a word yet of what the store is, nor asked for Flatpak and all of Flathub.)
        self.when_answered(ui, move |app, ui| {
            *app.first_asked.lock().unwrap() =
                Some((first, String::new(), crate::first::Then::Do(Box::new(again))));
            let text = "This store needs Flatpak, which also brings the apps of Flathub. Flatpak is set up first. Then you see the store, and are asked whether to add it.";
            app.ask(ui, 1, "Set up Flatpak?", text, Guarded::SourceFirst);
            let store = ui.global::<Store>();
            store.set_gate_no(l("Cancel"));
            store.set_gate_yes(l("Set up Flatpak"));
        });
    }

    /// The same for a `.flatpakrepo` file on this device, which many sites hand out.
    pub(crate) fn open_store_file(self: &Arc<Self>, ui: &AppWindow, file: &str) {
        // (Such a file is a few lines: anything large by that name is not read.)
        let path = crumpet_fetch::torrent::local_path(file);
        let small = std::fs::metadata(&path).is_ok_and(|file| file.is_file() && file.len() <= 256 * 1024);
        let text = small.then(|| std::fs::read_to_string(&path).ok()).flatten().unwrap_or_default();
        let platform = self.platform.read().unwrap().clone();
        match crumpet_fetch::stores::of_flatpak(&text, &platform, &self.stores_had()) {
            Ok(offer) => self.when_answered(ui, move |app, ui| app.offer_store(ui, offer)),
            Err(e) => {
                let file = file.to_string();
                self.store_needs(ui, &e, move |app, ui| app.open_store_file(ui, &file));
            }
        }
    }

    /// Why a store or a plugin is not added. One of Android apps is told to be for another
    /// device, which is not so where only Teacake's switch is off.
    pub(crate) fn why_not_added(&self, e: &Error) -> Told {
        let told = e.told("");
        let off = self.android_possible && !self.android_offered.load(Ordering::SeqCst);
        if off && told.summary == crumpet_fetch::stores::for_android().summary {
            return Told::new("This store has Android apps. To add it, switch on Teacake in Plugins first.");
        }
        told
    }

    fn refuse_store(&self, ui: &AppWindow, e: &Error) {
        let told = self.why_not_added(e);
        let said = [told.summary, told.detail].map(|words| i18n::tr(&words));
        let said: Vec<String> = said.into_iter().filter(|words| !words.is_empty()).collect();
        ui.global::<Store>().set_store_refused(said.join("\n").into());
        // (The TV's list may have the box off the screen by now, and a file is opened
        // with no box in sight.)
        self.toast(ui, &said[0], true);
    }

    /// What was found, and whether to add it: what kind of store, who runs it, how much
    /// is in it, its key and the warning. The rest is under "More info". What the store
    /// says of itself comes last and in quotes: only its address and key are known.
    fn offer_store(self: &Arc<Self>, ui: &AppWindow, offer: Offer) {
        if let Accepted::Repository(repository) = &offer.accepted {
            // One of those listed already is switched on instead.
            if let Some(id) = repository.built_in {
                self.catalog().forget_repository(repository);
                return self.switch_repository(ui, id, true);
            }
        }
        let run_by = i18n::tr(&format!("{}, run by “{}”.", i18n::tr(offer.kind), offer.by));
        let apps = match offer.apps {
            Some(1) => i18n::tr("It has 1 app."),
            Some(n) => i18n::tr(&format!("It has {n} apps.")),
            None => String::new(),
        };
        let key = match &offer.fingerprint {
            Some(key) => format!("{} {}", i18n::tr("The key it signs with:"), in_groups(key)),
            None => i18n::tr("It isn't signed."),
        };
        let run_by = [run_by, apps].into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
        let about = match offer.about.as_str() {
            "" => String::new(),
            about => i18n::tr(&format!("The store says: “{about}”")),
        };
        let unchecked = if offer.unchecked { i18n::tr(crumpet_fetch::plugins::UNCHECKED) } else { String::new() };
        let said = |last: String| {
            let warning = i18n::tr(&offer.warning);
            let lines = [offer.address.clone(), key.clone(), warning, unchecked.clone(), run_by.clone(), last];
            lines.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n\n")
        };
        // ("More info" takes the place of the store's own words, so that both answers
        // stay on a small screen however much it says.)
        let (text, more) = (said(about), said(i18n::tr(&offer.detail)));
        let title = format!("Add {}?", offer.name);
        *self.store_offer.lock().unwrap() = Some(offer);
        self.ask(ui, 1, &title, "", Guarded::AddStore);
        let store = ui.global::<Store>();
        store.set_gate_text(text.into());
        // (A row with no address is what is kept for `App::gate_read`.)
        *self.gate_more.lock().unwrap() = more;
        let more = LinkRow { label: l("More info"), url: SharedString::new() };
        store.set_gate_links(ModelRc::new(VecModel::from(vec![more])));
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Add"));
    }

    /// The question was put away without a yes: what was fetched to ask it goes.
    pub(crate) fn forget_offer(&self) {
        let offer = self.store_offer.lock().unwrap().take();
        if let Some(Accepted::Repository(repository)) = offer.map(|offer| offer.accepted) {
            self.catalog().forget_repository(&repository);
        }
    }

    pub(crate) fn answer_store(self: &Arc<Self>, ui: &AppWindow, yes: bool) {
        if !yes {
            return self.forget_offer();
        }
        // Another store may have been added since this one was looked at, or the same.
        // (A repository's apps go by its key, not its name.)
        let have = self.stores_had();
        let taken = |offer: &Offer| match &offer.accepted {
            Accepted::List(_) => crumpet_fetch::stores::is_taken(&offer.name, &have),
            Accepted::Flatpak(described) => have.flatpaks.iter().any(|kept| kept.address == described.address),
            Accepted::Repository(_) => false,
        };
        let Some(offer) = self.store_offer.lock().unwrap().take() else { return };
        // The plugin it came with is remembered once its store is there.
        let from = crate::plugins::address_of(&offer.accepted).to_string();
        if taken(&offer) {
            self.plugin_settled(ui, &from, false);
            return self.toast(ui, &format!("You already have {}.", offer.name), true);
        }
        let name = offer.name;
        match offer.accepted {
            Accepted::List(added) => {
                self.update_state(ui, |state| {
                    state.settings.own_sources.retain(|own| own.url != added.url);
                    state.settings.own_sources.push(OwnSource {
                        name: added.name,
                        url: added.url,
                        key: added.key,
                        off: false,
                        plugin: added.plugin.map(|kind| kind.word().to_string()).unwrap_or_default(),
                    });
                });
                self.plugin_settled(ui, &from, true);
                self.store_added(ui, &name);
            }
            Accepted::Repository(offer) => {
                let added = offer.accept();
                self.update_state(ui, |state| {
                    let kept = &mut state.settings.repositories.added;
                    kept.retain(|kept| kept.address != added.address);
                    kept.push(AddedRepository {
                        name: added.name,
                        address: added.address,
                        fingerprint: added.fingerprint,
                        on: true,
                    });
                });
                self.plugin_settled(ui, &from, true);
                self.store_added(ui, &name);
            }
            Accepted::Flatpak(described) => {
                // Flatpak fetches the store's list of apps now, which takes a moment.
                ui.global::<Store>().set_store_looking(true);
                self.job(
                    move |app| crumpet_fetch_install::install::add_store(&app.dirs, &described),
                    move |app, ui, added| {
                        ui.global::<Store>().set_store_looking(false);
                        match added {
                            Ok(added) => {
                                // (Two can have been on their way at once.)
                                let mut have = app.stores_had();
                                have.flatpaks.retain(|kept| kept.remote != added.remote);
                                let name = match crumpet_fetch::stores::is_taken(&name, &have) {
                                    true => {
                                        let had = have.flatpaks.iter().map(|kept| kept.name.as_str());
                                        let had: Vec<&str> =
                                            had.chain(have.lists.iter().map(|own| own.name.as_str())).collect();
                                        source::own::free_name(&format!("{name} ({})", added.remote), &had)
                                    }
                                    false => name,
                                };
                                app.update_state(ui, |state| {
                                    let kept = &mut state.settings.flatpak_stores;
                                    kept.retain(|kept| kept.remote != added.remote);
                                    kept.push(FlatpakStore {
                                        remote: added.remote,
                                        name: name.clone(),
                                        address: added.address,
                                        fingerprint: added.fingerprint,
                                        was_here: added.was_here,
                                        off: false,
                                    });
                                });
                                app.plugin_settled(ui, &from, true);
                                app.store_added(ui, &name);
                                // Its apps may be on this device already, from before.
                                app.scan_installed(ui);
                            }
                            Err(e) => {
                                app.plugin_settled(ui, &from, false);
                                app.refuse_store(ui, &e);
                            }
                        }
                    },
                );
            }
        }
    }

    fn store_added(self: &Arc<Self>, ui: &AppWindow, name: &str) {
        self.stores_changed(ui);
        let store = ui.global::<Store>();
        store.set_stores_added(store.get_stores_added() + 1);
        self.toast(ui, &format!("Added {name}"), false);
    }

    /// The stores changed: the catalog uses them as they are now.
    pub(crate) fn stores_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.rebuild_catalog();
        self.collections.lock().unwrap().clear();
        self.giveaways.lock().unwrap().clear();
        self.load_collections(ui);
        self.refresh_settings(ui);
        self.refresh(ui);
        self.ask_store_accounts();
    }

    /// Take away a store the person added. What was installed from it stays.
    pub fn remove_store(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if let Some(remote) = id.strip_prefix(FLATPAK).map(str::to_string) {
            let kept = self.state().settings.flatpak_stores;
            let Some(gone) = kept.into_iter().find(|kept| kept.remote == remote) else { return };
            self.forget_plugin(ui, &gone.address);
            self.update_state(ui, |state| state.settings.flatpak_stores.retain(|kept| kept.remote != remote));
            let name = gone.name.clone();
            self.job(
                {
                    let gone = gone.for_fetch();
                    move |app| crumpet_fetch_install::install::remove_store(&app.dirs, &gone)
                },
                // Flatpak keeps the place while an app from it is here, and that app
                // goes on getting its updates.
                move |app, ui, removed| {
                    app.scan_installed(ui);
                    if removed == crumpet_fetch_install::install::Removed::Failed {
                        app.toast(ui, &format!("{name} is out of Crumpet Market, but Flatpak still has it."), true);
                    }
                },
            );
            self.stores_changed(ui);
            return self.toast(ui, &format!("{} removed", gone.name), false);
        }
        let kept = self.state().settings.own_sources;
        let Some(gone) = kept.into_iter().find(|own| own.url == id) else { return };
        let slug = source::own::slug(&gone.name);
        self.stop_store_signin(ui);
        self.store_accounts.lock().unwrap().retain(|account| account.store.slug != slug);
        self.forget_plugin(ui, id);
        self.update_state(ui, |state| state.settings.own_sources.retain(|own| own.url != id));
        // What was kept of it goes with it, the sign-in too, unless another Crumpet app
        // on this device has the store as well: both use the same.
        let gone_too = gone.for_fetch();
        let forgotten = self.catalog().forget_store(&gone_too).and_then(|nobody_else| match nobody_else {
            // (One that signs nothing has no accounts, and the keyring isn't asked.)
            true if !gone_too.key.is_empty() => store_account::forget(&self.keeper, &gone_too.id()),
            _ => Ok(()),
        });
        self.stores_changed(ui);
        if let Err(e) = forgotten {
            return self.toast(ui, &e.told("").summary, true);
        }
        self.toast(ui, &format!("{} removed", gone.name), false);
    }

    /// The list of added stores, as Settings shows it.
    pub(crate) fn show_stores(&self, store: &Store) {
        let settings = self.state().settings;
        let row = |id: String, name: &str, kind: &str, address: &str| StoreRow {
            id: id.into(),
            name: name.into(),
            about: format!("{} · {}", i18n::tr(kind), place(address)).into(),
            account: 0,
            who: SharedString::new(),
            off: false,
            warning: self.warning_at(address),
        };
        use crumpet_fetch::stores::{FLATPAK as FLATPAK_STORE, LIST, SIGNED};
        let mut rows: Vec<StoreRow> = settings
            .flatpak_stores
            .iter()
            .map(|kept| row(format!("{FLATPAK}{}", kept.remote), &kept.name, FLATPAK_STORE, &kept.address))
            .collect();
        for own in &settings.own_sources {
            let kind = if own.key.is_empty() { LIST } else { SIGNED };
            let mut row = row(own.url.clone(), &own.name, kind, &own.url);
            if let Some(account) = self.store_account(&source::own::slug(&own.name)) {
                row.account = if account.signed_in { 2 } else { 1 };
                row.who = account.who.into();
            }
            rows.push(row);
        }
        for row in &mut rows {
            row.off = !self.store_at(&row.id).1;
        }
        let accounts: Vec<StoreRow> = rows.iter().filter(|row| row.account > 0).cloned().collect();
        store.set_added_stores(ModelRc::new(VecModel::from(rows)));
        store.set_store_accounts(ModelRc::new(VecModel::from(accounts)));
    }

    // ---- accounts at the stores that have them ----

    fn store_account(&self, slug: &str) -> Option<Account> {
        self.store_accounts.lock().unwrap().iter().find(|account| account.store.slug == slug).cloned()
    }

    #[doc(hidden)]
    pub fn is_signed_in_at(&self, slug: &str) -> bool {
        self.store_account(slug).is_some_and(|account| account.signed_in)
    }

    /// The person is signed in to the store this app is from.
    pub(crate) fn signed_in_at_store_of(&self, id: &AppId) -> Option<AddedStore> {
        let (slug, _) = id.key.split_once('/').filter(|_| id.source == SourceKind::Own)?;
        self.store_account(slug).filter(|account| account.signed_in).map(|account| account.store)
    }

    /// Which of the stores have accounts, whether the person is signed in there, and
    /// what they bought: asked at the start and whenever the stores or a sign-in change.
    pub(crate) fn ask_store_accounts(self: &Arc<Self>) {
        // (What was asked before answers for how things were then.)
        let turn = self.store_accounts_turn.fetch_add(1, Ordering::SeqCst) + 1;
        if !self.state().settings.own_sources.iter().any(|own| !own.key.is_empty()) {
            return;
        }
        self.job(App::accounts_at_stores, move |app, ui, accounts| app.store_accounts_answered(ui, accounts, turn));
    }

    #[doc(hidden)] // (Public for the tests, as is what takes its answer below.)
    pub fn accounts_at_stores(&self) -> Vec<Account> {
        let stores = self.catalog().added_stores().into_iter().filter(|store| store.live.sign_in.is_some());
        stores.map(|store| self.ask_store_account(store)).collect()
    }

    #[doc(hidden)]
    pub fn store_accounts_answered(self: &Arc<Self>, ui: &AppWindow, accounts: Vec<Account>, turn: u64) {
        if self.store_accounts_turn.load(Ordering::SeqCst) != turn {
            return;
        }
        let page = self.sold_on_page(ui);
        *self.store_accounts.lock().unwrap() = accounts;
        self.share_stores_owned();
        self.show_stores(&ui.global::<Store>());
        self.show_plugins(&ui.global::<Store>());
        self.show_if_bought(ui, page);
    }

    /// The app of the page that is open, where it is from an added store and not known
    /// to be the person's.
    fn sold_on_page(&self, ui: &AppWindow) -> Option<AppId> {
        let store = ui.global::<Store>();
        let id = store.get_details_open().then(|| AppId::parse(&store.get_app().id)).flatten()?;
        (id.source == SourceKind::Own && !self.is_bought(&id)).then_some(id)
    }

    fn is_bought(&self, id: &AppId) -> bool {
        let Some((slug, app)) = id.key.split_once('/') else { return false };
        self.store_account(slug).is_some_and(|account| account.signed_in && account.owned.contains(app))
    }

    /// The page showed an app to buy, and it is the person's by now: show it again, with
    /// the app itself to install.
    fn show_if_bought(self: &Arc<Self>, ui: &AppWindow, page: Option<AppId>) {
        if let Some(id) = page.filter(|id| self.is_bought(id) && self.sold_page_is(ui, id)) {
            self.open_again(ui, &id.to_string());
        }
    }

    fn sold_page_is(&self, ui: &AppWindow, id: &AppId) -> bool {
        let store = ui.global::<Store>();
        store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&id.to_string())
    }

    /// The person is back at the window, perhaps from buying the app whose page is open
    /// in their browser: ask its store.
    pub(crate) fn back_from_buying(self: &Arc<Self>, ui: &AppWindow) {
        let Some(id) = self.sold_on_page(ui).filter(|id| self.signed_in_at_store_of(id).is_some()) else { return };
        self.job(
            move |app| {
                app.ask_whether_bought(&id);
                id
            },
            |app, ui, id| app.show_if_bought(ui, Some(id)),
        );
    }

    fn ask_store_account(&self, store: AddedStore) -> Account {
        let http = self.catalog().http();
        let signed_in = store_account::signed_in(&self.keeper, &store);
        let asked = signed_in.then(|| store_account::owned(http.as_ref(), &self.keeper, &store).ok()).flatten();
        // Not answered just now: what it said last time holds.
        let known = self.store_account(&store.slug).filter(|_| signed_in).map(|known| (known.owned, known.who));
        let (owned, who) = asked.or(known).unwrap_or_default();
        // (The store may have ended the sign-in when it was asked.)
        let signed_in = signed_in && store_account::signed_in(&self.keeper, &store);
        Account { store, signed_in, who, owned }
    }

    /// The page of an app that is sold is opening, and it is not known to be bought:
    /// ask its store again, since the person may be back from buying it.
    pub(crate) fn ask_whether_bought(&self, id: &AppId) {
        let Some((slug, app)) = id.key.split_once('/').filter(|_| id.source == SourceKind::Own) else { return };
        let turn = self.store_accounts_turn.load(Ordering::SeqCst);
        let Some(account) = self.store_account(slug) else { return };
        if !account.signed_in || account.owned.contains(app) || !account.store.live.sells() {
            return;
        }
        self.keep_store_account(self.ask_store_account(account.store), turn);
    }

    #[doc(hidden)]
    pub fn keep_store_account(&self, fresh: Account, turn: u64) {
        {
            let mut accounts = self.store_accounts.lock().unwrap();
            // Signed out, or the store taken out, while it was asked: that stands.
            if self.store_accounts_turn.load(Ordering::SeqCst) != turn {
                return;
            }
            for account in accounts.iter_mut().filter(|known| known.store.slug == fresh.store.slug) {
                *account = fresh.clone();
            }
        }
        self.share_stores_owned();
    }

    /// Tell the catalog what the person bought at the added stores, so that it offers
    /// the apps themselves in place of the pages to buy them at.
    pub(crate) fn share_stores_owned(&self) {
        let accounts = self.store_accounts.lock().unwrap();
        let signed_in = accounts.iter().filter(|account| account.signed_in);
        let owned: BTreeMap<_, _> =
            signed_in.map(|account| (account.store.slug.clone(), account.owned.clone())).collect();
        drop(accounts);
        self.catalog().set_stores_owned(owned);
    }

    /// Before a file is fetched: where it is one the person bought at an added store,
    /// their sign-in there is lent to this one install, for as long as whoever calls
    /// holds the loan.
    pub(crate) fn lend_store_key(&self, address: &str) -> Result<store_account::Loan> {
        let catalog = self.catalog();
        let stores: Vec<AddedStore> =
            self.store_accounts.lock().unwrap().iter().map(|account| account.store.clone()).collect();
        store_account::lend_for(catalog.http().as_ref(), &self.keeper, &stores, address)
    }

    /// Sign in to an added store: it gives a short code, which the person types on its
    /// own page on any device, or scans.
    pub fn store_signin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let own = self.state().settings.own_sources.into_iter().find(|own| own.url == id);
        let Some(account) = own.and_then(|own| self.store_account(&source::own::slug(&own.name))) else { return };
        let to = account.store;
        self.stop_store_signin(ui);
        let generation = self.store_signin_turn.load(Ordering::SeqCst);
        let store = ui.global::<Store>();
        store.set_store_signin_id(id.into());
        store.set_store_signin_name(to.name.as_str().into());
        store.set_store_signin_state(1);
        self.job(
            {
                let to = to.clone();
                move |app| store_account::start(app.catalog().http().as_ref(), &to)
            },
            move |app, ui, started| {
                if app.store_signin_turn.load(Ordering::SeqCst) != generation {
                    return;
                }
                let code = match started {
                    Ok(code) => code,
                    Err(e) => return app.store_signin_ended(ui, Err(e), &to),
                };
                let store = ui.global::<Store>();
                store.set_store_signin_code(code.user_code.as_str().into());
                store.set_store_signin_page(code.verification_uri.as_str().into());
                // One that has the code in it already saves typing it.
                let scanned = [&code.verification_uri_complete, &code.verification_uri];
                let scanned = scanned.into_iter().find(|page| !page.is_empty()).cloned().unwrap_or_default();
                store.set_store_signin_picture(code_image(&scanned));
                store.set_store_signin_whole(scanned.as_str().into());
                app.sign_in_shown();
                store.set_store_signin_state(2);
                let asked = to.clone();
                app.job(
                    move |app| app.wait_for_store(&asked, &code, generation),
                    move |app, ui, done| app.store_answered(ui, done, &to, generation),
                );
            },
        );
    }

    /// Ask the store, as often as it allows, whether the code was entered. `false` where
    /// the person stopped waiting.
    fn wait_for_store(&self, store: &AddedStore, code: &store_account::Code, generation: u64) -> Result<bool> {
        use store_account::Poll;
        let ran_out = || Error::Unsupported("The code ran out before it was entered. Try again.".into());
        let going = || self.store_signin_turn.load(Ordering::SeqCst) == generation;
        let http = self.catalog().http();
        let (started, mut interval) = (Instant::now(), code.interval);
        loop {
            // In short steps, so that stopping is noticed promptly. (A test's stand-in
            // has answered by the time it is asked.)
            let until = Instant::now() + Duration::from_secs(if self.inline { 0 } else { interval });
            while going() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(200));
            }
            if !going() {
                return Ok(false);
            }
            match store_account::poll(http.as_ref(), &self.keeper, store, code)? {
                Poll::Done => return Ok(true),
                Poll::Pending => {}
                Poll::SlowDown(seconds) => interval = seconds,
                Poll::Denied => return Err(Error::Unsupported("Signing in was declined.".into())),
                Poll::Expired => return Err(ran_out()),
            }
            if started.elapsed().as_secs() > code.expires_in.max(60) {
                return Err(ran_out());
            }
        }
    }

    /// The wait for the code is over. Where the person had stopped it by then, or taken
    /// the store out, a sign-in that came through all the same is not kept.
    #[doc(hidden)] // (Public for the tests, where nothing happens in between.)
    pub fn store_answered(self: &Arc<Self>, ui: &AppWindow, done: Result<bool>, store: &AddedStore, generation: u64) {
        if self.store_signin_turn.load(Ordering::SeqCst) == generation {
            return self.store_signin_ended(ui, done, store);
        }
        if !matches!(done, Ok(true)) {
            return;
        }
        let store = store.clone();
        self.job(
            move |app| store_account::sign_out(&app.keeper, &store),
            |app, ui, forgotten| {
                app.ask_store_accounts();
                if let Err(e) = forgotten {
                    app.toast(ui, &e.told("").summary, true);
                }
            },
        );
    }

    fn store_signin_ended(self: &Arc<Self>, ui: &AppWindow, done: Result<bool>, store: &AddedStore) {
        self.stop_store_signin(ui);
        match done {
            Ok(true) => {
                self.ask_store_accounts();
                self.toast(ui, &format!("Signed in to {}", store.name), false);
            }
            Ok(false) => {}
            Err(e) => self.toast(ui, &e.told("").summary, true),
        }
    }

    /// Stop waiting for the person to enter the code.
    pub fn stop_store_signin(&self, ui: &AppWindow) {
        self.store_signin_turn.fetch_add(1, Ordering::SeqCst);
        let store = ui.global::<Store>();
        store.set_store_signin_state(0);
        store.set_store_signin_id(SharedString::new());
        store.set_store_signin_code(SharedString::new());
        store.set_store_signin_page(SharedString::new());
        store.set_store_signin_whole(SharedString::new());
        store.set_store_signin_picture(slint::Image::default());
    }

    pub fn store_signout(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let own = self.state().settings.own_sources.into_iter().find(|own| own.url == id);
        let Some(account) = own.and_then(|own| self.store_account(&source::own::slug(&own.name))) else { return };
        if let Err(e) = store_account::sign_out(&self.keeper, &account.store) {
            return self.toast(ui, &e.told("").summary, true);
        }
        for known in self.store_accounts.lock().unwrap().iter_mut() {
            if known.store.slug == account.store.slug {
                (known.signed_in, known.who, known.owned) = Default::default();
            }
        }
        self.share_stores_owned();
        self.show_stores(&ui.global::<Store>());
        self.show_plugins(&ui.global::<Store>());
        // (An answer still on its way is from before this.)
        self.ask_store_accounts();
        self.toast(ui, &format!("Signed out of {}", account.store.name), false);
    }
}

/// The site an address is at.
pub(crate) fn place(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split('/').next().unwrap_or_default().to_string()
}

/// A key's fingerprint as it is easiest to compare: capitals, in fours.
pub(crate) fn in_groups(key: &str) -> String {
    let key: Vec<char> = key.chars().filter(|c| c.is_ascii_hexdigit()).map(|c| c.to_ascii_uppercase()).collect();
    key.chunks(4).map(|four| four.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_is_shown_in_fours() {
        assert_eq!(super::in_groups("0a1b 2c3d4e"), "0A1B 2C3D 4E");
    }
}
