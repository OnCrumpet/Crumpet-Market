//! Torrents the person brings to the store: a pasted magnet link, or a `.torrent`
//! file given by its place on the computer or its address. Each gets a page; a
//! torrent client does the downloading.

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppWindow, Download, Store, TorrentFile};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::torrent;
use crumpet_fetch_install::install::Dirs;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

/// The most a `.torrent` file is read up to. They are small; one that is not is
/// something else with that ending.
const LARGEST: u64 = 8 * 1024 * 1024;

/// Where the search plugins the person added are kept.
pub(crate) fn plugins_folder(dirs: &Dirs) -> PathBuf {
    dirs.config.join("torrent-plugins")
}

/// Does this look like a `.torrent` file's place or address, not search words?
pub(crate) fn names_a_file(input: &str) -> bool {
    let input = input.trim();
    let path = input.split(['?', '#']).next().unwrap_or(input);
    !input.is_empty() && path.to_ascii_lowercase().ends_with(".torrent") // (not shown)
}

impl App {
    /// Read the `.torrent` file `input` names, away from the interface, and open the
    /// page of the torrent it describes.
    pub(crate) fn open_torrent_file(self: &Arc<Self>, ui: &AppWindow, input: &str) {
        let _ = ui;
        let input = input.trim().to_string();
        self.job(
            move |app| -> Result<AppId, String> {
                // A file of its own for each: two opened close together each read theirs.
                static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                let mut fetched = None;
                let local = crumpet_fetch::torrent::local_path(&input);
                let file = if input.starts_with("https://") || input.starts_with("http://") {
                    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let name = format!("fetched-{}-{n}.torrent", std::process::id()); // (not shown)
                    let kept = app.dirs.cache.join("torrents").join(name);
                    if let Some(folder) = kept.parent() {
                        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
                    }
                    // One that the person's Prowlarr or Jackett gave is kept without their key:
                    // it goes back in for this request, and nowhere else.
                    let address = match app.indexers() {
                        Some((connection, _)) => connection.with_key(&input),
                        None => input.clone(),
                    };
                    // Stopped as soon as it is larger than any torrent file is.
                    app.catalog()
                        .http()
                        .download(&address, &kept, &mut |done, _| done <= LARGEST)
                        .map_err(|e| e.to_string())?;
                    fetched = Some(kept.clone());
                    kept
                } else {
                    local
                };
                let read = || -> Result<torrent::Torrent, String> {
                    let size = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
                    if size > LARGEST {
                        return Err("That is not a torrent file.".to_string());
                    }
                    torrent::from_file(&std::fs::read(&file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
                };
                let read = read();
                if let Some(done_with) = fetched {
                    let _ = std::fs::remove_file(done_with);
                }
                let mut found = read?;
                // What a search said of it (who has it, where it was found) is not in
                // the file: it is carried over from the result that led here.
                if let Some(result) = torrent::all_remembered().into_iter().find(|known| {
                    known.file == input || (!known.file.is_empty() && known.file == torrent::without_key(&input))
                }) {
                    found.seeds = found.seeds.or(result.seeds);
                    found.leech = found.leech.or(result.leech);
                    found.published = found.published.or(result.published);
                    if found.site.is_empty() {
                        found.site = result.site;
                    }
                    if found.page.is_empty() {
                        found.page = result.page;
                    }
                    found.rights = result.rights;
                    // The name it was found under is the one people know it by:
                    // the file's own is often a folder's name.
                    if !result.name.trim().is_empty() {
                        found.name = result.name;
                    }
                }
                let id = AppId::new(SourceKind::Torrent, found.hash.clone());
                torrent::remember(found);
                Ok(id)
            },
            move |app, ui, found| match found {
                Ok(id) => app.open(ui, &id.to_string()),
                Err(e) => app.toast(ui, &format!("Couldn't read that torrent file: {e}"), true),
            },
        );
    }

    /// Write down the torrents the person has brought, so their pages are still
    /// there the next time the store is opened.
    pub(crate) fn keep_torrents(&self, ui: &AppWindow) {
        let known = torrent::all_remembered();
        if self.state().shared.torrents != known {
            self.update_state(ui, |state| state.torrents = known);
        }
    }

    /// A torrent a search found by the address of its file is not known until that
    /// file is read: do that, and show the torrent it really is. True when this was
    /// such a one, and its page is on the way.
    pub(crate) fn reads_torrent_first(self: &Arc<Self>, ui: &AppWindow, id: &str) -> bool {
        let unread = id
            .strip_prefix("torrent:")
            .and_then(torrent::remembered)
            // (A maker's own was read when it was found, and keeps its file's
            // address only to hand that file to a client.)
            .filter(|found| found.file_sha256.is_empty())
            .map(|found| found.file)
            .filter(|file| !file.is_empty());
        match unread {
            Some(file) => {
                self.open_torrent_file(ui, &file);
                true
            }
            None => false,
        }
    }

    /// Show in Plugins which search plugins there are, and whether they can run.
    pub(crate) fn show_torrent_plugins(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let names: Vec<SharedString> = crumpet_fetch::torrent_search::plugins(&plugins_folder(&self.dirs))
            .into_iter()
            .map(SharedString::from)
            .collect();
        store.set_torrent_plugins(ModelRc::new(VecModel::from(names)));
        store.set_torrent_search_ready(crumpet_fetch::torrent_search::python().is_some());
    }

    /// Look at a search plugin the person chose: a file on the computer, or the
    /// https address of one. It is fetched and looked at away from the interface,
    /// and kept only once the person has seen where it is from and what it may do.
    pub fn add_torrent_plugin(self: &Arc<Self>, ui: &AppWindow, from: &str) {
        let _ = ui;
        let from = from.trim().to_string();
        if from.is_empty() {
            return;
        }
        self.job(
            move |app| -> crumpet_fetch::Result<(String, String, String)> {
                let text = if from.starts_with("https://") || from.starts_with("http://") {
                    // Fetched afresh: a plugin is a program, and an answer kept from
                    // earlier is not what the address holds now. Plain http on the
                    // internet is asked about first (below).
                    app.catalog().http().get_landed(&from)?.0
                } else {
                    let file = Path::new(from.strip_prefix("file://").unwrap_or(&from));
                    std::fs::read_to_string(file)?
                };
                let name = crumpet_fetch::torrent_search::check(&from, &text)?;
                Ok((name, from, text))
            },
            move |app, ui, checked| match checked {
                Ok((name, from, text)) => {
                    app.when_answered(ui, move |app, ui| app.ask_to_add_plugin(ui, name, from, text))
                }
                Err(crumpet_fetch::Error::PlainHttp { url, host }) => {
                    let then = crate::gate::AfterPlainHttp::Plugin(url.clone());
                    app.when_answered(ui, move |app, ui| app.ask_plain_http(ui, &url, &host, None, then))
                }
                Err(e) => app.toast(ui, &format!("Couldn't add that plugin: {e}"), true),
            },
        );
    }

    /// Before a plugin is kept: where it is from, its fingerprint to compare with its
    /// maker's, and what it will be able to do on this device.
    fn ask_to_add_plugin(&self, ui: &AppWindow, name: String, from: String, text: String) {
        let fingerprint = crumpet_fetch::torrent_search::fingerprint(&text);
        let reach = if crumpet_fetch::torrent_search::shut_in_here() {
            l("It is a program. It will run shut away from your files and your other programs, with only the network.")
        } else {
            l("It is a program. On this device it cannot be shut away: it runs as you, and can read and change everything you can. Add it only if you trust whoever wrote it.")
        };
        // Fetched over plain http, it could have been changed on the way: said again
        // beside the fingerprint, which is how the person can tell.
        let plain = from.starts_with("http://") && !crumpet_fetch::http::is_local(&from);
        let said = match plain {
            true => format!("{name}, from {from}, over plain http"),
            false => format!("{name}, from {from}"),
        };
        let text_shown = format!("{}\nSHA-256: {fingerprint}\n\n{reach}", crate::i18n::tr(&said));
        self.ask(ui, 1, "Add this search plugin?", "", Guarded::AddPlugin(name, text));
        let store = ui.global::<Store>();
        store.set_gate_text(text_shown.into());
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Add it"));
    }

    /// The person said yes to a plugin they were shown.
    pub(crate) fn keep_torrent_plugin(self: &Arc<Self>, ui: &AppWindow, name: &str, text: &str) {
        match crumpet_fetch::torrent_search::add(&plugins_folder(&self.dirs), &format!("{name}.py"), text) {
            // What runs it is put in with the first one.
            Ok(name) if crumpet_fetch::torrent_search::python().is_none() => {
                let first = self.first_for(crumpet_fetch::told::Helper::Python);
                // (Nothing to put in here: a system that is one read-only image.)
                if first.any.is_empty() {
                    let said = [
                        "Search plugins need Python.".into(),
                        format!("{} isn't in this device's sources.", first.name),
                    ];
                    let said: Vec<String> = said.iter().map(|line: &String| crate::i18n::tr(line)).collect();
                    return self.toast(ui, &said.join(" "), true);
                }
                self.toast(ui, &format!("{name} added. It needs Python, which is being installed."), false);
                let then = |app: &Arc<App>, ui: &AppWindow| {
                    app.show_torrent_plugins(ui);
                    app.toast(ui, "Torrents your search plugins find now show when you search.", false);
                };
                self.ask_first(ui, first, String::new(), crate::first::Then::Do(Box::new(then)));
            }
            Ok(name) => self.toast(ui, &format!("{name} added. Torrents it finds now show when you search."), false),
            Err(e) => self.toast(ui, &format!("Couldn't add that plugin: {e}"), true),
        }
        self.show_torrent_plugins(ui);
    }

    pub fn remove_torrent_plugin(&self, ui: &AppWindow, name: &str) {
        crumpet_fetch::torrent_search::remove(&plugins_folder(&self.dirs), name);
        self.show_torrent_plugins(ui);
    }

    /// The person's qBittorrent, where they chose it as their torrent client.
    pub(crate) fn qbittorrent(&self) -> Option<crumpet_fetch_install::qbittorrent::Connection> {
        let settings = self.state().settings;
        let chosen = settings.torrent_client == "qbittorrent"; // (not shown)
        if !chosen || settings.qbittorrent_address.trim().is_empty() {
            return None;
        }
        Some(crumpet_fetch_install::qbittorrent::Connection {
            address: settings.qbittorrent_address,
            name: settings.qbittorrent_name,
            password: self.state().shared.sign_ins.qbittorrent_password,
        })
    }

    /// The Internet Archive is searched too (and what names no licence with it).
    pub fn set_archive_search(&self, ui: &AppWindow, on: bool, unstated: bool) {
        self.update_state(ui, |state| {
            state.settings.archive_off = !on;
            state.settings.archive_unstated = unstated;
        });
        let store = ui.global::<Store>();
        let settings = self.state().settings;
        store.set_archive_search(!settings.archive_off);
        store.set_archive_unstated(settings.archive_unstated);
    }

    /// The person's Prowlarr or Jackett, once it has answered to its key.
    pub(crate) fn indexers(&self) -> Option<(crumpet_fetch::indexers::Connection, crumpet_fetch::indexers::Kind)> {
        let settings = self.state().settings;
        let kind = crumpet_fetch::indexers::Kind::named(&settings.indexers_kind)?;
        if settings.indexers_address.trim().is_empty() {
            return None;
        }
        let connection = crumpet_fetch::indexers::Connection {
            address: settings.indexers_address,
            key: self.state().shared.sign_ins.indexers_key,
        };
        Some((connection, kind))
    }

    /// Show in Plugins where the person's Prowlarr or Jackett is.
    pub(crate) fn show_indexers(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let settings = self.state().settings;
        store.set_indexers_address(settings.indexers_address.clone().as_str().into());
        store.set_indexers_has_key(!self.state().sign_ins.indexers_key.is_empty());
        store.set_indexers_connected(self.indexers().is_some());
        store.set_archive_search(!settings.archive_off);
        store.set_archive_unstated(settings.archive_unstated);
    }

    /// Keep where the person's Prowlarr or Jackett is and its key, and ask it at
    /// once which it is: Settings says what answered. It is searched only once it
    /// has. An empty key keeps the one that is saved; an empty address forgets both.
    pub fn connect_indexers(self: &Arc<Self>, ui: &AppWindow, address: &str, key: &str) {
        let (address, key) = (address.trim().to_string(), key.trim().to_string());
        let forget = address.is_empty();
        self.update_state(ui, |state| {
            // A key saved for one address is never handed to another.
            let moved = state.settings.indexers_address != address;
            state.settings.indexers_kind = String::new();
            state.settings.indexers_address = address;
            if forget || (moved && key.is_empty()) {
                state.sign_ins.indexers_key = String::new();
            } else if !key.is_empty() {
                state.sign_ins.indexers_key = key;
            }
        });
        self.show_indexers(ui);
        let store = ui.global::<Store>();
        if forget {
            store.set_indexers_status(SharedString::new());
            return;
        }
        let settings = self.state().settings;
        let connection = crumpet_fetch::indexers::Connection {
            address: settings.indexers_address,
            key: self.state().shared.sign_ins.indexers_key,
        };
        store.set_indexers_status(l("Asking it…"));
        self.job(
            move |app| {
                let http = app.catalog().http();
                crumpet_fetch::indexers::check(http.as_ref(), &connection).map_err(|e| e.to_string())
            },
            |app, ui, answered| {
                let said = match answered {
                    Ok((kind, what)) => {
                        app.update_state(ui, |state| state.settings.indexers_kind = kind.name().to_string());
                        format!("Connected to {what}. A search now also asks it.")
                    }
                    Err(why) => why,
                };
                app.show_indexers(ui);
                ui.global::<Store>().set_indexers_status(l(said));
            },
        );
    }

    /// Crumpet Market's own torrent client, where it is the one chosen: it is, unless the
    /// person chose another, wherever Crumpet Market has one (not on Android).
    pub(crate) fn own_torrents(&self) -> Option<Arc<dyn crumpet_fetch::torrent::Client>> {
        self.state().settings.torrent_client.is_empty().then(|| self.torrents.clone()).flatten()
    }

    /// Show in Plugins which torrent client is chosen: 0 Crumpet Market's own, 1 the
    /// device's torrent app, 2 the person's qBittorrent.
    pub(crate) fn show_torrent_client(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let settings = self.state().settings;
        store.set_torrent_client_built_in(self.torrents.is_some());
        store.set_torrent_client(match settings.torrent_client.as_str() {
            "qbittorrent" => 2, // (not shown)
            "" if self.torrents.is_some() => 0,
            _ => 1,
        });
        store.set_torrent_share(settings.torrent_share);
        store.set_qbittorrent_address(settings.qbittorrent_address.as_str().into());
        store.set_qbittorrent_name(settings.qbittorrent_name.as_str().into());
        store.set_qbittorrent_has_password(!self.state().sign_ins.qbittorrent_password.is_empty());
    }

    /// Torrents go to Crumpet Market's own client (0), the device's torrent app (1) or the
    /// person's qBittorrent (2).
    pub fn set_torrent_client(&self, ui: &AppWindow, which: i32) {
        let name = match which {
            0 => "",
            2 => "qbittorrent", // (not shown)
            _ => "system",      // (not shown)
        };
        self.update_state(ui, |state| state.settings.torrent_client = name.to_string());
        ui.global::<Store>().set_qbittorrent_status(SharedString::new());
        self.show_torrent_client(ui);
    }

    /// Crumpet Market's own client shares the torrents the person made no choice for,
    /// or sends nothing of them to anyone.
    pub fn set_torrent_share(&self, ui: &AppWindow, share: bool) {
        self.update_state(ui, |state| {
            state.settings.torrent_share = share;
            state.settings.torrent_share_asked = true;
        });
        if let Some(client) = &self.torrents {
            client.share_by_default(share);
        }
        self.show_torrent_client(ui);
        self.show_sharing(ui);
    }

    /// Before the first torrent Crumpet Market's own client downloads: whether what
    /// the person downloads is shared with others. Asked once; neither answer is
    /// the one the keyboard starts on but "Don't share". True while it is asked.
    pub(crate) fn asks_to_share(&self, ui: &AppWindow, index: i32) -> bool {
        if self.state().settings.torrent_share_asked || self.own_torrents().is_none() {
            return false;
        }
        let is_torrent = {
            let current = self.current.lock().unwrap();
            current
                .release()
                .and_then(|release| release.options.get(index.max(0) as usize))
                .is_some_and(|option| option.plan.action == crumpet_fetch_install::install::Action::Torrent)
        };
        if !is_torrent {
            return false;
        }
        self.ask(
            ui,
            1,
            "Share what you download?",
            "A torrent comes from other people who share it. Shared, others can download it from this device while it arrives and once it is here. Not shared, Crumpet Market sends nothing of it to anyone. Some clients send less to one that shares nothing back, so it may download more slowly. Either way, the others sharing it see this device's address on the internet while it downloads. You can change this for each torrent on its page, and for new ones in Settings.",
            Guarded::ShareFirst(index),
        );
        let store = ui.global::<Store>();
        store.set_gate_no(l("Don't share"));
        store.set_gate_yes(l("Share"));
        true
    }

    /// Whether the torrent on the page is shared, with a switch for it where
    /// Crumpet Market's own client fetches it; where another client does, that it decides.
    pub(crate) fn show_sharing(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let key = store.get_app().id.to_string();
        let torrent = key.starts_with("torrent:"); // (not shown)
        let settings = self.state().settings;
        let (state, note) = match (torrent, settings.torrent_client.as_str(), self.own_torrents()) {
            (false, ..) => (0, ""),
            (true, "", Some(client)) => {
                let shared = client.sharing(&key).unwrap_or(settings.torrent_share);
                (if shared { 2 } else { 1 }, "")
            }
            (true, "qbittorrent", _) => (0, "qBittorrent decides whether this torrent is shared."),
            (true, ..) => (0, "The torrent app on this device decides whether this torrent is shared."),
        };
        store.set_torrent_sharing(state);
        store.set_torrent_sharing_note(l(note));
    }

    /// Share the torrent on the page, or never send any of it to anyone.
    pub fn set_torrent_sharing(&self, ui: &AppWindow, share: bool) {
        let key = ui.global::<Store>().get_app().id.to_string();
        self.set_download_sharing(ui, &key, share);
        self.show_sharing(ui);
    }

    /// Share one of the torrents Crumpet Market's own client has (`key`), or not.
    pub fn set_download_sharing(&self, ui: &AppWindow, key: &str, share: bool) {
        let Some(client) = self.own_torrents() else { return };
        // (Moving it between the two sessions looks over what is there: off the
        // window's thread.)
        let key = key.to_string();
        let moved = client.clone();
        if self.inline {
            if let Err(e) = moved.set_sharing(&key, share) {
                self.toast(ui, &e.to_string(), true);
            }
        } else {
            std::thread::spawn(move || {
                let _ = moved.set_sharing(&key, share);
            });
        }
        self.toast(ui, if share { "Shared with others" } else { "Not shared: nothing of it is sent to anyone" }, false);
    }

    /// Show in the Library every torrent Crumpet Market's own client has, and look again in
    /// a moment for as long as one of them is still arriving.
    pub(crate) fn show_downloads(self: &Arc<Self>, ui: &AppWindow) {
        self.open_tries(ui);
        let all = self.torrents.as_ref().map(|client| client.all()).unwrap_or_default();
        let arriving =
            self.waits_for_systems() || all.iter().any(|(_, progress)| !progress.finished && !progress.trouble);
        let rows: Vec<Download> = all
            .into_iter()
            .map(|(key, progress)| {
                let hash = key.strip_prefix("torrent:").unwrap_or(&key); // (not shown)
                let known = torrent::remembered(hash).map(|known| known.name).filter(|name| !name.is_empty());
                let percent = (progress.done * 100.0).floor() as u32;
                let (said, bar) = match (progress.trouble, progress.finished, progress.waiting) {
                    (true, _, _) => ("Something went wrong with this download.".to_string(), -1.0),
                    (_, true, _) => (format!("Downloaded to {}", progress.path), -1.0),
                    _ if progress.checking => ("Checking what is already here…".to_string(), -1.0),
                    (_, _, true) => ("Looking for others who have it…".to_string(), -1.0),
                    _ => (format!("Downloading: {percent}%"), progress.done),
                };
                let figures = torrent_figures(&progress);
                let mut status = l(said).to_string();
                let (checked, check_said) = check_of(hash);
                if checked > 0 {
                    status = format!("{status}  ·  {check_said}");
                }
                let shared = self.torrents.as_ref().and_then(|client| client.sharing(&key));
                Download {
                    sharing: match shared {
                        None => 0,
                        Some(false) => 1,
                        Some(true) => 2,
                    },
                    name: if progress.name.is_empty() { known.unwrap_or(key.clone()) } else { progress.name.clone() }
                        .into(),
                    id: key.into(),
                    status: if figures.is_empty() { status } else { format!("{status}  ·  {figures}") }.into(),
                    progress: bar,
                    place: if progress.finished { progress.path.as_str().into() } else { SharedString::new() },
                }
            })
            .collect();
        ui.global::<Store>().set_downloads(ModelRc::new(VecModel::from(rows)));
        self.show_activity(ui);
        // The TV's Library has them as a row of its own, made with its other rows.
        if ui.global::<Store>().get_shell() == crate::Shell::Tv {
            self.refresh(ui);
        }
        // One look every couple of seconds, however many asked for it.
        if arriving && !self.inline && !self.watching_downloads.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let (app, weak) = (self.clone(), ui.as_weak());
            slint::Timer::single_shot(std::time::Duration::from_secs(2), move || {
                app.watching_downloads.store(false, std::sync::atomic::Ordering::SeqCst);
                if let Some(ui) = weak.upgrade() {
                    app.show_downloads(&ui);
                }
            });
        }
    }

    /// All of a maker's own torrent is here, at `place`: what it brought is checked
    /// against what its maker published (see `official::check`), away from the
    /// interface (an image is gigabytes), once. A client that only pretends (the
    /// demo's) brought nothing to check, and is taken to match.
    pub(crate) fn check_arrived(self: &Arc<Self>, ui: &AppWindow, key: &str, place: &str) {
        let Some(found) = torrent::remembered(key) else { return };
        if !found.checked.is_empty() || found.official.is_empty() || place.is_empty() {
            return;
        }
        if !CHECKING.lock().unwrap().insert(key.to_string()) {
            return;
        }
        let pretends = self.own_torrents().is_some_and(|client| client.pretends());
        let (key, place) = (key.to_string(), place.to_string());
        self.show_check(ui);
        self.job(
            move |_| match pretends {
                true => (!found.sums.is_empty()).then_some(torrent::MATCHES),
                false => crumpet_fetch::official::check(&found, std::path::Path::new(&place)),
            },
            move |app, ui, checked| {
                CHECKING.lock().unwrap().remove(&key);
                if checked.is_none() {
                    app.could_not_check(&key);
                }
                if checked.is_some_and(|checked| torrent::note_checked(&key, checked)) {
                    app.keep_torrents(ui);
                }
                app.show_check(ui);
                app.show_downloads(ui);
            },
        );
    }

    /// What the page's torrent was found to be once it was all here: checking, its
    /// maker's checksum matched, or not (and then a way to delete it). Nothing for
    /// one with nothing to check it against.
    pub(crate) fn show_check(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let (state, said) = self.torrent_of(&id).map(|hash| check_of(&hash)).unwrap_or_default();
        store.set_torrent_check(state);
        store.set_torrent_check_said(said.into());
        self.show_try(ui);
    }

    /// Delete what a torrent brought, once the person said to: it did not match what
    /// its maker published. Only what Crumpet Market's own client put in the downloads
    /// folder, and the torrent is taken off the list of downloads.
    pub(crate) fn delete_download(self: &Arc<Self>, ui: &AppWindow, hash: &str) {
        let place = torrent::remembered(hash).map(|found| found.place).unwrap_or_default();
        let path = std::path::Path::new(&place);
        let downloads = self.dirs.downloads.clone();
        // (Never the downloads folder itself, nor anything outside it.)
        let inside = !place.is_empty() && path.starts_with(&downloads) && path != downloads.as_path();
        if !inside {
            self.toast(ui, "Crumpet Market did not put it there: delete it in its folder.", true);
            return;
        }
        let gone = match path.is_dir() {
            true => std::fs::remove_dir_all(path),
            false => std::fs::remove_file(path),
        };
        if let Err(e) = gone {
            self.toast(ui, &e.to_string(), true);
            return;
        }
        // The client's own folder for it, left empty, goes too.
        if let Some(folder) =
            path.parent().filter(|folder| folder.starts_with(&downloads) && *folder != downloads.as_path())
        {
            let _ = std::fs::remove_dir(folder);
        }
        if let Some(client) = &self.torrents {
            client.forget(&format!("torrent:{hash}"));
            client.forget(hash);
            // (Or fetched from a system's page, which the client knows it by.)
            let page = ui.global::<Store>().get_app().id.to_string();
            if self.torrent_of(&page).is_some_and(|of| of == hash) {
                client.forget(&page);
            }
        }
        let _ = torrent::arrived(hash, "", &[]);
        self.unchecked_again(ui, hash);
        self.show_downloads(ui);
        self.toast(ui, "Deleted", false);
        let id = ui.global::<Store>().get_app().id.to_string();
        let is_open = self.torrent_of(&id).is_some_and(|of| of == hash);
        self.forget_brought(hash);
        if is_open {
            self.open(ui, &id);
        }
    }

    /// What this torrent brought is gone: fetched again, it is another file, and is checked
    /// again.
    pub(crate) fn unchecked_again(&self, ui: &AppWindow, hash: &str) {
        let _ = torrent::note_checked(hash, "");
        self.keep_torrents(ui);
        // (Writing that down reads what was written before, which brings the old word back.)
        let _ = torrent::note_checked(hash, "");
    }

    /// Ask whether to delete what the page's torrent brought.
    pub fn ask_delete_download(&self, ui: &AppWindow) {
        let id = ui.global::<Store>().get_app().id.to_string();
        let Some(hash) = self.torrent_of(&id) else { return };
        self.ask(
            ui,
            1,
            "Delete what it brought?",
            "It does not match what its maker published: it may be damaged, or not what it says it is. Its files are deleted from this device, and it is taken off the list of downloads.",
            Guarded::DeleteDownload(hash),
        );
        let store = ui.global::<Store>();
        store.set_gate_no(l("Keep it"));
        store.set_gate_yes(l("Delete"));
    }

    /// Take a torrent off the list of downloads: nothing more of it is fetched or
    /// shared. What has arrived stays where it is.
    pub fn forget_download(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if let Some(client) = &self.torrents {
            client.forget(id);
        }
        self.no_try_of(ui, id);
        self.show_downloads(ui);
        self.toast(ui, "Taken off the list. What was downloaded is still in its folder.", false);
    }

    /// Open the folder one of the downloads is in.
    pub fn show_download_files(&self, ui: &AppWindow, place: &str) {
        let path = std::path::Path::new(place);
        let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
        if let Err(e) = (self.opener)(folder) {
            self.toast(ui, &e.to_string(), true);
        }
    }

    /// Open the folder a finished torrent's files are in.
    pub fn show_torrent_files(&self, ui: &AppWindow) {
        let place = ui.global::<Store>().get_torrent_place().to_string();
        let path = std::path::Path::new(&place);
        // A single file is shown in the folder it is in, never opened: nothing
        // from a torrent is run by the store.
        let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
        if let Err(e) = (self.opener)(folder) {
            self.toast(ui, &e.to_string(), true);
        }
    }

    /// Keep where the person's qBittorrent is and how to sign in, and try it at
    /// once: Settings says whether it answered. An empty password keeps the one
    /// that is saved.
    pub fn connect_qbittorrent(self: &Arc<Self>, ui: &AppWindow, address: &str, name: &str, password: &str) {
        let (address, name, password) = (address.trim().to_string(), name.trim().to_string(), password.to_string());
        self.update_state(ui, |state| {
            state.settings.torrent_client = "qbittorrent".to_string(); // (not shown)
                                                                       // A password saved for one address is never handed to another.
            if state.settings.qbittorrent_address != address && password.is_empty() {
                state.sign_ins.qbittorrent_password = String::new();
            }
            state.settings.qbittorrent_address = address;
            state.settings.qbittorrent_name = name;
            if !password.is_empty() {
                state.sign_ins.qbittorrent_password = password;
            }
        });
        self.show_torrent_client(ui);
        let Some(connection) = self.qbittorrent() else { return };
        ui.global::<Store>().set_qbittorrent_status(l("Trying qBittorrent…"));
        self.job(
            move |app| {
                let http = app.catalog().http();
                crumpet_fetch_install::qbittorrent::sign_in(http.as_ref(), &connection)
                    .and_then(|session| session.version())
                    .map_err(|e| e.to_string())
            },
            |_, ui, answered| {
                let said = match answered {
                    Ok(version) => format!("Connected to qBittorrent {version}."),
                    Err(why) => why,
                };
                ui.global::<Store>().set_qbittorrent_status(l(said));
            },
        );
    }

    /// Say on a torrent's page how far the chosen client has got with it (Crumpet Market's
    /// own, or the person's qBittorrent), and look again every few seconds for as
    /// long as that page is open.
    /// `id` is the page's: a torrent's own, or an app's that offers one.
    pub(crate) fn watch_torrent(self: &Arc<Self>, ui: &AppWindow, hash: &str) {
        let _ = ui;
        let (own, qbittorrent) = (self.own_torrents(), self.qbittorrent());
        if own.is_none() && qbittorrent.is_none() {
            return;
        }
        let by_bilby = own.is_some();
        let generation = self.details_generation.load(std::sync::atomic::Ordering::SeqCst);
        let hash = hash.to_string();
        let asked = hash.clone();
        self.job(
            move |app| match (own, qbittorrent) {
                (Some(client), _) => client.progress(&asked),
                (None, Some(connection)) => {
                    let http = app.catalog().http();
                    // qBittorrent knows a torrent by its hash alone.
                    let hash = asked.strip_prefix("torrent:").unwrap_or(&asked).to_string(); // (not shown)
                    crumpet_fetch_install::qbittorrent::sign_in(http.as_ref(), &connection)
                        .and_then(|session| session.progress(&hash))
                        .ok()
                        .flatten()
                }
                (None, None) => None,
            },
            move |app, ui, progress| {
                if app.details_generation.load(std::sync::atomic::Ordering::SeqCst) != generation {
                    return;
                }
                let store = ui.global::<Store>();
                let Some(progress) = progress else {
                    store.set_torrent_status(SharedString::new());
                    store.set_torrent_detail(SharedString::new());
                    store.set_torrent_files(ModelRc::default());
                    store.set_torrent_files_more(0);
                    store.set_torrent_place(SharedString::new());
                    store.set_torrent_offer(SharedString::new());
                    return;
                };
                let percent = (progress.done * 100.0).floor() as u32;
                let (done, said) = match (progress.trouble, progress.finished, by_bilby) {
                    (true, _, true) => (true, "Something went wrong with this download.".to_string()),
                    (true, _, false) => (true, "qBittorrent reports a problem with this download.".to_string()),
                    (_, true, true) => (true, format!("Downloaded to {}", progress.path)),
                    (_, true, false) => (true, format!("Downloaded by qBittorrent to {}", progress.path)),
                    _ if progress.checking => (false, "Checking what is already here…".to_string()),
                    _ if progress.waiting => (false, "Looking for others who have it…".to_string()),
                    (_, _, true) => (false, format!("Downloading: {percent}%")),
                    (_, _, false) => (false, format!("qBittorrent is downloading it: {percent}%")),
                };
                store.set_torrent_status(l(said));
                store.set_torrent_detail(torrent_figures(&progress).as_str().into());
                // What it brought, once it is here: named, and said in plain words
                // what each is. None of it is opened.
                let brought: Vec<TorrentFile> = match progress.finished && by_bilby {
                    true => progress
                        .files
                        .iter()
                        .take(8)
                        .map(|(name, size)| TorrentFile {
                            name: name.rsplit(['/', '\\']).next().unwrap_or(name).into(),
                            kind: l(crumpet_fetch::torrent::what_is(name)),
                            size: crumpet_fetch::model::human_size(*size).into(),
                        })
                        .collect(),
                    false => Vec::new(),
                };
                let more = if brought.is_empty() { 0 } else { progress.files.len().saturating_sub(brought.len()) };
                store.set_torrent_files(ModelRc::new(VecModel::from(brought)));
                // All here, and the store's own client fetched it: what it brought
                // that can be installed is offered on its page, which is shown
                // again once so that the offer is there.
                if let (true, true, Some(key)) = (by_bilby, progress.finished, hash.strip_prefix("torrent:")) {
                    if torrent::arrived(key, &progress.path, &progress.files) {
                        app.keep_torrents(ui);
                        app.check_arrived(ui, key, &progress.path);
                        return app.open(ui, &hash);
                    }
                }
                // All of it here, wherever the client that fetched it put it: checked
                // against its maker's checksum, once. (Where the person's device app
                // has it instead, Crumpet Market is not told where it is.)
                if let (true, false, Some(key)) = (progress.finished, progress.trouble, hash.strip_prefix("torrent:")) {
                    app.check_arrived(ui, key, &progress.path);
                }
                // Started from a project's or a recipe's page: the torrent has a
                // page of its own, which is where what it brought is installed from.
                let offer = match by_bilby && !progress.trouble && !hash.starts_with("torrent:") {
                    // (not shown)
                    true => crumpet_fetch::source::torrent::offer_from(&progress).unwrap_or_default(),
                    false => String::new(),
                };
                if !offer.is_empty() {
                    app.keep_torrents(ui);
                }
                let from_a_page = by_bilby && progress.finished && !progress.trouble && !hash.starts_with("torrent:"); // (not shown)
                if from_a_page && torrent::valid_hash(&progress.hash) {
                    app.system_arrived(ui, &hash, &progress);
                }
                app.show_check(ui);
                store.set_torrent_offer(offer.as_str().into());
                // The line under the button said it was on its way: now it is here.
                if by_bilby
                    && progress.finished
                    && store.get_install_message() == l("Crumpet Market is downloading it.")
                {
                    store.set_install_message(l("Downloaded"));
                }
                store.set_torrent_files_more(more as i32);
                app.show_downloads(ui);
                store.set_torrent_progress(if done || progress.waiting || progress.checking {
                    -1.0
                } else {
                    progress.done
                });
                // Crumpet Market's own files are on this device, and can be shown in their folder.
                let here = by_bilby && progress.finished && !progress.trouble;
                store.set_torrent_place(if here { progress.path.as_str().into() } else { SharedString::new() });
                // Looked at again in a moment, until it is all here. (A test asks once.)
                if !done && !app.inline {
                    let (app, weak, hash) = (app.clone(), ui.as_weak(), hash.clone());
                    slint::Timer::single_shot(std::time::Duration::from_secs(2), move || {
                        if let Some(ui) = weak.upgrade() {
                            app.watch_torrent(&ui, &hash);
                        }
                    });
                }
            },
        );
    }
}

/// The torrents whose files are being checked just now, by hash.
static CHECKING: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// The same, for a page about to be shown.
pub(crate) fn check_state(hash: &str) -> (i32, String) {
    check_of(hash)
}

/// Is what this torrent brought being checked just now?
pub(crate) fn is_checking(hash: &str) -> bool {
    CHECKING.lock().unwrap().contains(hash)
}

/// What a torrent was found to be (see `App::show_check`): 0 nothing to say, 1
/// being checked, 2 its maker's checksum matched, 3 it did not; and that in words.
fn check_of(hash: &str) -> (i32, String) {
    let Some(found) = torrent::remembered(hash) else { return (0, String::new()) };
    let maker = found.official.clone();
    if CHECKING.lock().unwrap().contains(hash) {
        return (1, crate::i18n::tr("Checking it against {}'s published checksum…").replacen("{}", &maker, 1));
    }
    match found.checked.as_str() {
        torrent::MATCHES if found.signed => {
            (2, crate::i18n::tr("Signed by {}, and matches its published checksum").replacen("{}", &maker, 1))
        }
        torrent::MATCHES => (2, crate::i18n::tr("Matches {}'s published checksum").replacen("{}", &maker, 1)),
        torrent::DIFFERS => (3, crate::i18n::tr("Doesn't match the published checksum: don't open it")),
        _ => (0, String::new()),
    }
}

/// The figures under a torrent's progress, in the person's language: how much is
/// here, how fast it comes, how long the rest takes, how many it is connected to,
/// and what has been given to others. Each only where there is something to say.
fn torrent_figures(progress: &crumpet_fetch::torrent::Progress) -> String {
    use crumpet_fetch::model::human_size;
    let tr = |text: String| crate::i18n::tr(&text);
    let mut parts = Vec::new();
    let fetching = !progress.finished && !progress.waiting && !progress.checking && !progress.trouble;
    if fetching && progress.size > 0 {
        let here = (progress.size as f64 * progress.done as f64) as u64;
        // Figures and signs only, the same in every language.
        parts.push(format!("{} / {}", human_size(here), human_size(progress.size)));
        // (not shown)
    }
    if fetching && progress.speed > 0 {
        parts.push(format!("{}/s", human_size(progress.speed))); // (not shown)
    }
    if let (true, Some(left)) = (fetching, progress.left) {
        let minutes = left.div_ceil(60);
        parts.push(tr(match (left < 60, minutes / 60) {
            (true, _) => "Less than a minute left".to_string(),
            (_, 0) => format!("About {minutes} min left"),
            (_, hours) => format!("About {hours} h {} min left", minutes % 60),
        }));
    }
    if let (false, Some(people)) = (progress.finished, progress.people) {
        parts.push(tr(format!("People connected: {people}")));
    }
    if progress.uploaded > 0 {
        parts.push(tr(format!("Given to others: {}", human_size(progress.uploaded))));
    }
    parts.join("  ·  ")
}
