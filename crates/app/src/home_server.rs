//! Apps for a home server (Jellyfin Server): setting one up on this computer, and what its
//! page has to say and to press.
//!
//! What can be done with one is a list of rows (`Store.server-rows`), made here and drawn by
//! every layout, so that none has less than another. Choosing a folder is the same list
//! with the folders in it: a TV has no dialog to choose one in, and another computer's
//! folders are in no dialog here. So is choosing the computer an app runs on: this one, or
//! another at home that the person added.
//!
//! What has to be filled in (the app's first account, another computer) is a form
//! (`Store.server-fields`), likewise made here and drawn by each layout in its own way.
//!
//! How an app is run, updated and shared is Fetch's (`crumpet_fetch_install::servers`).

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppCard, AppWindow, ServerField, ServerPage, ServerRow, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::servers::{folder_name, is_moonlight, Server};
use crumpet_fetch::told::{Action, Told, NAME};
use crumpet_fetch::{Error, Result};
use crumpet_fetch_accounts::secrets::HOME_KEY;
use crumpet_fetch_install::install::Outcome;
use crumpet_fetch_install::servers::remote::{Key, Known};
use crumpet_fetch_install::servers::{
    account, Folders, Found, Mended, Owner, Place, Reach, Ready, State, Step, Updated,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

/// The computers that can run server apps for the person.
pub(crate) struct Homes {
    /// This one, where it can.
    here: Option<Arc<dyn Place>>,
    /// How the others are reached, and those that were, by their address.
    reach: Arc<dyn Reach>,
    far: Mutex<BTreeMap<String, Arc<dyn Place>>>,
}

impl Homes {
    pub(crate) fn new(here: Option<Arc<dyn Place>>, reach: Arc<dyn Reach>) -> Homes {
        Homes { here, reach, far: Mutex::default() }
    }
}

/// What is known of the server apps on this computer.
#[derive(Default)]
pub(crate) struct Servers {
    /// Each as it was last looked at, by its id on the list.
    apps: BTreeMap<String, Seen>,
    /// The folder being chosen on the open page.
    choosing: Option<Choosing>,
    /// What is being filled in on it.
    form: Option<Form>,
    /// The folder that is being looked for, and those whose start is being waited for.
    looking: Option<(String, String)>,
    watched: BTreeSet<String>,
    /// What went wrong as it was last read: of which app, and the words.
    read: Option<(String, String)>,
    /// What opens them on a TV is being installed.
    pub(crate) browser_coming: bool,
}

/// What the person is asked to fill in, for which app.
#[derive(Clone, PartialEq)]
struct Form {
    app: String,
    what: Ask,
}

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    /// The app's first account.
    Owner,
    /// Another computer at home.
    Computer,
    /// The password on the computer the app is on, for its administrator's part.
    Password,
}

/// What a form says: the title, what there is to know, the button, and each field with
/// whether it is secret.
pub(crate) type Asked = (SharedString, SharedString, SharedString, Vec<(SharedString, bool)>);

/// Have the page ask for that. (Only a form that is another one than what is there: what
/// was typed in it stays.)
pub(crate) fn put_form(store: &Store, asked: Option<Asked>, page: ServerPage) -> ServerPage {
    let (title, text, button, fields) = asked.unwrap_or_default();
    if store.get_server().form != title {
        let fields: Vec<ServerField> = fields
            .into_iter()
            .map(|(label, secret)| ServerField { label, secret, value: SharedString::new() })
            .collect();
        store.set_server_fields(ModelRc::new(VecModel::from(fields)));
    }
    ServerPage { form: title, form_text: text, form_button: button, ..page }
}

impl Ask {
    fn says(self, app: &str, computer: &str) -> Asked {
        match self {
            Ask::Owner => (
                l(format!("Your account in {app}")),
                l("It is kept in the app itself and nowhere else. Crumpet Market does not keep the password, so write it down."),
                l("Make your account"),
                vec![(l("Name to sign in with"), false), (l("Password, 8 characters or more"), true)],
            ),
            Ask::Computer => (
                l("Another computer at home"),
                l("One with Linux or TrueNAS that is on when you want to use the app. This device signs in there once with your password, and gets a key of its own for later. The password is not saved."),
                l("Add it"),
                vec![
                    (l("Its name or address on your network"), false),
                    (l("Your name on that computer"), false),
                    (l("Your password on that computer"), true),
                ],
            ),
            Ask::Password => (
                l(format!("Your password on {computer}")),
                l("This is something only an administrator of that computer may do. The password is not saved."),
                l("Continue"),
                vec![(l("Your password on that computer"), true)],
            ),
        }
    }
}

#[derive(Default, Clone)]
struct Seen {
    /// The computer it was looked at on: what is said and done on the page is about that one.
    at: Option<String>,
    app: Option<Server>,
    found: Option<Found>,
    /// Whether it has its owner, once that could be asked.
    owner: Option<bool>,
    /// The folders for one that is not set up yet, once there was a look at what is there.
    folders: Option<Folders>,
    /// It was removed, and its data is still here.
    kept: bool,
    /// Every device at home can open what runs there, as soon as it has its owner.
    always_shared: bool,
    /// Its address for the other devices at home.
    home: Option<String>,
    /// What is being done to it, in words.
    doing: String,
    /// Why the last thing that was asked did not work.
    wrong: String,
    /// Why its computer could not be asked how it is.
    away: String,
    /// The row that was pressed for what could not be done without the person's password on
    /// the other computer: pressed again once it is given.
    waits: String,
}

/// Which folder: for which app, under which key of its entry, and where the person is. With
/// the key [`WHERE`] it is the computer that is being chosen, and `names` are the addresses.
#[derive(Clone, Default)]
struct Choosing {
    app: String,
    key: String,
    at: String,
    names: Vec<String>,
    /// It is the folder all others are in.
    top: bool,
    /// The app may be given it.
    good: bool,
}

/// Made-up computers for the demo and for tests: any name and password is let in, but for the
/// password "wrong".
#[derive(Default)]
pub struct PretendHome(Mutex<BTreeMap<String, Arc<crumpet_fetch_install::servers::Pretend>>>);

impl PretendHome {
    /// The one at an address, to look at.
    /// (One called "truenas" goes as a TrueNAS does.)
    pub fn at(&self, address: &str) -> Arc<crumpet_fetch_install::servers::Pretend> {
        let made = |address: &str| match address.starts_with("truenas") {
            true => Arc::new(crumpet_fetch_install::servers::Pretend::nas()),
            false => Arc::default(),
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(address.into())
            .or_insert_with(|| made(address))
            .clone()
    }
}

impl Reach for PretendHome {
    fn add(&self, address: &str, user: &str, password: &str, _: Key) -> Result<(Known, Arc<dyn Place>)> {
        if password == "wrong" {
            return Err(Told::new("That name or password isn't right.").into());
        }
        let name = address.split('.').next().unwrap_or(address).to_string();
        let known = Known { name, address: address.trim().into(), user: user.into(), ..Known::default() };
        let place = self.at(&known.address);
        Ok((known, place))
    }
    fn open(&self, known: &Known, _: Key) -> Arc<dyn Place> {
        self.at(&known.address)
    }
}

const WHERE: &str = "where"; // (not shown)
/// The Install button, where a row's key is meant.
const INSTALL: &str = "install"; // (not shown)

/// The server a page is about.
fn server_id(id: &str) -> Option<String> {
    AppId::parse(id).filter(|id| id.source == SourceKind::Server).map(|id| id.key)
}

pub(crate) fn row(key: &str, name: SharedString, note: SharedString) -> ServerRow {
    ServerRow { key: key.into(), name, note, enabled: true, ..Default::default() }
}

/// The folders a server is likely to want that are there: the person's own Videos for films
/// and Music for music, by the names their desktop gave them.
fn likely_folders(app: &Server, place: &dyn Place) -> Folders {
    let Ok((home, names)) = place.folders_in("") else { return Folders::new() };
    let mut likely = Folders::new();
    for folder in &app.folders {
        let known = match folder.key.as_str() {
            "video" => dirs_name("VIDEOS", &["Videos", "Movies", "Films"]), // (not shown)
            "music" => dirs_name("MUSIC", &["Music"]),                      // (not shown)
            "audiobooks" => vec!["Audiobooks".into()],                      // (not shown)
            "podcasts" => vec!["Podcasts".into()],                          // (not shown)
            "photos" => dirs_name("PICTURES", &["Pictures", "Photos"]),     // (not shown)
            "books" => vec!["Books".into()],                                // (not shown)
            _ => Vec::new(),
        };
        // (One the app writes to itself is for the person to choose.)
        let there = known.iter().find(|name| names.contains(name)).filter(|_| !folder.writes);
        if let Some(name) = there {
            likely.insert(folder.key.clone(), format!("{}/{name}", home.trim_end_matches('/')));
        }
    }
    likely
}

/// A folder of the person's as their desktop calls it ("Vidéos"), then as it often is.
fn dirs_name(which: &str, usual: &[&str]) -> Vec<String> {
    let line = format!("XDG_{which}_DIR=\"$HOME/"); // (not shown)
    let config = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from);
    let config = config.or_else(|| std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config")));
    let named = config.and_then(|config| std::fs::read_to_string(config.join("user-dirs.dirs")).ok());
    let named = named.and_then(|text| {
        let named = text.lines().find_map(|one| one.trim().strip_prefix(&line)).map(|rest| rest.trim_end_matches('"'));
        named.filter(|name| !name.is_empty() && !name.contains('/')).map(str::to_string)
    });
    named.into_iter().chain(usual.iter().map(|name| name.to_string())).collect()
}

/// Everything there is to press for a server, in order.
fn rows_of(seen: &Seen, computer: Option<&str>, installed: bool) -> Vec<ServerRow> {
    let Some(app) = &seen.app else { return Vec::new() };
    let mut rows = Vec::new();
    let one = seen.found.as_ref().map(|found| &found.installed);
    if !seen.away.is_empty() {
        let note = l("Its data and settings are on that computer, and stay as they are.");
        let note = if installed { note } else { SharedString::new() };
        rows.push(ServerRow { button: l("Try again"), ..row("look", l("Look for that computer again"), note) });
        if installed && computer.is_some_and(|name| !name.is_empty()) {
            let note = l("For a computer you no longer have. Nothing is changed on it.");
            rows.push(row("gone", l("Take it out of your Library"), note));
        }
    }
    if one.is_none() && !installed {
        let (note, button) = match computer {
            Some("") => (l("This computer"), l("Change")),
            Some(name) => (name.into(), l("Change")),
            None => (l("No computer chosen yet."), l("Choose")),
        };
        rows.push(ServerRow { button, ..row(WHERE, l("The computer it runs on"), note) });
    }
    let unowned = seen.owner == Some(false);
    if let Some(one) = one {
        if seen.found.as_ref().is_some_and(|found| found.state == State::Failed) {
            let note = l("Its data stays as it is.");
            rows.push(ServerRow { button: l("Start again"), ..row("again", l("Start it again"), note) });
        }
        if unowned {
            let note = l("The name and password you will sign in to it with. Do this before others can reach it.");
            rows.push(ServerRow { button: l("Make it"), asks: true, ..row("owner", l("Make your account"), note) });
        }
        // (Where every device at home can open it anyway there is nothing to switch.)
        let (note, can) = match (one.shared, seen.owner) {
            (true, _) => (l("Any device on your home network can open it. Whoever does signs in first."), true),
            (false, Some(true)) => (l("Only the computer it runs on can open it now."), true),
            (false, Some(false)) => {
                (l("Make your account first: until then, whoever opens it could take it over."), false)
            }
            (false, None) => {
                (l("Only the computer it runs on can open it now. This can be changed once it is running."), false)
            }
        };
        let on =
            ServerRow { switch: true, on: one.shared, enabled: can, ..row("share", l("Other devices at home"), note) };
        rows.extend((!seen.always_shared).then_some(on));
    }
    let folders = one.map(|one| &one.folders).or(seen.folders.as_ref());
    // (Which folders there are is that computer's to say.)
    for folder in app.folders.iter().filter(|_| computer.is_some() && seen.away.is_empty()) {
        let chosen = folders.and_then(|folders| folders.get(&folder.key));
        let note = match (chosen, folder.writes) {
            (Some(path), _) => path.into(),
            (None, false) => l("No folder chosen. It can look in the one you choose, and changes nothing there."),
            (None, true) => l("No folder chosen. It also saves what it downloads there."),
        };
        let button = if chosen.is_some() { l("Change") } else { l("Choose") };
        rows.push(ServerRow { button, ..row(&format!("folder:{}", folder.key), l(folder_name(&folder.key)), note) });
    }
    if let (Some(one), Some(found)) = (one, &seen.found) {
        let note = l("It runs whenever its computer is on, also when nobody is signed in.");
        rows.push(ServerRow { switch: true, on: !one.off, ..row("turn", l("Runs by itself"), note) });
        if let Some(before) = &found.before {
            let note = l("With everything as it was before the update. What was added since is lost.");
            let name = l(format!("Go back to version {before}"));
            rows.push(ServerRow { button: l("Go back"), ..row("back", name, note) });
        }
    } else if seen.kept {
        let note = l("Its accounts, settings and library are still here, for when you install it again.");
        rows.push(ServerRow { button: l("Delete"), ..row("data", l("Delete what it kept"), note) });
    }
    if !seen.doing.is_empty() {
        rows.iter_mut().for_each(|row| row.enabled = false);
    }
    rows
}

/// The folders to choose from, and the ways out of there.
fn rows_to_choose(choosing: &Choosing, chosen: bool) -> Vec<ServerRow> {
    let mut rows = Vec::new();
    if choosing.good {
        rows.push(ServerRow { button: l("Choose"), ..row("here", l("Use this folder"), choosing.at.as_str().into()) });
    }
    if !choosing.top {
        rows.push(row("up", l("Up one folder"), SharedString::new()));
    }
    rows.extend(choosing.names.iter().map(|name| ServerRow {
        folder: true,
        ..row(&format!("into:{name}"), name.as_str().into(), SharedString::new())
    }));
    if chosen {
        rows.push(row("none", l("Give it no folder"), SharedString::new()));
    }
    rows.push(row("stop", l("Cancel"), SharedString::new()));
    rows
}

/// The computers to choose from.
fn rows_of_computers(here: bool, known: &[Known], chosen: Option<&str>, busy: &[String]) -> Vec<ServerRow> {
    let mut rows = Vec::new();
    let mark = |address: &str| if chosen == Some(address) { l("Chosen") } else { SharedString::new() };
    if here {
        rows.push(row("at:", l("This computer"), mark("")));
    }
    for one in known {
        let note = [mark(&one.address).to_string(), one.address.clone()];
        let note = note.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
        rows.push(row(&format!("at:{}", one.address), one.name.as_str().into(), note.into()));
    }
    let note = l("One with Linux or TrueNAS that is on when you want to use the app.");
    rows.push(ServerRow { button: l("Add it"), asks: true, ..row("computer", l("Another computer at home"), note) });
    // (One an app still runs on stays: the app could not be reached any more.)
    for one in known.iter().filter(|one| !busy.contains(&one.address)) {
        let name = l(format!("Take {} off this list", one.name));
        rows.push(row(&format!("forget:{}", one.address), name, SharedString::new()));
    }
    rows.push(row("stop", l("Cancel"), SharedString::new()));
    rows
}

/// How it is doing, and how good that is: 0 plain, 1 well, 2 on its way, 3 not well.
fn status(seen: &Seen) -> (SharedString, i32) {
    if !seen.wrong.is_empty() {
        return (seen.wrong.as_str().into(), 3);
    }
    if !seen.doing.is_empty() {
        return (seen.doing.as_str().into(), 2);
    }
    if !seen.away.is_empty() {
        return (seen.away.as_str().into(), 3);
    }
    match seen.found.as_ref().map(|found| found.state) {
        Some(State::Running) => (l("Running"), 1),
        Some(State::Starting) => (l("Starting…"), 2),
        Some(State::Off) => (l("Stopped"), 0),
        Some(State::Failed) => (l("It stopped by itself."), 3),
        None => (l("Runs on a computer at home, and is opened from any screen there."), 0),
    }
}

/// What went wrong, in the person's language.
pub(crate) fn in_words(e: &Error, name: &str) -> String {
    let told = e.told(name);
    let said = [told.summary, told.detail].into_iter().filter(|said| !said.is_empty());
    said.map(|said| l(said.as_str()).to_string()).collect::<Vec<_>>().join(" ")
}

/// The person's language the way these apps write it: `de-DE`.
fn language() -> String {
    let own = crate::i18n::language();
    if own.contains('-') {
        return own.to_string();
    }
    let country = match own {
        "en" => "US",
        "ar" => "SA",
        "hi" => "IN",
        "ja" => "JP",
        "ko" => "KR",
        "zh" => "CN",
        other => return format!("{other}-{}", other.to_uppercase()),
    };
    format!("{own}-{country}")
}

impl App {
    /// The address of the computer an app is on, or is to be: nothing for this one, `None` where
    /// none was chosen yet.
    fn server_at(&self, id: &str) -> Option<String> {
        let state = self.state();
        match state.settings.servers_at.get(id) {
            Some(at) if at.is_empty() || state.settings.computers.iter().any(|one| one.address == *at) => {
                Some(at.clone()).filter(|at| !at.is_empty() || self.homes.here.is_some())
            }
            _ => self.homes.here.is_some().then(String::new),
        }
    }

    /// The name of that computer: nothing for this one.
    fn server_on(&self, id: &str) -> Option<String> {
        let at = self.server_at(id)?;
        let state = self.state();
        let known = state.settings.computers.iter().find(|one| one.address == at);
        Some(known.map(|one| one.name.clone()).unwrap_or_default())
    }

    /// The addresses of those that something runs on, is being set up on, or waits to go
    /// on, in the line or paused: taken off the list, it would be set up on this computer instead.
    fn computers_in_use(&self) -> Vec<String> {
        let coming = self.installing.lock().unwrap().as_ref().and_then(|(id, _)| server_id(id));
        let waiting: Vec<String> = {
            let queue = self.download_queue.lock().unwrap();
            let paused = self.paused.lock().unwrap();
            let both = queue.iter().chain(paused.iter());
            both.filter_map(|one| server_id(&one.details.summary.id.to_string())).collect()
        };
        let state = self.state();
        let there = state.library.iter().filter_map(|app| server_id(&app.id)).chain(coming).chain(waiting);
        there.filter_map(|app| state.settings.servers_at.get(&app).cloned()).collect()
    }

    /// The place it is. (Not for the interface's own thread: the key to it is in the keyring.)
    fn place_of(&self, id: &str) -> Result<Arc<dyn Place>> {
        self.place_on(&self.server_at(id))
    }

    fn place_on(&self, at: &Option<String>) -> Result<Arc<dyn Place>> {
        let choose = || Error::from(Told::new("Choose the computer it runs on first."));
        self.place_at(at.as_ref().ok_or_else(choose)?)
    }

    fn place_at(&self, address: &str) -> Result<Arc<dyn Place>> {
        let gone = || Error::NotFound(address.into());
        if address.is_empty() {
            return self.homes.here.clone().ok_or_else(gone);
        }
        let there = self.homes.far.lock().unwrap_or_else(PoisonError::into_inner).get(address).cloned();
        if let Some(there) = there {
            return Ok(there);
        }
        let known = self.state().settings.computers.iter().find(|one| one.address == address).cloned();
        let place = self.homes.reach.open(&known.ok_or_else(gone)?, self.home_key()?);
        self.homes.far.lock().unwrap_or_else(PoisonError::into_inner).insert(address.into(), place.clone());
        Ok(place)
    }

    /// This device's key to the person's other computers, made when it is first needed.
    fn home_key(&self) -> Result<Key> {
        let no_keyring = || Told::new("The key to your other computers couldn't be read from this device's keyring.");
        match self.keeper.look(HOME_KEY) {
            Some(Some(kept)) => Key::from_kept(&kept).ok_or_else(|| no_keyring().into()),
            // (Not "there is none": a new one would lock the person out of what they added.)
            None => Err(no_keyring().action(Action::TryAgain).into()),
            Some(None) => {
                let (key, keep) = Key::make()?;
                self.keeper.put(HOME_KEY, &keep)?;
                Ok(key)
            }
        }
    }

    pub(crate) fn servers<T>(&self, with: impl FnOnce(&mut Servers) -> T) -> T {
        with(&mut self.home_servers.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The server's part of the open page, from what is known of it.
    pub(crate) fn show_server(&self, ui: &AppWindow) {
        if let Some(sender) = self.on_sender(ui) {
            return self.show_sunshine(ui, sender);
        }
        if self.on_others(ui) {
            return self.show_others(ui);
        }
        let store = ui.global::<Store>();
        let Some(id) = server_id(&store.get_app().id) else {
            store.set_server(ServerPage::default());
            store.set_server_fields(ModelRc::default());
            return store.set_server_rows(ModelRc::default());
        };
        let (seen, choosing, form) = self.servers(|servers| {
            let choosing = servers.choosing.clone().filter(|one| one.app == id);
            let form = servers.form.clone().filter(|one| one.app == id);
            (servers.apps.get(&id).cloned().unwrap_or_default(), choosing, form)
        });
        let computer = self.server_on(&id);
        let page = format!("server:{id}"); // (not shown)
        let installed = self.state().installed(&page).is_some();
        let given = seen.found.as_ref().map(|found| &found.installed.folders).or(seen.folders.as_ref());
        let mut rows = match &choosing {
            Some(one) if one.key == WHERE => {
                let (at, busy) = (self.server_at(&id), self.computers_in_use());
                let state = self.state();
                rows_of_computers(self.homes.here.is_some(), &state.settings.computers, at.as_deref(), &busy)
            }
            Some(one) => rows_to_choose(one, given.is_some_and(|given| given.contains_key(&one.key))),
            None => rows_of(&seen, computer.as_deref(), installed),
        };
        // (What is being installed is to be what the page said when that began.)
        if self.installing_is(&page) {
            rows.iter_mut().for_each(|row| row.enabled = false);
        }
        let name = seen.app.as_ref().map(|app| app.name.clone()).unwrap_or_default();
        let asked = form.map(|form| form.what.says(&name, computer.as_deref().unwrap_or_default()));
        let choosing_what = |one: &Choosing| match one.key.as_str() {
            WHERE => l("The computer it runs on"),
            key => l(format!("Which folder? {}", l(folder_name(key)))),
        };
        if store.get_details_open() && !seen.wrong.is_empty() {
            self.servers(|servers| servers.read = Some((id.clone(), seen.wrong.clone())));
        }
        let (status, tone) = status(&seen);
        let home = seen.home.clone().filter(|_| seen.found.is_some()).unwrap_or_default();
        let page = ServerPage {
            shown: seen.app.is_some(),
            here: seen.found.is_some() || (installed && !seen.away.is_empty()),
            status,
            tone,
            busy: !seen.doing.is_empty(),
            choosing: choosing.as_ref().map(choosing_what).unwrap_or_default(),
            place: computer.unwrap_or_default().into(),
            at: choosing.map(|one| one.at.into()).unwrap_or_default(),
            code: if home.is_empty() { Default::default() } else { crate::pictures::code_image(&home) },
            home: home.into(),
            ..ServerPage::default()
        };
        store.set_server(put_form(&store, asked, page));
        // (Only what differs: a list made anew would take the keyboard's focus with it.)
        if let Some(made) = crate::models::put(store.get_server_rows(), rows) {
            store.set_server_rows(made);
        }
    }

    /// Another page was opened: what was being filled in or chosen on the one before is over.
    pub(crate) fn server_page_opens(self: &Arc<Self>) {
        self.servers(|servers| {
            (servers.form, servers.choosing, servers.looking) = (None, None, None);
            // (What was said on it was read. What went wrong with no page open to say it on is
            // still to be.)
            if let Some((id, said)) = servers.read.take() {
                let seen = servers.apps.get_mut(&id).filter(|seen| seen.doing.is_empty() && seen.wrong == said);
                seen.into_iter().for_each(|seen| seen.wrong.clear());
            }
        });
        self.forget_told();
        self.leave_others();
    }

    /// Installing or updating it begins: what went wrong before is over, and until it ends
    /// nothing on the page changes what it is about.
    pub(crate) fn server_install_begins(&self, ui: &AppWindow, id: &str) {
        self.servers(|servers| {
            servers.form.take_if(|form| form.app == id && form.what == Ask::Password);
            servers.choosing.take_if(|one| one.app == id);
            servers.looking = None;
            servers.apps.entry(id.into()).or_default().wrong.clear();
        });
        self.show_server(ui);
    }

    /// Is something being done to any of them, whichever page is open?
    pub(crate) fn servers_busy(&self) -> bool {
        self.servers(|servers| servers.browser_coming || servers.apps.values().any(|seen| !seen.doing.is_empty()))
    }

    pub(crate) fn look_at_open_server(self: &Arc<Self>, ui: &AppWindow) {
        if let Some(sender) = self.on_sender(ui) {
            return self.look_at_sunshine(sender);
        }
        // (For any page: whether one of the person's other computers has that app.)
        let moonlights = AppId::parse(&ui.global::<Store>().get_app().id).is_some_and(|id| is_moonlight(&id));
        self.look_at_others(moonlights, false);
        if let Some(id) = server_id(&ui.global::<Store>().get_app().id) {
            self.look_at_server(&id);
        }
    }

    /// Look at how a server is doing, and show it where its page is open.
    pub(crate) fn look_at_server(self: &Arc<Self>, id: &str) {
        let id = id.to_string();
        let at = self.server_at(&id);
        self.job(
            {
                let (id, at) = (id.clone(), at.clone());
                move |app| {
                    let listed = app.catalog().servers().into_iter().find(|one| one.id == id);
                    let nothing = Seen { app: listed.clone(), at: at.clone(), ..Seen::default() };
                    // (Nowhere yet: what the list says of it.)
                    if at.is_none() {
                        return nothing;
                    }
                    let found = app.place_on(&at).and_then(|place| place.find(&id).map(|found| (place, found)));
                    let (place, found) = match found {
                        Ok(found) => found,
                        Err(e) => return Seen { away: in_words(&e, ""), ..nothing },
                    };
                    let place = place.as_ref();
                    let one = found.as_ref().map(|found| &found.installed);
                    let running = found.as_ref().is_some_and(|found| found.state == State::Running);
                    // (Of one whose first account is not known here, nobody can say.)
                    let owner = one.filter(|one| running && account::known(&one.app));
                    let owner = owner.and_then(|one| place.has_owner(app.catalog().http().as_ref(), one).ok());
                    let entry = listed.or_else(|| one.map(|one| one.app.clone()));
                    let likely = entry.as_ref().filter(|_| found.is_none()).map(|app| likely_folders(app, place));
                    Seen {
                        at,
                        owner,
                        folders: likely,
                        kept: found.is_none() && place.kept(&id).unwrap_or(false),
                        always_shared: place.always_shared(),
                        home: one.and_then(|one| place.address_at_home(one)),
                        app: entry,
                        found,
                        ..Seen::default()
                    }
                }
            },
            move |app, ui, seen| {
                // (Another computer was chosen meanwhile: that one is looked at too.)
                if app.server_at(&id) != at {
                    return;
                }
                let starting = seen.found.as_ref().is_some_and(|found| found.state == State::Starting);
                app.version_runs(ui, &id, seen.found.as_ref());
                app.servers(|servers| {
                    let was = servers.apps.entry(id.clone()).or_default();
                    // What was chosen, and what is going on, is not the look's to change.
                    // (Folders are those of one computer.)
                    let same = was.at.is_none() || was.at == seen.at;
                    let folders = was.folders.take().filter(|_| same).or(seen.folders.clone());
                    let (doing, wrong) = (std::mem::take(&mut was.doing), std::mem::take(&mut was.wrong));
                    *was = Seen { folders, doing, wrong, waits: std::mem::take(&mut was.waits), ..seen };
                });
                app.show_server(ui);
                let store = ui.global::<Store>();
                let open = store.get_details_open() && server_id(&store.get_app().id).as_deref() == Some(&id);
                // On its way up: looked at again until it is.
                if starting && open && !app.inline && app.servers(|servers| servers.watched.insert(id.clone())) {
                    let (app, id) = (app.clone(), id.clone());
                    slint::Timer::single_shot(std::time::Duration::from_secs(3), move || {
                        app.servers(|servers| servers.watched.remove(&id));
                        app.look_at_server(&id);
                    });
                }
            },
        );
    }

    /// The Library has the version that runs, also after going back, and after another
    /// device brought it to a new one.
    fn version_runs(&self, ui: &AppWindow, id: &str, found: Option<&Found>) {
        let page = format!("server:{id}"); // (not shown)
        let Some(runs) = found.map(|found| found.installed.app.version.clone()) else { return };
        if self.state().installed(&page).is_none_or(|app| app.version == runs) {
            return;
        }
        self.update_state(ui, |state| {
            state.library.iter_mut().filter(|app| app.id == page).for_each(|app| app.version.clone_from(&runs));
        });
        let store = ui.global::<Store>();
        if store.get_app().id == page {
            store.set_installed_version(runs.into());
        }
    }

    /// Do something to a server that takes a while, say what meanwhile, and then how it
    /// went.
    fn change_server(
        self: &Arc<Self>,
        ui: &AppWindow,
        id: &str,
        key: &str,
        doing: &str,
        work: impl FnOnce(&App, &dyn Place) -> Result<()> + Send + 'static,
    ) {
        if self.installing_is(&format!("server:{id}")) {
            return;
        }
        let busy = self.servers(|servers| {
            let seen = servers.apps.entry(id.to_string()).or_default();
            if !seen.doing.is_empty() {
                return true;
            }
            (seen.doing, seen.wrong, seen.waits) = (l(doing).into(), String::new(), String::new());
            // (Asked for anew where it is wanted again.)
            servers.form.take_if(|form| form.app == id && form.what == Ask::Password);
            false
        });
        if busy {
            return;
        }
        self.show_server(ui);
        self.keep_awake(ui);
        let (id, key) = (id.to_string(), key.to_string());
        // (The computer the page is about now, whatever is found on others meanwhile.)
        let at = self.server_at(&id);
        self.job(
            move |app| app.place_on(&at).and_then(|place| work(app, place.as_ref())),
            move |app, ui, done| {
                let failed = done.err().filter(|e| !matches!(e, Error::Cancelled));
                let password = failed.as_ref().is_some_and(|e| e.told("").action == Action::Password);
                app.servers(|servers| {
                    let name = servers.apps.get(&id).and_then(|seen| seen.app.as_ref()).map(|app| app.name.clone());
                    if password {
                        servers.form = Some(Form { app: id.clone(), what: Ask::Password });
                    } else if failed.is_none() {
                        servers.form.take_if(|form| form.app == id);
                    }
                    let seen = servers.apps.entry(id.clone()).or_default();
                    seen.doing.clear();
                    seen.wrong = failed.map(|e| in_words(&e, &name.unwrap_or_default())).unwrap_or_default();
                    seen.waits = if password { key } else { String::new() };
                });
                app.show_server(ui);
                app.look_at_server(&id);
                app.when_idle(ui);
            },
        );
    }

    /// One of the rows was pressed.
    pub fn press_server(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        if let Some(sender) = self.on_sender(ui) {
            return self.press_sunshine(ui, sender, key);
        }
        if self.on_others(ui) {
            return self.press_others(ui, key);
        }
        let page = ui.global::<Store>().get_app().id;
        let Some(id) = server_id(&page) else { return };
        // (An install goes on with what was chosen when it began.)
        if self.installing_is(&page) {
            return;
        }
        let seen = self.servers(|servers| {
            let seen = servers.apps.entry(id.clone()).or_default();
            // (What went wrong was read by now.)
            if seen.doing.is_empty() {
                seen.wrong.clear();
            }
            seen.clone()
        });
        let one = seen.found.as_ref().map(|found| &found.installed);
        // Switched to what it is not now: that is what goes on after a password, too.
        let key = match (key, one) {
            ("share", Some(one)) if one.shared => "share:off", // (not shown)
            ("share", Some(_)) => "share:on",                  // (not shown)
            (key, _) => key,
        };
        let which = key.strip_prefix("folder:");
        let acts = ["owner", "share:on", "share:off", "turn", "again", "back", "data", "gone"].contains(&key);
        if acts || which.is_some() {
            // Found on another computer meanwhile: that one is shown first.
            if seen.at != self.server_at(&id) {
                return self.look_at_server(&id);
            }
        }
        // Where the PIN guards installing and removing apps, it guards what is as good as that.
        if (acts || which.is_some_and(|_| one.is_some())) && self.needs_pin_to_install(&format!("{page}:{key}")) {
            let why = "Installing and removing apps on this device needs the PIN.";
            return self.ask(ui, 2, "Enter the PIN", why, Guarded::ServerPress(page.into(), key.into()));
        }
        self.act_on_server(ui, id, key, &seen);
    }

    /// Do what a row says, with every question about who may answered.
    fn act_on_server(self: &Arc<Self>, ui: &AppWindow, id: String, key: &str, seen: &Seen) {
        let one = seen.found.as_ref().map(|found| &found.installed);
        let choosing = self.servers(|servers| servers.choosing.clone());
        if let Some(which) = key.strip_prefix("folder:") {
            let given = one.map(|one| &one.folders).or(seen.folders.as_ref()).and_then(|given| given.get(which));
            return self.look_in_folder(&id, which, given.cloned().unwrap_or_default());
        }
        match (key, choosing) {
            ("stop", _) => {
                self.servers(|servers| (servers.choosing, servers.form, servers.looking) = (None, None, None));
                self.show_server(ui);
            }
            // (What was being filled in alone.)
            ("away", _) => {
                self.servers(|servers| servers.form = None);
                self.show_server(ui);
            }
            ("look", _) => self.look_at_server(&id),
            ("owner", _) => self.ask_for(ui, &id, Ask::Owner),
            ("computer", _) => self.ask_for(ui, &id, Ask::Computer),
            (WHERE, _) => {
                let choosing = Choosing { app: id, key: WHERE.into(), ..Choosing::default() };
                self.servers(|servers| servers.choosing = Some(choosing));
                self.show_server(ui);
            }
            (at, Some(_)) if at.starts_with("at:") => self.run_server_at(ui, &id, &at["at:".len()..]),
            (gone, Some(_)) if gone.starts_with("forget:") => self.forget_computer(ui, &id, &gone["forget:".len()..]),
            ("gone", _) => self.let_server_go(ui, &id),
            ("here", Some(choosing)) => self.give_folder(ui, &id, &choosing.key, Some(choosing.at)),
            ("none", Some(choosing)) => self.give_folder(ui, &id, &choosing.key, None),
            ("up", Some(choosing)) => {
                let up = choosing.at.rsplit_once('/').map(|(up, _)| up).filter(|up| !up.is_empty()).unwrap_or("/");
                self.look_in_folder(&id, &choosing.key, up.to_string());
            }
            (into, Some(choosing)) if into.starts_with("into:") => {
                let into = format!("{}/{}", choosing.at.trim_end_matches('/'), &into["into:".len()..]);
                self.look_in_folder(&id, &choosing.key, into);
            }
            ("share:on", _) => {
                if seen.owner != Some(true) {
                    return;
                }
                self.change_server(ui, &id.clone(), key, "Opening it to your home…", move |app, place| {
                    // (Asked now, and not as it was when the page was opened: gone back to a
                    // version from before its account, whoever comes first would make it theirs.)
                    let found = place.find(&id)?.ok_or_else(|| Error::NotFound(id.clone()))?;
                    if !place.has_owner(app.catalog().http().as_ref(), &found.installed)? {
                        let first = "Make your account first: until then, whoever opens it could take it over.";
                        return Err(Told::new(first).into());
                    }
                    place.share(&id, true, &mut |_| true).map(drop)
                });
            }
            ("share:off", _) => {
                self.change_server(ui, &id.clone(), key, "Closing it to other devices…", move |_, place| {
                    place.share(&id, false, &mut |_| true).map(drop)
                });
            }
            ("turn", _) => {
                let Some(on) = one.map(|one| one.off) else { return };
                let doing = if on { "Starting…" } else { "Stopping…" };
                self.change_server(ui, &id.clone(), key, doing, move |_, place| {
                    place.turn(&id, on, &mut |_| true).map(drop)
                });
            }
            ("again", _) => {
                self.change_server(ui, &id.clone(), key, "Starting…", move |_, place| {
                    place.turn(&id, true, &mut |_| true).map(drop)
                });
            }
            ("back", _) => {
                let Some(before) = seen.found.as_ref().and_then(|found| found.before.clone()) else { return };
                let title = format!("Go back to version {before}?");
                let text = "Everything in it goes back to how it was right before the update. What was added or changed in it since then is lost.";
                let text = self.with_its_computer(&id, text);
                let at = seen.at.clone().unwrap_or_default();
                self.ask(ui, 1, &title, "", Guarded::ServerBack(id, at, before));
                let store = ui.global::<Store>();
                store.set_gate_text(text);
                store.set_gate_no(l("Cancel"));
                store.set_gate_yes(l("Go back"));
            }
            ("data", _) => {
                let text = "Its accounts, settings and library go for good. Your own files, such as your films and music, stay where they are.";
                let text = self.with_its_computer(&id, text);
                let at = seen.at.clone().unwrap_or_default();
                self.ask(ui, 1, "Delete what it kept?", "", Guarded::ServerData(id, at));
                let store = ui.global::<Store>();
                store.set_gate_text(text);
                store.set_gate_no(l("Cancel"));
                store.set_gate_yes(l("Delete"));
            }
            _ => {}
        }
    }

    /// A question about an app on another computer says which one that is.
    fn with_its_computer(&self, id: &str, text: &str) -> SharedString {
        let computer = self.server_on(id).filter(|name| !name.is_empty());
        let on = computer.map(|name| l(format!("This is on {name}.")).to_string());
        on.into_iter().chain([l(text).to_string()]).collect::<Vec<_>>().join(" ").into()
    }

    /// The row that was pressed on that page, once the PIN was given.
    pub(crate) fn press_server_after_pin(self: &Arc<Self>, ui: &AppWindow, page: &str, key: &str) {
        if ui.global::<Store>().get_app().id == page {
            self.press_server(ui, key);
        }
    }

    /// Have something filled in; asked for once more, it is put away.
    fn ask_for(&self, ui: &AppWindow, id: &str, what: Ask) {
        self.servers(|servers| {
            let form = Form { app: id.into(), what };
            servers.form = if servers.form.as_ref() == Some(&form) { None } else { Some(form) };
        });
        self.show_server(ui);
    }

    /// What was asked for is filled in.
    pub fn answer_server(self: &Arc<Self>, ui: &AppWindow) {
        if let Some(sender) = self.on_sender(ui) {
            return self.answer_sunshine(ui, sender);
        }
        if self.on_others(ui) {
            return self.answer_others(ui);
        }
        let Some(form) = self.servers(|servers| servers.form.clone()) else { return };
        if server_id(&ui.global::<Store>().get_app().id).as_ref() != Some(&form.app) {
            return;
        }
        let given: Vec<String> = ui.global::<Store>().get_server_fields().iter().map(|one| one.value.into()).collect();
        match (form.what, given.as_slice()) {
            (Ask::Owner, [name, password]) => self.make_server_owner(ui, name, password),
            (Ask::Computer, [address, user, password]) => self.add_computer(ui, &form.app, address, user, password),
            (Ask::Password, [password]) => {
                let (id, password) = (form.app.clone(), password.clone());
                let waits = self.servers(|servers| {
                    servers.form = None;
                    servers.apps.get(&id).map(|seen| seen.waits.clone()).unwrap_or_default()
                });
                self.show_server(ui);
                let (page, at) = (ui.global::<Store>().get_app().id, self.server_at(&id));
                self.job(
                    move |app| app.place_on(&at).map(|place| place.remember(&password)).is_ok(),
                    move |app, ui, _| match waits.as_str() {
                        // (Another page is open by now, and what it offers is not meant.)
                        _ if ui.global::<Store>().get_app().id != page => {}
                        "" => {}
                        INSTALL => ui.global::<Store>().invoke_install(0),
                        // (Who may was asked before the password was.)
                        row => {
                            let seen = app.servers(|servers| servers.apps.get(&id).cloned().unwrap_or_default());
                            app.act_on_server(ui, id, row, &seen);
                        }
                    },
                );
            }
            _ => {}
        }
    }

    /// Have an app run on that computer. (Only before it is installed.)
    fn run_server_at(self: &Arc<Self>, ui: &AppWindow, id: &str, address: &str) {
        self.update_state(ui, |state| drop(state.settings.servers_at.insert(id.into(), address.into())));
        self.servers(|servers| {
            servers.choosing = None;
            // (Its folders were another computer's.)
            let seen = servers.apps.entry(id.into()).or_default();
            *seen = Seen { app: seen.app.take(), at: Some(address.into()), ..Seen::default() };
        });
        self.show_server(ui);
        self.look_at_server(id);
    }

    fn add_computer(self: &Arc<Self>, ui: &AppWindow, id: &str, address: &str, user: &str, password: &str) {
        // (One that shows another key than it did is not given the password as if nothing was.)
        let listed = self.state().settings.computers.iter().any(|one| one.address.eq_ignore_ascii_case(address.trim()));
        if listed {
            let why = l("That computer is on your list already. To sign in to it anew, take it off the list first.");
            self.servers(|servers| servers.apps.entry(id.into()).or_default().wrong = why.into());
            return self.show_server(ui);
        }
        let busy = self.servers(|servers| {
            let seen = servers.apps.entry(id.into()).or_default();
            let busy = !seen.doing.is_empty();
            if !busy {
                (seen.doing, seen.wrong) = (l("Signing in to that computer…").into(), String::new());
            }
            busy
        });
        if busy {
            return;
        }
        self.show_server(ui);
        let (id, address, user, password) =
            (id.to_string(), address.to_string(), user.to_string(), password.to_string());
        self.job(
            move |app| app.homes.reach.add(&address, &user, &password, app.home_key()?),
            move |app, ui, added| {
                let (known, place) = match added {
                    Ok(added) => added,
                    Err(e) => {
                        app.servers(|servers| {
                            let seen = servers.apps.entry(id.clone()).or_default();
                            (seen.doing, seen.wrong) = (String::new(), in_words(&e, ""));
                        });
                        app.show_server(ui);
                        return app.when_idle(ui);
                    }
                };
                let at = known.address.clone();
                app.homes.far.lock().unwrap_or_else(PoisonError::into_inner).insert(at.clone(), place);
                app.update_state(ui, |state| {
                    state.settings.computers.retain(|one| one.address != known.address);
                    state.settings.computers.push(known);
                });
                app.servers(|servers| {
                    servers.form.take_if(|form| form.app == id && form.what == Ask::Computer);
                    servers.apps.entry(id.clone()).or_default().doing.clear();
                });
                // (Installed meanwhile, or being installed, it stays where that is.)
                let page = format!("server:{id}"); // (not shown)
                match app.installing_is(&page) || app.state().installed(&page).is_some() {
                    true => app.show_server(ui),
                    false => app.run_server_at(ui, &id, &at),
                }
                // (Apps may be on it from before.)
                app.find_servers_at(&at);
                app.when_idle(ui);
            },
        );
    }

    /// Take a computer off the list, and this device's key off that computer.
    fn forget_computer(self: &Arc<Self>, ui: &AppWindow, id: &str, address: &str) {
        let known = self.state().settings.computers.iter().find(|one| one.address == address).cloned();
        let Some(known) = known.filter(|one| !self.computers_in_use().contains(&one.address)) else {
            return self.show_server(ui);
        };
        let busy = self.servers(|servers| {
            let seen = servers.apps.entry(id.into()).or_default();
            let busy = !seen.doing.is_empty();
            if !busy {
                let doing = l(format!("Taking this device's key off {}…", known.name));
                (seen.doing, servers.choosing) = (doing.into(), None);
            }
            busy
        });
        if busy {
            return;
        }
        self.show_server(ui);
        let (id, at, name) = (id.to_string(), address.to_string(), known.name);
        let there = at.clone();
        self.job(
            move |app| app.place_at(&there).and_then(|place| place.let_go()),
            // (Only now: before, its address and the way in are still needed.)
            move |app, ui, done| {
                app.homes.far.lock().unwrap_or_else(PoisonError::into_inner).remove(&at);
                app.update_state(ui, |state| {
                    state.settings.computers.retain(|one| one.address != at);
                    state.settings.servers_at.retain(|_, one| *one != at);
                });
                let why = done.err().map(|_| {
                    l(format!("{name} is off the list, but it still has this device's key, because it couldn't be reached. To take that off too, add it again and take it off the list while it is on."))
                });
                app.servers(|servers| {
                    let seen = servers.apps.entry(id.clone()).or_default();
                    seen.doing.clear();
                    seen.wrong = why.map(Into::into).unwrap_or_default();
                });
                app.show_server(ui);
                app.look_at_server(&id);
                app.when_idle(ui);
            },
        );
    }

    /// Its computer is gone for good: it leaves the Library, and nothing is asked of that
    /// computer. (Where it does come back, the app is found on it at the next start.)
    fn let_server_go(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let page = format!("server:{id}"); // (not shown)
        self.update_state(ui, |state| {
            state.settings.servers_at.remove(id);
            state.remove(&page);
        });
        self.updates.lock().unwrap().remove(&page);
        self.servers(|servers| {
            let seen = servers.apps.entry(id.into()).or_default();
            *seen = Seen { app: seen.app.take(), ..Seen::default() };
        });
        ui.global::<Store>().set_installed_version(SharedString::new());
        self.refresh(ui);
        self.show_server(ui);
        self.look_at_server(id);
    }

    /// Show the folders in one, to choose from.
    fn look_in_folder(self: &Arc<Self>, id: &str, key: &str, at: String) {
        let (there, key, computer) = (id.to_string(), key.to_string(), self.server_at(id));
        let asked = (there.clone(), key.clone());
        self.servers(|servers| servers.looking = Some(asked.clone()));
        self.job(
            // (One that has gone since: the person's own folder.)
            move |app| {
                let place = app.place_on(&computer)?;
                let (at, names) = place.folders_in(&at).or_else(|_| place.folders_in(""))?;
                let (top, good) = (at == place.top(), place.may_give(&at));
                Ok::<_, Error>(Choosing { app: there, key, at, names, top, good })
            },
            move |app, ui, found| match found {
                // (Cancelled meanwhile, or another page was opened.)
                _ if app.servers(|servers| servers.looking.take_if(|one| *one == asked)).is_none() => {}
                Ok(choosing) => {
                    app.servers(|servers| servers.choosing = Some(choosing));
                    app.show_server(ui);
                }
                Err(e) => app.toast(ui, &e.told("").summary, true),
            },
        );
    }

    fn give_folder(self: &Arc<Self>, ui: &AppWindow, id: &str, key: &str, at: Option<String>) {
        let set = |folders: &mut Folders| match &at {
            Some(at) => drop(folders.insert(key.to_string(), at.clone())),
            None => drop(folders.remove(key)),
        };
        let installed = self.servers(|servers| {
            servers.choosing = None;
            let seen = servers.apps.entry(id.to_string()).or_default();
            let mut folders = match &seen.found {
                Some(found) => found.installed.folders.clone(),
                None => seen.folders.clone().unwrap_or_default(),
            };
            set(&mut folders);
            match &seen.found {
                Some(_) => Some(folders),
                None => {
                    seen.folders = Some(folders);
                    None
                }
            }
        });
        let Some(folders) = installed else { return self.show_server(ui) };
        let one = id.to_string();
        self.change_server(ui, id, "", "Giving it the folder. It restarts for that…", move |_, place| {
            place.give_folders(&one, &folders, &mut |_| true).map(drop)
        });
    }

    /// Make the first account of the server on the page.
    pub fn make_server_owner(self: &Arc<Self>, ui: &AppWindow, name: &str, password: &str) {
        let Some(id) = server_id(&ui.global::<Store>().get_app().id) else { return };
        if let Some(problem) = account::problem(name, password) {
            self.servers(|servers| servers.apps.entry(id).or_default().wrong = l(problem).into());
            return self.show_server(ui);
        }
        let who = Owner {
            name: name.trim().into(),
            password: password.into(),
            language: language(),
            folders: Default::default(),
        };
        self.change_server(ui, &id.clone(), "", "Making your account…", move |app, place| {
            let found = place.find(&id)?.ok_or_else(|| Error::NotFound(id.clone()))?;
            let called = |key: &String| (key.clone(), l(folder_name(key)).to_string());
            let who = Owner { folders: found.installed.folders.keys().map(called).collect(), ..who };
            place.make_owner(app.catalog().http().as_ref(), &found.installed, &who)
        });
    }

    /// The answer was yes: back to `before`, the version the question named, on the computer
    /// it was about.
    pub(crate) fn server_goes_back(self: &Arc<Self>, ui: &AppWindow, id: &str, at: &str, before: String) {
        if self.server_at(id).as_deref() != Some(at) {
            return self.look_at_server(id);
        }
        let one = id.to_string();
        self.change_server(ui, id, "", "Going back to the version before…", move |_, place| {
            place.go_back(&one, &before, &mut |_| true).map(drop)
        });
    }

    pub(crate) fn server_data_goes(self: &Arc<Self>, ui: &AppWindow, id: &str, at: &str) {
        if self.server_at(id).as_deref() != Some(at) {
            return self.look_at_server(id);
        }
        let one = id.to_string();
        self.change_server(ui, id, "", "Deleting…", move |_, place| {
            // (What was left of one that was removed was meant, and not one that was set up
            // from another device since.)
            match place.find(&one)? {
                Some(_) => Ok(()),
                None => place.remove(&one, true),
            }
        });
    }

    /// Set a server up, or bring it to a newer version: what `Action::ServerApp` does.
    /// `say` puts a line and how far it is on the button; a no from `going` calls a
    /// download off.
    pub(crate) fn set_up_server(
        &self,
        id: &str,
        say: &mut dyn FnMut(&str, Option<f32>),
        going: &dyn Fn() -> bool,
    ) -> Result<Outcome> {
        let app = self.catalog().servers().into_iter().find(|one| one.id == id);
        let app = app.ok_or_else(|| Error::NotFound("This app is no longer on the list.".into()))?;
        let at = self.server_at(id);
        let place = self.place_of(id)?;
        let place = place.as_ref();
        // (Its administrator's password is asked for on the page, and the install goes on then.)
        let asking = |e: Error| {
            if e.told("").action == Action::Password {
                self.servers(|servers| {
                    servers.form = Some(Form { app: id.into(), what: Ask::Password });
                    servers.apps.entry(id.into()).or_default().waits = INSTALL.into();
                });
            }
            e
        };
        let ready = place.ready()?;
        if ready == Ready::NeedsPodman && at.as_deref().is_some_and(|at| !at.is_empty()) {
            say("Getting that computer ready for it…", None);
            place.get_podman().map_err(asking)?;
            place.ready()?;
        } else if ready == Ready::NeedsPodman {
            say("Installing what it needs. Your system may ask for your password…", None);
            let platform = self.platform.read().unwrap().clone();
            let podman = crumpet_fetch_install::needs::set_up_package(&platform, crumpet_fetch::told::Helper::Podman);
            let podman = podman.ok_or_else(|| {
                Told::new("Home server apps can't run on this system.")
                    .detail("They run in Podman, which this system does not come with and has no package of.")
            })?;
            self.install_requirement(&podman)?;
            if place.ready()? == Ready::NeedsPodman {
                return Err(Told::new("Home server apps can't run here yet.")
                    .detail("Podman was installed, but it does not start. Restart the computer and try again.")
                    .into());
            }
        }
        let mut tell = |step: Step| {
            match step {
                Step::Downloading(done, of) => {
                    let share = (done as f32 / of.max(1) as f32).min(1.0);
                    say(&format!("Downloading  ·  {}%", (share * 100.0) as u32), Some(share * 0.9));
                }
                Step::Copying => say("Copying its data first, for the way back…", Some(0.92)),
                Step::Starting => say("Starting it…", Some(0.96)),
                Step::GoingBack => say("It didn't start. Going back to the version before…", Some(0.96)),
            }
            going()
        };
        let message = if let Some(found) = place.find(id)? {
            match place.update(&app, &mut tell)? {
                // (One the person stopped stays off.)
                Updated::Same | Updated::Yes if found.installed.off => format!("{} is up to date.", app.name),
                Updated::Same | Updated::Yes => format!("{} is up to date and running.", app.name),
                Updated::WentBack(why) => {
                    return Err(Told::new(format!(
                        "The new version of {NAME} didn't start, so the one before runs again."
                    ))
                    .plain("The new version didn't start, so the one before runs again.")
                    .detail(why)
                    .with_log()
                    .into())
                }
            }
        } else {
            let folders = self.servers(|servers| servers.apps.get(id).and_then(|seen| seen.folders.clone()));
            let folders = folders.unwrap_or_else(|| likely_folders(&app, place));
            place.install(&app, &folders, &mut tell)?;
            format!("{} is running.", app.name)
        };
        Ok(Outcome { message, file: None, store_managed: false, flatpak_app: None, package: None, source: None })
    }

    /// Open a server's page, in what opens pages here.
    pub(crate) fn open_server(self: &Arc<Self>, ui: &AppWindow, page: String, name: String) {
        use crumpet_fetch_install::install::find_tv_browser;
        if self.opens_sites_in_browser() && find_tv_browser(&self.dirs).is_none() {
            // What opens it here is not there: fetched, and then opened.
            if self.needs_pin_to_install(&format!("open:{page}")) {
                let why = "Installing and removing apps on this device needs the PIN.";
                self.ask(ui, 2, "Enter the PIN", why, Guarded::ServerOpen(page, name));
                return;
            }
            self.toast(ui, &format!("Installing what {name} needs, then opening it…"), false);
            // (Pressed again while it is on its way: once is enough.)
            if !self.servers(|servers| std::mem::replace(&mut servers.browser_coming, true)) {
                self.job(
                    |app| app.ensure_browser_soon(&|| true),
                    move |app, ui, done| {
                        app.servers(|servers| servers.browser_coming = false);
                        match done {
                            Ok(_) => {
                                app.record_fetched(ui);
                                app.open_server(ui, page, name);
                            }
                            Err(e) => app.toast(ui, &e.to_string(), true),
                        }
                        app.when_idle(ui);
                    },
                );
            }
            return;
        }
        self.toast_opening(ui, &name);
        let Some(id) = server_id(&page) else { return };
        let at = self.server_at(&id);
        // (Another computer is asked for it, which may take a while to answer, or not do so.)
        self.job(
            move |app| app.server_address(&id, &at),
            move |app, ui, address| match address.and_then(|address| app.open_page_of_ours(&address)) {
                Ok(()) => app.note_played(ui, &page, 0),
                Err(e) => app.toast(ui, &in_words(&e, &name), true),
            },
        );
    }

    /// Where a server is opened from here.
    fn server_address(&self, id: &str, at: &Option<String>) -> Result<String> {
        let place = self.place_on(at)?;
        let found = place.find(id)?.ok_or_else(|| Told::new("This app is not installed there."))?;
        // (Another computer's by its own address, once it is open to the home: that stays good
        // when the store is closed.)
        let far = at.as_ref().is_some_and(|at| !at.is_empty());
        let home = place.address_at_home(&found.installed).filter(|_| far);
        home.map_or_else(|| place.address(&found.installed), Ok)
    }

    /// Take a server off this computer; what it kept stays, and its page says so.
    pub(crate) fn remove_server(self: &Arc<Self>, ui: &AppWindow, page: &str) {
        let Some(id) = server_id(page) else { return };
        let (one, page, at) = (id.clone(), page.to_string(), self.server_at(&id));
        if !self.leaving.lock().unwrap().insert(page.to_lowercase()) {
            return;
        }
        self.servers(|servers| servers.choosing = None);
        self.job(
            move |app| app.place_on(&at)?.remove(&one, false),
            move |app, ui, done| {
                app.leaving.lock().unwrap().remove(&page.to_lowercase());
                match done {
                    Ok(()) => app.forget_entry(ui, &page, true),
                    Err(e) => {
                        let name = app.state().installed(&page).map(|entry| entry.name.clone()).unwrap_or_default();
                        app.toast(ui, &crate::problems::not_uninstalled(&e, &name), true);
                    }
                }
                app.look_at_server(&id);
            },
        );
        self.show_server(ui);
    }

    /// At the start: finish what a power cut left half done, and have the Library list the
    /// servers that are here and no others.
    pub(crate) fn find_servers(self: &Arc<Self>) {
        if self.homes.here.is_some() {
            self.find_servers_at("");
        }
        let far: Vec<String> = self.state().settings.computers.iter().map(|one| one.address.clone()).collect();
        far.iter().for_each(|at| self.find_servers_at(at));
    }

    /// The same for one computer. (One that is not reached says nothing of what is on it.)
    fn find_servers_at(self: &Arc<Self>, address: &str) {
        let (at, there) = (address.to_string(), address.to_string());
        self.job(
            move |app| {
                let place = app.place_at(&at).ok()?;
                let found = place.list().ok()?;
                let mut said = Vec::new();
                for id in found.iter().filter(|one| one.unfinished).map(|one| one.installed.app.id.clone()) {
                    let what = match place.mend(&id, &mut |_| true) {
                        Ok(Mended::WentBack(_)) => "The new version didn't start, so the one before runs again.",
                        Ok(Mended::TakenOff(_)) => "The app didn't start, so it was taken off again.",
                        _ => continue,
                    };
                    said.push((id, l(what).to_string()));
                }
                let again = found.iter().any(|one| one.unfinished);
                let found = if again { place.list().ok()? } else { found };
                Some((found, said))
            },
            move |app, ui, found| {
                let Some((found, said)) = found else { return };
                let mended = !said.is_empty();
                app.servers(|servers| {
                    said.into_iter().for_each(|(id, said)| servers.apps.entry(id).or_default().wrong = said);
                });
                if mended {
                    app.look_at_open_server(ui);
                }
                let page = |found: &Found| format!("server:{}", found.installed.app.id); // (not shown)
                let state = app.state();
                let of_ours = |id: &str| {
                    server_id(id)
                        .is_some_and(|id| state.settings.servers_at.get(&id).map_or("", String::as_str) == there)
                };
                let gone: Vec<String> =
                    state.library.iter().map(|app| app.id.clone()).filter(|id| of_ours(id)).collect();
                let gone: Vec<String> =
                    gone.into_iter().filter(|id| !found.iter().any(|one| page(one).eq_ignore_ascii_case(id))).collect();
                // (What is being set up now is that install's to write down.)
                let gone: Vec<String> = gone.into_iter().filter(|id| !app.installing_is(id)).collect();
                let new: Vec<&Found> = found
                    .iter()
                    .filter(|one| !app.installing_is(&page(one)))
                    .filter(|one| {
                        let had = state.installed(&page(one));
                        // (One that also runs on another computer stays the one there.)
                        had.is_none_or(|had| had.version != one.installed.app.version && of_ours(&had.id))
                    })
                    .collect();
                if gone.is_empty() && new.is_empty() {
                    return;
                }
                let entries: Vec<crate::state::InstalledApp> = new
                    .into_iter()
                    .map(|one| {
                        let before = state.installed(&page(one)).cloned();
                        crate::state::InstalledApp {
                            id: page(one),
                            name: one.installed.app.name.clone(),
                            version: one.installed.app.version.clone(),
                            ..before.unwrap_or_else(|| crate::state::InstalledApp {
                                installed_at: crate::state::now_unix(),
                                ..Default::default()
                            })
                        }
                    })
                    .collect();
                let on_it: Vec<String> = entries.iter().filter_map(|entry| server_id(&entry.id)).collect();
                app.update_state(ui, |state| {
                    for id in on_it {
                        state.settings.servers_at.insert(id, there.clone());
                    }
                    gone.iter().for_each(|id| drop(state.remove(id)));
                    entries.iter().for_each(|entry| state.record_install(entry.clone()));
                });
                app.refresh(ui);
                // (The open page may be about one that was thought to be on another computer.)
                app.look_at_open_server(ui);
            },
        );
    }

    /// The app that goes with the one on the page: Jellyfin with Jellyfin Server, and the
    /// other way round. So do Moonlight and Sunshine.
    pub(crate) fn load_goes_with(self: &Arc<Self>, ui: &AppWindow, generation: u64) {
        let store = ui.global::<Store>();
        store.set_goes_with(AppCard::default());
        let Some(id) = AppId::parse(&store.get_app().id) else { return };
        self.job(
            move |app| app.catalog().goes_with(&id),
            move |app, ui, with| {
                let store = ui.global::<Store>();
                let same = app.details_generation.load(std::sync::atomic::Ordering::SeqCst) == generation;
                if let (Some(with), true) = (with, same) {
                    let own = AppId::parse(&store.get_app().id);
                    let is_server = own.as_ref().is_some_and(|id| id.source == SourceKind::Server);
                    let sends = |id: &AppId| crate::sunshine::Sender::of(id).is_some();
                    store.set_goes_with_is(l(match () {
                        _ if is_server => "Its app for this device",
                        _ if own.as_ref().is_some_and(sends) => "The app for your other devices",
                        _ if sends(&with.id) => "For the computer your games are on",
                        _ => "The server it goes with",
                    }));
                    store.set_goes_with(app.card_open(&with));
                }
            },
        );
    }
}
