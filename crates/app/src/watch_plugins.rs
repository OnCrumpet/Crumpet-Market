//! The plugins of movies and TV: a switch for each streaming service, the person's own key
//! for who has what, and their own servers (Jellyfin, Emby, Plex, and those for music alone
//! that speak OpenSubsonic, such as Navidrome), with signing in to them.
//! What is switched on and signed in to is kept by Crumpet Fetch, for every Crumpet app.
//!
//! On a TV each sign-in can be done there, by a link or by a code to scan: a server's own
//! code where it has one (Jellyfin, Plex), and the page that sealed words come from
//! (`crumpet_fetch_accounts::phone`) for a key, an address or a password.

use crate::cards::tint_for;
use crate::i18n::tr;
use crate::pictures::code_image;
use crate::text::{initials, l};
use crate::{App, AppWindow, PluginGroup, PluginRow, Shell, Store, Watch};
use crumpet_fetch::error::{Error, Result};
use crumpet_fetch::watch::shelf::{Server, Software};
use crumpet_fetch::watch::{front, open, services::Service, streaming};
use crumpet_fetch_accounts::media_server::{self, Code, Poll};
use crumpet_fetch_accounts::phone::{OwnServer, What};
use crumpet_fetch_accounts::secrets;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What a service's plugin is called: `watch:netflix`.
pub(crate) const SERVICE: &str = "watch:"; // (not shown)
/// The key's. (No service is called that.)
pub(crate) const KEY: &str = "watch:key"; // (not shown)
/// `server:jellyfin`, and `server:jellyfin:<number>` for one that is signed in to.
pub(crate) const SERVER: &str = "server:"; // (not shown)

/// `PluginRow.kind`.
const KIND_SERVICE: i32 = 6;
const KIND_KEY: i32 = 7;
const KIND_SERVER: i32 = 8;

/// What the on-screen keyboard is asked for (`Watch.type-what`).
mod typed {
    pub const KEY: i32 = 0;
    pub const ADDRESS: i32 = 1;
    pub const NAME: i32 = 2;
    pub const PASSWORD: i32 = 3;
    /// A key made on the server's own page.
    pub const OWN_KEY: i32 = 4;
    /// The name, or nothing for whoever has such a key.
    pub const NAME_OR_KEY: i32 = 5;
}

/// What the person is signed in to, as it was last read from the keyring; and what of a
/// server has been typed so far on a TV.
#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) servers: Vec<Server>,
    has_key: bool,
    typing: Option<(Software, OwnServer)>,
}

fn server_id(server: &Server) -> String {
    format!("{}:{}", server.software.plugin(), server.id) // (not shown)
}

fn software_of(id: &str) -> Option<Software> {
    Software::ALL
        .into_iter()
        .find(|software| id == software.plugin() || id.starts_with(&format!("{}:", software.plugin())))
}

/// What is at this address. (A server for music alone is asked in another way.)
fn find(http: &dyn crumpet_fetch::http::Http, software: Software, address: &str) -> Result<media_server::Found> {
    match software {
        Software::Subsonic => media_server::look_subsonic(http, address),
        _ => media_server::look(http, address),
    }
}

fn about(software: Software) -> &'static str {
    match software {
        Software::Jellyfin | Software::Emby => "Movies, TV and music on your own server",
        Software::Plex => "Movies, TV and music on your Plex servers",
        Software::Subsonic => "Music on your own server",
    }
}

/// Whether this is one of these plugins.
pub(crate) fn is_one(id: &str) -> bool {
    id.starts_with(SERVICE) || id.starts_with(SERVER)
}

impl App {
    /// The services as far as they are known: with a key, those of the person's country once
    /// the tab has been open.
    fn services_known(&self) -> Vec<Service> {
        let read = self.watching.lock().unwrap().services.clone();
        if read.is_empty() {
            open::services(&self.country())
        } else {
            read
        }
    }

    /// Their groups on "Yours".
    pub(crate) fn watch_groups(&self, dark: bool) -> Vec<PluginGroup> {
        let choices = front::Choices::open(&self.watch_files().choices).unwrap_or_default();
        let services = self.services_known().into_iter().map(|service| {
            let id = service.plugin();
            let about = match (service.movies, service.shows) {
                (true, false) => "Movies",
                (false, true) => "TV shows",
                _ => "Movies and TV shows",
            };
            let logo = crate::watch_pictures::kept_logo(&service.id, dark);
            let on = choices.has(&id);
            PluginRow {
                on,
                id: id.into(),
                name: service.name.as_str().into(),
                about: l(about),
                letters: initials(&service.name).into(),
                tint: tint_for(&service.name),
                icon: logo.unwrap_or_default(),
                browse: on,
                kind: KIND_SERVICE,
                ..Default::default()
            }
        });
        let (has_key, servers) = {
            let watching = self.watching.lock().unwrap();
            (watching.kept.has_key, watching.kept.servers.clone())
        };
        let mut key = PluginRow {
            id: KEY.into(),
            name: "Movie of the Night".into(), // (not shown)
            about: l("Who has what in your country, and what it costs"),
            letters: "MN".into(), // (not shown)
            tint: tint_for(KEY),
            status: l(if has_key { "Your key is saved" } else { "Needs a key of your own" }),
            mark: i32::from(has_key),
            on: true,
            kind: KIND_KEY,
            ..Default::default()
        };
        self.dress(&mut key);
        let rows: Vec<PluginRow> = std::iter::once(key).chain(services).collect();
        let own: Vec<PluginRow> = Software::ALL
            .into_iter()
            .map(|software| {
                let there: Vec<&str> =
                    servers.iter().filter(|s| s.software == software).map(|s| s.name.as_str()).collect();
                let mut row = PluginRow {
                    id: software.plugin().into(),
                    name: software.name().into(),
                    about: l(about(software)),
                    letters: initials(software.name()).into(),
                    tint: tint_for(software.name()),
                    status: if there.is_empty() { l("Not signed in") } else { there.join(", ").into() },
                    mark: i32::from(!there.is_empty()),
                    on: choices.has(&software.plugin()),
                    kind: KIND_SERVER,
                    account: if there.is_empty() { 1 } else { 2 },
                    ..Default::default()
                };
                self.dress(&mut row);
                row
            })
            .collect();
        let group = |title: &str, rows: Vec<PluginRow>| PluginGroup {
            title: l(title),
            accounts: rows.iter().any(|row| row.account == 1),
            rows: ModelRc::new(VecModel::from(rows)),
        };
        vec![group("Movies and TV", rows), group("Your own movies, TV and music", own)]
    }

    /// The rows a TV has under "Accounts" for them: one to sign in for each kind of server,
    /// and one to sign out for each server.
    pub(crate) fn watch_accounts(&self) -> Vec<PluginRow> {
        let watching = self.watching.lock().unwrap();
        let row = |id: String, name: &str, account: i32, kind: i32, what: &'static str| PluginRow {
            id: id.into(),
            name: name.into(),
            about: l(what),
            letters: initials(name).into(),
            tint: tint_for(name),
            on: true,
            kind,
            account,
            ..Default::default()
        };
        let has_key = if watching.kept.has_key { 2 } else { 1 };
        let what = "Who has what in your country, and what it costs";
        let mut rows = vec![row(KEY.into(), "Movie of the Night", has_key, KIND_KEY, what)]; // (not shown)
        for software in Software::ALL {
            rows.push(row(software.plugin(), software.name(), 1, KIND_SERVER, about(software)));
        }
        for server in &watching.kept.servers {
            rows.push(row(server_id(server), &server.name, 2, KIND_SERVER, about(server.software)));
        }
        drop(watching);
        rows.iter_mut().for_each(|row| self.dress(row));
        rows
    }

    /// The website of one of them.
    pub(crate) fn watch_plugin_page(id: &str) -> &'static str {
        match id {
            KEY => "https://developers.movieofthenight.com/", // (not shown)
            _ => match software_of(id) {
                Some(Software::Jellyfin) => "https://jellyfin.org/", // (not shown)
                Some(Software::Emby) => "https://emby.media/",       // (not shown)
                Some(Software::Plex) => "https://www.plex.tv/",      // (not shown)
                Some(Software::Subsonic) => "https://www.navidrome.org/", // (not shown)
                None => "",
            },
        }
    }

    /// Look in the keyring for what the person is signed in to.
    pub(crate) fn load_watch_accounts(self: &Arc<Self>) {
        self.job(
            |app| {
                let key = app.keeper.take(secrets::STREAMING_KEY).is_some_and(|key| !key.trim().is_empty());
                (key, media_server::servers(&app.keeper))
            },
            |app, ui, (has_key, servers)| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    watching.kept.has_key = has_key;
                    watching.kept.servers = servers;
                }
                app.show_watch_servers(ui);
                app.show_plugins(&ui.global::<Store>());
            },
        );
    }

    /// The servers of the plugin whose page is open.
    pub(crate) fn show_watch_servers(&self, ui: &AppWindow) {
        let Some(software) = software_of(&ui.global::<Store>().get_plugin().id) else { return };
        let servers: Vec<crate::WatchServer> = {
            let watching = self.watching.lock().unwrap();
            let of_it = watching.kept.servers.iter().filter(|server| server.software == software);
            of_it
                .map(|server| crate::WatchServer {
                    id: server_id(server).into(),
                    name: server.name.as_str().into(),
                    who: server.who.as_str().into(),
                    address: server.address.as_str().into(),
                })
                .collect()
        };
        ui.global::<Watch>().set_servers(ModelRc::new(VecModel::from(servers)));
    }

    /// Switch a service, or a kind of server, on or off.
    pub(crate) fn switch_watch_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        if id == KEY {
            return;
        }
        if let Err(e) = front::Choices::switch(&self.watch_files().choices, id, on) {
            self.toast(ui, &e.told("").summary, true);
        }
        self.show_plugins(&ui.global::<Store>());
        self.watch_theirs_changed();
        // (The person's own servers have music too.)
        if id.starts_with(SERVER) {
            self.albums_changed(ui);
        }
        if on && software_of(id).is_some() {
            self.own_servers_are_due();
            self.read_own_servers();
        }
    }

    /// Show what the service of this plugin has.
    pub(crate) fn browse_watch_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let Some(service) = id.strip_prefix(SERVICE) else { return };
        // (Switched off, it is not to be looked through: switching it on may take the PIN.)
        if !front::Choices::open(&self.watch_files().choices).unwrap_or_default().has(id) {
            return;
        }
        let store = ui.global::<Store>();
        store.set_page(0);
        if store.get_home_tab() != crate::watch::TAB {
            store.invoke_show_home_tab(crate::watch::TAB);
        }
        // (From the front page of the tab, which is where Back leads; and that is asked for
        // first, since it may begin anew.)
        self.leave_watch();
        self.open_watch(ui);
        self.browse_service(ui, service, None);
    }

    /// Sign in from a tile, or on a TV from a row; pressed again meanwhile, stop.
    pub(crate) fn watch_sign_in(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let watch = ui.global::<Watch>();
        if watch.get_signing() == id {
            return self.watch_sign_in_stop(ui);
        }
        let on_tv = ui.global::<Store>().get_shell() == Shell::Tv;
        match software_of(id) {
            Some(Software::Plex) => self.ask_for_code(ui, Software::Plex, None),
            // (Its page has the boxes to type into.)
            _ if !on_tv => {}
            Some(_) => self.from_a_phone(ui, id, What::Server),
            None if id == KEY => self.from_a_phone(ui, id, What::Streaming),
            None => {}
        }
    }

    pub(crate) fn watch_sign_in_stop(self: &Arc<Self>, ui: &AppWindow) {
        self.watch_signing(ui, "");
        self.stop_store_signin(ui);
        self.watching.lock().unwrap().kept.typing = None;
    }

    /// Which of them is being signed in to. Every step of it goes on only while its number is
    /// still the last (`store_signin_turn`, which an added store's sign-in goes by too: only
    /// one code is ever shown).
    fn watch_signing(&self, ui: &AppWindow, id: &str) -> u64 {
        let watch = ui.global::<Watch>();
        watch.set_signing(id.into());
        watch.set_phone(false);
        watch.set_said(SharedString::new());
        self.store_signin_turn.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn signing_still(&self, turn: u64) -> bool {
        self.store_signin_turn.load(Ordering::SeqCst) == turn
    }

    /// It came to nothing: said where it was begun.
    fn watch_sign_in_failed(self: &Arc<Self>, ui: &AppWindow, e: &Error) {
        self.watch_sign_in_stop(ui);
        let told = e.told("");
        let said = [told.summary.as_str(), told.detail.as_str()];
        let said = said.iter().filter(|line| !line.is_empty()).map(|line| tr(line)).collect::<Vec<_>>().join(" ");
        ui.global::<Watch>().set_said(said.as_str().into());
        if ui.global::<Store>().get_shell() == Shell::Tv {
            self.toast(ui, &said, true);
        }
    }

    /// On a TV: show the codes that lead another device to the page where it is typed.
    fn from_a_phone(self: &Arc<Self>, ui: &AppWindow, id: &str, what: What) {
        self.stop_store_signin(ui);
        let turn = self.watch_signing(ui, id);
        self.phone_sheet(ui);
        ui.global::<Watch>().set_phone(true);
        let software = software_of(id);
        self.job(
            move |app| app.phones_answer(what, &|| app.signing_still(turn)),
            move |app, ui, answer| {
                if !app.signing_still(turn) {
                    return;
                }
                match (answer, software) {
                    (Err(e), _) => app.watch_sign_in_failed(ui, &e),
                    (Ok(None), _) => app.watch_sign_in_stop(ui),
                    (Ok(Some(key)), None) => app.save_watch_key(ui, &key),
                    (Ok(Some(said)), Some(software)) => match OwnServer::of(&said) {
                        Some(said) => app.sign_in_to_server(ui, software, said),
                        None => app.watch_sign_in_stop(ui),
                    },
                }
            },
        );
    }

    /// "On this TV", from the screen with those codes: the keyboard on the screen.
    pub(crate) fn type_watch_here(self: &Arc<Self>, ui: &AppWindow) {
        let id = ui.global::<Watch>().get_signing();
        // (The other device is waited for no more: only one of the two is to answer.)
        self.watch_sign_in_stop(ui);
        match software_of(&id) {
            Some(software) => {
                let empty = OwnServer { address: String::new(), name: String::new(), password: String::new() };
                self.watching.lock().unwrap().kept.typing = Some((software, empty));
                // (Where such a server is unless it was told otherwise.)
                let port = if software == Software::Subsonic { 4533 } else { 8096 };
                ui.global::<Watch>().set_type_example(format!("192.168.1.10:{port}").into()); // (not shown)
                self.ask_to_type(ui, typed::ADDRESS);
            }
            None => self.ask_to_type(ui, typed::KEY),
        }
    }

    fn ask_to_type(&self, ui: &AppWindow, what: i32) {
        let watch = ui.global::<Watch>();
        watch.set_type_what(what);
        watch.set_type_tick(watch.get_type_tick().wrapping_add(1));
    }

    /// It was typed on the TV: what comes next is asked for, or the sign-in is made.
    pub(crate) fn watch_typed(self: &Arc<Self>, ui: &AppWindow, what: i32, words: &str) {
        if what == typed::KEY {
            if !words.trim().is_empty() {
                self.save_watch_key(ui, words);
            }
            return;
        }
        let Some((software, mut said)) = self.watching.lock().unwrap().kept.typing.take() else { return };
        // (Nothing typed calls it off. A password may be empty: some have none at home.)
        if words.trim().is_empty() && ![typed::PASSWORD, typed::NAME_OR_KEY].contains(&what) {
            return;
        }
        let next = match what {
            typed::ADDRESS => {
                said.address = words.trim().to_string();
                // (Its own code spares the person the rest; and one for music alone says first
                // whether it takes a key.)
                if matches!(software, Software::Jellyfin | Software::Subsonic) {
                    return self.sign_in_to_server(ui, software, said);
                }
                typed::NAME
            }
            typed::NAME_OR_KEY if words.trim().is_empty() => typed::OWN_KEY,
            typed::NAME | typed::NAME_OR_KEY => {
                said.name = words.trim().to_string();
                typed::PASSWORD
            }
            _ => {
                said.password = words.to_string();
                return self.sign_in_to_server(ui, software, said);
            }
        };
        self.watching.lock().unwrap().kept.typing = Some((software, said));
        self.ask_to_type(ui, next);
    }

    /// Sign in to a server at home: with a code where only its address was given, else with
    /// the name and the password, or with a key: that stands where the password would, and
    /// there is no name with it.
    pub(crate) fn sign_in_to_server(self: &Arc<Self>, ui: &AppWindow, software: Software, said: OwnServer) {
        self.stop_store_signin(ui);
        let turn = self.watch_signing(ui, &software.plugin());
        ui.global::<Watch>().set_busy(true);
        self.job(
            {
                let said = said.clone();
                move |app| {
                    let http = app.catalog().http();
                    let found = find(http.as_ref(), software, &said.address)?;
                    let key = software == Software::Subsonic && said.name.is_empty() && !said.password.is_empty();
                    if key && !found.by_key {
                        let none = "This server takes no API keys. Sign in with your name and password there.";
                        return Err(Error::Unsupported(none.into()));
                    }
                    if key {
                        let server = media_server::with_key(http.as_ref(), &app.keeper, &found, said.password.trim())?;
                        return Ok((found, Some(server)));
                    }
                    if said.name.is_empty() {
                        return Ok((found, None));
                    }
                    let server =
                        media_server::with_password(http.as_ref(), &app.keeper, &found, &said.name, &said.password)?;
                    Ok((found, Some(server)))
                }
            },
            move |app, ui, done: Result<_>| {
                ui.global::<Watch>().set_busy(false);
                let (found, server) = match done {
                    Ok(done) => done,
                    Err(e) if app.signing_still(turn) => return app.watch_sign_in_failed(ui, &e),
                    Err(_) => return,
                };
                match server {
                    // (Kept already, whatever was pressed since: shown, and signed out of there.)
                    Some(server) => app.signed_in_to_servers(ui, vec![server]),
                    None if !app.signing_still(turn) => {}
                    None if found.by_code => app.ask_for_code(ui, found.software, Some(found)),
                    None if ui.global::<Store>().get_shell() == Shell::Tv => {
                        app.watch_signing(ui, "");
                        app.watching.lock().unwrap().kept.typing = Some((found.software, said));
                        app.ask_to_type(ui, if found.by_key { typed::NAME_OR_KEY } else { typed::NAME });
                    }
                    // (Its address is good: the page asks for the rest, and for a key where it
                    // takes one.)
                    None if software == Software::Subsonic => {
                        app.watch_signing(ui, "");
                        let watch = ui.global::<Watch>();
                        watch.set_found(found.name.as_str().into());
                        watch.set_found_at(found.address.as_str().into());
                        watch.set_found_keys(found.by_key);
                    }
                    None => {
                        let none = "This server gives out no codes. Sign in with your name and password there.";
                        app.watch_sign_in_failed(ui, &Error::Unsupported(none.into()));
                    }
                }
            },
        );
    }

    /// A server's own code, to type on any device or to scan: shown as an added store's is.
    fn ask_for_code(self: &Arc<Self>, ui: &AppWindow, software: Software, found: Option<media_server::Found>) {
        self.stop_store_signin(ui);
        let turn = self.watch_signing(ui, &software.plugin());
        let store = ui.global::<Store>();
        store.set_store_signin_id(software.plugin().into());
        let name = found.as_ref().map_or(software.name(), |found| found.name.as_str());
        store.set_store_signin_name(name.into());
        store.set_store_signin_state(1);
        self.job(
            move |app| {
                let http = app.catalog().http();
                match &found {
                    Some(found) => media_server::start(http.as_ref(), found),
                    None => media_server::start_plex(http.as_ref()),
                }
            },
            move |app, ui, started| {
                if !app.signing_still(turn) {
                    return;
                }
                let code = match started {
                    Ok(code) => code,
                    Err(e) => return app.watch_sign_in_failed(ui, &e),
                };
                let store = ui.global::<Store>();
                store.set_store_signin_code(code.user_code.as_str().into());
                store.set_store_signin_page(code.page.as_str().into());
                let scanned = if code.page_with_code.is_empty() { &code.page } else { &code.page_with_code };
                store.set_store_signin_picture(code_image(scanned));
                store.set_store_signin_whole(scanned.as_str().into());
                app.sign_in_shown();
                store.set_store_signin_state(2);
                app.job(
                    move |app| app.wait_for_server(&code, turn),
                    move |app, ui, done| match done {
                        // (Approved a moment after it was called off: it is kept, so it is shown.)
                        Ok(servers) if !servers.is_empty() => app.signed_in_to_servers(ui, servers),
                        Err(e) if app.signing_still(turn) => app.watch_sign_in_failed(ui, &e),
                        _ => {}
                    },
                );
            },
        );
    }

    /// Ask, as often as is allowed, whether the code was entered. Nothing where the person
    /// stopped waiting.
    fn wait_for_server(&self, code: &Code, turn: u64) -> Result<Vec<Server>> {
        let ran_out = || Error::Unsupported("The code ran out before it was entered. Try again.".into());
        let http = self.catalog().http();
        let started = Instant::now();
        loop {
            let until = Instant::now() + Duration::from_secs(if self.inline { 0 } else { code.interval.max(1) });
            while self.signing_still(turn) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(200));
            }
            if !self.signing_still(turn) {
                return Ok(Vec::new());
            }
            match media_server::poll(http.as_ref(), &self.keeper, code)? {
                Poll::Done(servers) => return Ok(servers),
                Poll::Pending => {}
                Poll::Expired => return Err(ran_out()),
            }
            if started.elapsed().as_secs() > code.expires_in.max(60) {
                return Err(ran_out());
            }
        }
    }

    fn signed_in_to_servers(self: &Arc<Self>, ui: &AppWindow, servers: Vec<Server>) {
        self.watch_sign_in_stop(ui);
        self.let_go_of_browser();
        let names = servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>().join(", ");
        self.toast(ui, &tr("Signed in to {}").replacen("{}", &names, 1), false);
        ui.global::<Watch>().set_found(SharedString::new());
        self.load_watch_accounts();
        self.watch_changed(ui);
        // What is there is read at once, or the first title looked up would not be found in it.
        self.job(
            move |app| {
                let files = app.watch_files();
                let http = app.catalog().http();
                let read = |server: &Server| {
                    // (Each on its own: a server may have the one and not the other.)
                    let (http, shelves) = (http.as_ref(), &files.shelves);
                    let music = media_server::refresh_music(http, &app.keeper, shelves, server).err();
                    if !server.software.has_movies() {
                        return music;
                    }
                    media_server::refresh(http, &app.keeper, shelves, server).err().or(music)
                };
                servers.iter().filter_map(read).next()
            },
            |app, ui, failed| {
                if let Some(e) = failed {
                    app.toast(ui, &e.told("").summary, true);
                }
                app.watch_theirs_changed();
                app.albums_changed(ui);
            },
        );
    }

    /// Sign out: of the server with this id, or forget the key.
    pub(crate) fn watch_sign_out(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if id == KEY {
            return self.save_watch_key(ui, "");
        }
        let server = {
            let watching = self.watching.lock().unwrap();
            watching.kept.servers.iter().find(|server| server_id(server) == id).cloned()
        };
        let Some(server) = server else { return };
        // (First of all: a picture that is on its way sees it, and is not kept.)
        self.leave_server(ui, &server.id);
        self.job(
            move |app| {
                let shelves = app.watch_files().shelves;
                let done = media_server::sign_out(app.catalog().http().as_ref(), &app.keeper, &shelves, &server);
                app.forget_pictures_of(&server.id);
                (done, server)
            },
            |app, ui, (done, server)| {
                match done {
                    Ok(true) => app.toast(ui, &tr("Signed out of {}").replacen("{}", &server.name, 1), false),
                    // (It has no list of devices. What it was asked with is gone from here.)
                    Ok(false) if server.software == Software::Subsonic => {
                        let said =
                            tr("Signed out of {}. If you used an API key, you can delete it on the server's own page.");
                        app.toast(ui, &said.replacen("{}", &server.name, 1), false)
                    }
                    // The sign-in is gone from here all the same.
                    Ok(false) => {
                        let said =
                            tr("Signed out here. {} still lists this device: take it out there too if you like.");
                        app.toast(ui, &said.replacen("{}", &server.name, 1), false)
                    }
                    Err(e) => app.toast(ui, &e.told("").summary, true),
                }
                app.load_watch_accounts();
                app.watch_theirs_changed();
                app.watch_changed(ui);
                app.albums_changed(ui);
            },
        );
    }

    /// Keep the person's key, once it is known to be taken; empty forgets it.
    pub(crate) fn save_watch_key(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        self.stop_store_signin(ui);
        let turn = self.watch_signing(ui, if key.trim().is_empty() { "" } else { KEY });
        let key = key.trim().to_string();
        let cleared = key.is_empty();
        ui.global::<Watch>().set_busy(!cleared);
        self.job(
            move |app| {
                if cleared {
                    app.keeper.forget(secrets::STREAMING_KEY);
                    return Ok(true);
                }
                streaming::check(app.catalog().http().as_ref(), &key)?;
                // (Stopped meanwhile: it is not kept.)
                if !app.signing_still(turn) {
                    return Ok(false);
                }
                app.keeper.put(secrets::STREAMING_KEY, &key).map(|()| true)
            },
            move |app, ui, done: Result<bool>| {
                ui.global::<Watch>().set_busy(false);
                match done {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(e) if app.signing_still(turn) => return app.watch_sign_in_failed(ui, &e),
                    Err(_) => return,
                }
                if app.signing_still(turn) {
                    app.watch_sign_in_stop(ui);
                }
                if cleared {
                    // (A save writes down what the keyring could not be told to forget, to be
                    // forgotten at the next start: else the key would be back then.)
                    // (Where that could not be written either, it is said, and not "forgotten".)
                    if !app.saved_state(ui, |_| {}) {
                        app.load_watch_accounts();
                        return app.watch_changed(ui);
                    }
                }
                app.toast(ui, if cleared { "Key forgotten" } else { "Key saved on this device" }, false);
                app.load_watch_accounts();
                app.watch_changed(ui);
            },
        );
    }

    /// What a hint on the tab offers: the page, or on a TV the sign-in, of the plugin that
    /// brings it.
    pub(crate) fn follow_hint(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        let on_tv = store.get_shell() == Shell::Tv;
        if id == crate::watch_show::ADD_KEY && on_tv {
            return self.watch_sign_in(ui, KEY);
        }
        store.set_page(crate::plugins::PAGE);
        if on_tv {
            // (Its accounts, or the switches of the services: see `Store.tv-settings-at`.)
            store.set_tv_settings_at(if id == crate::watch_show::ADD_SERVER { 13 } else { 14 });
            return;
        }
        store.invoke_show_plugins(0);
        if id == crate::watch_show::ADD_KEY {
            self.open_plugin(ui, KEY);
        }
    }
}
