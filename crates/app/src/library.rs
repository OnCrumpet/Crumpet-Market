//! What is on the device: finding it, starting it and taking it off.

#[cfg(target_os = "linux")]
use crate::activation::wayland_activation;
use crate::gate::Guarded;
use crate::home_tabs::{is_a_game, HomeTab, Narrowed};
use crate::state::{InstalledApp, State};
use crate::text::{l, plain, plural};
use crate::{App, AppCard, AppWindow, Elsewhere, Section, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::source::in_a_browser;
use crumpet_fetch::Error;
use crumpet_fetch_install::{ai_models, install, winrun};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The Flatpak app an id names, from Flathub (`flathub:org.example.App`) or from a
/// store the person added (`flatpak:store/org.example.App`).
pub(crate) fn flatpak_of(id: &str) -> Option<&str> {
    let added = || id.strip_prefix("flatpak:")?.split_once('/').map(|(_, app)| app); // (not shown)
    id.strip_prefix("flathub:").or_else(added)
}

/// The Flatpak stores the person added, as Crumpet Fetch takes them.
fn flatpak_stores(state: &State) -> Vec<crumpet_fetch::source::flatpaks::Added> {
    state.settings.flatpak_stores.iter().map(crate::state::FlatpakStore::for_fetch).collect()
}

/// Said of an app that took the place of its own Android version (see `App::took_androids_place`).
fn its_android_version_goes() -> SharedString {
    l("The Android version it replaced will be removed, with everything you saved in that one.")
}

/// An app that is being put on the device is not taken off at the same time.
fn wait_to_remove(name: &str) -> String {
    format!("{name} is being installed or updated. Remove it when that has finished.")
}

/// How many of the person's own Home shows at most.
const MOST_YOURS: usize = 12;

/// The first dozen, and as many of those that are no games even where the games that lead
/// the list are more than that: under Home's tab of apps they are what is shown.
fn first_of_each_kind(mut found: Vec<crumpet_fetch::model::AppSummary>) -> Vec<crumpet_fetch::model::AppSummary> {
    let (mut all, mut apps) = (0, 0);
    found.retain(|app| {
        let is_app = !is_a_game(app);
        all += 1;
        apps += usize::from(is_app);
        all <= MOST_YOURS || (is_app && apps <= MOST_YOURS)
    });
    found
}

/// Whether this page is a home server's.
fn is_a_server(id: &str) -> bool {
    id.starts_with("server:") // (not shown)
}

impl App {
    /// Is the copy of a Flatpak app that Flatpak starts the one `id` means, and not one
    /// of the same name from another store? Also where Flatpak doesn't say whose it is.
    fn is_the_copy(&self, state: &State, id: &str, app_id: &str) -> bool {
        use crumpet_fetch::source::flatpaks;
        let roots = &self.dirs.flatpak_roots;
        match id.strip_prefix("flatpak:").and_then(|key| key.split_once('/')) {
            Some((store, _)) => flatpaks::origin(roots, app_id).is_none_or(|from| from == store),
            None => flatpaks::id_of_installed(roots, &flatpak_stores(state), app_id).is_none(),
        }
    }

    /// Find what is installed on the device that the store did not install: Flatpaks,
    /// Steam games and the system's packages. Read from disk, in the background.
    pub fn scan_installed(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        self.job(
            |app| {
                let os = app.platform.read().unwrap().os;
                // (A Flatpak the store installed from a bundle is in its library
                // under the project it came from, and is not listed again here.)
                // Nor one from a store since taken away, which the library still names.
                let state = app.state();
                let bundles: Vec<String> = state
                    .shared
                    .library
                    .iter()
                    .map(|entry| match entry.id.strip_prefix("flatpak:") {
                        Some(_) => flatpak_of(&entry.id).unwrap_or_default().to_string(),
                        None => entry.flatpak.clone(),
                    })
                    .collect();
                let stores = flatpak_stores(&state);
                let id_of = |id: &str| {
                    crumpet_fetch::source::flatpaks::id_of_installed(&app.dirs.flatpak_roots, &stores, id)
                        .map_or_else(|| format!("flathub:{id}"), |id| id.to_string())
                };
                let mut apps: Vec<(String, String)> =
                    crumpet_fetch::source::flathub::installed_apps(&app.dirs.flatpak_roots)
                        .into_iter()
                        .filter(|(id, _)| !bundles.iter().any(|bundle| bundle == id))
                        .map(|(id, name)| (id_of(&id), name))
                        .collect();
                let libraries =
                    app.steam_libraries.clone().unwrap_or_else(|| crumpet_fetch::source::steam::default_libraries(os));
                apps.extend(
                    crumpet_fetch::source::steam::installed_games(&libraries)
                        .into_iter()
                        .map(|(id, name)| (format!("steam:{id}"), name)),
                );
                // What the system's package manager installed and shows in the app menu.
                let catalog = app.catalog();
                let mut entries = std::collections::HashMap::new();
                // Package files the store installed itself (a project's own build
                // from GitHub) have their place in the library already: the system's
                // package of that name is not listed a second time.
                let own_files: Vec<String> = app
                    .state()
                    .library
                    .iter()
                    .filter_map(|entry| entry.path.as_deref())
                    .filter_map(|path| Path::new(path).file_name().map(|name| name.to_string_lossy().into_owned()))
                    .filter(|file| file.contains(".pkg.tar")) // (not shown)
                    .collect();
                // And now: what a package file became is recorded by its name
                // (`apt:google-chrome-stable`).
                let packages_of_files: Vec<String> = app
                    .state()
                    .library
                    .iter()
                    .filter(|entry| !entry.package.is_empty())
                    .map(|entry| entry.package.to_ascii_lowercase())
                    .collect();
                let own_package = |name: &str| {
                    own_files.iter().any(|file| file.starts_with(&format!("{name}-")))
                        || packages_of_files
                            .iter()
                            .any(|package| package.split_once(':').is_some_and(|(_, key)| key == name))
                };
                for (id, name, entry) in catalog.installed_programs() {
                    if own_package(&id.key) {
                        continue;
                    }
                    let state = app.state();
                    if id.source == SourceKind::Sparkle && !App::is_looked_after(&state, &id, &name, entry.as_deref()) {
                        continue;
                    }
                    let id = id.to_string();
                    if !apps.iter().any(|(known, _)| known.eq_ignore_ascii_case(&id)) {
                        if let Some(entry) = entry {
                            entries.insert(id.to_ascii_lowercase(), entry);
                        }
                        apps.push((id, name));
                    }
                }
                // (By name, only what the system installed as an app, with an entry in
                // the app menu: a GitHub project called linux-cachyos-lts was marked
                // installed because the kernel package of that name is, C09.)
                let packages = catalog.installed_programs().iter().map(|(id, _, _)| plain(&id.key)).collect();
                // What came from the AUR, and which of it the AUR has a newer version
                // of. Every one of them belongs in the Library, also a tool with no
                // entry in the app menu: it is there to be updated and removed.
                let mut aur = crate::Aur::default();
                if catalog.available_sources().contains(&SourceKind::Aur) {
                    let mut installed = install::aur::foreign(app.host.as_ref());
                    installed.retain(|(name, _)| !own_package(name));
                    let names: Vec<String> = installed.iter().map(|(name, _)| name.clone()).collect();
                    let newest = catalog.versions(SourceKind::Aur, &names);
                    aur.pending = install::aur::pending(app.host.as_ref(), &installed, &newest);
                    aur.installed =
                        installed.into_iter().filter(|(name, _)| newest.iter().any(|(n, _)| n == name)).collect();
                    for (name, _) in &aur.installed {
                        let id = format!("aur:{name}");
                        if !apps.iter().any(|(known, _)| known.eq_ignore_ascii_case(&id)) {
                            apps.push((id, name.clone()));
                        }
                    }
                }
                app.give_web_apps_their_own_windows();
                // On Android: an app Crumpet Market installed that has since been removed (from
                // Android's own settings, say) leaves the library.
                #[cfg(target_os = "android")]
                let gone: Vec<String> = app
                    .state()
                    .library
                    .iter()
                    .filter(|entry| entry.file.to_ascii_lowercase().ends_with(".apk"))
                    .filter(|entry| {
                        // By the package it was installed as; an F-Droid app from before
                        // that was kept, by its own name there.
                        let package = entry.package.strip_prefix("android:").map(String::from).or_else(|| {
                            crumpet_fetch::model::AppId::parse(&entry.id)
                                .filter(|id| matches!(id.source, SourceKind::FDroid | SourceKind::Obtainium))
                                .map(|id| id.key)
                        });
                        package.is_some_and(|package| crate::android::has_package(&package) == Some(false))
                    })
                    .map(|entry| entry.id.clone())
                    .collect();
                // Elsewhere: one installed from a package file that its package manager
                // no longer has (removed in a terminal, or by another store) leaves it
                // too. Not on a system that is one image, where one just added is
                // listed only after the next start; and only on the person's own
                // device, where the package manager is the real one.
                #[cfg(not(target_os = "android"))]
                let gone: Vec<String> = {
                    let image = app.platform.read().unwrap().linux.as_ref().is_some_and(|linux| linux.image);
                    app.state()
                        .library
                        .iter()
                        .filter(|_| app.real_device && !image)
                        .filter(|entry| {
                            crumpet_fetch::model::AppId::parse(&entry.package)
                                .is_some_and(|package| catalog.package_on_device(&package).is_none())
                        })
                        // (An Android app from before that package is still here, and nothing
                        // else leads to it.)
                        .filter(|entry| !app.is_teacakes(entry))
                        .map(|entry| entry.id.clone())
                        .collect()
                };
                let ids = apps.iter().map(|(id, _)| id.to_ascii_lowercase()).collect();
                (Elsewhere { apps, ids, packages, entries }, aur, gone)
            },
            |app, ui, (found, aur, gone)| {
                *app.elsewhere.write().unwrap() = found;
                app.looked_through.store(true, Ordering::SeqCst);
                *app.aur.lock().unwrap() = aur;
                if !gone.is_empty() {
                    app.update_state(ui, |state| {
                        for id in &gone {
                            state.remove(id);
                        }
                    });
                }
                app.refresh(ui);
                // A page that is open may be one of them: it says so now.
                let store = ui.global::<Store>();
                if store.get_details_open() {
                    app.show_aur_installed(&store);
                    app.show_outside_update(&store);
                    app.say_what_makes_way(ui);
                    // And which of its sources it is installed from.
                    app.show_source_tabs(&store);
                }
            },
        );
    }

    /// Web apps added while no browser here could give them a window of their own
    /// open as pages in the usual browser. Once such a browser is installed, their
    /// menu entries are written again to use it.
    pub(crate) fn give_web_apps_their_own_windows(&self) {
        if self.opens_sites_in_browser() || install::find_app_browser(&self.dirs).is_none() {
            return;
        }
        for app in &self.state().shared.library {
            let Some(url) = in_a_browser(&app.id, &app.name) else { continue };
            let entry = install::menu_entry_path(&self.dirs, &app.id);
            let plain = std::fs::read_to_string(&entry).is_ok_and(|text| !text.contains("--app="));
            if plain {
                let _ = install::write_web_shortcut(&self.dirs, &app.id, &app.name, &url);
            }
        }
    }

    /// Is this app on the device although the store did not install it? Its own entry
    /// may be (a Flatpak, a Steam game), or the system's package of the same name: the
    /// VLC on Flathub's page is "installed" when the distribution's vlc is.
    pub(crate) fn installed_elsewhere(&self, id: &AppId, name: &str) -> bool {
        let known = self.elsewhere.read().unwrap();
        let text = id.to_string();
        if known.ids.contains(&text.to_ascii_lowercase()) {
            return true;
        }
        // By name, only when the app's name and the last part of its id agree on it,
        // so that somebody's unrelated project called "notes" is not marked.
        let tail = plain(id.key.rsplit(['/', '.']).next().unwrap_or(&id.key));
        tail.chars().count() >= 3 && tail == plain(name) && known.packages.contains(&tail)
    }

    /// The app on this device that is this one under another name for it: the system's
    /// own steam package when the page open is Steam's from its maker's website or
    /// from Flathub. Matched as `installed_elsewhere` matches, so that the page of an
    /// app marked "Installed" can also open it.
    pub(crate) fn same_app_here(&self, id: &str, name: &str) -> Option<String> {
        let app = AppId::parse(id)?;
        // An app of a store the person added is itself alone: that store chose its name.
        if app.source == SourceKind::FlatpakStore {
            return None;
        }
        let tail_of = |key: &str| plain(key.rsplit(['/', '.']).next().unwrap_or(key));
        let tail = tail_of(&app.key);
        if tail.chars().count() < 3 || tail != plain(name) {
            return None;
        }
        let known = self.elsewhere.read().unwrap();
        known
            .apps
            .iter()
            .filter(|(other, _)| !other.eq_ignore_ascii_case(id) && !other.starts_with("flatpak:")) // (not shown)
            .find(|(other, other_name)| {
                plain(other_name) == tail || AppId::parse(other).is_some_and(|other| tail_of(&other.key) == tail)
            })
            .map(|(other, _)| other.clone())
    }

    /// What to start for the app whose page is open, and the id it is on the device
    /// under: its own, or that of the same app installed some other way.
    pub(crate) fn to_start(&self, id: &str, name: &str) -> Option<(String, PathBuf)> {
        if let Some(path) = self.launchable(id) {
            return Some((id.to_string(), path));
        }
        let twin = self.same_app_here(id, name)?;
        // Another source of this very page is not this source: its tab opens it,
        // and this one offers what its own source can do. (A page on pacman's
        // Steam said "Open" for the Flatpak, straight after pacman's was removed.)
        if self.sources_of(id).iter().any(|(member, _)| member.eq_ignore_ascii_case(&twin)) {
            return None;
        }
        let path = self.launchable(&twin)?;
        Some((twin, path))
    }

    /// Is the app on its way off the device, asked for and not done yet?
    pub(crate) fn is_leaving(&self, id: &str) -> bool {
        let id = id.to_lowercase();
        let leaving = self.leaving.lock().unwrap();
        leaving.contains(&id) || flatpak_of(&id).is_some_and(|key| leaving.contains(key))
    }

    /// The file to run for an app the store placed itself, if it is still there.
    pub(crate) fn launchable(&self, id: &str) -> Option<PathBuf> {
        // (Being removed: still on disk for a moment, and not to be started.)
        if self.is_leaving(id) {
            return None;
        }
        // The store itself is already open. Only a newer copy just placed can be
        // "opened": that restarts into it.
        if crate::updates::is_own(self.store_app.as_ref(), id) {
            return self.self_new.lock().unwrap().clone();
        }
        // On Android, Android starts it, the way its launcher entry does.
        #[cfg(target_os = "android")]
        if let Some(package) = self.android_package(id) {
            let started = format!("android:{package}"); // (not shown)
            return crate::android::can_launch(&package).then(|| PathBuf::from(started));
        }
        let state = self.state.lock().unwrap();
        // A server's own page is one like that, on this computer.
        let a_server = is_a_server(id);
        // A web app is opened by starting Crumpet Browser on its address on a TV, and in
        // the person's own browser anywhere else.
        if a_server || in_a_browser(id, "").is_some() {
            state.installed(id)?;
            if !self.opens_sites_in_browser() {
                return Some(PathBuf::from("browser"));
            }
            let found = install::find_tv_browser(&self.dirs).map(|browser| browser.program);
            // (A server without it is opened all the same: `open_server` fetches it first.)
            return found.or_else(|| a_server.then(|| PathBuf::from("browser")));
        }
        // A Flatpak is run by Flatpak, whoever installed it.
        if let Some(app_id) = flatpak_of(id) {
            // Flatpak starts the copy there is, and which store that is from is said on
            // the page: another store's has no Open here.
            if !self.is_the_copy(&state, id, app_id) {
                return None;
            }
            // (An add-on from Flathub has nothing to start: no Open for it.)
            return crumpet_fetch::source::flathub::can_be_started(&self.dirs.flatpak_roots, app_id)
                .then(|| self.dirs.flatpak.clone());
        }
        // So is one that arrived as a bundle from the developer's own page.
        if let Some(app_id) = state.installed(id).map(|a| a.flatpak.as_str()).filter(|f| !f.is_empty()) {
            return install::flatpak_app_installed(&self.dirs, app_id).then(|| self.dirs.flatpak.clone());
        }
        // Something Steam has installed is started by asking Steam.
        if let Some(number) = id.strip_prefix("steam:") {
            use crumpet_fetch::source::steam;
            let os = self.platform.read().unwrap().os;
            let libraries = self.steam_libraries.clone().unwrap_or_else(|| steam::default_libraries(os));
            return steam::is_installed(&libraries, number).then(|| steam::run_link(number)).flatten();
        }
        // What the system's package manager installed is started as its menu entry says.
        if state.installed(id).is_none() {
            if let Some(entry) = self.outside_entry(id) {
                return Some(entry);
            }
        }
        // A package file the store installed is the package manager's now: started
        // as the menu entry among its package's files says.
        if let Some(entry) = state.installed(id).and_then(|a| self.package_entry(&a.package)) {
            return Some(entry);
        }
        // A file found on the computer and taken on is started where it is.
        if let Some(found) = state.installed(id).filter(|a| !a.found_at.is_empty()) {
            let path = PathBuf::from(&found.found_at);
            return path.is_file().then_some(path);
        }
        // What winget installed is started by its place in Windows' Start menu: its own
        // installer put it wherever it liked, and winget does not say where.
        let by_winget = id.strip_prefix("winget:").zip(state.installed(id));
        if let Some(entry) = by_winget.and_then(|(key, app)| install::start_menu_entry(key, &app.name)) {
            return Some(entry);
        }
        let app = state.installed(id)?;
        // An AI model is opened in the app that runs it, also one the person got there.
        let model = app.path.as_deref().map(Path::new).filter(|path| ai_models::is_model(path));
        if let Some(path) = model {
            return ai_models::find(&self.dirs, path);
        }
        let app = Some(app).filter(|a| a.store_managed)?;
        let path = PathBuf::from(app.path.as_deref()?);
        (path.starts_with(&self.dirs.applications) && path.is_file()).then_some(path)
    }

    /// The app-menu entry that starts the system package a package file became
    /// (`apt:google-chrome-stable`), while its package manager has it.
    pub(crate) fn package_entry(&self, package: &str) -> Option<PathBuf> {
        let package = AppId::parse(package)?;
        self.catalog().package_on_device(&package)?.1.filter(|entry| entry.is_file())
    }

    /// Is `path` the menu entry of the package the library entry `id` became?
    fn is_package_entry(&self, id: &str, path: &Path) -> bool {
        let package = self.state.lock().unwrap().installed(id).map(|a| a.package.clone()).unwrap_or_default();
        !package.is_empty() && self.package_entry(&package).is_some_and(|entry| entry == path)
    }

    /// The Flatpak app behind this entry, when Flatpak is what runs it: one from Flathub
    /// or another Flatpak store, or one the store installed from a downloaded bundle.
    pub(crate) fn flatpak_app(&self, id: &str) -> Option<String> {
        if let Some(app_id) = flatpak_of(id) {
            return Some(app_id.to_string());
        }
        let state = self.state.lock().unwrap();
        state.installed(id).map(|a| a.flatpak.clone()).filter(|f| install::flatpak_app_id_ok(f))
    }

    /// Start the open app, when the store installed it as a file it can run.
    ///
    /// The window system is first asked for leave to bring another window to the
    /// front (see `install::grant_activation`), which takes a moment to arrive; the app
    /// is started when it has, or shortly after if it never does.
    pub fn launch(self: &Arc<Self>, ui: &AppWindow) {
        #[cfg(target_os = "linux")]
        if !self.inline && !self.launch_waiting.load(Ordering::SeqCst) {
            use slint::winit_030::winit::platform::startup_notify::WindowExtStartupNotify;
            use slint::winit_030::WinitWindowAccessor;
            // On Wayland the store asks itself, with the serial of the press that led
            // here, and has the answer at once.
            if let Some(token) = wayland_activation(ui, |activation| activation.token()).flatten() {
                install::grant_activation(token);
                self.launch_now(ui);
                return;
            }
            // Elsewhere (the X Window System) the windowing library asks, and the
            // answer arrives as an event a moment later.
            let asked = ui.window().with_winit_window(|window| window.request_activation_token().is_ok());
            if asked == Some(true) {
                self.launch_waiting.store(true, Ordering::SeqCst);
                let (app, weak) = (self.clone(), ui.as_weak());
                slint::Timer::single_shot(std::time::Duration::from_millis(600), move || {
                    if let Some(ui) = weak.upgrade() {
                        app.launch_granted(&ui, None);
                    }
                });
                return;
            }
        }
        self.launch_now(ui);
    }

    /// Have the window system let the next program started come to the front, where it can
    /// be asked at once (Wayland).
    #[cfg(target_os = "linux")]
    pub(crate) fn vouch_for_next(&self, ui: &AppWindow) {
        let token = (!self.inline).then(|| wayland_activation(ui, |activation| activation.token()).flatten());
        if let Some(token) = token.flatten() {
            install::grant_activation(token);
        }
    }

    /// The window system answered (or took too long to): start what was waiting, once.
    /// (Android starts apps its own way: nothing waits there.)
    #[cfg(not(target_os = "android"))]
    pub(crate) fn launch_granted(self: &Arc<Self>, ui: &AppWindow, token: Option<String>) {
        if !self.launch_waiting.swap(false, Ordering::SeqCst) {
            return;
        }
        if let Some(token) = token {
            install::grant_activation(token);
        }
        self.launch_now(ui);
    }

    pub(crate) fn launch_now(self: &Arc<Self>, ui: &AppWindow) {
        let page = ui.global::<Store>().get_app();
        let Some((id, path)) = self.to_start(page.id.as_str(), page.name.as_str()) else { return };
        let requirement = self.needed.lock().unwrap().clone();
        self.start_app(ui, id, path, page.name.to_string(), requirement, self.lacks_fuse.load(Ordering::SeqCst));
    }

    /// Open a page of the person's own (a website of theirs, a server's): in Crumpet Browser
    /// on a TV, and in the browser that is there anywhere else.
    pub(crate) fn open_in_a_browser(&self, url: &str) -> crumpet_fetch::Result<()> {
        if self.opens_sites_in_browser() {
            return match install::find_tv_browser(&self.dirs) {
                Some(browser) => (self.runner)(
                    &browser.program,
                    &browser.args(&[format!("--url={url}")]), // (not shown)
                ),
                None => Err(crumpet_fetch::Error::NotFound("Crumpet Browser is no longer on this device.".into())),
            };
        }
        // A window of its own where a browser here can give it one; else a page in the
        // usual browser.
        match install::find_app_browser(&self.dirs) {
            Some(browser) => (self.runner)(&browser.program, &browser.args(url)),
            None => (self.browser)(url),
        }
    }

    /// The same for the page of a server the person set up at home. There is no certificate for
    /// an address at home, so it is plain http, which [`Self::browser`] takes from nobody: what
    /// that is given can come from an app's own words. This address is Crumpet's.
    pub(crate) fn open_page_of_ours(&self, url: &str) -> crumpet_fetch::Result<()> {
        let a_window = self.opens_sites_in_browser() || install::find_app_browser(&self.dirs).is_some();
        let plain = url.starts_with("http://") && !url.chars().any(|c| c.is_whitespace() || c.is_control());
        match plain && !a_window {
            true => (self.opener)(Path::new(url)),
            false => self.open_in_a_browser(url),
        }
    }

    /// Start this app, whichever page is open. `requirement` is the package it needs
    /// first, and `lacks_fuse` whether this device could not run it as an AppImage.
    pub(crate) fn start_app(
        self: &Arc<Self>,
        ui: &AppWindow,
        id: String,
        path: PathBuf,
        name: String,
        requirement: Option<AppId>,
        lacks_fuse: bool,
    ) {
        // The store's own newer copy: start it and leave, so the person is in the new
        // version at once.
        if crate::updates::is_own(self.store_app.as_ref(), &id) {
            self.restart_into_new(ui);
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(package) = path.to_str().and_then(|path| path.strip_prefix("android:")) {
            if let Err(e) = crate::android::launch(package) {
                self.toast(ui, &format!("Couldn't open {}: {e}", name), true);
            }
            return;
        }
        if is_a_server(&id) {
            return self.open_server(ui, id, name);
        }
        let address = in_a_browser(&id, &name);
        // A website on a TV, and what opens it is gone: put back, and then opened.
        if address.is_some() && self.opens_sites_in_browser() && install::find_tv_browser(&self.dirs).is_none() {
            let first = self.first_for(crumpet_fetch::told::Helper::Browser);
            let said = format!("Installing what {name} needs, then opening it…");
            let page = id.clone();
            let then = move |app: &Arc<App>, ui: &AppWindow| {
                // (Still not there: said, and not tried for ever.)
                match install::find_tv_browser(&app.dirs) {
                    Some(_) => app.start_app(ui, id, path, name, requirement, lacks_fuse),
                    None => app.toast(ui, &format!("Couldn't open {name}."), true),
                }
            };
            self.ask_first(ui, first, page, crate::first::Then::Do(Box::new(then)));
            if ui.global::<Store>().get_helper_going() {
                self.toast(ui, &said, false);
            }
            return;
        }
        let started = if let Some(url) = address {
            self.open_in_a_browser(&url)
        } else if let Some(app_id) = self.flatpak_app(&id) {
            (self.runner)(&path, &["run".to_string(), app_id])
        } else if for_the_system(&id, &path) || crate::outside::is_mac_app(&path) {
            (self.opener)(&path)
        } else if path.extension().is_some_and(|end| end == "desktop")
            || self.outside_entry(&id).is_some_and(|entry| entry == path)
            || self.is_package_entry(&id, &path)
        {
            self.launch_outside(&path)
        } else {
            // A program is watched for a moment as it starts, away from the interface:
            // one that closes straight away says why.
            // Only an AppImage needs FUSE; one already unpacked starts as it is.
            let lacks_fuse = lacks_fuse && crumpet_fetch_install::needs::as_appimage(&path).is_some();
            let layering = if lacks_fuse { self.layering.clone() } else { None };
            // Already added and waiting on a restart: starting it now would only fail.
            if layering.is_some() && self.fuse_staged.load(Ordering::SeqCst) {
                self.ask_restart(ui, &name);
                return;
            }
            let said = match (lacks_fuse, &requirement) {
                _ if layering.is_some() => Some(format!("Adding what {name} needs to this system…")),
                (true, Some(_)) => Some(format!("Installing what {name} needs, then opening it…")),
                (true, None) => Some(format!("Getting {name} ready to run on this system, then opening it…")),
                _ => None,
            };
            match said {
                Some(said) => self.toast(ui, &said, false),
                None => self.toast_opening(ui, &name),
            }
            let launcher = self.launcher.clone();
            let app_id = id.clone();
            let (me, timed_id) = (self.clone(), id.clone());
            let app_name = name;
            let started_from = path.clone();
            self.job(
                move |app| {
                    // As when installing: FUSE where it can be had, else unpack the app.
                    let mut program = path.clone();
                    let mut unpack = lacks_fuse && requirement.is_none();
                    if let Some(tool) = &layering {
                        // Added: it runs after a restart, which is asked about next.
                        if app.stage_fuse(tool) {
                            return Ok(None);
                        }
                        unpack = true;
                    } else if let (true, Some(package)) = (lacks_fuse, &requirement) {
                        unpack = app.install_requirement(package).is_err();
                    }
                    if unpack {
                        program = install::unpack_appimage(&path)?;
                    }
                    // A GOG game's saves come from GOG's cloud first, where they changed
                    // there. Where they changed on both sides, it is not started: the
                    // person chooses on its page which to keep.
                    me.saves_before_play(&timed_id)?;
                    // An Epic game is told who is playing.
                    let words = app.epic_words(&timed_id, &program);
                    if app.times_play {
                        app.playing.lock().unwrap().insert(timed_id.clone());
                        // What a GOG game records goes to GOG through Comet, started
                        // first so that the game finds it at once.
                        app.gog_play.comet_for(app, &timed_id, &program);
                    }
                    if app.times_play {
                        // Timed, minute by minute: how long it was played is the
                        // person's to see in their library. When it ends, its saves
                        // go to GOG's cloud.
                        // (Over within moments, nothing is left to watch, nor Comet
                        // to keep for it.)
                        let gone_at_once = timed_id.clone();
                        let me_too = me.clone();
                        // A GOG game's time is told to GOG, as Galaxy does: written
                        // down as it goes, here rather than on the interface's
                        // thread, and told when it ends.
                        let mut playing = app.gog_play.starting(app, &timed_id, crate::state::now_unix());
                        let played = move |seconds: u64, ended: bool| {
                            if let Some(playing) = playing.as_mut() {
                                me.gog_played_more(playing, seconds, ended);
                            }
                            let (app, id) = (me.clone(), timed_id.clone());
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = app.ui.upgrade() {
                                    if seconds > 0 {
                                        app.note_played(&ui, &id, seconds);
                                        app.just_opened.lock().unwrap().remove(&id.to_lowercase());
                                    }
                                    if ended {
                                        app.playing.lock().unwrap().remove(&id);
                                        app.gog_play.comet_done(&id);
                                        // Only sent: nothing here is replaced, in case
                                        // the game is in truth still writing.
                                        app.cloud_saves(
                                            &ui,
                                            &id,
                                            Some(crumpet_fetch_install::gog_saves::Keep::SendOnly),
                                        );
                                    }
                                }
                            });
                        };
                        // Gone again with an error soon after: said, and not counted.
                        let (told, closed_id) = (me_too.clone(), gone_at_once.clone());
                        let failed = me_too;
                        let closed = move |_| {
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = told.ui.upgrade() {
                                    told.closed_soon(&ui, &closed_id);
                                }
                            });
                        };
                        app.opens(&gone_at_once);
                        match install::launch_told(&program, &words, Box::new(played), Some(Box::new(closed))) {
                            Ok(true) => {}
                            Ok(false) => {
                                app.just_opened.lock().unwrap().remove(&gone_at_once.to_lowercase());
                                app.gog_play.comet_done(&gone_at_once);
                            }
                            Err(e) => {
                                app.gog_play.comet_done(&gone_at_once);
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui) = failed.ui.upgrade() {
                                        failed.came_to_nothing(&ui, &gone_at_once);
                                    }
                                });
                                return Err(e);
                            }
                        }
                    } else if !words.is_empty() {
                        (app.runner)(&program, &words)?;
                    } else {
                        launcher(&program)?;
                    }
                    Ok((program != path).then_some(program))
                },
                move |app, ui, started: crumpet_fetch::Result<Option<PathBuf>>| match started {
                    Ok(None) if app.fuse_just_staged.swap(false, Ordering::SeqCst) => {
                        app.show_app_sources(ui);
                        app.when_answered(ui, move |app, ui| app.ask_restart(ui, &app_name));
                    }
                    // It runs from its folder now: the library and the menu follow.
                    Ok(Some(program)) => {
                        let now = program.display().to_string();
                        app.update_state(ui, |state| {
                            if let Some(entry) = state.library.iter_mut().find(|a| a.id == app_id) {
                                entry.path = Some(now.clone());
                            }
                        });
                        let _ = install::add_menu_entry(&app.dirs, &app_id, &app_name, &program);
                        app.show_app_sources(ui);
                        app.note_played(ui, &app_id, 0);
                    }
                    Ok(None) => app.note_played(ui, &app_id, 0),
                    // An AppImage that turns out to need FUSE after all: unpacked, which needs
                    // nothing, and started again.
                    Err(crumpet_fetch::Error::Told(told))
                        if !lacks_fuse
                            && told.action
                                == crumpet_fetch::told::Action::Install(crumpet_fetch::told::Helper::Fuse)
                            && crumpet_fetch_install::needs::as_appimage(&started_from).is_some() =>
                    {
                        app.start_app(ui, app_id, started_from, app_name, None, true);
                    }
                    Err(e) => app.toast(ui, &format!("Couldn't open it. {e}"), true),
                },
            );
            return;
        };
        match started {
            Ok(()) => {
                self.toast_opening(ui, &name);
                // Handed to something else to start (Flatpak, Steam, a browser): how
                // long it runs is not known here, but when it was last started is.
                self.note_played(ui, &id, 0);
            }
            Err(e) => self.toast(ui, &format!("Couldn't open it: {e}"), true),
        }
    }

    /// What the Library says before an app in it is removed.
    pub(crate) fn removal_said(&self, entry: &InstalledApp) -> SharedString {
        let own = self.removal_with_saves(entry);
        let android = if self.took_androids_place(entry) { its_android_version_goes() } else { SharedString::new() };
        joined(&[&own, &android, &l(not_again(&entry.id))])
    }

    /// What is said on the open app's page beside Uninstall, and on a TV as Remove asks to
    /// be pressed again, of what goes with the app: what was saved in it, with an Android app on
    /// a Linux (also with one that this app took the place of) and with one that has a folder of
    /// its own; with one installed from a package file, on apt, its settings on the system (a
    /// software source its package set up). And, in place of the choice of updating by itself,
    /// that its maker's source updates it with the system. Said on every road to a page, with
    /// whether there is a choice of updates at all: what the page before said must not stay.
    pub(crate) fn show_uninstall_note(&self, store: &Store, entry: Option<&InstalledApp>) {
        let mut own = SharedString::new();
        let mut more = SharedString::new();
        let mut android = SharedString::new();
        let mut again = SharedString::new();
        if let Some(entry) = entry {
            let purged = entry.package.starts_with("apt:"); // (not shown)
            if self.is_android_app(entry) || (!purged && self.has_its_own_folder(entry)) {
                own = self.removal_with_saves(entry);
            } else if purged {
                own = l("This also removes its system settings.");
                more = l("Crumpet Market installed it from a package file, so apt removes it together with the settings it keeps on the system, such as a software source it set up. Your own files stay.");
            }
            if self.took_androids_place(entry) {
                android = its_android_version_goes();
            }
            again = l(not_again(&entry.id));
        }
        store.set_uninstall_note(joined(&[&own, &android, &again]));
        // (The reason speaks of the app itself, so it follows what it is the reason for.)
        store.set_uninstall_note_whole(joined(&[&own, &more, &android, &again]));
        store.set_uninstall_note_more(more);
        // Its maker's own source brings its updates with the system's: nothing here to choose.
        let source = entry.map(|entry| entry.source.as_str()).filter(|source| !source.is_empty());
        let mut updates =
            source.map(|source| l(format!("Updates with your system, from {source}."))).unwrap_or_default();
        // A game from Amazon has none any more, which is said in the same place.
        if let Some(entry) = entry.filter(|entry| entry.without_updates()) {
            updates = l(no_more_updates(entry));
        }
        store.set_package_updates(updates);
        store.set_without_updates(entry.is_some_and(InstalledApp::without_updates));
    }

    /// Is the app on the page one the store did not install, but can take off the
    /// device: a Flatpak, a Steam game, or something the system's own tools look after?
    pub(crate) fn can_uninstall(&self, state: &State, store: &Store) -> bool {
        let id = store.get_app().id.to_string();
        if id.is_empty() || state.installed(&id).is_some() {
            return false;
        }
        let Some(app) = AppId::parse(&id).filter(|_| !self.is_leaving(&id)) else { return false };
        match app.source {
            SourceKind::Flathub => {
                crumpet_fetch::source::flathub::is_here(&self.dirs.flatpak_roots, &flatpak_stores(state), &app.key)
            }
            // The same app may be here from another store: only that one's page offers it.
            // (It is the person's own copy: the last of the folders.)
            SourceKind::FlatpakStore => app.key.split_once('/').is_some_and(|(remote, key)| {
                crumpet_fetch::source::flatpaks::origin(
                    self.dirs.flatpak_roots.last().map_or(&[], std::slice::from_ref),
                    key,
                )
                .as_deref()
                    == Some(remote)
            }),
            SourceKind::Steam => {
                self.elsewhere.read().unwrap().apps.iter().any(|(known, _)| known.eq_ignore_ascii_case(&id))
            }
            // On a system that is one image, only what was layered onto it comes off:
            // Bazzite offered Uninstall for what is part of the image, which
            // rpm-ostree cannot take away.
            SourceKind::Dnf if self.platform.read().unwrap().linux.as_ref().is_some_and(|l| l.image) => {
                !store.get_installed_version().is_empty()
                    && crumpet_fetch_install::os::layered_packages(self.host.as_ref())
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&app.key))
            }
            _ => {
                !store.get_installed_version().is_empty()
                    && install::removal(&app, &self.platform.read().unwrap()).is_some()
            }
        }
    }

    /// Have Flatpak take an app off the device: `id` is its page, `key` its name to
    /// Flatpak, and `from_file` that it came from a downloaded file (then only the
    /// person's own copy goes). It takes a while, and may not go through: a password not
    /// given, a copy there for everyone. So the app stays where it is listed until
    /// Flatpak has answered, and is not offered to be opened or uninstalled meanwhile.
    fn uninstall_flatpak(self: &Arc<Self>, ui: &AppWindow, id: &str, key: &str, name: &str, from_file: bool) {
        self.toast(ui, &format!("Uninstalling {name}…"), false);
        // (Asked twice: the first is still at it.)
        if !self.leaving.lock().unwrap().insert(key.to_lowercase()) {
            return;
        }
        self.refresh(ui);
        let (id, key, name) = (id.to_string(), key.to_string(), name.to_string());
        let asked = key.clone();
        let store_of = id.strip_prefix("flatpak:").and_then(|key| key.split_once('/')); // (not shown)
        let of_store = store_of.map(|(store, _)| store.to_string());
        self.job(
            move |app| {
                // (The person's own folder is the last of them.)
                let roots = &app.dirs.flatpak_roots;
                let roots =
                    if from_file || of_store.is_some() { &roots[roots.len().saturating_sub(1)..] } else { &roots[..] };
                let there = || crumpet_fetch::source::flathub::is_installed(roots, &asked);
                let stores = flatpak_stores(&app.state());
                // From a store the person added: that copy, and no other.
                let taken = match of_store {
                    Some(store) => install::uninstall_from_store(&app.dirs, &store, &asked).map(|_was_there| ()),
                    None => install::uninstall_flatpak(&app.dirs, &asked, from_file, &stores),
                };
                match taken {
                    // (Taken off some other way meanwhile: it is as gone as was asked.)
                    Err(e) if there() => return Err(e),
                    _ => {}
                }
                // The runtimes nothing else uses go after it (1.7 to 2.5 GB stayed after
                // each uninstall), as the system's own app stores do.
                let unused = ["uninstall", "--unused", "--noninteractive", "--assumeyes"].map(String::from);
                let _ = (app.runner)(&app.dirs.flatpak, &unused);
                Ok(())
            },
            move |app, ui, result| {
                app.leaving.lock().unwrap().remove(&key.to_lowercase());
                if let Err(e) = result {
                    app.refresh(ui);
                    app.look_at_open_server(ui);
                    return app.toast(ui, &crate::problems::not_uninstalled(&e, &name), true);
                }
                let store = ui.global::<Store>();
                if app.state().installed(&id).is_some() {
                    app.forget_entry(ui, &id, true);
                } else {
                    app.scan_installed(ui);
                    if store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&id) {
                        store.set_installed_version(SharedString::new());
                        app.open_again(ui, &id);
                    }
                    app.refresh(ui);
                }
                app.toast(ui, &format!("{name} uninstalled"), false);
            },
        );
    }

    /// Take an add-on out of its game or app, with what only came along for it. It leaves
    /// the library once it is gone.
    fn uninstall_add_on(self: &Arc<Self>, ui: &AppWindow, id: AppId, entry: InstalledApp) {
        if self.is_on_its_way(ui, &entry.id) {
            return self.toast(ui, &wait_to_remove(&entry.name), true);
        }
        self.toast(ui, &format!("Uninstalling {}…", entry.name), false);
        // (Asked twice: the first is still at it.)
        if !self.leaving.lock().unwrap().insert(entry.id.to_lowercase()) {
            return;
        }
        self.refresh(ui);
        self.job(
            move |app| {
                let platform = app.platform.read().unwrap().clone();
                crumpet_fetch_install::community::remove(&app.dirs, &platform, &id, &mut || true)
            },
            move |app, ui, removed| {
                app.leaving.lock().unwrap().remove(&entry.id.to_lowercase());
                match removed {
                    Ok(kept) => {
                        app.forget_entry(ui, &entry.id, true);
                        if let Some(kept) = kept {
                            app.toast(ui, &kept, false);
                        }
                    }
                    Err(e) => {
                        app.refresh(ui);
                        app.toast(ui, &e.told(&entry.name).summary, true);
                    }
                }
            },
        );
    }

    /// Have Teacake take an Android app off this Linux, with what was saved in it. It
    /// leaves the library once it is gone: where Teacake could not, it is still here, and
    /// can be removed another time. (Where it was there before a package or a Flatpak of the same
    /// app, that one goes next: see `forget_removed`.)
    fn uninstall_by_teacake(self: &Arc<Self>, ui: &AppWindow, entry: InstalledApp) {
        use crumpet_fetch_install::teacake;
        // An update on its way would put it back, without what was saved in it.
        if self.is_on_its_way(ui, &entry.id) {
            return self.toast(ui, &wait_to_remove(&entry.name), true);
        }
        self.toast(ui, &format!("Uninstalling {}…", entry.name), false);
        // (Asked twice: the first is still at it.)
        if !self.leaving.lock().unwrap().insert(entry.id.to_lowercase()) {
            return;
        }
        self.refresh(ui);
        let removed = entry.clone();
        self.job(
            move |app| {
                // (Asked before: once it is removed, nothing says what was there.)
                let mut placed = removed.path.iter().chain(&removed.left_behind).map(Path::new);
                let stays = placed.find_map(|path| teacake::stays_behind(&app.dirs, path));
                let state = app.state();
                let gone = install::remove_app(&app.dirs, &state, &removed);
                // (Another entry that is started by the same file keeps it, and this one goes.)
                (gone, stays, gone || !teacake::is_still_here(&app.dirs, &state, &removed))
            },
            move |app, ui, (gone, stays, forget)| {
                app.leaving.lock().unwrap().remove(&entry.id.to_lowercase());
                if !forget {
                    app.refresh(ui);
                    return app.toast(ui, &format!("{} could not be uninstalled.", entry.name), true);
                }
                // (Nor is an update of it that waited its turn, or was paused, begun now.)
                let waits = |w: &crate::Waiting| w.details.summary.id.to_string().eq_ignore_ascii_case(&entry.id);
                app.download_queue.lock().unwrap().retain(|waiting| !waits(waiting));
                let store = ui.global::<Store>();
                if store.get_app().id.as_str().eq_ignore_ascii_case(&entry.id) {
                    store.set_queued(false);
                }
                app.discard_paused(ui, &entry.id);
                app.not_coming(ui, &entry.id);
                let own = InstalledApp { left_behind: Vec::new(), ..entry.clone() };
                if app.is_the_systems(&own) && !app.is_teacakes(&own) {
                    app.update_state(ui, |state| state.forget_left_behind(&entry.left_behind));
                    return app.forget_removed(ui, &entry.id);
                }
                app.forget_entry(ui, &entry.id, gone);
                if let Some(stays) = stays.filter(|_| gone) {
                    app.toast(ui, stays, false);
                }
            },
        );
    }

    /// Take an app off the device that the store did not put there. Flatpak and Steam
    /// are asked to; what the system's own tools look after is removed with them, by
    /// itself or not at all.
    pub(crate) fn uninstall_outside(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let Some(app_id) = AppId::parse(id) else { return };
        let store = ui.global::<Store>();
        let shown = store.get_app();
        let name = if shown.id == id && !shown.name.is_empty() { shown.name.to_string() } else { app_id.key.clone() };
        match app_id.source {
            SourceKind::Flathub | SourceKind::FlatpakStore => {
                let Some(key) = flatpak_of(id) else { return };
                self.uninstall_flatpak(ui, id, key, &name, false)
            }
            SourceKind::Steam => {
                // Steam removes its own games, and asks first: handed the address the
                // way an install is (straight to Steam, waiting for it to start), and
                // followed until its manifest of the game is gone.
                match (self.opener)(std::path::Path::new(&format!("steam://uninstall/{}", app_id.key))) {
                    Ok(()) => {
                        self.toast(ui, &format!("Steam asks whether to uninstall {name}"), false);
                        self.watch_steam_uninstall(ui, id, &name);
                    }
                    Err(e) => self.toast(ui, &crate::problems::not_uninstalled(&e, &name), true),
                }
            }
            _ => self.uninstall_with_system(ui, &app_id, &name),
        }
    }

    /// Have the system's own tool remove a package, a snap or a winget package.
    pub(crate) fn uninstall_with_system(self: &Arc<Self>, ui: &AppWindow, app_id: &AppId, name: &str) {
        self.uninstall_by_system(ui, app_id, name, None, false)
    }

    /// The same, for what the library keeps as `entry` (its page's id): out of the
    /// library only once it is off the device. Permission not given, or a tool that
    /// refuses, leaves both as they were. `from_file` is that a package file became it:
    /// what that set up for itself is taken off too (purged, on apt).
    fn uninstall_by_system(
        self: &Arc<Self>,
        ui: &AppWindow,
        app_id: &AppId,
        name: &str,
        entry: Option<String>,
        from_file: bool,
    ) {
        // Never what the computer needs to start: its kernel, its init, its boot loader.
        if let Some(why) = install::keeps_the_system_running(self.host.as_ref(), app_id) {
            return self.toast(ui, why, true);
        }
        // The software source its package set up for itself, to look for afterwards.
        let source =
            entry.as_deref().and_then(|id| self.state().installed(id).map(|a| a.source.clone())).unwrap_or_default();
        let platform = self.platform.read().unwrap().clone();
        let removal = match from_file {
            true => install::removal_purging(app_id, &platform),
            false => install::removal(app_id, &platform),
        };
        let Some(removal) = removal else { return };
        let on_its_way = entry.clone().unwrap_or_else(|| app_id.to_string()).to_lowercase();
        // An install of it that is under way would put it back.
        if self.is_on_its_way(ui, &on_its_way) {
            return self.toast(ui, &wait_to_remove(name), true);
        }
        // (Asked twice: the first is still at it.)
        if !self.leaving.lock().unwrap().insert(on_its_way.clone()) {
            return;
        }
        let later = removal.command.contains("rpm-ostree");
        self.toast(ui, &format!("Uninstalling {name}…"), false);
        self.refresh(ui);
        let (id, name) = (app_id.to_string(), name.to_string());
        // The system's own package manager is asked afterwards whether it is gone:
        // its tool can end well and leave the package (held back, or put back by
        // something that needs it), and the page must not say otherwise. (On the
        // person's own device only: a demonstration's packages never change.)
        // [Not tried: no test has a package manager whose packages go; on a real
        // Arch or Debian this was not run.]
        let (asked, package) = (app_id.clone(), app_id.clone());
        let called = name.clone();
        let system = self.real_device
            && matches!(
                app_id.source,
                SourceKind::Pacman
                    | SourceKind::Apt
                    | SourceKind::Dnf
                    | SourceKind::Zypper
                    | SourceKind::Apk
                    | SourceKind::OpenStore
            );
        self.job(
            move |app| {
                // One installed from a package file goes as it came: through the
                // machine the store installs with (on a TV, its password on screen).
                let ran = match from_file {
                    true => install::remove_on(app.host.as_ref(), &removal),
                    false => install::remove_with(&removal, &app.dirs),
                };
                // (winget may have nothing by that name while Windows still lists it.)
                install::msi::unless_listed(ran, &called)?;
                let still = system && !later && app.catalog().package_on_device(&asked).is_some();
                // Its package's own removal takes its source with it (Chrome's does,
                // when purged); what is left is said, never quietly kept.
                let places: Vec<PathBuf> = install::SOURCE_PLACES.iter().map(PathBuf::from).collect();
                let left = match system && !source.is_empty() {
                    true => install::sources_naming(&source, &places).into_iter().next(),
                    false => None,
                };
                Ok((still, left.map(|file| (source, file))))
            },
            move |app, ui, result: Result<(bool, Option<(String, PathBuf)>), Error>| {
                app.leaving.lock().unwrap().remove(&on_its_way);
                let (result, left) = match result {
                    Ok((still, left)) => (Ok(still), left),
                    Err(e) => (Err(e), None),
                };
                let store = ui.global::<Store>();
                // The page and the library know it by its page's id.
                let id = entry.clone().unwrap_or(id);
                if let (Ok(false) | Err(Error::NotFound(_)), Some(gone)) = (&result, &entry) {
                    app.update_state(ui, |state| {
                        state.remove(gone);
                    });
                    app.updates.lock().unwrap().remove(gone);
                    if store.get_app().id == gone.as_str() {
                        store.set_in_library(false);
                        store.set_installed_version(SharedString::new());
                        store.set_install_log(SharedString::new());
                        // ("Installed." stayed under Steam's page after it went, C notes.)
                        store.set_install_message(SharedString::new());
                    }
                }
                match result {
                    Ok(true) => app.toast(ui, &format!("{name} is still on this device"), true),
                    Ok(_) if later => app.toast(ui, &format!("{name} will be gone after a restart"), false),
                    Ok(_) => {
                        // (Its page may be read again before the device has been looked through.)
                        if package.source == SourceKind::Aur {
                            app.aur.lock().unwrap().installed.retain(|(known, _)| *known != package.key);
                        }
                        if store.get_app().id == id.as_str() {
                            store.set_installed_version(SharedString::new());
                            store.set_install_log(SharedString::new());
                        }
                        // (The log of the install that is now undone goes too: kept,
                        // it kept the page's Manage tab there with nothing else in it.)
                        if let Some(gone) = AppId::parse(&id) {
                            let _ = std::fs::remove_file(app.install_log_path(&gone));
                        }
                        match left {
                            // What to do about it, and on its page the folder to do it in.
                            Some((source, file)) => {
                                let said = format!("{name} uninstalled. Remove {source} from your software sources.");
                                app.toast(ui, &said, true);
                                if store.get_app().id == id.as_str() {
                                    let folder = file.parent().map(PathBuf::from).unwrap_or_default();
                                    let told = crumpet_fetch::told::Told::new(format!("Remove {source} from your software sources."))
                                        .detail(format!("{name} is uninstalled, but a file in this folder still names {source} as a place to install software from."))
                                        .action(crumpet_fetch::told::Action::OpenFolder(folder));
                                    app.show_problem(&store, Some(told));
                                }
                            }
                            None => {
                                app.read_page_again(ui, &id);
                                app.toast(ui, &format!("{name} uninstalled"), false);
                            }
                        }
                    }
                    Err(Error::Cancelled) => app.toast(ui, &format!("{name} was not uninstalled"), false),
                    // winget has nothing to take off, and Windows does not list it: most
                    // likely it went some other way, and the library lets it go. That is
                    // not certain, so it is not said to be gone.
                    Err(Error::NotFound(_)) if entry.is_some() => {
                        if let Some(gone) = AppId::parse(&id) {
                            let _ = std::fs::remove_file(app.install_log_path(&gone));
                        }
                        app.toast(ui, &format!("{name} removed from your library. If it is still installed, uninstall it in Windows' Settings, under Apps."), false)
                    }
                    Err(e) => app.toast(ui, &crate::problems::not_uninstalled(&e, &name), true),
                }
                app.scan_installed(ui);
                app.refresh(ui);
                // (Not gone after all: what it offers to press is there again.)
                app.look_at_open_server(ui);
            },
        );
    }

    /// Something from the library was started from here just now (`seconds` is 0),
    /// or has run that many seconds more. Kept in the library, and said on its page
    /// where that is the one open.
    pub fn note_played(&self, ui: &AppWindow, id: &str, seconds: u64) {
        let mut known = false;
        self.update_state(ui, |state| known = state.note_played(id, seconds, crate::state::now_unix()));
        let store = ui.global::<Store>();
        if known && store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            store.set_played(self.played_text(id));
        }
        // The Library's rows say it too: brought up to date when something is
        // started. (Not as it runs: the lists would be built anew under the person.)
        if known && seconds == 0 {
            self.refresh(ui);
        }
    }

    /// An app is being started: when it was last played is remembered, for [`App::closed_soon`].
    /// One started again before it is known what came of it is one more of the same. (Public
    /// for the tests, as that one is: they start nothing.)
    #[doc(hidden)]
    pub fn opens(&self, id: &str) {
        let before = self.state().installed(id).map_or(0, |entry| entry.last_played);
        self.just_opened.lock().unwrap().entry(id.to_lowercase()).or_insert((0, before)).0 += 1;
    }

    /// One start of an app came to nothing: with no other copy of it open, when it was last
    /// played is again what it was.
    #[doc(hidden)]
    pub fn came_to_nothing(&self, ui: &AppWindow, id: &str) {
        let before = {
            let mut opened = self.just_opened.lock().unwrap();
            // (Nothing is known of it: another copy ran on, and that was playing it.)
            let Some((copies, before)) = opened.get_mut(&id.to_lowercase()) else { return };
            *copies -= 1;
            if *copies > 0 {
                return;
            }
            let before = *before;
            opened.remove(&id.to_lowercase());
            before
        };
        self.update_state(ui, |state| {
            if let Some(entry) = state.library.iter_mut().find(|app| app.id.eq_ignore_ascii_case(id)) {
                entry.last_played = before;
            }
        });
    }

    /// An app that was opening closed with an error before it can have been used: said, and
    /// not counted as played.
    #[doc(hidden)]
    pub fn closed_soon(&self, ui: &AppWindow, id: &str) {
        self.came_to_nothing(ui, id);
        let store = ui.global::<Store>();
        if store.get_app().id.as_str().eq_ignore_ascii_case(id) {
            store.set_played(self.played_text(id));
        }
        self.refresh(ui);
        let name = self.state().installed(id).map(|entry| entry.name.clone());
        if let Some(name) = name {
            self.toast_about(ui, &format!("{name} closed soon after it started, with an error."), id);
        }
    }

    /// What Steam on this device says of how long its games were played: read from
    /// Steam's own files as the store starts, with nothing asked of anyone.
    pub(crate) fn read_steam_playtime(self: &Arc<Self>) {
        let os = self.platform.read().unwrap().os;
        let steamid = self.steam.read().unwrap().as_ref().map(|account| account.steamid.clone());
        // Steam's own files only on the person's own device: a demonstration or a
        // test has no Steam. What a sign-in learnt is the store's own file.
        let real = self.real_device;
        let kept = self.steam_played_file();
        self.job(
            move |_| {
                let learnt = crumpet_fetch_accounts::steam_played::kept(&kept);
                if !real {
                    return learnt;
                }
                let here = crumpet_fetch_accounts::steam_played::of(
                    &crumpet_fetch::source::steam::roots(os),
                    steamid.as_deref(),
                );
                crumpet_fetch_accounts::steam_played::longer(learnt, here)
            },
            |app, ui, found| app.take_steam_playtime(ui, found),
        );
    }

    /// Where what a Steam sign-in learnt of the account's playing is kept: with the
    /// store's own files on this device, apart from the settings and their backups.
    pub(crate) fn steam_played_file(&self) -> PathBuf {
        self.dirs.config.join("steam-played.json")
    }

    /// Steam's word on how long games were played, from wherever it came: put with
    /// what is known already (the longer time, the later day), and said on the page
    /// that is open.
    pub(crate) fn take_steam_playtime(
        &self,
        ui: &AppWindow,
        found: std::collections::HashMap<u32, crumpet_fetch_accounts::steam_played::Played>,
    ) {
        if found.is_empty() {
            return;
        }
        {
            let mut known = self.store_played.lock().unwrap();
            for (game, played) in found {
                let entry = known.entry(AppId::new(SourceKind::Steam, game.to_string()).to_string()).or_default();
                entry.seconds = entry.seconds.max(played.seconds);
                entry.last = entry.last.max(played.last);
            }
        }
        let store = ui.global::<Store>();
        store.set_played(self.played_text(store.get_app().id.as_str()));
    }

    /// A GOG game's page was opened: where the person owns it, GOG is asked, with
    /// their sign-in, how long they have played it. Once for each game while the
    /// store is open.
    pub(crate) fn ask_gog_playtime(self: &Arc<Self>, id: &str) {
        let Some(app_id) = AppId::parse(id).filter(|app| app.source == SourceKind::Gog && self.owns(app)) else {
            return;
        };
        let (Ok(game), Some(user)) =
            (app_id.key.parse::<u64>(), self.gog.read().unwrap().as_ref().map(|account| account.user.clone()))
        else {
            return;
        };
        let key = app_id.to_string();
        // Asked already (an entry with nothing in it says "and nothing known"), or
        // being asked: what is there stays as it is.
        {
            let mut known = self.store_played.lock().unwrap();
            if known.contains_key(&key) {
                return;
            }
            known.insert(key.clone(), Default::default());
        }
        let generation = self.gog_play.keys.sign_in();
        self.job(
            move |app| {
                let access = app.gog_working_key(std::time::Duration::from_secs(45 * 60), false)?;
                crumpet_fetch_accounts::gog_played::of(app.catalog().http().as_ref(), &access, &user, game)
            },
            move |app, ui, seconds: crumpet_fetch::Result<Option<u64>>| {
                // Signed out, or in as someone else, meanwhile: not theirs to show,
                // and not "asked" for whoever is signed in now.
                if app.gog_play.keys.sign_in() != generation {
                    app.store_played.lock().unwrap().remove(&key);
                    return;
                }
                match seconds {
                    Ok(Some(seconds)) => {
                        let played = crumpet_fetch_accounts::steam_played::Played { seconds, last: 0 };
                        app.store_played.lock().unwrap().insert(key.clone(), played);
                        let store = ui.global::<Store>();
                        if store.get_app().id.as_str().eq_ignore_ascii_case(&key) {
                            store.set_played(app.played_text(&key));
                        }
                    }
                    Ok(None) => {}
                    // GOG did not answer: asked again the next time its page is opened.
                    // Said where problems are written down, without the address
                    // asked, which holds the account's number.
                    Err(e) => {
                        let why = match e {
                            Error::Status { code, .. } => format!("it answered {code}"), // (not shown)
                            Error::Network(_) => "the network".to_string(),              // (not shown)
                            Error::Parse(_) => "an answer that could not be read".to_string(), // (not shown)
                            _ => "something else".to_string(),                           // (not shown)
                        };
                        eprintln!("crumpet-market: GOG did not say how long a game was played: {why}");
                        app.store_played.lock().unwrap().remove(&key);
                    }
                }
            },
        );
    }

    /// The same, as short as a tile can show whole in any of its languages: "100
    /// hours  ·  47 days ago" (whole hours from ten up, "1 h 20 min" below, minutes
    /// alone under an hour). The whole sentence is on the app's page and above a
    /// TV's rows.
    pub(crate) fn played_brief(&self, id: &str) -> SharedString {
        let (played, last_played) = self.played_and_last(id);
        if played < 60 && last_played == 0 {
            return SharedString::new();
        }
        let (hours, minutes) = (played / 3600, played % 3600 / 60);
        // ("played" is said by the row, "Continue playing": a tile has no room for it
        // in German or Russian.)
        let long = match (hours, minutes) {
            (0, 0) => SharedString::new(),
            (0, minutes) => crate::l(crate::text::counted(minutes, "{n} min", "{n} min")),
            (hours, _) if hours >= 10 => {
                let rounded = (played + 1800) / 3600;
                crate::l(crate::text::counted(rounded, "{n} hour", "{n} hours"))
            }
            (hours, minutes) => crate::l(format!("{hours} h {minutes} min")),
        };
        if last_played == 0 {
            return long;
        }
        let now = crate::state::now_unix();
        let when =
            crate::l(crumpet_fetch::model::age_label(&crumpet_fetch::model::date_from_unix(last_played as i64), now));
        match long.is_empty() {
            true => when,
            false => format!("{long}  ·  {when}").into(),
        }
    }

    /// How long something was played, in seconds, and when last (Unix time): the
    /// longer of what its store says and what was counted here.
    pub(crate) fn played_and_last(&self, id: &str) -> (u64, u64) {
        let of_store = self.store_played.lock().unwrap().get(&id.to_lowercase()).copied().unwrap_or_default();
        let counted = {
            let state = self.state.lock().unwrap();
            state.installed(id).map(|entry| (entry.played, entry.last_played)).unwrap_or_default()
        };
        (of_store.seconds.max(counted.0), of_store.last.max(counted.1))
    }

    /// "3 h 20 min played  ·  Last played yesterday": how long something was played
    /// and when last. The longer of what its store says (Steam's own files, GOG's
    /// answer) and what was counted here when it was started from Crumpet Market; nothing
    /// where neither knows of any. Only what a store of games has is said to be played:
    /// anything else, a video player say, was opened and used (true of a game too).
    pub(crate) fn played_text(&self, id: &str) -> SharedString {
        let (played, last_played) = self.played_and_last(id);
        let game = AppId::parse(id).is_some_and(|id| id.source.has_only_games());
        if played < 60 && last_played == 0 {
            return SharedString::new();
        }
        let (hours, minutes) = (played / 3600, played % 3600 / 60);
        let long = match (hours, minutes) {
            (0, 0) => SharedString::new(),
            (0, minutes) if game => crate::l(format!("{minutes} min played")),
            (hours, minutes) if game => crate::l(format!("{hours} h {minutes} min played")),
            (0, minutes) => crate::l(format!("{minutes} min used")),
            (hours, minutes) => crate::l(format!("{hours} h {minutes} min used")),
        };
        let now = crate::state::now_unix();
        let when = crumpet_fetch::model::age_label(&crumpet_fetch::model::date_from_unix(last_played as i64), now);
        // "today" and "3 days ago" are put into the person's language first: filled
        // in as one word, they would be taken for a name and left as they are.
        // GOG says how long, and not when.
        if last_played == 0 {
            return long;
        }
        let last = match game {
            true => crate::l(format!("Last played {}", crate::l(when))),
            false => crate::l(format!("Last opened {}", crate::l(when))),
        };
        if long.is_empty() {
            last
        } else {
            format!("{long}  ·  {last}").into()
        }
    }

    /// Ask the stores what the person's favourites cost now (those sold on Steam,
    /// GOG or Epic, and not already theirs): shown on the favourites, and the person told when
    /// one goes on sale. A minute after start and then every six hours, whether or not
    /// updates are looked for; never two looks at once.
    pub(crate) fn check_prices(self: &Arc<Self>) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);
        if self.prices_asked.lock().unwrap().is_some_and(|asked| asked.elapsed() < EVERY) {
            return;
        }
        let state = self.state();
        let all: Vec<String> = state.favourites.iter().map(|favourite| favourite.id.clone()).collect();
        // A game the person has, installed or owned in its store, is not watched.
        let wanted: Vec<crate::state::Favourite> = state
            .favourites
            .iter()
            .filter(|favourite| ["steam:", "gog:", "epic:"].iter().any(|shop| favourite.id.starts_with(shop)))
            .filter(|favourite| state.installed(&favourite.id).is_none())
            .filter(|favourite| AppId::parse(&favourite.id).is_none_or(|id| !self.owns(&id)))
            .cloned()
            .collect();
        if wanted.is_empty() || self.asking_prices.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.prices_asked.lock().unwrap() = Some(std::time::Instant::now());
        let told = self.dirs.config.join("sales-told.json");
        self.job(
            move |app| {
                let wanted: Vec<&crate::state::Favourite> = wanted.iter().collect();
                let prices = crumpet_fetch_accounts::price_watch::prices(&app.catalog(), &wanted);
                let new = crumpet_fetch_accounts::price_watch::newly_on_sale(&prices, &all, &told);
                app.asking_prices.store(false, Ordering::SeqCst);
                (prices, new)
            },
            |app, ui, (prices, new)| app.show_prices(ui, prices, new),
        );
    }

    /// What the favourites cost now, on their tiles; and the person told of those
    /// newly on sale: as a notice from the system while Crumpet Market is in the tray, else
    /// on screen.
    pub fn show_prices(
        &self,
        ui: &AppWindow,
        prices: Vec<crumpet_fetch_accounts::price_watch::Price>,
        new: Vec<crumpet_fetch_accounts::price_watch::Price>,
    ) {
        // Kept, one a day, for a game's comparison: the lowest the person has seen it.
        let record = crumpet_fetch::meta::price_record_file(&self.dirs.config);
        let now = crate::state::now_unix();
        for price in &prices {
            let _ = crumpet_fetch::meta::prices::note(&record, &price.id, &price.price, now);
        }
        *self.fav_prices.lock().unwrap() = prices.into_iter().map(|price| (price.id.clone(), price)).collect();
        self.refresh(ui);
        let said = match new.as_slice() {
            [] => return,
            [one] => {
                let was = one.discount.as_ref().map(|cut| cut.was.as_str()).unwrap_or_default();
                format!("{} is on sale: −{}%, now {} instead of {}.", one.name, one.cut(), one.price, was)
            }
            many => crate::i18n::trn(
                "{n} of your favourites is on sale.",
                "{n} of your favourites are on sale.",
                many.len(),
            ),
        };
        if self.in_tray.load(Ordering::SeqCst) {
            (self.notifier)("Crumpet Market", &crate::i18n::tr(&said));
        } else {
            self.toast(ui, &said, false);
        }
    }

    /// A new major version of an app the person has (2.8 to 3.0), worth more than the
    /// mark on its card: a banner of its own on the home page, which opens its page.
    /// The newest such of them, if any; a smaller update is only marked on its card.
    pub(crate) fn big_update_row(&self, here: &Narrowed) -> Option<Section> {
        let state = self.state();
        let updates = self.updates.lock().unwrap();
        let (app, version) = state
            .library
            .iter()
            .filter(|app| here.holds_id(&app.id))
            .filter_map(|app| match updates.get(&app.id) {
                Some(crumpet_fetch::catalog::UpdateStatus::Available { version, .. })
                    if crumpet_fetch::version::is_major_step(&app.version, version) =>
                {
                    Some((app, version.clone()))
                }
                _ => None,
            })
            .max_by_key(|(app, _)| app.installed_at)?;
        drop(updates);
        let card = self.library_card(app);
        let bare = |v: &str| v.trim_start_matches(['v', 'V']).to_string();
        Some(Section {
            title: crate::l(format!("{} {} is out", app.name, bare(&version))),
            note: crate::l(format!("You have {}.", bare(&app.version))),
            apps: ModelRc::new(VecModel::from(vec![crate::cards::at_the_top(card)])),
            look: 2,
            ..Default::default()
        })
    }

    /// "Continue playing": the person's games, by when they were last played, newest
    /// first: those in the library (Crumpet Market's own count, and what their store says) and
    /// those the Steam app installed (what Steam says). Each says how long it was
    /// played and when, and opens its page, where Open starts it. Nothing when no game
    /// has been played that anyone knows of.
    pub(crate) fn continue_row(&self) -> Option<Section> {
        const MOST: usize = 10;
        let state = self.state();
        // As the home page's other rows: nothing for adults in family mode, nor unless
        // the person asked for such things on the home page. A game the Steam app
        // installed says nothing of that here: in family mode, such games are left out.
        let settings = &state.settings;
        let adult_ok = !settings.family_mode && settings.adult_on_home;
        let of_store = self.store_played.lock().unwrap().clone();
        let elsewhere = self.elsewhere.read().unwrap().apps.clone();
        let last_by_store = |id: &str| of_store.get(&id.to_lowercase()).map_or(0, |played| played.last);
        let is_game = |id: &AppId| {
            matches!(
                id.source,
                SourceKind::Steam
                    | SourceKind::Gog
                    | SourceKind::Epic
                    | SourceKind::Amazon
                    | SourceKind::Launchers
                    | SourceKind::XboxCloud
            )
        };
        let mut found: Vec<(u64, AppCard)> = Vec::new();
        for app in &state.library {
            if !AppId::parse(&app.id).is_some_and(|id| is_game(&id)) || (app.adult && !adult_ok) {
                continue;
            }
            let last = app.last_played.max(last_by_store(&app.id));
            if last > 0 {
                let mut card = self.library_card(app);
                card.whole = self.played_text(&app.id);
                card.summary = self.played_brief(&app.id);
                found.push((last, card));
            }
        }
        for (id, name) in elsewhere.iter().filter(|_| !settings.family_mode) {
            let Some(app_id) = AppId::parse(id).filter(|app_id| app_id.source == SourceKind::Steam) else { continue };
            let last = last_by_store(id);
            if last == 0 || found.iter().any(|(_, card)| card.id.as_str().eq_ignore_ascii_case(id)) {
                continue;
            }
            let mut card = self.card(&crumpet_fetch::model::AppSummary::new(app_id, name.clone()));
            card.whole = self.played_text(id);
            card.summary = self.played_brief(id);
            found.push((last, card));
        }
        found.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
        // A game had at two stores is one game to carry on with: the copy played last.
        let mut once = crate::one::Shown::default();
        found.retain(|(_, card)| match AppId::parse(card.id.as_str()) {
            Some(id) => once.first(&crumpet_fetch::model::AppSummary::new(id, card.name.to_string())),
            None => true,
        });
        found.truncate(MOST);
        // (Cards were made for every played game before this; a library's played games
        // are few enough for that.)
        let cards: Vec<AppCard> =
            found.into_iter().map(|(_, card)| AppCard { recent: true, ..self.with_noted_rating(card) }).collect();
        (!cards.is_empty()).then(|| Section {
            title: crate::l("Continue playing"),
            apps: ModelRc::new(VecModel::from(cards)),
            ..Default::default()
        })
    }

    /// What is the person's and could be on this device but is not, the likeliest
    /// next install of all: games their GOG, Epic and Steam accounts own, and their
    /// favourites from sources this device can use, one of each in turn: an account with
    /// hundreds of games would otherwise be all there is. Steam's are those played last; GOG
    /// and Epic do not say when that was. As little as is kept of each: see
    /// `yours_listed` for the rest. Nothing in family mode: favourites carry no word
    /// of whether they are for adults, and whoever is using the device then did not
    /// choose them.
    fn yours(&self) -> Vec<crumpet_fetch::model::AppSummary> {
        let state = self.state();
        if state.settings.family_mode {
            return Vec::new();
        }
        let mut of_gog: Vec<crumpet_fetch::model::AppSummary> = Vec::new();
        // (As the Library's list of them: a GOG sign-in is offered only where its games
        // can be played.)
        for title in self.gog_titles.lock().unwrap().iter().filter(|title| title.is_a_game()) {
            let id = AppId::new(SourceKind::Gog, title.id.to_string());
            if state.installed(&id.to_string()).is_some() {
                continue;
            }
            let mut app = crumpet_fetch::model::AppSummary::new(id, title.title.clone());
            app.categories = vec!["games"];
            app.icon_url = Some(title.picture.clone()).filter(|picture| !picture.is_empty());
            of_gog.push(app);
        }
        let mut of_epic = self.epic_owned();
        of_epic.retain(|app| state.installed(&app.id.to_string()).is_none());
        let mut of_steam: Vec<crumpet_fetch::model::AppSummary> = Vec::new();
        let here = self.catalog().active_sources();
        // Games the Steam account owns, played last first: Steam gives only their
        // numbers, so each has no name until its store page is asked (`load_yours`),
        // and is shown only then. A few: each is a request to Steam.
        if here.contains(&SourceKind::Steam) {
            const STEAM_MOST: usize = 6;
            let owned = self.steam.read().unwrap().as_ref().map(|account| account.owned.clone()).unwrap_or_default();
            let on_device: std::collections::HashSet<String> =
                self.elsewhere.read().unwrap().apps.iter().map(|(id, _)| id.to_lowercase()).collect();
            let played = self.store_played.lock().unwrap().clone();
            let last = |id: &str| played.get(id).map_or(0, |played| played.last);
            let mut games: Vec<String> = owned
                .iter()
                .map(|number| format!("steam:{number}"))
                .filter(|id| state.installed(id).is_none() && !on_device.contains(id))
                .collect();
            // Played last first; then the newest on Steam, whose numbers are larger.
            games.sort_by_key(|id| std::cmp::Reverse((last(id), id.len(), id.clone())));
            for id in games.into_iter().take(STEAM_MOST) {
                let Some(id) = AppId::parse(&id) else { continue };
                let mut app = crumpet_fetch::model::AppSummary::new(id, String::new());
                app.categories = vec!["games"];
                of_steam.push(app);
            }
        }
        let mut saved: Vec<crumpet_fetch::model::AppSummary> = Vec::new();
        for favourite in &state.favourites {
            // Crumpet Market itself is on this device: it is what is showing this.
            let Some(id) = AppId::parse(&favourite.id)
                .filter(|id| here.contains(&id.source) && !crumpet_fetch::model::is_itself(id))
            else {
                continue;
            };
            let known = |app: &crumpet_fetch::model::AppSummary| app.id.to_string().eq_ignore_ascii_case(&favourite.id);
            if state.installed(&favourite.id).is_some()
                || [&of_gog, &of_epic, &of_steam, &saved].into_iter().flatten().any(known)
            {
                continue;
            }
            let mut app = crumpet_fetch::model::AppSummary::new(id, favourite.name.clone());
            app.author = favourite.author.clone();
            app.summary = favourite.summary.clone();
            // What its store asked at the last look, where it watches the price.
            if let Some(priced) = self.fav_prices.lock().unwrap().get(&favourite.id) {
                app.price = Some(priced.price.clone()).filter(|price| !price.is_empty());
                app.discount = priced.discount.clone();
            }
            saved.push(app);
        }
        first_of_each_kind(in_turn([of_gog, of_epic, of_steam, saved]))
    }

    /// "Yours, not on this device" on Home, its cards as full as any other row's:
    /// once its source has been asked (see `load_yours`), each says what that says.
    pub(crate) fn yours_row(&self, here: &Narrowed) -> Option<Section> {
        let listed = self.yours_listed.lock().unwrap().clone();
        let on_tv = self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Tv;
        let cards: Vec<AppCard> = self
            .yours()
            .into_iter()
            .take(if here.tab == HomeTab::Everything { MOST_YOURS } else { usize::MAX })
            .map(|mine| {
                let full = listed.get(&mine.id.to_string()).cloned().flatten();
                let known = full.is_some();
                let mut app = full.unwrap_or_else(|| mine.clone());
                // The name the person knows it by, and its own picture where the
                // source gave none; the price watched, where the store said one.
                if !mine.name.is_empty() {
                    app.name = mine.name.clone();
                }
                if app.icon_url.is_none() {
                    app.icon_url = mine.icon_url.clone();
                }
                if mine.price.is_some() {
                    (app.price, app.discount) = (mine.price.clone(), mine.discount.clone());
                }
                if app.summary.is_empty() {
                    app.summary = mine.summary.clone();
                }
                (app, known)
            })
            // A TV recommends only what belongs on a TV, even of the person's own: by
            // what its source says of it, so a favourite waits for that.
            .filter(|(app, known)| here.holds(app, *known) && (!on_tv || app.suits_tv()))
            .map(|(app, _)| app)
            // A game known so far only by its number waits for its name; one its
            // store says does not run here is not offered.
            .filter(|app| {
                !app.name.is_empty() && app.install_label.as_deref() != Some(crumpet_fetch::catalog::NOT_HERE)
            })
            .map(|app| self.card(&app))
            .filter(|card| !card.adult)
            .collect();
        // (Owned in two stores, or saved from one and owned in another: one tile.)
        let cards = crate::one::once_each(cards);
        (!cards.is_empty()).then(|| Section {
            title: crate::l("Yours, not on this device"),
            note: crate::l("Bought or saved, and not installed here yet"),
            apps: ModelRc::new(VecModel::from(cards)),
            ..Default::default()
        })
    }

    /// Ask the sources, in the background and once each, what the apps in "Yours,
    /// not on this device" are, then show the row again with what they said.
    pub(crate) fn load_yours(self: &Arc<Self>) {
        let wanted: Vec<AppId> = {
            let mut listed = self.yours_listed.lock().unwrap();
            self.yours()
                .into_iter()
                .map(|app| app.id)
                .filter(|id| match listed.entry(id.to_string()) {
                    // (One that could not be had is asked for again after a while.)
                    std::collections::hash_map::Entry::Occupied(asked) => {
                        let failed = self.yours_failed.lock().unwrap().get(&id.to_string()).copied();
                        let again = asked.get().is_none()
                            && failed.is_some_and(|at| at.elapsed() > std::time::Duration::from_secs(600));
                        if again {
                            self.yours_failed.lock().unwrap().remove(&id.to_string());
                        }
                        again
                    }
                    std::collections::hash_map::Entry::Vacant(asked) => {
                        asked.insert(None);
                        true
                    }
                })
                .collect()
        };
        if wanted.is_empty() {
            return;
        }
        self.job(
            move |app| {
                let catalog = app.catalog();
                wanted.into_iter().map(|id| (id.to_string(), catalog.source_summary(&id).ok())).collect::<Vec<_>>()
            },
            |app, ui, said| {
                let now = std::time::Instant::now();
                let failed = said.iter().filter(|(_, found)| found.is_none()).map(|(id, _)| (id.clone(), now));
                app.yours_failed.lock().unwrap().extend(failed);
                app.yours_listed.lock().unwrap().extend(said);
                app.refresh(ui);
                app.load_pictures(ui);
            },
        );
    }

    /// Apps the person has that Home's "Side by side" could start from, the likeliest
    /// first: what Crumpet Market installed, then what came from another store (Flathub, a
    /// Snap), then the system's own packages, which are as often parts of the desktop
    /// as apps anyone chose. Within each, a different one first each day, so the
    /// table is not always about the same app. Crumpet Market itself is not one.
    fn side_by_side_seeds(&self) -> Vec<(AppId, String)> {
        let state = self.state();
        let elsewhere = self.elsewhere.read().unwrap().apps.clone();
        let day = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() / 86_400);
        let system = |id: &AppId| {
            matches!(
                id.source,
                SourceKind::Pacman | SourceKind::Apt | SourceKind::Dnf | SourceKind::Zypper | SourceKind::Apk
            )
        };
        let by_bilby: Vec<(String, String)> =
            state.library.iter().filter(|app| !app.adult).map(|app| (app.id.clone(), app.name.clone())).collect();
        let mut seeds: Vec<(AppId, String)> = Vec::new();
        for (apps, packages) in [(&by_bilby, false), (&elsewhere, false), (&elsewhere, true)] {
            let mut these: Vec<(AppId, String)> = apps
                .iter()
                .filter_map(|(id, name)| Some((AppId::parse(id)?, name.clone())))
                .filter(|(id, _)| !crumpet_fetch::model::is_itself(id) && !crate::not_yet::is(id.source))
                // A torrent or a website says nothing of what it is like.
                .filter(|(id, _)| !matches!(id.source, SourceKind::Torrent | SourceKind::Web) && system(id) == packages)
                .filter(|(id, _)| !seeds.iter().any(|(seen, _)| seen == id))
                .collect();
            these.sort_by_key(|(id, _)| id.to_string());
            these.dedup_by(|a, b| a.0 == b.0);
            if !these.is_empty() {
                let first = day as usize % these.len();
                these.rotate_left(first);
            }
            seeds.extend(these);
        }
        seeds
    }

    /// Look for Home's "Side by side": the first of a few apps the person has whose
    /// sources file at least two others with it. Only what the sources say counts
    /// (Flathub's categories and keywords, Steam's "more like this"), never a guess
    /// from words. Each app is asked about once a run; the next few are asked when
    /// more of what is installed is known (the system's list comes later) and
    /// nothing was found yet.
    pub(crate) fn load_side_by_side(self: &Arc<Self>) {
        const AT_ONCE: usize = 3;
        // Each is a few requests to its sources: past this many, there is no table.
        const AT_MOST: usize = 9;
        const BESIDE: usize = 3;
        // One look at a time: the next few are asked only if these had nothing.
        // (Asked from the event loop only, so the flag is not raced for.)
        if self.state().settings.family_mode
            || self.side_by_side.lock().unwrap().is_some()
            || self.side_by_side_busy.load(Ordering::SeqCst)
        {
            return;
        }
        let seeds: Vec<(AppId, String)> = {
            let mut tried = self.side_by_side_tried.lock().unwrap();
            let room = AT_ONCE.min(AT_MOST.saturating_sub(tried.len()));
            let seeds: Vec<(AppId, String)> = self
                .side_by_side_seeds()
                .into_iter()
                .filter(|(id, _)| !tried.contains(&id.to_string()))
                .take(room)
                .collect();
            tried.extend(seeds.iter().map(|(id, _)| id.to_string()));
            seeds
        };
        if seeds.is_empty() {
            return;
        }
        self.side_by_side_busy.store(true, Ordering::SeqCst);
        let on_tv = self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Tv;
        self.job(
            move |app| {
                let catalog = app.catalog();
                if !app.state().settings.hide_ratings {
                    catalog.load_ratings(&app.dirs.cache);
                }
                seeds.into_iter().find_map(|(id, name)| {
                    // An app its source no longer lists is still the one the person has.
                    let seed =
                        catalog.source_summary(&id).unwrap_or_else(|_| crumpet_fetch::model::AppSummary::new(id, name));
                    // On a TV, only something to watch or play: a file manager set
                    // beside others is no use from the sofa.
                    let for_tv = ["video", "music", "games"]; // (not shown)
                    if on_tv && !seed.categories.iter().any(|kind| for_tv.contains(kind)) {
                        return None;
                    }
                    let found = catalog.similar(&seed, &[], BESIDE);
                    // Nor any from a list that is to be credited where its picks are
                    // shown, licence and all: a row of Home has no place for that.
                    let ours = !found.guessed && found.credits.is_empty();
                    (ours && found.apps.len() >= 2).then_some((seed, found))
                })
            },
            // (After this, the pictures are asked for, which asks about the next few
            // apps when these had nothing alike.)
            |app, ui, found| {
                app.side_by_side_busy.store(false, Ordering::SeqCst);
                let mut kept = app.side_by_side.lock().unwrap();
                if found.is_some() && kept.is_none() {
                    *kept = found;
                    drop(kept);
                    app.refresh(ui);
                }
            },
        );
    }

    /// Look for Home's "News from apps you have": what the makers of a few of the
    /// person's apps posted lately: a Steam game's announcements, and the release notes
    /// of what was installed from a code host. Again only when more of those are
    /// known (the system's list of what Steam has arrives after start-up).
    pub(crate) fn load_home_news(self: &Arc<Self>) {
        const ASKED: usize = 5;
        const SHOWN: usize = 3;
        // What is older than this is not news.
        const LATELY_DAYS: i64 = 90;
        // Nor where the start is to contact nobody about the apps that are here.
        let state = self.state();
        if state.settings.family_mode || state.settings.skip_update_check_on_start {
            return;
        }
        let elsewhere = self.elsewhere.read().unwrap().apps.clone();
        let mut games: Vec<(AppId, String)> = state
            .library
            .iter()
            .filter(|app| !app.adult)
            .map(|app| (app.id.clone(), app.name.clone()))
            .chain(elsewhere)
            .filter_map(|(id, name)| Some((AppId::parse(&id).filter(|id| id.source == SourceKind::Steam)?, name)))
            .collect();
        games.sort_by_key(|(id, _)| id.to_string());
        games.dedup_by(|a, b| a.0 == b.0);
        // The games played last are the ones whose news the person cares about.
        let played = self.store_played.lock().unwrap().clone();
        games
            .sort_by_key(|(id, _)| std::cmp::Reverse(played.get(&id.to_string().to_lowercase()).map_or(0, |p| p.last)));
        games.truncate(ASKED);
        // And what the person installed from a code host, newest installed first: its
        // makers' release notes are their news. Not Crumpet Market itself, whose own news is
        // its update.
        let mut projects: Vec<&crate::state::InstalledApp> = state
            .library
            .iter()
            .filter(|app| {
                AppId::parse(&app.id).is_some_and(|id| id.source.is_forge() && !crumpet_fetch::model::is_itself(&id))
            })
            .collect();
        projects.sort_by_key(|app| std::cmp::Reverse(app.installed_at));
        games.extend(
            projects.into_iter().take(ASKED).filter_map(|app| Some((AppId::parse(&app.id)?, app.name.clone()))),
        );
        if games.len() <= self.home_news_for.load(Ordering::SeqCst) {
            return;
        }
        self.home_news_for.store(games.len(), Ordering::SeqCst);
        self.job(
            move |app| {
                let catalog = app.catalog();
                let mut found: Vec<(crumpet_fetch::model::AppSummary, crumpet_fetch::model::News)> =
                    std::thread::scope(|scope| {
                        let asked: Vec<_> = games
                            .into_iter()
                            .map(|(id, name)| {
                                let catalog = &catalog;
                                scope.spawn(move || {
                                    let newest = if id.source.is_forge() {
                                        // A release: titled by its version, its notes made plain
                                        // and brief, as a banner says what a version brings.
                                        let (version, mut news) = catalog.release_news(&id)?;
                                        // ("v3.4.0" is a tag's name; the version is 3.4.0.)
                                        let version = version
                                            .strip_prefix(['v', 'V'])
                                            .filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                                            .unwrap_or(&version);
                                        news.title = crate::l(format!("Version {version}")).to_string();
                                        news.text = crate::text::brief_notes(&news.text);
                                        if news.text.is_empty() {
                                            return None;
                                        }
                                        news
                                    } else {
                                        catalog.news(&id).into_iter().next()?
                                    };
                                    let summary = catalog
                                        .source_summary(&id)
                                        .unwrap_or_else(|_| crumpet_fetch::model::AppSummary::new(id, name));
                                    Some((summary, newest))
                                })
                            })
                            .collect();
                        asked.into_iter().filter_map(|answer| answer.join().ok().flatten()).collect()
                    });
                // (Under test, whatever the made-up posts' dates: the tests run on any day.)
                let now = crate::state::now_unix();
                found.retain(|(_, news)| {
                    app.inline
                        || crumpet_fetch::model::days_since(&news.date, now).is_some_and(|days| days <= LATELY_DAYS)
                });
                found.sort_by(|a, b| b.1.date.cmp(&a.1.date));
                found.truncate(SHOWN);
                // Each post's picture, fetched and decoded here as the app page's are.
                let http = catalog.http();
                let dir = app.dirs.cache.join("screenshots");
                found
                    .into_iter()
                    .map(|(summary, news)| {
                        let picture = (!news.picture.is_empty())
                            .then(|| {
                                crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, &news.picture).ok().flatten()
                            })
                            .flatten()
                            .and_then(|path| crate::pictures::decode_screenshot(&path));
                        (summary, news, picture)
                    })
                    .collect::<Vec<_>>()
            },
            |app, ui, found| {
                if !found.is_empty() {
                    *app.home_news.lock().unwrap() = found;
                    app.refresh(ui);
                }
            },
        );
    }

    /// "News from apps you have" on Home: the posts for the panel, and the apps they are
    /// from, each card titled with its post (what a TV's remote goes along).
    pub(crate) fn home_news_row(&self, ui: &AppWindow) -> Option<Section> {
        let found = self.home_news.lock().unwrap().clone();
        let now = crate::state::now_unix();
        let posts: Vec<crate::HomeNews> = found
            .iter()
            .map(|(app, news, picture)| {
                let ago = crate::l(crumpet_fetch::model::age_label(&news.date, now));
                crate::HomeNews {
                    app: self.card(app),
                    title: news.title.clone().into(),
                    meta: [ago.to_string(), news.by.clone()]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join("  ·  ")
                        .into(),
                    // The start of it: a card says what the post is about, and the
                    // whole of it is under the app's News tab, where the card leads.
                    text: opening_lines(&news.text).into(),
                    ago,
                    pictured: picture.is_some(),
                    video: picture.is_some() && !news.video_url.is_empty(),
                    picture: picture.clone().map(slint::Image::from_rgba8).unwrap_or_default(),
                }
            })
            .filter(|post| !post.app.adult)
            .collect();
        let store = ui.global::<Store>();
        if let Some(made) = crate::models::put(store.get_home_news(), posts.clone()) {
            store.set_home_news(made);
        }
        let cards: Vec<AppCard> = posts
            .into_iter()
            // (Of a post named "Version 3.4", the tile says that once.)
            .map(|post| AppCard { summary: post.title.clone(), ..crate::cards::under(post.app, &post.title) })
            .collect();
        (!cards.is_empty()).then(|| Section {
            title: crate::l("News from apps you have"),
            note: crate::l("Written by their makers"),
            apps: ModelRc::new(VecModel::from(cards)),
            look: 6,
            ..Default::default()
        })
    }

    /// Look for Home's "What people say": of the first few of the day's picks (or of
    /// Home's rows), the first with a review worth putting forward. The services give their reviews
    /// most helpful first [as they say; not checked for each], and the first is taken
    /// that is of four or five stars and came whole, short enough to show whole: a
    /// review is never cut here, where cutting could change what it says. (On a TV with
    /// its text drawn larger a longer one is its title alone, so one without a title has
    /// to be shorter: see `room_for_a_review`.) Its app's average stands beside it. Not where ratings are hidden.
    pub(crate) fn load_home_review(self: &Arc<Self>, ui: &AppWindow) {
        const FROM_PICKS: usize = 3;
        const AT_ONCE: usize = 6;
        // Each is a request to a ratings service: past this many, there is no review.
        const AT_MOST: usize = 10;
        const LONGEST: usize = 420;
        // (Asked from the event loop only, so the flag is not raced for.)
        if self.state().settings.hide_ratings
            || self.home_review.lock().unwrap().is_some()
            || self.home_review_busy.load(Ordering::SeqCst)
        {
            return;
        }
        // Only from Home itself: a category being browsed has rows of its own.
        if self.browsing.lock().unwrap().is_some() {
            return;
        }
        // The day's first picks; then, where those have none (a website, a project on
        // GitHub: no reviews to be had), the first app of each of Home's rows.
        let store = ui.global::<Store>();
        let on_tv = self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Tv;
        let rows: Vec<AppCard> = if on_tv { store.get_tv_rows() } else { store.get_sections() }
            .iter()
            .filter(|row| row.look == 0)
            .filter_map(|row| row.apps.row_data(0))
            .collect();
        let mut picks: Vec<AppId> = Vec::new();
        for card in store.get_picks().iter().take(FROM_PICKS).chain(rows) {
            if let Some(id) = AppId::parse(&card.id).filter(|id| !card.adult && !picks.contains(id)) {
                picks.push(id);
            }
        }
        // Those not asked about yet: Home's rows grow as the sources' lists arrive.
        let picks: Vec<AppId> = {
            let mut tried = self.home_review_tried.lock().unwrap();
            let room = AT_ONCE.min(AT_MOST.saturating_sub(tried.len()));
            let fresh: Vec<AppId> =
                picks.into_iter().filter(|id| !tried.contains(&id.to_string())).take(room).collect();
            tried.extend(fresh.iter().map(|id| id.to_string()));
            fresh
        };
        if picks.is_empty() {
            return;
        }
        self.home_review_busy.store(true, Ordering::SeqCst);
        let asked = self.catalog();
        self.job(
            move |app| {
                let catalog = app.catalog();
                catalog.load_ratings(&app.dirs.cache);
                picks.into_iter().find_map(|id| {
                    let review = catalog.reviews_in(&id, crate::i18n::language()).into_iter().find(|review| {
                        review.stars >= 4
                            && !review.cut
                            && !review.text.trim().is_empty()
                            && review.text.chars().count() <= LONGEST
                            && (!review.title.trim().is_empty() || room_for_a_review(&review.text))
                    })?;
                    let summary = catalog.source_summary(&id).ok()?;
                    Some((summary, review))
                })
            },
            // (After this, the pictures are asked for, which asks about apps Home has
            // shown since, where these had nothing.)
            move |app, ui, found| {
                app.home_review_busy.store(false, Ordering::SeqCst);
                // (What may be shown changed meanwhile, with Family mode: asked again.)
                if !Arc::ptr_eq(&asked, &app.catalog()) {
                    app.home_review_tried.lock().unwrap().clear();
                    return;
                }
                if found.is_some() {
                    *app.home_review.lock().unwrap() = found;
                    app.refresh(ui);
                }
            },
        );
    }

    /// "What people say" on Home, once a review was found: the review for the panel,
    /// and its app's card with the review's words.
    pub(crate) fn home_review_row(&self, ui: &AppWindow) -> Option<Section> {
        if self.state().settings.hide_ratings {
            return None;
        }
        let (app, review) = self.home_review.lock().unwrap().clone()?;
        let card = self.card(&app);
        if card.adult {
            return None;
        }
        let by = [review.author.clone(), review.date.clone()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");
        ui.global::<Store>().set_home_review(crate::HomeReview {
            app: card.clone(),
            stars: review.stars as i32,
            title: review.title.clone().into(),
            text: review.text.clone().into(),
            by: by.into(),
        });
        let words = if review.title.is_empty() { review.text.clone() } else { review.title.clone() };
        let quoted = AppCard { summary: format!("“{words}”").into(), ..card };
        Some(Section {
            title: crate::l("What people say"),
            note: crate::l("One review, as its writer put it"),
            apps: ModelRc::new(VecModel::from(vec![quoted])),
            look: 7,
            ..Default::default()
        })
    }

    /// Each of `kinds` as a tile: its name and colour, what it is in a line, and
    /// what it is doing for the person ("212 owned", "5 of yours", "Not signed in").
    /// `mine` is what the person has, from anywhere. A desk's and a phone's panel
    /// "Where your apps come from" and a TV's row "Browse one source" say the same
    /// of a source, from here.
    pub(crate) fn source_tiles(&self, ui: &AppWindow, kinds: &[SourceKind], mine: &[AppId]) -> Vec<crate::SourceTile> {
        let store = ui.global::<Store>();
        let steam = self.steam.read().unwrap().as_ref().map(|account| account.owned.len());
        let gog = self.gog.read().unwrap().as_ref().map(|account| account.owned.len());
        let epic = self.epic.read().unwrap().as_ref().map(|account| account.owned.len());
        kinds
            .iter()
            .map(|&kind| {
                let yours = mine.iter().filter(|id| id.source == kind).count();
                let status = match (kind, steam, gog) {
                    (SourceKind::Steam, Some(owned), _) => crate::i18n::trn("{n} owned", "{n} owned", owned),
                    (SourceKind::Steam, None, _) if store.get_steam_available() => {
                        crate::l("Not signed in").to_string()
                    }
                    (SourceKind::Gog, _, Some(owned)) => crate::i18n::trn("{n} owned", "{n} owned", owned),
                    (SourceKind::Gog, _, None) if store.get_gog_available() => crate::l("Not signed in").to_string(),
                    (SourceKind::Epic, ..) if epic.is_some() => {
                        crate::i18n::trn("{n} owned", "{n} owned", epic.unwrap_or_default())
                    }
                    (SourceKind::Epic, ..) if store.get_epic_available() => crate::l("Not signed in").to_string(),
                    _ if yours > 0 => crate::i18n::trn("{n} of yours", "{n} of yours", yours),
                    _ => crate::l("On").to_string(),
                };
                crate::SourceTile {
                    id: kind.prefix().into(),
                    name: crate::l(kind.label()),
                    hue: crate::cards::source_hue(kind),
                    status: status.into(),
                    about: crate::l(kind.about()),
                    ..Default::default()
                }
            })
            .collect()
    }

    /// What the person has, from anywhere: the store's own library and what the
    /// system's tools installed.
    pub(crate) fn everything_mine(&self) -> Vec<AppId> {
        let elsewhere = self.elsewhere.read().unwrap().apps.clone();
        self.state()
            .library
            .iter()
            .map(|app| app.id.clone())
            .chain(elsewhere.into_iter().map(|(id, _)| id))
            .filter_map(|id| AppId::parse(&id))
            .filter(|id| !crumpet_fetch::model::is_itself(id))
            .collect()
    }

    /// "Where your apps come from" on Home: each source in use, in its colour, with
    /// what it does for the person. Teaches the colours the cards use, and leads to
    /// where sources are kept. [The design counts the apps each source has for this
    /// device; nothing here knows that without fetching each one's whole list, so
    /// each says what it is to the person instead.]
    pub(crate) fn home_sources_row(&self, ui: &AppWindow) -> Option<Section> {
        let store = ui.global::<Store>();
        let mine = self.everything_mine();
        let kinds: Vec<SourceKind> = self
            .catalog()
            .active_sources()
            .into_iter()
            // A torrent is no source of apps one keeps.
            .filter(|kind| *kind != SourceKind::Torrent)
            .collect();
        let tiles = self.source_tiles(ui, &kinds, &mine);
        if let Some(made) = crate::models::put_by(store.get_home_sources(), tiles.clone(), same_tile) {
            store.set_home_sources(made);
        }
        (!tiles.is_empty()).then(|| Section {
            title: crate::l("Where your apps come from"),
            note: format!("{}  ·  {}", store.get_device_name(), crate::l("Everything shown works here")).into(),
            look: 8,
            ..Default::default()
        })
    }

    /// Measure Home's "Room on this device": the room left on the disk Crumpet Market keeps
    /// its files on, and what each of the person's apps takes of its own (see
    /// `crate::room`). Again only when more of what is installed is known;
    /// reading folders takes a moment, so off the event loop.
    pub(crate) fn load_room(self: &Arc<Self>) {
        let state = self.state();
        let elsewhere = self.elsewhere.read().unwrap().apps.clone();
        let known = state.library.len() + elsewhere.len();
        if known <= self.room_measured_for.load(Ordering::SeqCst) {
            return;
        }
        self.room_measured_for.store(known, Ordering::SeqCst);
        let os = self.platform.read().unwrap().os;
        let libraries =
            self.steam_libraries.clone().unwrap_or_else(|| crumpet_fetch::source::steam::default_libraries(os));
        let mine: Vec<(String, String, String, Option<String>)> = state
            .library
            .iter()
            .filter(|app| {
                !crumpet_fetch::model::is_itself(&AppId::parse(&app.id).unwrap_or(AppId::new(SourceKind::Own, "")))
            })
            .map(|app| {
                (app.id.clone(), app.name.clone(), app.flatpak.clone(), app.path.clone().filter(|_| app.store_managed))
            })
            .chain(elsewhere.into_iter().map(|(id, name)| (id, name, String::new(), None)))
            .collect();
        self.job(
            move |app| {
                let roots = &app.dirs.flatpak_roots;
                let disk = crate::room::disk_space(&app.dirs.cache)
                    .or_else(|| app.dirs.cache.parent().and_then(crate::room::disk_space));
                let games = crate::room::steam_game_sizes(&libraries);
                let mut sizes: Vec<(String, String, u64, bool)> = Vec::new();
                for (id, name, flatpak, path) in mine {
                    if sizes.iter().any(|(seen, ..)| seen.eq_ignore_ascii_case(&id)) {
                        continue;
                    }
                    let parsed = AppId::parse(&id);
                    let found = match parsed.as_ref().map(|id| id.source) {
                        Some(SourceKind::Steam) => games
                            .iter()
                            .find(|(number, ..)| parsed.as_ref().is_some_and(|id| id.key == *number))
                            .map(|(_, bytes, library)| (*bytes, library.clone())),
                        Some(SourceKind::Flathub | SourceKind::FlatpakStore) => {
                            let key = if flatpak.is_empty() {
                                flatpak_of(&id).unwrap_or_default().to_string()
                            } else {
                                flatpak.clone()
                            };
                            crate::room::flatpak_app_size(roots, &key)
                        }
                        _ if !flatpak.is_empty() => crate::room::flatpak_app_size(roots, &flatpak),
                        // (An Android app is in the folder of what it runs in: what is
                        // here of one is a line that starts it, not its size.)
                        _ => path
                            .as_deref()
                            .map(Path::new)
                            .filter(|path| crumpet_fetch_install::teacake::folder_of(&app.dirs, path).is_none())
                            .and_then(|path| match ai_models::is_model(path) {
                                // (What the library has of one is a line beside it.)
                                true => ai_models::find(&app.dirs, path).map(|path| (ai_models::size_of(&path), path)),
                                false => Some((crate::room::size_on_disk(path), path.to_path_buf())),
                            }),
                    };
                    if let Some((bytes, place)) = found.filter(|(bytes, _)| *bytes > 0) {
                        sizes.push((id, name, bytes, crate::room::on_disk(disk, &place)));
                    }
                }
                sizes.sort_by_key(|(_, _, bytes, _)| std::cmp::Reverse(*bytes));
                (disk, sizes)
            },
            |app, ui, measured| {
                *app.room.lock().unwrap() = Some(measured);
                app.refresh(ui);
            },
        );
    }

    /// "Room on this device" on Home: how much is free and what the person's apps
    /// take, then the largest of them, each a way to its page (where it is removed).
    /// And what share of all the room each of those is, for a TV's bar of it.
    pub(crate) fn room_row(&self, ui: &AppWindow) -> Option<Section> {
        const SHOWN: usize = 5;
        let (disk, sizes) = self.room.lock().unwrap().clone()?;
        if sizes.is_empty() {
            return None;
        }
        let total: u64 = sizes.iter().map(|(_, _, bytes, _)| bytes).sum();
        let take = crate::l(format!("Your apps take {}", crumpet_fetch::model::human_size(total)));
        let note = match disk {
            Some((free, _)) => {
                format!("{}  ·  {take}", crate::l(format!("{} free", crumpet_fetch::model::human_size(free))))
            }
            None => take.to_string(),
        };
        let (cards, taken): (Vec<AppCard>, Vec<(u64, bool)>) = sizes
            .into_iter()
            .take(SHOWN)
            .filter_map(|(id, name, bytes, here)| {
                let mut app = crumpet_fetch::model::AppSummary::new(AppId::parse(&id)?, name);
                app.installed_size = Some(bytes);
                Some((self.card(&app), (bytes, here)))
            })
            .filter(|(card, _)| !card.adult)
            .unzip();
        let (shares, left) = crate::room::shares(disk, total, &taken);
        let store = ui.global::<Store>();
        store.set_home_room_free(left);
        if let Some(made) = crate::models::put(store.get_home_room_shares(), shares) {
            store.set_home_room_shares(made);
        }
        (!cards.is_empty()).then(|| Section {
            title: crate::l("Room on this device"),
            note: note.into(),
            apps: ModelRc::new(VecModel::from(cards)),
            look: 9,
            ..Default::default()
        })
    }

    /// Ask the stores for Home's "Top this week". Once a run: each store's ranking is
    /// a request or two, and the chart changes slowly.
    pub(crate) fn load_top_this_week(self: &Arc<Self>) {
        const ASKED: usize = 12;
        if self.top_asked.swap(true, Ordering::SeqCst) {
            return;
        }
        self.job(
            |app| {
                let catalog = app.catalog();
                if !app.state().settings.hide_ratings {
                    catalog.load_ratings(&app.dirs.cache);
                }
                catalog.top_this_week(ASKED)
            },
            |app, ui, top| {
                if !top.is_empty() {
                    *app.top_this_week.lock().unwrap() = top;
                    app.refresh(ui);
                }
            },
        );
    }

    /// "Top this week" on Home: the first few of the stores' rankings taken in turn,
    /// numbered. On a TV, only what belongs on a TV.
    pub(crate) fn top_row(&self, here: &Narrowed) -> Option<Section> {
        const SHOWN: usize = 6;
        let top = self.top_this_week.lock().unwrap().clone();
        let on_tv = self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Tv;
        let mut orders: Vec<String> = Vec::new();
        let cards: Vec<AppCard> = top
            .into_iter()
            .filter(|(app, _)| !crumpet_fetch::model::is_itself(&app.id) && (!on_tv || app.suits_tv()))
            .filter(|(app, _)| here.holds(app, true))
            .map(|(app, order)| {
                if !orders.contains(&order) {
                    orders.push(order);
                }
                self.card(&app)
            })
            .filter(|card| !card.adult)
            .take(SHOWN)
            .collect();
        if cards.len() < 3 {
            return None;
        }
        let from = orders.iter().map(|order| crate::i18n::tr(order)).collect::<Vec<_>>().join(", ");
        Some(Section {
            title: crate::l("Top this week"),
            note: crate::l(format!("{from}, taken in turn")),
            apps: ModelRc::new(VecModel::from(cards)),
            look: 10,
            ..Default::default()
        })
    }

    /// "Like Krita, side by side" on Home: the app the person has first, then the
    /// others, each with what people choose by. Three at least, or nothing.
    pub(crate) fn side_by_side_row(&self, here: &Narrowed) -> Option<Section> {
        let (seed, found) = self.side_by_side.lock().unwrap().clone().filter(|(seed, _)| here.holds(seed, true))?;
        let cards: Vec<AppCard> = std::iter::once(&seed)
            .chain(found.apps.iter())
            .map(|app| self.card(app))
            .filter(|card| !card.adult)
            .collect();
        (cards.len() >= 3).then(|| Section {
            title: crate::l(format!("Like {}, side by side", seed.name)),
            note: crate::l("Apps that do the same job as one you have"),
            apps: ModelRc::new(VecModel::from(cards)),
            look: 5,
            ..Default::default()
        })
    }

    /// Bring the games new to one of the person's store wishlists into their
    /// favourites (see `crumpet_fetch_accounts::wishlist`), named by the store, and say so. Not
    /// where the person switched it off; nor in family mode, where what is shown is
    /// not left to a list kept elsewhere.
    pub fn bring_in_wishlist(self: &Arc<Self>, kind: SourceKind, wished: Vec<String>) {
        let state = self.state();
        if state.settings.leave_wishlists || state.settings.family_mode {
            return;
        }
        // Whose wishlist it is: what was seen on it is kept apart from anyone else's.
        // And signed out, or in as someone else, by the time it is named: not theirs.
        let (whose, generation) = match kind {
            SourceKind::Steam => (
                self.steam.read().unwrap().as_ref().map(|account| account.steamid.clone()),
                self.steam_generation.load(Ordering::SeqCst),
            ),
            SourceKind::Gog => {
                (self.gog.read().unwrap().as_ref().map(|account| account.user.clone()), self.gog_play.keys.sign_in())
            }
            _ => return,
        };
        let Some(whose) = whose else { return };
        let list = format!("{}:{whose}", kind.prefix());
        let generation = (kind, generation);
        let favourites = state.favourites.clone();
        let installed: Vec<String> = state.library.iter().map(|app| app.id.to_lowercase()).collect();
        let seen = self.dirs.config.join("wishlists-seen.json");
        self.job(
            {
                let (list, seen) = (list.clone(), seen.clone());
                move |app| {
                    // Not the person's own game: installed, or owned in its store.
                    let theirs = |id: &str| {
                        installed.contains(&id.to_lowercase()) || AppId::parse(id).is_some_and(|id| app.owns(&id))
                    };
                    // GOG's are named by its public listing, as the games the person
                    // owns there are, whether or not GOG is searched; Steam's by its
                    // source.
                    let names = |keys: &[String]| match kind {
                        SourceKind::Gog => {
                            let ids: Vec<u64> = keys.iter().filter_map(|key| key.parse().ok()).collect();
                            crumpet_fetch::gog_titles::names(app.catalog().http().as_ref(), &ids)
                                .into_iter()
                                .map(|title| (title.id.to_string(), title.title))
                                .collect()
                        }
                        _ => app.catalog().names(kind, keys),
                    };
                    crumpet_fetch_accounts::wishlist::bring(kind, &list, &wished, &favourites, &seen, theirs, names)
                }
            },
            move |app, ui, found: crumpet_fetch_accounts::wishlist::Found| {
                let now = match generation.0 {
                    SourceKind::Steam => app.steam_generation.load(Ordering::SeqCst),
                    _ => app.gog_play.keys.sign_in(),
                };
                if now != generation.1 {
                    return;
                }
                app.show_brought(ui, found.favourites);
                // Noted only once they are among the favourites: a game noted and then
                // not kept (Crumpet Market closed meanwhile) would never be brought.
                crumpet_fetch_accounts::wishlist::note(&list, &found.seen, &seen);
            },
        );
    }

    /// Games from a wishlist, put with the favourites (last, in the wishlist's own
    /// order), priced at once, and the person told.
    pub fn show_brought(self: &Arc<Self>, ui: &AppWindow, brought: Vec<crate::state::Favourite>) {
        let mut added: Vec<String> = Vec::new();
        self.update_state(ui, |state| {
            for favourite in brought {
                if !state.is_favourite(&favourite.id) {
                    added.push(favourite.name.clone());
                    state.favourites.push(favourite);
                }
            }
        });
        let said = match added.as_slice() {
            [] => return,
            [one] => format!("{one} from your wishlist is now in your Favourites."),
            many => crate::i18n::trn(
                "{n} game from your wishlist is now in your Favourites.",
                "{n} games from your wishlist are now in your Favourites.",
                many.len(),
            ),
        };
        self.refresh(ui);
        *self.prices_asked.lock().unwrap() = None;
        self.check_prices();
        if self.in_tray.load(Ordering::SeqCst) {
            (self.notifier)("Crumpet Market", &crate::i18n::tr(&said));
        } else {
            self.toast(ui, &said, false);
        }
    }

    /// Look at the GOG wishlist now, not at the next look.
    pub(crate) fn look_at_wishlists_now(self: &Arc<Self>) {
        *self.gog_wishlist_asked.lock().unwrap() = None;
        self.check_gog_wishlist();
    }

    /// Ask GOG what is on the person's wishlist there, and bring what is new into the
    /// favourites: a minute after start, then every six hours, and when they sign in.
    /// (Steam's comes with what the account owns: see `take_steam_account`.)
    pub(crate) fn check_gog_wishlist(self: &Arc<Self>) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);
        let settings = self.state().settings;
        if self.gog.read().unwrap().is_none() || settings.leave_wishlists || settings.family_mode {
            return;
        }
        {
            let mut asked = self.gog_wishlist_asked.lock().unwrap();
            if asked.is_some_and(|asked| asked.elapsed() < EVERY) {
                return;
            }
            *asked = Some(std::time::Instant::now());
        }
        let generation = self.gog_play.keys.sign_in();
        self.job(
            |app| {
                let access = app.gog_working_key(std::time::Duration::from_secs(45 * 60), false)?;
                crumpet_fetch_accounts::gog_account::wishlist(app.catalog().http().as_ref(), &access)
            },
            move |app, _ui, wished: crumpet_fetch::Result<Vec<u64>>| {
                // Signed out, or in as someone else, meanwhile: not theirs.
                if app.gog_play.keys.sign_in() != generation {
                    return;
                }
                match wished {
                    Ok(ids) => app.bring_in_wishlist(SourceKind::Gog, ids.iter().map(u64::to_string).collect()),
                    // Asked again at the next look. Said where problems are written
                    // down, without what was asked.
                    Err(e) => {
                        let why = match e {
                            Error::Status { code, .. } => format!("it answered {code}"), // (not shown)
                            Error::Network(_) => "the network".to_string(),              // (not shown)
                            Error::Parse(_) => "an answer that could not be read".to_string(), // (not shown)
                            _ => "something else".to_string(),                           // (not shown)
                        };
                        eprintln!("crumpet-market: GOG did not say what is on the wishlist: {why}");
                    }
                }
            },
        );
    }

    pub fn remove_from_library(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if crate::updates::is_own(self.store_app.as_ref(), id) {
            self.toast(ui, "That is Crumpet Market itself, which you are using. To remove it, delete its file.", true);
            return;
        }
        if self.needs_pin_to_install(&format!("remove:{id}")) {
            let why = "Installing and removing apps on this device needs the PIN.";
            self.ask(ui, 2, "Enter the PIN to remove it", why, Guarded::Remove(id.to_string()));
            return;
        }
        // On Android, Android removes it, and asks the person first: the library lets
        // it go only once Android says it is gone. (It said "removed" and the app
        // stayed, with nothing asked.)
        #[cfg(target_os = "android")]
        if let Some(package) = self.android_package(id) {
            return self.uninstall_android(ui, id, package);
        }
        self.forget_removed(ui, id);
    }

    /// Take an app out of the library, and off the device wherever the store can.
    pub(crate) fn forget_removed(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if id.starts_with("server:") {
            return self.remove_server(ui, id);
        }
        // Sunshine is stopped first: what starts it with the computer would stay behind.
        if AppId::parse(id).is_some_and(|id| crumpet_fetch::servers::is_sunshine(&id)) {
            let id = id.to_string();
            return self.leave_sunshine(ui, move |app, ui| app.take_off(ui, &id));
        }
        self.take_off(ui, id)
    }

    fn take_off(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        // An Android app on Linux is Teacake's to take off, and stays until it has. (Also the
        // one that a version for Linux took the place of, however that one is removed.)
        let teacakes = self.state().installed(id).cloned().filter(|entry| self.is_teacakes(entry));
        if let Some(entry) = teacakes {
            return self.uninstall_by_teacake(ui, entry);
        }
        // Nor is a store's game taken off, with what was saved in it, while it is installed or
        // updated: here, or by another Crumpet app.
        if let Some(game) = self.state().installed(id).filter(|game| self.is_game_on_its_way(ui, game)) {
            return self.toast(ui, &wait_to_remove(&game.name), true);
        }
        // Installed from a package file: its package manager takes it off first.
        let from_file = self.state().installed(id).map(|entry| (entry.package.clone(), entry.name.clone()));
        if let Some((package, name)) = from_file.filter(|(package, _)| !package.is_empty()) {
            if let Some(package) = AppId::parse(&package) {
                return self.uninstall_by_system(ui, &package, &name, Some(id.to_string()), true);
            }
        }
        // A Flatpak is removed by Flatpak, and stays in the library until it has been.
        let flatpak = self.state().installed(id).and_then(|entry| {
            let bundled = Some(entry.flatpak.as_str()).filter(|f| install::flatpak_app_id_ok(f));
            let known = flatpak_of(id);
            known.or(bundled).map(|key| (key.to_string(), entry.name.clone(), known.is_none()))
        });
        if let Some((key, name, from_file)) = flatpak {
            return self.uninstall_flatpak(ui, id, &key, &name, from_file);
        }
        if let Some(app_id) = AppId::parse(id).filter(crumpet_fetch_install::community::is_one) {
            if let Some(entry) = self.state().installed(id).cloned() {
                return self.uninstall_add_on(ui, app_id, entry);
            }
        }
        // What the system's own tools look after stays until they have taken it off: gone
        // from the library first, a winget that refused left the app on the device with
        // nothing here to say so.
        if let (Some(app_id), Some(entry)) = (AppId::parse(id), self.state().installed(id).cloned()) {
            let platform = self.platform.read().unwrap().clone();
            // (Without the tool, as after a move to another computer, nothing could take
            // it off, and it would never leave. A Windows app that Crumpet Market set up on
            // Linux is in its own folder, which goes with the entry.)
            let there = match app_id.source {
                SourceKind::Snap => platform.linux.as_ref().is_some_and(|linux| linux.snap),
                SourceKind::OpenStore => platform.linux.as_ref().is_some_and(|linux| linux.ubuntu_touch),
                SourceKind::Winget | SourceKind::Scoop => {
                    platform.os == crumpet_fetch::platform::Os::Windows && !entry.store_managed
                }
                // (Asked to take off what it does not have, it is done at once.)
                SourceKind::Homebrew => !entry.store_managed,
                _ => self.catalog().installed_packages().contains(&app_id.key),
            };
            if there && install::removal(&app_id, &platform).is_some() {
                return self.uninstall_by_system(ui, &app_id, &entry.name, Some(id.to_string()), false);
            }
        }
        // An AI model stays in the library while it is here: Windows keeps a file that a
        // program has open, and nothing else would say what fills the disk.
        let model = self.state().installed(id).cloned().filter(|entry| ai_models::still_here(&self.dirs, entry));
        if let Some(entry) = model {
            let state = self.state();
            let gone = install::remove_app(&self.dirs, &state, &entry);
            // (Another entry that is started by the same one keeps it, and this one goes.)
            let anothers = state.library.iter().any(|other| other.id != entry.id && other.path == entry.path);
            if !anothers && ai_models::still_here(&self.dirs, &entry) {
                let said = crumpet_fetch_install::said::model_stays(&entry.name);
                return self.toast(ui, &format!("{} {}", l(said.summary), l(said.detail)), true);
            }
            return self.forget_entry(ui, id, gone);
        }
        self.forget_entry(ui, id, false)
    }

    /// Is an install or an update of this app under way, or being looked up?
    fn is_on_its_way(&self, ui: &AppWindow, id: &str) -> bool {
        self.installing_is(id) || ui.global::<Store>().get_updating_id().as_str().eq_ignore_ascii_case(id)
    }

    /// The same of a game of a store's that Crumpet Fetch keeps in a folder of its own. (A GOG
    /// game's has a turn, which whichever app is at it has: `install::remove_app` leaves it then.)
    fn is_game_on_its_way(&self, ui: &AppWindow, game: &InstalledApp) -> bool {
        if install::saves_go_too(&self.dirs, game).is_none() {
            return false;
        }
        let gog = AppId::parse(&game.id).filter(|id| id.source == SourceKind::Gog);
        let folder = gog.map(|id| self.dirs.applications.join("GOG").join(id.key)).filter(|folder| folder.is_dir());
        self.is_on_its_way(ui, &game.id)
            || folder.is_some_and(|folder| crumpet_fetch::turn::Turn::now(&folder).is_none())
    }

    /// Is this an Android app that was set up on this Linux through Teacake, or one that was
    /// until a version for Linux took its place (which Teacake then removes with it)?
    pub(crate) fn is_teacakes(&self, entry: &InstalledApp) -> bool {
        self.is_android_app(entry) || self.took_androids_place(entry)
    }

    /// Is this itself an Android app that was set up on this Linux through Teacake?
    fn is_android_app(&self, entry: &InstalledApp) -> bool {
        entry.store_managed && entry.path.as_ref().is_some_and(|path| self.is_in_teacakes_care(path))
    }

    /// Was this an Android app here until a version for Linux took its place? (That one is
    /// still here, and goes when this does.)
    fn took_androids_place(&self, entry: &InstalledApp) -> bool {
        entry.left_behind.iter().any(|path| self.is_in_teacakes_care(path))
    }

    fn is_in_teacakes_care(&self, path: &str) -> bool {
        crumpet_fetch_install::teacake::folder_of(&self.dirs, Path::new(path)).is_some()
    }

    /// Is it in a folder of its own that is removed whole: a program that came as an archive, a
    /// Windows program with all of its Windows, a game from GOG, Epic or Amazon? Or is such a
    /// folder of an earlier version here still? It is kept for what was saved in it, and goes
    /// when the app does (`install::remove_app`).
    fn has_its_own_folder(&self, entry: &InstalledApp) -> bool {
        // (Both kinds of folder are named after the app in the same way.)
        let windows = winrun::launcher_of(&winrun::folder_for_app(&self.dirs, &entry.id, None));
        let unpacked = windows.strip_prefix(winrun::root(&self.dirs)).ok();
        let folder = "Unpacked"; // (not shown)
        let unpacked = unpacked.map(|rest| self.dirs.applications.join(folder).join(rest));
        let left = entry.left_behind.iter().map(PathBuf::from);
        let mut left = left.filter(|left| {
            winrun::folder_of(&self.dirs, left).is_some() || install::unpacked::folder_of(&self.dirs, left).is_some()
        });
        // (Also where a Flatpak came after it. What the system's package manager removes leaves
        // those folders alone.)
        if AppId::parse(&entry.package).is_none()
            && (left.any(|left| left.is_file()) || windows.is_file() || unpacked.is_some_and(|run| run.is_file()))
        {
            return true;
        }
        let placed = entry.path.as_ref().filter(|_| entry.store_managed && !self.is_the_systems(entry));
        let inside = placed.and_then(|path| Path::new(path).strip_prefix(&self.dirs.applications).ok());
        inside.is_some_and(|rest| rest.components().count() > 1)
    }

    /// `removal_of`, on its way to the screen. Of a store's game Crumpet Fetch says it: also
    /// where else something that was saved in it is, which goes with it.
    fn removal_with_saves(&self, entry: &InstalledApp) -> SharedString {
        match install::saves_go_too(&self.dirs, entry) {
            Some(said) => crate::i18n::tr_sentences(&said).into(),
            None => l(self.removal_of(entry)),
        }
    }

    /// What removing this app does (see `pages::removal`), less what goes with it of an Android
    /// app it took the place of (`removal_said` has both).
    pub(crate) fn removal_of(&self, entry: &InstalledApp) -> &'static str {
        if self.is_android_app(entry) {
            // (Its app takes its folder with it.)
            "This uninstalls it from this device, with everything you saved in it."
        } else if self.has_its_own_folder(entry) {
            "This deletes the app's folder, with anything it saved in there."
        } else {
            crate::pages::removal(&entry.id, Some(entry))
        }
    }

    /// Did a package file or a Flatpak become this app, which the system or Flatpak removes?
    fn is_the_systems(&self, entry: &InstalledApp) -> bool {
        AppId::parse(&entry.package).is_some() || install::flatpak_app_id_ok(&entry.flatpak)
    }

    /// The library's side of it: the entry, what is known of its updates, its files
    /// where the store placed them. `gone` is that it has been taken off already, by
    /// Flatpak or out of its game.
    pub(crate) fn forget_entry(self: &Arc<Self>, ui: &AppWindow, id: &str, gone: bool) {
        let mut removed = None;
        // What was put into it (extra content for a game) leaves the library with it.
        let mut with_it: Vec<String> = Vec::new();
        self.update_state(ui, |state| {
            let inside = |app: &&InstalledApp| !app.inside.is_empty() && app.inside.eq_ignore_ascii_case(id);
            with_it = state.library.iter().filter(inside).map(|app| app.id.clone()).collect();
            removed = state.remove(id);
        });
        // Not the store's own: something else put it on the device.
        let Some(entry) = removed else { return self.uninstall_outside(ui, id) };
        // A Steam game the library kept: Steam itself still has it, and is asked to
        // take it off, as for one the store found there. (Only out of the library,
        // the page went on saying it was installed, and nothing reached Steam.)
        let steam_has_it = AppId::parse(id).is_some_and(|app_id| {
            let os = self.platform.read().unwrap().os;
            let libraries =
                self.steam_libraries.clone().unwrap_or_else(|| crumpet_fetch::source::steam::default_libraries(os));
            app_id.source == SourceKind::Steam && crumpet_fetch::source::steam::is_installed(&libraries, &app_id.key)
        });
        if steam_has_it {
            return self.uninstall_outside(ui, id);
        }
        // What is known of updates for it goes, and for anything that left with it.
        self.updates.lock().unwrap().remove(id);
        for id in &with_it {
            self.updates.lock().unwrap().remove(id);
        }
        let mut message = format!("{} removed from your library", entry.name);
        // Extra content that was put into a game: its files are among the game's
        // own now, and which were the game's before is not known. Said, not hidden.
        if !entry.inside.is_empty() {
            message = format!(
                "{} removed from your library. Its files stay in the game until the game is removed.",
                entry.name
            );
        }
        // Only files the store itself placed, and only inside its own Applications folder.
        // (An Android app was asked of Teacake before it came to this: not a second time.)
        if !self.is_teacakes(&entry) && install::remove_app(&self.dirs, &self.state(), &entry) {
            message = format!("{} uninstalled", entry.name);
        }
        // A Windows program its own installer put on: Windows Installer takes an .msi's
        // off by its product code; anything else is said to be still there, not
        // "removed" over a program that stays installed.
        let installer = entry.file.to_lowercase();
        let windows = self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Windows;
        if windows && !entry.store_managed && (installer.ends_with(".msi") || installer.ends_with(".exe")) {
            let by_msi = installer.ends_with(".msi").then(|| install::msi::uninstall_command(&entry.name)).flatten();
            message = match by_msi.map(|args| (self.runner)(std::path::Path::new("msiexec"), &args)) {
                Some(Ok(())) => format!("Uninstalling {}…", entry.name),
                _ => format!(
                    "{} removed from your library. It is still installed: uninstall it in Windows' Settings, under Apps.",
                    entry.name
                ),
            };
        }
        // Whatever the store put in the app menu for it goes too (an AppImage, a web app).
        install::remove_menu_entry(&self.dirs, id);
        if id.starts_with("web:") {
            message = format!("{} removed from your apps", entry.name);
        }
        if gone {
            message = format!("{} uninstalled", entry.name);
        }
        let store = ui.global::<Store>();
        if store.get_app().id == id {
            // (The system's own copy, where it has one, is what is left.)
            let left = if self.is_part_of_system(id) { "installed" } else { "" }; // (not shown)
            store.set_installed_version(left.into());
            // Gone from the library: its page has nothing left to manage, and how its
            // last install went is no longer what the page is about.
            store.set_in_library(false);
            store.set_install_log(SharedString::new());
            store.set_install_message(SharedString::new());
            // What is said of its files and its updates is about the system's copy now.
            if !left.is_empty() {
                self.show_release(ui);
                self.show_safety(ui);
            }
        }
        // (And the log of the install that is now undone: kept, it kept the page's
        // Manage tab there with nothing in it but that.)
        if let Some(app_id) = AppId::parse(id) {
            let _ = std::fs::remove_file(self.install_log_path(&app_id));
        }
        self.refresh(ui);
        self.forget_android_app(id);
        self.read_page_again(ui, id);
        self.toast(ui, &message, false);
    }

    /// An app was removed. What its page offers goes by what is here, where Android apps run: the
    /// version for Linux may be had again now, or the Android app, or that one no longer. And the
    /// page of what is from no source any more is made of its entry, which is gone.
    fn read_page_again(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        let open = store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(id);
        let of_its_entry = AppId::parse(id).is_some_and(|id| id.source.lists_nothing());
        if open && (of_its_entry || self.platform.read().unwrap().runs_android()) {
            self.open_again(ui, id);
        }
    }
}

#[cfg(target_os = "android")]
impl App {
    /// The Android package behind an app: the one the store installed it as, or, for
    /// an F-Droid or Google Play app, its own name there, where Android has it.
    pub(crate) fn android_package(&self, id: &str) -> Option<String> {
        let kept =
            self.state().installed(id).and_then(|entry| entry.package.strip_prefix("android:").map(String::from));
        if kept.is_some() {
            return kept;
        }
        let app = AppId::parse(id)?;
        let named = matches!(app.source, SourceKind::FDroid | SourceKind::GooglePlay | SourceKind::Obtainium);
        (named && crate::android::has_package(&app.key) == Some(true)).then_some(app.key)
    }

    /// Ask Android to remove it. Android asks the person; once it is gone (and
    /// Android's package manager agrees) it leaves the library as anything else does.
    fn uninstall_android(self: &Arc<Self>, ui: &AppWindow, id: &str, package: String) {
        let name = self.state().installed(id).map(|entry| entry.name.clone()).unwrap_or_else(|| package.clone());
        self.toast(ui, "Android asks you to confirm.", false);
        let id = id.to_string();
        self.job(
            move |_| crate::android::uninstall(&package),
            move |app, ui, result| match result {
                Ok(()) if app.state().installed(&id).is_some() => app.forget_removed(ui, &id),
                // Not the store's own (an F-Droid app it found): only the page changes.
                Ok(()) => {
                    let store = ui.global::<Store>();
                    if store.get_app().id == id.as_str() {
                        store.set_installed_version(SharedString::new());
                    }
                    app.refresh(ui);
                    app.toast(ui, &format!("{name} uninstalled"), false);
                }
                // Kept, on Android's own screen: nothing to say.
                Err(crumpet_fetch::Error::Cancelled) => {}
                Err(e) => app.toast(ui, &crate::problems::not_uninstalled(&e, &name), true),
            },
        );
    }
}

impl App {
    /// Where apps the store did not install are looked for: the folders people keep
    /// AppImages in, beside the one for downloads.
    fn folders_to_search(&self) -> Vec<PathBuf> {
        let mut folders = vec![self.dirs.applications.clone(), self.dirs.downloads.clone()];
        // The store's Applications folder is in the person's home; so are the rest.
        if let Some(home) = self.dirs.applications.parent() {
            // Folder names, as people and other tools make them.
            const USUAL: [&str; 6] = ["Downloads", "AppImages", "Apps", "Desktop", "bin", ".local/bin"]; // (not shown)
            for name in USUAL {
                folders.push(home.join(name));
            }
        }
        folders
    }

    /// Look through the person's folders for AppImages the store did not install, and
    /// take on each one that says where its updates come from: it joins the library,
    /// stays where it is, and is written over when it is updated.
    pub fn find_apps(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_finding_apps() {
            return;
        }
        store.set_finding_apps(true);
        let folders = self.folders_to_search();
        self.job(
            move |app| {
                let state = app.state();
                let catalog = app.catalog();
                let mut silent = 0;
                let mut taken: Vec<InstalledApp> = Vec::new();
                for found in crumpet_fetch::found::appimages(&folders) {
                    let Some(id) = found.id.clone() else {
                        silent += 1;
                        continue;
                    };
                    let known = id.to_string();
                    // Already in the library, or the same app found a second time.
                    let have = state.installed(&known).is_some() || taken.iter().any(|a| a.id.eq_ignore_ascii_case(&known));
                    let placed = state.library.iter().any(|a| a.path.as_deref().is_some_and(|p| Path::new(p) == found.path));
                    if have || placed {
                        continue;
                    }
                    // Its name as its source gives it; the file's own where that cannot be had.
                    let mut summary = catalog
                        .source_summary(&id)
                        .unwrap_or_else(|_| crumpet_fetch::model::AppSummary::new(id.clone(), found.name.clone()));
                    if summary.name.is_empty() {
                        summary.name = found.name.clone();
                    }
                    let file = found.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let mut entry =
                        InstalledApp::new(&summary, &found.version, "AppImage", &file, crate::state::now_unix());
                    entry.path = Some(found.path.display().to_string());
                    entry.found_at = found.path.display().to_string();
                    taken.push(entry);
                }
                (taken, silent)
            },
            |app, ui, (taken, silent)| {
                ui.global::<Store>().set_finding_apps(false);
                let added = taken.len();
                if added > 0 {
                    app.update_state(ui, |state| {
                        for entry in taken {
                            state.record_install(entry);
                        }
                    });
                    app.refresh(ui);
                    app.toast(ui, &format!("{} added to your library from this computer.", plural(added, "app")), false);
                    // What it has found may already be out of date.
                    app.check_updates(ui, false);
                } else if silent > 0 {
                    app.toast(
                        ui,
                        "The AppImages on this computer do not say where their updates come from, so Crumpet Market cannot look after them.",
                        false,
                    );
                } else {
                    app.toast(ui, "No apps were found that are not already in your library.", false);
                }
            },
        );
    }
}

/// Are two tiles of a source the same to look at? (Their pictures are lists, which
/// are compared by what is in them.)
pub(crate) fn same_tile(was: &crate::SourceTile, is: &crate::SourceTile) -> bool {
    use slint::Model;
    (&was.id, &was.name, was.hue, &was.status, &was.about, was.on)
        == (&is.id, &is.name, is.hue, &is.status, &is.about, is.on)
        && was.icons.row_count() == is.icons.row_count()
        && was.icons.iter().zip(is.icons.iter()).all(|(was, is)| was == is)
}

/// Does the system start this one, from a file or link that stands for the program?
fn for_the_system(id: &str, path: &Path) -> bool {
    // A link, which the system passes to Steam; and a shortcut in the Start menu, of which
    // Windows knows what it stands for.
    id.starts_with("steam:") || path.extension().is_some_and(|end| end.eq_ignore_ascii_case("lnk"))
}

/// The first few lines of a post, at most about three lines' worth on a card,
/// run together and cut at a word. (A post's whole text, a
/// patch's list of fixes, made Home's cards as tall as the page.)
pub(crate) fn opening_lines(text: &str) -> String {
    const MOST: usize = 240;
    let mut out = String::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
        if out.chars().count() >= MOST {
            break;
        }
    }
    if out.chars().count() <= MOST {
        return out;
    }
    let cut: String = out.chars().take(MOST).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head).trim_end_matches([',', ';', ':', '.']);
    format!("{cut}…")
}

/// Is a review without a title short enough to stand whole in a TV's banner, where the
/// person has text drawn as large as it goes? About four lines of 55 letters, a letter of
/// Chinese, Japanese or Korean as wide as two.
fn room_for_a_review(text: &str) -> bool {
    const LINES: usize = 4;
    const LETTERS: usize = 55;
    let wide = |letter: char| if ('\u{1100}'..'\u{1200}').contains(&letter) || letter >= '\u{2E80}' { 2 } else { 1 };
    let lines = |line: &str| line.chars().map(wide).sum::<usize>().div_ceil(LETTERS).max(1);
    text.trim().lines().map(lines).sum::<usize>() <= LINES
}

/// What is said of the updates of an app that has none here (`InstalledApp::without_updates`):
/// a game that Crumpet installed from Amazon Games is told of. One in the cloud is a link.
pub(crate) fn no_more_updates(entry: &InstalledApp) -> &'static str {
    match AppId::parse(&entry.id).map(|id| id.source) {
        Some(SourceKind::Amazon) => crumpet_fetch::source::theirs::NO_MORE_UPDATES,
        _ => "",
    }
}

/// What there is to say of these, one after the other.
fn joined(said: &[&SharedString]) -> SharedString {
    let said: Vec<&str> = said.iter().map(|said| said.as_str()).filter(|said| !said.is_empty()).collect();
    said.join(" ").into()
}

/// What is said before an app is removed that cannot be had here again: a game that Crumpet
/// installed from Amazon Games. (One in the cloud is put back among the apps at any time.)
pub(crate) fn not_again(id: &str) -> &'static str {
    match AppId::parse(id).map(|id| id.source) {
        Some(SourceKind::Amazon) => "Crumpet can't install it again.",
        _ => "",
    }
}

/// All of these lists, one from each in turn.
fn in_turn<T>(lists: [Vec<T>; 4]) -> Vec<T> {
    let mut lists = lists.map(Vec::into_iter);
    let mut taken = Vec::new();
    loop {
        let before = taken.len();
        taken.extend(lists.iter_mut().filter_map(Iterator::next));
        if taken.len() == before {
            return taken;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twenty games of the person's own leave room for the apps they saved.
    #[test]
    fn many_games_do_not_crowd_out_the_apps_a_person_saved() {
        let of = |id: String| crumpet_fetch::model::AppSummary::new(AppId::parse(&id).unwrap(), id.clone());
        let games = (0..20).map(|n| of(format!("gog:{n}")));
        let apps = (0..15).map(|n| of(format!("flathub:org.a.App{n}")));
        let kept = first_of_each_kind(games.chain(apps).collect());
        assert_eq!(kept.iter().filter(|app| is_a_game(app)).count(), 12);
        assert_eq!(kept.iter().filter(|app| !is_a_game(app)).count(), 12);
        assert!(kept[..12].iter().all(is_a_game), "and Home's first dozen are what they were");
    }

    #[test]
    fn a_review_without_a_title_is_short_enough_for_a_tv() {
        assert!(room_for_a_review("Works well enough. I moved everything over in an evening."));
        assert!(!room_for_a_review(&"It does all of it. ".repeat(20)));
        assert!(!room_for_a_review("One\nfew\nwords\na\nline"), "each on a line of its own");
        assert!(room_for_a_review(&"動".repeat(100)) && !room_for_a_review(&"動".repeat(120)));
    }

    #[test]
    fn each_list_has_its_turn_and_a_short_one_leaves_its_room_to_the_others() {
        let lists = [vec!["g1", "g2", "g3", "g4"], vec!["e1"], vec![], vec!["s1", "s2"]];
        assert_eq!(in_turn(lists), ["g1", "e1", "s1", "g2", "s2", "g3", "g4"]);
    }

    #[test]
    fn a_shortcut_in_the_start_menu_is_started_by_the_system() {
        let by_it = |id: &str, path: &str| for_the_system(id, Path::new(path));
        assert!(by_it("winget:Harbor.Harbor", "Programs/Harbor.lnk") && by_it("winget:Harbor.Harbor", "HARBOR.LNK"));
        assert!(by_it("steam:620", "steam://run/620"));
        assert!(!by_it("winget:Harbor.Harbor", "Harbor.exe") && !by_it("github:harbor/harbor", "Harbor.AppImage"));
    }
}
