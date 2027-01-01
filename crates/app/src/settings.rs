//! The Settings page, and applying what is chosen there: language, country, layout,
//! sources, where downloads go.

use crate::gate::Guarded;
use crate::options::Picked;
use crate::state::Settings;
use crate::text::{l, plural};
use crate::{i18n, sound, App, AppWindow, Shell, SourceChoice, Store, Theme, WindowsApp, ICON_PNG};
use crumpet_fetch::model::{AppId, SourceGroup, SourceKind};
use crumpet_fetch::platform::{FormFactor, Os};
use crumpet_fetch::switches::Switches;
use crumpet_fetch::{Catalog, Platform};
use crumpet_fetch_install::install::{self, Dirs};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// A change to the settings a PIN guards: family and adult content, and whatever
/// brings in programs or apps from somewhere new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    FamilyMode(bool),
    /// Family mode's age (0 for none).
    FamilyAge(u8),
    AdultOnHome(bool),
    AdultUncovered(bool),
    PinForInstalls(bool),
    AutoUpdate(bool),
    SetPin,
    RemovePin,
    /// A torrent search plugin, from a file or an address: a program that runs.
    AddPlugin(String),
    /// Somebody's store, by its address.
    AddStore(String),
    /// One of the added stores switched on or off, by its row's id.
    Store(String, bool),
    /// The plugin from Community that is being looked at, by its id.
    SharedPlugin(String),
    /// The same from a file on this device that describes it.
    OpenStore(String),
    /// One of the Android app repositories switched on or off, by its id.
    Repository(String, bool),
    /// qBittorrent at an address, with a name and password.
    ConnectQbittorrent(String, String, String),
    /// Prowlarr or Jackett at an address, with its key.
    ConnectIndexers(String, String),
    /// One of the places apps come from, switched on or off.
    Source(String, bool),
    /// Android apps offered on this Linux.
    AndroidApps(bool),
    /// The Internet Archive's torrents searched, and those with no rights stated.
    ArchiveSearch(bool, bool),
    /// Flatpak or snapd installed, and with it the apps of Flathub or the Snap Store.
    SetUp(crumpet_fetch::told::Helper, String),
    /// The country whose prices, and whose age ratings, the stores are asked for.
    Country(String),
    /// winget put in on this Windows, and with it the apps it has.
    SetUpWinget,
    /// Windows programs offered on this Linux, set up to run through Proton.
    WindowsApps(bool),
}

/// How long after a change of country the next asks for no PIN.
const COUNTRY_CLEARED_FOR: std::time::Duration = std::time::Duration::from_secs(20);

/// The country the system is set to, for prices: the United States where it does not say.
pub(crate) fn system_country() -> String {
    sys_locale::get_locale()
        .and_then(|locale| crumpet_fetch::region::country_of(&locale))
        .or_else(crumpet_fetch::region::from_env)
        .unwrap_or_else(|| "US".to_string())
}

/// The language of ours that the system is set to; English when not asked to look.
pub(crate) fn system_language(look: bool) -> &'static str {
    match sys_locale::get_locale() {
        Some(locale) if look => i18n::for_locale(&locale),
        _ => "en",
    }
}

/// Show everything in this language from now on: the interface's own text and what
/// the code puts on screen.
pub(crate) fn apply_language(code: &str) {
    i18n::set_language(code);
    let _ = slint::select_bundled_translation(match i18n::language() {
        "en" => "",
        known => known,
    });
}

pub(crate) fn theme_mode(name: &str) -> i32 {
    match name {
        "light" => 1,
        "dark" => 2,
        _ => 0,
    }
}

/// Light or dark, as chosen. The TV layout is designed dark, and its quiet text is lighter:
/// it is read from across a room.
pub(crate) fn light_or_dark(ui: &AppWindow, tv: bool, theme: &str) {
    let look = ui.global::<Theme>();
    look.set_mode(if tv { 2 } else { theme_mode(theme) });
    look.set_far(tv);
}

/// 0 decide for me, 1 desktop, 2 TV, 3 phone: the saved layout choice as the
/// interface shows it.
pub(crate) fn interface_mode(saved: &str) -> i32 {
    match saved {
        "desktop" => 1,
        "tv" => 2,
        "phone" => 3,
        _ => 0,
    }
}

/// The saved layout choices, in the order `interface_mode` numbers them.
const LAYOUTS: [&str; 4] = ["", "desktop", "tv", "phone"]; // (not shown)

/// The shape to behave as, given the saved layout choice and what was detected.
pub(crate) fn form_for(saved: &str, detected: FormFactor) -> FormFactor {
    match saved {
        "tv" => FormFactor::Tv,
        // "Desktop" on a phone still means the phone's own layout.
        "desktop" | "phone" if detected == FormFactor::Tv => FormFactor::Desktop,
        _ => detected,
    }
}

pub(crate) fn shell_for(form_factor: FormFactor) -> Shell {
    match form_factor {
        FormFactor::Desktop => Shell::Desktop,
        FormFactor::Mobile => Shell::Mobile,
        FormFactor::Tv => Shell::Tv,
    }
}

/// The layout to show, and whether it may follow the window's width. "Phone" is a
/// layout only: the phone's, at any width, while what is offered stays what suits
/// this device.
pub(crate) fn shell_chosen(saved: &str, form: FormFactor) -> (Shell, bool) {
    match saved {
        "phone" if form != FormFactor::Tv => (Shell::Mobile, false),
        _ => (shell_for(form), form != FormFactor::Tv),
    }
}

/// The source with this short name (`flathub`, `steam`).
pub(crate) fn source_named(name: &str) -> Option<SourceKind> {
    AppId::parse(&format!("{name}:x")).map(|id| id.source)
}

/// The sources that have nothing but Android apps.
const ANDROIDS_OWN: [SourceKind; 3] = [SourceKind::FDroid, SourceKind::Repo, SourceKind::Obtainium];

pub(crate) fn make_catalog(
    platform: &Platform,
    demo: bool,
    android: bool,
    settings: &Settings,
    token: &str,
    dirs: &Dirs,
) -> Arc<Catalog> {
    let mut catalog = if demo {
        let mut catalog = Catalog::demo(platform.clone());
        // What a made-up Crumpet OS has in its image is in the menu of the demo's own folders.
        catalog.look_for_built_in(&dirs.menu);
        // And its Mac's apps are in its own folder of them.
        catalog.look_for_mac_apps(&dirs.applications);
        catalog
    } else {
        // A token typed into Settings wins over the environment.
        let token =
            Some(token.to_string()).filter(|t| !t.trim().is_empty()).or_else(|| std::env::var("GITHUB_TOKEN").ok());
        // Prices are those of the country the person chose, else the system's own.
        let country = crumpet_fetch::region::country(&settings.country).unwrap_or_else(system_country);
        Catalog::live_for(platform.clone(), token, dirs, &country)
    };
    catalog.include_prereleases = settings.include_prereleases;
    catalog.show_everything = settings.show_everything;
    catalog.disabled = settings.disabled_sources.iter().filter_map(|name| source_named(name)).collect();
    catalog.disabled.extend(crate::not_yet::SOURCES);
    // Android apps switched off while some are on this Linux: their sources as one that is
    // switched off is, not looked in and still asked about what is installed from it. And
    // projects' own Android apps are updated where they are here, and not offered anew.
    if !android && platform.runs_android() {
        catalog.disabled.extend(ANDROIDS_OWN);
    }
    // (Said too where none are here: a page that was read before still shows them.)
    catalog.new_android_apps = android || platform.linux.is_none();
    catalog.use_own_sources(settings.own_sources.iter().map(crate::state::OwnSource::for_fetch).collect());
    let flatpaks = settings.flatpak_stores.iter().map(crate::state::FlatpakStore::for_fetch).collect();
    catalog.use_flatpak_stores(flatpaks, dirs.flatpak.clone(), dirs.flatpak_roots.clone());
    catalog.use_repositories(&settings.repositories.for_fetch());
    catalog.use_torrent_plugins(crate::torrents::plugins_folder(dirs), dirs.cache.join("qbt"));
    // (The made-up demo catalog has it off already: the list names real apps.)
    catalog.essentials = catalog.essentials && !settings.hide_essentials;
    catalog.own_tests = !settings.hide_own_tests;
    catalog.anticheat = settings.asks(crate::information::ANTICHEAT);
    catalog.ask_protondb(settings.asks(crate::information::PROTONDB));
    catalog.prefer = crumpet_fetch::compat::Prefer::named(&settings.prefer_kind);
    catalog.set_parental(crumpet_fetch::parental::Policy {
        family_mode: settings.family_mode,
        adult_on_home: settings.adult_on_home,
        up_to_age: settings.family_age,
    });
    // In the language Crumpet Market is being shown in, which is set before any catalog is made.
    catalog.use_flatpak(dirs.flatpak_roots.clone(), i18n::language());
    // And the app repositories', whose lists carry their texts in many languages.
    // Another language means reading a list whole again, which for F-Droid is 78 MB: not
    // on a connection paid for by the megabyte, where the device says so.
    catalog.set_language(i18n::language());
    #[cfg(target_os = "android")]
    crate::android::note_metered();
    // Steam's own words in the same language as Flathub's.
    crumpet_fetch::source::steam::speak(i18n::language());
    Arc::new(catalog)
}

/// The file a list of apps is saved to and brought in from, in the downloads folder.
pub(crate) const APP_LIST: &str = "crumpet-market-apps.json"; // (not shown)
/// The name Bilby saved it under, before it became Crumpet Store: still brought in.
const BILBYS_APP_LIST: &str = "bilby-apps.json"; // (not shown)

impl App {
    /// Put winget in where Windows has none, or one too old, and search its apps from then
    /// on. (A test's Windows has it as soon as it is asked for.)
    pub(crate) fn set_up_winget(self: &Arc<Self>, ui: &AppWindow) {
        if self.setting_up_winget.swap(true, Ordering::SeqCst) {
            return;
        }
        self.toast_for(ui, "Setting up winget…", false, 60);
        self.job(
            |app| match app.real_device {
                true => crumpet_fetch::source::winget::set_up(),
                false => Ok(()),
            },
            |app, ui, done| {
                app.setting_up_winget.store(false, Ordering::SeqCst);
                let waited = app.waited_for_winget();
                if let Err(e) = done {
                    let told = e.told("winget"); // (not shown)
                    app.winget_not_set_up(ui, &told);
                    return app.first_not_begun(ui, waited, &told);
                }
                app.winget_missing.store(false, Ordering::SeqCst);
                app.rebuild_catalog();
                app.lists_changed(ui);
                app.refresh_settings(ui);
                app.refresh(ui);
                app.toast(ui, "winget is set up. Its apps are searched now.", false);
                for (first, page, then) in waited {
                    app.begin_first(ui, first, page, then);
                }
            },
        );
    }

    /// Is winget missing or too old, on a real Windows? (A played one is taken to have it;
    /// `winget_missing` stands in for that in tests.)
    pub(crate) fn lacks_winget(&self) -> bool {
        self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Windows
            && (self.winget_missing.load(Ordering::SeqCst)
                || (self.real_device && !crumpet_fetch::source::winget::ready()))
    }

    /// It could not be put in: why, and the Microsoft Store's page of it, which is the one
    /// other way there is.
    fn winget_not_set_up(&self, ui: &AppWindow, told: &crumpet_fetch::told::Told) {
        let tr = crate::i18n::tr;
        let mut said = vec![tr(&told.summary), tr(&told.detail)];
        let page = std::path::Path::new(crumpet_fetch::source::winget::APP_INSTALLER);
        if (self.opener)(page).is_ok() {
            said.push(tr("The Microsoft Store has it too: its page is open now."));
        }
        said.retain(|line| !line.is_empty());
        self.toast_for(ui, &said.join(" "), true, 20);
    }

    /// Turn on something of a game's that is a program of its own (GameMode, MangoHud):
    /// put in first where it is not here, and then turned on.
    pub(crate) fn turn_on_with(
        self: &Arc<Self>,
        ui: &AppWindow,
        helper: crumpet_fetch::told::Helper,
        turn_on: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        if self.has_program_of(helper) {
            return turn_on(self, ui);
        }
        let first = self.first_for(helper);
        let name = first.name.clone();
        if first.any.is_empty() {
            return self.toast(ui, &format!("{name} isn't in this device's sources."), true);
        }
        let settings = self.state().settings;
        if !settings.pin_for_installs || settings.pin_hash.is_empty() {
            self.toast(ui, &format!("Setting up {name}…"), false);
        }
        self.ask_first(ui, first, String::new(), crate::first::Then::Do(Box::new(turn_on)));
    }

    /// Is the program of one of these on this device?
    fn has_program_of(&self, helper: crumpet_fetch::told::Helper) -> bool {
        let program = match helper {
            crumpet_fetch::told::Helper::MangoHud => "mangohud",
            _ => "gamemoderun",
        };
        self.dirs.programs.iter().any(|dir| dir.join(program).is_file())
    }

    pub(crate) fn refresh_settings(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let settings = self.state().settings;
        store.set_theme_mode(theme_mode(&settings.theme));
        store.set_include_prereleases(settings.include_prereleases);
        store.set_lowest_price(settings.best_lowest_price);
        store.set_show_ratings(!settings.hide_ratings);
        store.set_reviewer_number(self.state().reviewer.into());
        self.show_accepted(ui);
        store.set_plays_trailers(cfg!(not(target_os = "android")));
        store.set_on_android(self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Android);
        store.set_openh264(!settings.no_openh264);
        store.set_check_updates_on_start(!settings.skip_update_check_on_start);
        // How often to look again while open: as one of the choices offered.
        store.set_check_every(match self.state().check_every_hours() {
            0 => 0,
            1 => 1,
            24 => 3,
            _ => 2,
        });
        store.set_sync_folder(settings.sync_folder.as_str().into());
        store.set_has_token(!self.state().sign_ins.github_token.trim().is_empty());
        store.set_has_steamgriddb_key(!self.state().sign_ins.steamgriddb_key.trim().is_empty());
        store.set_has_itad_key(!self.state().sign_ins.itad_key.trim().is_empty());
        store.set_keys_in_file(self.keys_in_file);
        store.set_keys_in_keyring(self.keeper.all_in_keyring());
        store.set_keys_trouble(self.keeper.in_trouble());
        store.set_keyring_apps(self.keys_in_file && !self.keyrings_to_offer().is_empty());
        store.set_sounds(settings.sounds_on(ui.get_effective()));
        if let Some(app) = self.me.get().and_then(|app| app.upgrade()) {
            app.tune_music(ui);
        }
        store.set_language_packs(self.language_packs_line().into());
        store.set_gamepad(!settings.ignore_gamepad);
        store.set_wishlists(!settings.leave_wishlists);
        store.set_gog_galaxy(!settings.leave_galaxy);
        store.set_gog_playtime(!settings.leave_gog_playtime);
        // GOG games are started (and timed) by the store on Linux only.
        store.set_gog_playtime_possible(cfg!(target_os = "linux"));
        store.set_gog_galaxy_possible(crumpet_fetch_install::galaxy::release().is_some());
        store.set_show_essentials(!settings.hide_essentials);
        store.set_show_everything(settings.show_everything);
        let possible = self.windows_possible();
        store.set_windows_possible(possible);
        store.set_store_kept_by(crate::updates::KeptBy::number(self.kept_by));
        // Finding apps already here looks for AppImages, which only Linux has.
        store.set_can_find_apps(self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Linux);
        // A second kernel to start from, offered on Arch where there is one: never
        // installed unasked, only its page opened.
        let kernel = crumpet_fetch_install::os::fallback_kernel(self.host.as_ref(), &self.platform.read().unwrap());
        store.set_fallback_kernel(kernel.unwrap_or_default().into());
        store.set_windows_apps(possible && !settings.hide_windows_apps);
        store.set_android_possible(self.android_possible);
        store.set_android_apps(self.android_offered.load(Ordering::SeqCst));
        // How they run: in general, and what each installed one does differently.
        use crumpet_fetch_install::winrun::{self, Choices, Proton};
        let general = Choices::read(&winrun::general_choices(&self.dirs));
        store.set_windows_proton(match general.proton {
            Proton::Unset | Proton::Standard => 0,
            Proton::Ge => 1,
            Proton::Cachyos => 2,
        });
        store.set_windows_overlay(general.overlay == Some(true));
        store.set_windows_gamemode(general.gamemode == Some(true));
        {
            use crumpet_fetch::told::Helper;
            let (mangohud, gamemode) = (self.has_program_of(Helper::MangoHud), self.has_program_of(Helper::GameMode));
            store.set_mangohud_here(mangohud);
            store.set_gamemode_here(gamemode);
            store.set_has_mangohud(mangohud || !self.first_for(Helper::MangoHud).any.is_empty());
            store.set_has_gamemode(gamemode || !self.first_for(Helper::GameMode).any.is_empty());
        }
        let installed: Vec<WindowsApp> = self
            .state()
            .library
            .iter()
            .filter_map(|app| {
                let folder = winrun::folder_of(&self.dirs, std::path::Path::new(app.path.as_deref()?))?;
                let own = Choices::read(&winrun::app_choices(&folder));
                Some(WindowsApp {
                    id: app.id.as_str().into(),
                    name: app.name.as_str().into(),
                    proton: match own.proton {
                        Proton::Unset => 0,
                        Proton::Standard => 1,
                        Proton::Ge => 2,
                        Proton::Cachyos => 3,
                    },
                    overlay: match own.overlay {
                        None => 0,
                        Some(true) => 1,
                        Some(false) => 2,
                    },
                })
            })
            .collect();
        store.set_windows_installed(ModelRc::new(VecModel::from(installed)));
        store.set_auto_update(settings.auto_update);
        store.set_close_to_tray(!settings.quit_on_close);
        store.set_prefer_kind(crumpet_fetch::compat::Prefer::named(&settings.prefer_kind).number());
        store.set_prefer_applies(self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Linux);
        self.show_stores(&store);
        // Flatpak, and snapd on Ubuntu, where they can be set up from this system's
        // own packages: Flathub and the Snap Store are searched once they are.
        {
            use crumpet_fetch::told::Helper;
            let platform = self.platform.read().unwrap().clone();
            let can = |helper| crumpet_fetch_install::needs::set_up_package(&platform, helper).is_some();
            store.set_can_set_up_flatpak(can(Helper::Flatpak));
            store.set_can_set_up_snapd(can(Helper::Snapd));
            store.set_can_set_up_winget(self.lacks_winget());
            // Known of the device (`LinuxInfo::flathub_off`), or found in this store's
            // own Flatpak folders (a test's, a made-up device's).
            let linux = platform.linux.as_ref();
            let off = linux.is_some_and(|linux| linux.flathub_off)
                || crumpet_fetch::source::flathub::Flathub::turned_off(&self.dirs.flatpak_roots);
            store.set_can_turn_on_flathub(linux.is_some_and(|linux| linux.flatpak) && off);
            store.set_can_turn_on_multilib(linux.is_some_and(|linux| linux.multilib_off));
        }
        // Android's app repositories, where Android apps are installed.
        let android = {
            let platform = self.platform.read().unwrap();
            let offered = platform.runs_android() && self.android_offered.load(Ordering::SeqCst);
            offered || platform.os == crumpet_fetch::platform::Os::Android
        };
        store.set_repositories_here(android);
        let repositories: Vec<crate::RepositoryRow> = crumpet_fetch::fdroid::listed(&settings.repositories.for_fetch())
            .into_iter()
            .map(|listed| crate::RepositoryRow {
                id: listed.id.as_str().into(),
                name: listed.name.as_str().into(),
                about: match self.warning_at(&listed.address) {
                    none if none.is_empty() => l(listed.about.as_str()),
                    reported => reported,
                },
                // Its name is its own to choose: where it is tells it from another.
                address: if listed.built_in { SharedString::new() } else { listed.address.as_str().into() },
                on: listed.on,
                added: !listed.built_in,
            })
            .collect();
        let added: Vec<crate::RepositoryRow> = repositories.iter().filter(|row| row.added).cloned().collect();
        store.set_repositories_added(ModelRc::new(VecModel::from(added)));
        // A desk's and a phone's list: those in use, until the person asks for the rest.
        // Nineteen built-in ones made the section long on a phone for the one or two
        // most people use. (A TV moves through its rows one at a time: it lists all.)
        let (unfolded, touched) = self.repositories_unfolded.lock().unwrap().clone();
        let shown: Vec<crate::RepositoryRow> = repositories
            .iter()
            .filter(|row| unfolded || row.on || row.added || touched.contains(row.id.as_str()))
            .cloned()
            .collect();
        store.set_repositories_folded((repositories.len() - shown.len()) as i32);
        store.set_repositories_shown(ModelRc::new(VecModel::from(shown)));
        store.set_repositories(ModelRc::new(VecModel::from(repositories)));
        store.set_family_mode(settings.family_mode);
        store.set_family_age(i32::from(settings.family_age.unwrap_or(0)));
        store.set_adult_on_home(settings.adult_on_home);
        store.set_adult_uncovered(settings.adult_uncovered);
        store.set_has_pin(!settings.pin_hash.is_empty());
        store.set_pin_for_installs(settings.pin_for_installs);
        let steam = self.steam.read().unwrap().clone();
        // Steam is a desktop program: its library is offered wherever it runs.
        let os = self.platform.read().unwrap().os;
        store.set_steam_available(matches!(os, Os::Windows | Os::MacOs | Os::Linux));
        let gog = self.gog.read().unwrap().clone();
        let epic = self.epic.read().unwrap().clone();
        // Where its games run, which is not on every computer that Legendary is made for.
        let runs = self.platform.read().unwrap().arch == crumpet_fetch::platform::Arch::X86_64 || os != Os::Linux;
        store.set_epic_available(
            crumpet_fetch_install::legendary::release().is_some() && store.get_steam_available() && runs,
        );
        store.set_epic_signed_in(epic.is_some());
        store.set_epic_summary(
            epic.map(|a| i18n::trn("{n} game", "{n} games", a.owned.len())).unwrap_or_default().into(),
        );
        store.set_tv_browser(self.opens_sites_in_browser());
        store.set_gog_available(matches!(os, Os::Windows | Os::MacOs | Os::Linux));
        store.set_gog_signed_in(gog.is_some());
        store
            .set_gog_summary(gog.map(|a| i18n::trn("{n} game", "{n} games", a.owned.len())).unwrap_or_default().into());
        store.set_steam_signed_in(steam.is_some());
        // The window that posts reviews keeps a session of its own.
        let left = |folder: std::path::PathBuf| crumpet_fetch_accounts::window::session_kept(&folder);
        store.set_steam_session_left(steam.is_none() && left(self.steam_session()));
        store.set_gog_session_left(!store.get_gog_signed_in() && left(self.gog_session()));
        // Steam, asked again unseen, no longer knew the sign-in: said here, and nowhere
        // louder, since nothing is lost but how fresh the hours are.
        let stale = steam.is_some() && self.steam_refreshed().is_some_and(|(_, outcome)| outcome == "nobody");
        store.set_steam_note(if stale {
            l("Sign in to Steam again to update your hours.")
        } else {
            SharedString::new()
        });
        store.set_steam_summary(
            steam
                .map(|a| i18n::trn("{n} game or tool", "{n} games and tools", a.owned.len()))
                .unwrap_or_default()
                .into(),
        );
        // A key kept to keep the hours up to date: said, with a way to remove it.
        if store.get_steam_key_state() == 0 && self.steam_key_kept().is_some() && store.get_steam_signed_in() {
            store.set_steam_key_state(4);
        }
        store.set_downloads_dir(self.downloads_folder().display().to_string().into());
        store.set_downloads_custom(!settings.downloads_dir.trim().is_empty());
        store.set_ask_where(settings.ask_where);
        store.set_show_welcome(!settings.welcomed);
        store.set_interface_mode(interface_mode(&settings.interface));
        // "System" first, then every language by its own name.
        let system = system_language(self.real_device);
        let own_name = |code: &str| {
            i18n::languages().into_iter().find(|(known, _)| *known == code).map(|(_, name)| name).unwrap_or("English")
        };
        let mut languages = vec![SourceChoice {
            id: SharedString::new(),
            label: format!("{} ({})", i18n::tr("System"), own_name(system)).into(),
            on: settings.language.is_empty(),
            count: 0,
        }];
        // A language written in letters this device may have no font for is also
        // named in Latin ones, so that its choice is never a row of empty boxes.
        // (Those names are for whoever cannot read the language yet: not translated.)
        let in_latin = |code: &str| match code {
            "ru" => " · Russian",  // (not shown)
            "zh" => " · Chinese",  // (not shown)
            "ja" => " · Japanese", // (not shown)
            "ko" => " · Korean",   // (not shown)
            "hi" => " · Hindi",    // (not shown)
            "ar" => " · Arabic",   // (not shown)
            _ => "",
        };
        languages.extend(i18n::languages().into_iter().map(|(code, name)| SourceChoice {
            id: code.into(),
            // A name written right to left would otherwise turn the whole label round
            // ("Arabic · العربية"): the label is set left to right, and the name
            // within it keeps its own direction (an isolate around it).
            label: match code {
                "ar" => format!("\u{200E}\u{2067}{name}\u{2069}{}", in_latin(code)).into(),
                _ => format!("{name}{}", in_latin(code)).into(),
            },
            on: settings.language == code,
            count: 0,
        }));
        store.set_joined_letters(matches!(i18n::language(), "ar" | "hi"));
        store.set_cjk_text(matches!(i18n::language(), "zh" | "ja" | "ko"));
        store.set_language_name(
            languages.iter().find(|choice| choice.on).map(|choice| choice.label.clone()).unwrap_or_default(),
        );
        store.set_languages(ModelRc::new(VecModel::from(languages)));
        // The countries, the same way: the system's own first, named.
        let chosen = crumpet_fetch::region::country(&settings.country);
        let mut countries = vec![SourceChoice {
            id: SharedString::new(),
            label: format!("{} ({})", i18n::tr("System"), crumpet_fetch::region::name_of(&system_country())).into(),
            on: chosen.is_none(),
            count: 0,
        }];
        countries.extend(crumpet_fetch::region::countries().iter().map(|(code, name)| SourceChoice {
            id: code.into(),
            label: name.into(),
            on: chosen.as_deref() == Some(code.as_str()),
            count: 0,
        }));
        store.set_country_name(
            countries.iter().find(|choice| choice.on).map(|choice| choice.label.clone()).unwrap_or_default(),
        );
        store.set_countries(ModelRc::new(VecModel::from(countries)));
        // (The stores the person added have a switch each: see `App::show_plugins`.)
        let mut kinds = self.sources_with_a_switch();
        kinds.retain(|kind| kind.group() != SourceGroup::Added);
        store.set_sources(ModelRc::new(VecModel::from(
            kinds
                .iter()
                .map(|&kind| SourceChoice {
                    id: kind.prefix().into(),
                    label: l(kind.label()),
                    on: self.source_is_on(&settings, kind),
                    count: 0,
                })
                .collect::<Vec<_>>(),
        )));
        store.set_sources_safety(ModelRc::new(VecModel::from(
            kinds
                .iter()
                .map(|&kind| crate::safety::of_source(kind, kind.prefix(), &self.platform.read().unwrap().os_name))
                .collect::<Vec<_>>(),
        )));
        self.show_torrent_plugins(ui);
        self.show_torrent_client(ui);
        self.show_indexers(ui);
        self.show_plugins(&store);
        // The person's own choice, or the system's: either one asking is enough.
        // (Or the window is drawn without a graphics card: see `crate::drawing`.)
        let slow = self.slow_drawing.load(Ordering::SeqCst);
        ui.global::<Theme>().set_reduce_motion(settings.reduce_motion || self.system_motion || slow);
        store.set_system_reduce_motion(self.system_motion);
        store.set_can_register(self.self_program.is_some());
        store.set_in_menu(self.self_program.is_some() && install::self_entry_path(&self.dirs).is_file());
        self.refresh_quota(ui);
    }

    /// What can be installed here has changed (Windows programs or Android apps are
    /// offered now, or no longer): a new catalog, and the search made again.
    pub(crate) fn offers_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.rebuild_catalog();
        // (Sources have rows of their own on the home page, and theirs come and go too.)
        self.lists_changed(ui);
        self.refresh_settings(ui);
        self.refresh(ui);
        let query = ui.global::<Store>().get_query().to_string();
        if ui.global::<Store>().get_page() == 1 && !query.trim().is_empty() {
            self.search(ui, &query);
        }
    }

    /// Offer Android apps on this Linux, or stop.
    pub(crate) fn set_android_apps(self: &Arc<Self>, ui: &AppWindow, on: bool) {
        if !self.android_possible {
            return;
        }
        self.update_state(ui, |state| state.settings.show_android_apps = on);
        self.offer_android_apps(on);
        self.offers_changed(ui);
    }

    /// Go by the switch for Android apps, as it now is.
    fn offer_android_apps(&self, on: bool) {
        self.android_offered.store(on, Ordering::SeqCst);
        // The apps that are here, or on their way, still open, update and have pages.
        // (What is being installed now is known by its id alone, which does not say.)
        let coming = |w: &crate::Waiting| w.option.info.format == crumpet_fetch::asset::Format::Apk;
        let installing = self.installing.lock().unwrap().is_some();
        let waiting = self.download_queue.lock().unwrap().iter().any(coming);
        let paused = self.paused.lock().unwrap().iter().any(coming);
        let looked_after = on || installing || waiting || paused || self.state().has_android_apps(&self.dirs);
        let mut platform = self.platform.write().unwrap();
        match (self.real_device, platform.linux.as_mut()) {
            (true, _) => platform.offer_android(looked_after),
            (false, Some(linux)) => linux.android = looked_after,
            (false, None) => {}
        }
    }

    /// Another Crumpet app switched something: what follows from it here, as where it is
    /// switched in this one.
    pub(crate) fn switches_changed(self: &Arc<Self>, ui: &AppWindow, before: &Switches, now: &Switches) {
        if before.android_apps != now.android_apps && self.android_possible {
            self.offer_android_apps(now.android_apps);
        }
        if before.windows_apps != now.windows_apps && self.windows_possible() {
            self.offer_windows_apps(now.windows_apps);
            self.windows_apps_switched(ui);
        }
        for place in before.not_asked.symmetric_difference(&now.not_asked) {
            self.place_switched(ui, place, now.asks(place));
        }
        self.offers_changed(ui);
        self.plugin_details_changed(ui);
    }

    /// The sources of this device that can be chosen from: not those of Android apps on a Linux
    /// where they are switched off, though those already here are still looked after.
    pub(crate) fn sources_here(&self) -> Vec<SourceKind> {
        let mut kinds = self.catalog().available_sources();
        kinds.retain(|kind| !crate::not_yet::is(*kind));
        if self.platform.read().unwrap().runs_android() && !self.android_offered.load(Ordering::SeqCst) {
            kinds.retain(|kind| !ANDROIDS_OWN.contains(kind));
        }
        kinds
    }

    /// The sources that have a switch: those to choose from, and those of Android apps on a
    /// Linux that could run them, also while they are switched off. (Always last, so that no
    /// row moves as they are switched.)
    pub(crate) fn sources_with_a_switch(&self) -> Vec<SourceKind> {
        let mut kinds = self.sources_here();
        if self.android_possible {
            kinds.retain(|kind| !ANDROIDS_OWN.contains(kind));
            // (Not Obtainium's list, which is asked on Android only: a switch that does
            // nothing.)
            kinds.extend(ANDROIDS_OWN.into_iter().filter(|kind| *kind != SourceKind::Obtainium));
        }
        kinds
    }

    /// Is this one of the sources of Android apps, on a Linux where those are switched off?
    pub(crate) fn waits_for_android(&self, kind: SourceKind) -> bool {
        self.android_possible && ANDROIDS_OWN.contains(&kind) && !self.android_offered.load(Ordering::SeqCst)
    }

    pub(crate) fn source_is_on(&self, settings: &Settings, kind: SourceKind) -> bool {
        !settings.disabled_sources.iter().any(|name| name == kind.prefix()) && !self.waits_for_android(kind)
    }

    pub(crate) fn rebuild_catalog(&self) {
        let settings = self.state().settings;
        let token = self.state().shared.sign_ins.github_token;
        let fresh = (self.catalog_factory)(&self.platform.read().unwrap(), &settings, &token, &self.dirs);
        // Ratings fetched earlier stay; the factory hands back a shared catalog, so the
        // old one's are passed on only where that is possible.
        let old = self.catalog();
        let fresh = match Arc::try_unwrap(fresh) {
            Ok(mut catalog) => {
                catalog.share_ratings_with(&old);
                Arc::new(catalog)
            }
            Err(shared) => shared,
        };
        // (Before anything can ask it.)
        self.tell_of_android_apps_to(&fresh);
        *self.catalog.write().unwrap() = fresh;
        // What the old one was asked for the end of Home is not shown when it comes (see
        // `load_later_collections`): the new one may be asked again.
        self.later_paging.lock().unwrap().values_mut().for_each(|at| at.asked_again());
        self.share_gog_library();
        self.share_stores_owned();
        self.share_epic_library();
        self.share_theirs(&self.state());
    }

    /// What may be listed has changed (a source, Family mode, the device's shape), and the
    /// catalog with it: the lists fetched before are put away and fetched again.
    pub(crate) fn lists_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.row_in_full_again(ui);
        self.collections.lock().unwrap().clear();
        self.giveaways.lock().unwrap().clear();
        self.load_collections(ui);
    }

    /// A row of Home shown in full is fetched again too: it would else be shown as it was, now
    /// or on the way back from a search (see `leave_search`), with what may no longer be.
    fn row_in_full_again(self: &Arc<Self>, ui: &AppWindow) {
        if self.browsing_page.load(Ordering::SeqCst) {
            return; // (A category's own page, not Home.)
        }
        let row = self.browsing.lock().unwrap().take();
        if let Some((title, _)) = row {
            self.browse_category(ui, &title, false);
        }
    }

    /// Use the desktop or the TV layout, now and from the next start on. `mode` is 0 to
    /// let the store decide, 1 for desktop, 2 for TV, 3 for the phone's layout.
    /// Choose the layout. Leaving the TV layout is asked about first: the one it
    /// leads to is for a mouse and keyboard, and with only a remote there may be no
    /// way back.
    pub fn set_interface(self: &Arc<Self>, ui: &AppWindow, mode: i32) {
        let name = LAYOUTS.get(mode as usize).copied().unwrap_or("");
        let on_tv = self.platform.read().unwrap().form_factor == FormFactor::Tv;
        if on_tv && form_for(name, self.detected) != FormFactor::Tv {
            self.ask(
                ui,
                1,
                "Leave the TV layout?",
                "The desktop layout is made for a mouse and keyboard. With only a remote, you may not be able to come back to this one.",
                Guarded::Interface(mode),
            );
            let store = ui.global::<Store>();
            store.set_gate_no(l("Stay"));
            store.set_gate_yes(l("Leave"));
            return;
        }
        self.apply_interface(ui, mode);
    }

    pub(crate) fn apply_interface(self: &Arc<Self>, ui: &AppWindow, mode: i32) {
        let name = LAYOUTS.get(mode as usize).copied().unwrap_or("");
        self.update_state(ui, |state| {
            state.settings.interface = name.to_string();
            // Having chosen is an answer to the question, too.
            state.settings.asked_about_tv = true;
        });
        let form = form_for(name, self.detected);
        let changed = {
            let mut platform = self.platform.write().unwrap();
            let changed = platform.form_factor != form;
            platform.form_factor = form;
            changed
        };
        if let Some(asking) = &self.asking {
            asking.on_tv(form == FormFactor::Tv);
        }
        let store = ui.global::<Store>();
        store.set_ask_tv(false);
        let (shell, adaptive) = shell_chosen(name, form);
        store.set_shell(shell);
        store.set_adaptive(adaptive);
        // A TV has no use for window borders; a desktop wants them back.
        if !self.inline {
            // (On a handheld's desktop the title bar stays, and in Steam's gaming mode there
            // is none: see where the window is opened.)
            let whole = (form == FormFactor::Tv || store.get_handheld()) && !store.get_handheld_desktop();
            ui.window().set_fullscreen(whole);
        }
        let theme = self.theme_override.clone().unwrap_or_else(|| self.state().settings.theme);
        light_or_dark(ui, form == FormFactor::Tv, &theme);
        store.set_page(0);
        self.close_details(ui);
        if changed {
            // What suits a TV differs (TV builds first, websites on Linux), so the lists
            // are fetched again for the new shape.
            self.rebuild_catalog();
            self.lists_changed(ui);
            let platform = self.platform.read().unwrap().clone();
            store.set_platform_title(l(platform.title()));
            store.set_device_name(l(platform.friendly()));
            self.refresh(ui);
        }
        self.listening_if_due(ui);
        self.refresh_settings(ui);
    }

    /// Keep the store's own app-menu entry in step with the setting: there, and pointing
    /// at the file it is running from, or gone.
    pub(crate) fn apply_menu_entry(&self, ui: &AppWindow) {
        // Websites in a TV's list of apps start Crumpet Browser by its file, which
        // an update since may have replaced: without this they start nothing.
        install::mend_tv_web_entries(&self.dirs);
        let Some(program) = &self.self_program else { return };
        if self.state().settings.hide_from_menu {
            install::unregister_self(&self.dirs);
        } else if let Err(e) = install::register_self(&self.dirs, program, ICON_PNG) {
            self.toast(ui, &format!("Could not add Crumpet Market to the app menu: {e}"), true);
        }
    }

    /// Change the language Crumpet Market is shown in. An empty code means the system's own.
    pub fn set_language(self: &Arc<Self>, ui: &AppWindow, code: &str) {
        let known = code.is_empty() || i18n::languages().iter().any(|(known, _)| *known == code);
        if !known {
            return;
        }
        self.update_state(ui, |state| state.settings.language = code.to_string());
        apply_language(if code.is_empty() { system_language(self.real_device) } else { code });
        self.plugin_details_changed(ui);
        // What the stores are asked for changes with it, and so does everything the
        // code has already put on screen.
        self.rebuild_catalog();
        let store = ui.global::<Store>();
        let platform = self.platform.read().unwrap().clone();
        store.set_platform_title(l(platform.title()));
        store.set_device_name(l(platform.friendly()));
        self.refresh_settings(ui);
        // ("Your system's browser", in the list of them.)
        #[cfg(not(target_os = "android"))]
        self.show_browsers(&store);
        self.show_system(ui, 0, "");
        self.load_collections(ui);
        self.refresh(ui);
        self.near_changed(ui);
        if store.get_details_open() {
            let id = store.get_app().id.to_string();
            self.open(ui, &id);
        }
    }

    /// The folder of an installed Windows app, by the app's id.
    pub(crate) fn windows_folder(&self, id: &str) -> Option<PathBuf> {
        let path = self.state().installed(id)?.path.clone()?;
        crumpet_fetch_install::winrun::folder_of(&self.dirs, std::path::Path::new(&path))
    }

    /// Change how Windows apps run: in general, or (given an id) for one app alone.
    /// The launchers read the choices each time they start, so nothing else changes.
    pub(crate) fn change_windows(
        &self,
        ui: &AppWindow,
        id: Option<&str>,
        change: impl FnOnce(&mut crumpet_fetch_install::winrun::Choices),
    ) {
        use crumpet_fetch_install::winrun::{self, Choices};
        let file = match id {
            None => winrun::general_choices(&self.dirs),
            Some(id) => match self.windows_folder(id) {
                Some(folder) => winrun::app_choices(&folder),
                None => return,
            },
        };
        let mut choices = Choices::read(&file);
        change(&mut choices);
        if let Err(e) = choices.write(&file) {
            self.toast(ui, &format!("That could not be saved: {e}"), true);
        }
        self.refresh_settings(ui);
    }

    /// Change the country whose prices the stores are asked for. An empty code means
    /// the system's own.
    pub fn set_country(self: &Arc<Self>, ui: &AppWindow, code: &str) {
        let known = code.is_empty() || crumpet_fetch::region::countries().iter().any(|(known, _)| known == code);
        if !known || self.state().settings.country == code {
            return;
        }
        // Given a moment ago, the PIN holds while a remote steps on through the list:
        // asked at every country on the way, none far down it would ever be reached.
        if self.country_cleared.lock().unwrap().is_some_and(|until| std::time::Instant::now() < until) {
            return self.country_chosen(ui, code);
        }
        self.request_setting(ui, Change::Country(code.to_string()));
        // The list shows what is so while the question is up.
        self.refresh_settings(ui);
    }

    fn country_chosen(self: &Arc<Self>, ui: &AppWindow, code: &str) {
        // (Reached without a PIN where the change asks for none: nothing is cleared then.)
        let guarded = {
            let settings = self.state().settings;
            settings.family().has_pin() && settings.family_mode && settings.family_age.is_some()
        };
        *self.country_cleared.lock().unwrap() = guarded.then(|| std::time::Instant::now() + COUNTRY_CLEARED_FOR);
        self.update_state(ui, |state| state.settings.country = code.to_string());
        // The stores are asked afresh: what is on screen carries the old prices.
        // (And another country's board may rate them for other ages.)
        self.rebuild_catalog();
        self.found_again(ui);
        self.row_in_full_again(ui);
        self.refresh_settings(ui);
        self.load_collections(ui);
        self.refresh(ui);
        self.near_changed(ui);
        let store = ui.global::<Store>();
        if store.get_details_open() {
            let id = store.get_app().id.to_string();
            self.open(ui, &id);
        }
    }

    /// The country after this one in the list (or before it), and round again: for a remote.
    pub fn step_country(self: &Arc<Self>, ui: &AppWindow, forward: bool) {
        let mut codes = vec![""];
        codes.extend(crumpet_fetch::region::countries().iter().map(|(code, _)| code.as_str()));
        let now = self.state().settings.country;
        let at = codes.iter().position(|code| *code == now).unwrap_or(0);
        let next = if forward { at + 1 } else { at + codes.len() - 1 } % codes.len();
        self.set_country(ui, codes[next]);
    }

    /// The language after this one in the list, and round again: for a remote.
    pub fn next_language(self: &Arc<Self>, ui: &AppWindow) {
        let mut codes = vec![""];
        codes.extend(i18n::languages().into_iter().map(|(code, _)| code));
        let now = self.state().settings.language;
        let at = codes.iter().position(|code| *code == now).unwrap_or(0);
        self.set_language(ui, codes[(at + 1) % codes.len()]);
    }

    /// Where downloads go: the folder the person chose in Settings, else the usual one.
    pub(crate) fn downloads_folder(&self) -> PathBuf {
        let chosen = self.state.lock().unwrap().settings.downloads_dir.trim().to_string();
        if chosen.is_empty() {
            self.dirs.downloads.clone()
        } else {
            PathBuf::from(chosen)
        }
    }

    /// One of the repositories switched on or off.
    pub fn switch_repository(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        let listed = crumpet_fetch::fdroid::listed(&self.state().settings.repositories.for_fetch());
        let Some(this) = listed.into_iter().find(|listed| listed.id == id) else { return };
        self.repositories_unfolded.lock().unwrap().1.insert(id.to_string());
        self.update_state(ui, |state| {
            let repositories = &mut state.settings.repositories;
            match this.built_in {
                true => {
                    repositories.switched.retain(|(known, _)| known != id);
                    repositories.switched.push((id.to_string(), on));
                }
                false => {
                    let address = this.address.trim_end_matches('/');
                    for added in
                        repositories.added.iter_mut().filter(|added| added.address.trim_end_matches('/') == address)
                    {
                        added.on = on;
                    }
                }
            }
        });
        self.stores_changed(ui);
    }

    /// Take a repository the person added away. What was installed from it stays.
    pub fn remove_repository(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let listed = crumpet_fetch::fdroid::listed(&self.state().settings.repositories.for_fetch());
        let Some(this) = listed.into_iter().find(|listed| listed.id == id && !listed.built_in) else { return };
        let address = this.address.trim_end_matches('/').to_string();
        self.forget_plugin(ui, &address);
        self.update_state(ui, |state| {
            state.settings.repositories.added.retain(|added| added.address.trim_end_matches('/') != address)
        });
        self.stores_changed(ui);
        self.toast(ui, &format!("{} removed", this.name), false);
    }

    /// Measure what the store's own things take on the device, off the
    /// interface's thread: a large downloads folder takes a moment to add up.
    pub fn measure_storage(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_storage_measuring() {
            return;
        }
        store.set_storage_measuring(true);
        let (downloads, library) = (self.downloads_folder(), self.state().shared.library);
        self.job(
            move |app| crumpet_fetch_install::storage::measure(&app.dirs, &downloads, &library),
            |app, ui, report| {
                let store = ui.global::<Store>();
                let size = crumpet_fetch::model::human_size;
                let rooms: Vec<crate::Fact> = report
                    .rooms
                    .iter()
                    .map(|room| crate::Fact {
                        name: l(room.what),
                        value: format!("{}  ·  {}", size(room.bytes), room.place.display()).into(),
                    })
                    .collect();
                let apps: Vec<crate::Fact> = report
                    .largest
                    .iter()
                    .map(|(name, bytes)| crate::Fact { name: name.as_str().into(), value: size(*bytes).into() })
                    .collect();
                let spent: u64 = report.leftovers.iter().map(|(_, bytes)| bytes).sum();
                store.set_storage_left(if report.leftovers.is_empty() {
                    SharedString::new()
                } else {
                    l(format!(
                        "Installers of apps that are already installed are still in the downloads folder: {}, taking {}.",
                        report.leftovers.len(),
                        size(spent)
                    ))
                });
                store.set_storage_left_count(report.leftovers.len() as i32);
                *app.leftovers.lock().unwrap() = report.leftovers;
                store.set_storage_rooms(ModelRc::new(VecModel::from(rooms)));
                store.set_storage_apps(ModelRc::new(VecModel::from(apps)));
                store.set_storage_measuring(false);
                store.set_storage_measured(true);
            },
        );
    }

    /// Remove the installers the last look found left behind, and look again.
    pub fn remove_leftovers(self: &Arc<Self>, ui: &AppWindow) {
        let found = std::mem::take(&mut *self.leftovers.lock().unwrap());
        if found.is_empty() {
            return;
        }
        let (gone, bytes) = crumpet_fetch_install::storage::remove_leftovers(&found);
        let room = crumpet_fetch::model::human_size(bytes);
        self.toast(ui, &format!("Installers removed: {gone}. Room given back: {room}."), false);
        self.measure_storage(ui);
    }

    /// Write the person's apps and favourites to a file in the downloads folder,
    /// to carry to another device. Nothing of the settings goes with it.
    pub fn save_app_list(&self, ui: &AppWindow) {
        let folder = self.downloads_folder();
        let file = folder.join(APP_LIST);
        let written = std::fs::create_dir_all(&folder)
            .map_err(|e| e.to_string())
            .and_then(|_| self.state().backup_json().map_err(|e| e.to_string()))
            .and_then(|text| {
                // Another device's list may be waiting there to be brought in: it is kept.
                let kept = self.keep_list_with_more(&file)?;
                crumpet_fetch::library::write_private(&file, text.as_bytes()).map_err(|e| e.to_string())?;
                Ok(kept)
            });
        match written {
            Ok(None) => self.toast(ui, &format!("Your list of apps was saved to {}", file.display()), false),
            Ok(Some(kept)) => self.toast(
                ui,
                &format!(
                    "Your list of apps was saved to {}. The list that was there has apps this device does not, and is kept as {}.",
                    file.display(),
                    kept.display()
                ),
                false,
            ),
            Err(e) => self.toast(ui, &format!("The list could not be saved: {e}"), true),
        }
    }

    /// Before a list is saved at `file`: one that is there and names an app this device
    /// has neither installed nor among its favourites is moved to a name of its own,
    /// with the day. Where to, if one was.
    fn keep_list_with_more(&self, file: &std::path::Path) -> Result<Option<PathBuf>, String> {
        let Ok(there) = std::fs::read_to_string(file) else { return Ok(None) };
        let state = self.state();
        let known = |id: &str| state.installed(id).is_some() || state.is_favourite(id);
        // (What cannot be read as a list is not known to be nothing: kept too.)
        let more =
            crumpet_fetch_accounts::bundle::read(&there).is_none_or(|apps| !apps.iter().all(|app| known(&app.id)));
        if !more {
            return Ok(None);
        }
        let day = crumpet_fetch::model::date_from_unix(crate::state::now_unix() as i64);
        let name = |n: u32| match n {
            1 => format!("crumpet-market-apps {day}.json"),       // (not shown)
            n => format!("crumpet-market-apps {day} ({n}).json"), // (not shown)
        };
        let to = (1..).map(|n| file.with_file_name(name(n))).find(|to| !to.exists()).ok_or_else(String::new)?;
        std::fs::rename(file, &to).map_err(|e| e.to_string())?;
        Ok(Some(to))
    }

    /// Keep this device's list of apps in a folder kept in sync between the person's
    /// devices, and bring in the others' (see `crumpet_fetch_accounts::sync`). Empty to stop.
    pub fn set_sync_folder(&self, ui: &AppWindow, folder: &str) {
        let folder = folder.trim().to_string();
        if !folder.is_empty() && !std::path::Path::new(&folder).is_absolute() {
            return self.toast(ui, "Type the folder's full path.", true);
        }
        // Made now if it is not there (only now: see `sync::write`).
        if !folder.is_empty() {
            if let Err(e) = std::fs::create_dir_all(&folder) {
                return self.toast(ui, &format!("Crumpet Market could not write to that folder: {e}"), true);
            }
        }
        ui.global::<Store>().set_sync_problem(false);
        self.update_state(ui, |state| {
            if state.settings.device_id.is_empty() {
                state.settings.device_id = crumpet_fetch_accounts::sync::new_device_id();
            }
            state.settings.sync_folder = folder.clone();
        });
        ui.global::<Store>().set_sync_folder(folder.as_str().into());
        if folder.is_empty() {
            return self.toast(ui, "Your list is no longer kept in a folder.", false);
        }
        // Written now (it is written at every change after this), and the others read.
        let state = self.state();
        match crumpet_fetch_accounts::sync::write(std::path::Path::new(&folder), &state.settings.device_id, &state) {
            Ok(()) => {
                if !self.sync_now(ui) {
                    self.toast(
                        ui,
                        "Your list is kept in that folder now. Your other devices' lists there are read too.",
                        false,
                    );
                }
            }
            Err(e) => self.toast(ui, &format!("Crumpet Market could not write to that folder: {e}"), true),
        }
    }

    /// Bring in what the other devices' lists in the synced folder have that this one
    /// has not been offered yet: as favourites, each as this device has it. Whether
    /// anything came.
    pub fn sync_now(&self, ui: &AppWindow) -> bool {
        let state = self.state();
        if state.settings.sync_folder.is_empty() || state.settings.device_id.is_empty() {
            return false;
        }
        let folder = std::path::Path::new(&state.settings.sync_folder);
        let others = crumpet_fetch_accounts::sync::others(folder, &state.settings.device_id);
        let platform = self.platform.read().unwrap().clone();
        let (apps, seen) =
            crumpet_fetch_accounts::sync::new_here(&state, others, &self.catalog().active_sources(), &platform);
        if seen.is_empty() {
            return false;
        }
        let count = apps.len();
        self.update_state(ui, |state| {
            state.synced.extend(seen);
            state.favourites.extend(apps);
        });
        if count > 0 {
            self.refresh(ui);
            self.toast(
                ui,
                &format!(
                    "{} from your other devices are in your favourites. Install them all from there.",
                    plural(count, "app")
                ),
                false,
            );
        }
        count > 0
    }

    /// Read a list of apps from the downloads folder: one Crumpet Market saved on another
    /// device, or `winget export`'s file from a Windows computer (saved under the same
    /// name). Its apps become favourites here, each as this device has it, not library
    /// entries: they are not installed here yet ("Install them all" does that).
    pub fn bring_in_app_list(&self, ui: &AppWindow) {
        let file = self.downloads_folder().join(APP_LIST);
        let bilbys = self.downloads_folder().join(BILBYS_APP_LIST);
        let file = if !file.exists() && bilbys.exists() { bilbys } else { file };
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(_) => {
                return self.toast(
                    ui,
                    &format!("There is no list to bring in. Put the saved file at {}", file.display()),
                    true,
                )
            }
        };
        let Some(wanted) = crumpet_fetch_accounts::bundle::read(&text) else {
            return self.toast(ui, "That file is not a list of apps saved by Crumpet Market or by winget.", true);
        };
        let platform = self.platform.read().unwrap().clone();
        let here = crumpet_fetch_accounts::bundle::for_here(wanted, &self.catalog().active_sources(), &platform);
        let mut added = 0;
        self.update_state(ui, |state| {
            for app in here.apps {
                // What is already here, installed or marked, stays as it is.
                if state.installed(&app.id).is_none() && !state.is_favourite(&app.id) {
                    state.favourites.push(app);
                    added += 1;
                }
            }
        });
        self.refresh(ui);
        let mut said = match added {
            0 => "Everything on that list is already here.".to_string(),
            n => {
                format!("{} from your list are now in your favourites. Install them all from there.", plural(n, "app"))
            }
        };
        if !here.missing.is_empty() {
            said = format!("{said} No version for this device: {}.", here.missing.join(", "));
        }
        self.toast(ui, &said, !here.missing.is_empty() && added == 0);
    }

    /// Choose the folder downloads go to, with the system's own dialog.
    pub fn choose_downloads(&self, ui: &AppWindow) {
        match (self.picker)(&self.downloads_folder()) {
            Picked::Folder(folder) => self.set_downloads(ui, &folder.display().to_string()),
            Picked::Cancelled => {}
            Picked::NoDialog => self.toast(
                ui,
                "This system has no folder chooser Crumpet Market can call. Type the folder's path instead.",
                true,
            ),
        }
    }

    /// Set the folder downloads go to. Empty goes back to the usual one. A folder
    /// that cannot be made or written to is refused, with the reason.
    pub fn set_downloads(&self, ui: &AppWindow, path: &str) {
        let path = path.trim();
        if !path.is_empty() {
            let folder = PathBuf::from(path);
            let usable = folder.is_absolute()
                && std::fs::create_dir_all(&folder).is_ok()
                && std::fs::write(folder.join(".crumpet-write-test"), b"").is_ok();
            let _ = std::fs::remove_file(folder.join(".crumpet-write-test"));
            if !usable {
                self.toast(
                    ui,
                    "That folder cannot be used: it must be a full path that this account can write to.",
                    true,
                );
                return;
            }
        }
        let path = path.to_string();
        self.update_state(ui, |state| state.settings.downloads_dir = path);
        self.refresh_settings(ui);
        self.toast(ui, &format!("Downloads now go to {}", self.downloads_folder().display()), false);
    }

    /// The layout in use, where the window is there to ask (a TV's otherwise, when
    /// the device is one).
    pub(crate) fn shell_now(&self) -> crate::Shell {
        match self.ui.upgrade() {
            Some(ui) => ui.get_effective(),
            None if self.platform.read().unwrap().form_factor == FormFactor::Tv => crate::Shell::Tv,
            None => crate::Shell::Desktop,
        }
    }

    /// Make one of the quiet sounds of moving about, unless they are switched off.
    pub fn play(&self, sound: sound::Sound) {
        self.music_touched();
        // Nothing of the store's own is heard over a video.
        if self.ui.upgrade().is_some_and(|ui| ui.global::<Store>().get_video_open()) {
            return;
        }
        if !self.state.lock().unwrap().settings.sounds_on(self.shell_now()) {
            return;
        }
        if let Some(heard) = &self.heard {
            heard(sound);
            return;
        }
        if !self.silent {
            #[cfg(not(target_os = "android"))]
            if self.music_press(sound) {
                return;
            }
            #[cfg(not(target_os = "android"))]
            self.player.get_or_init(sound::Player::start).play(sound);
            #[cfg(target_os = "android")]
            if let Some(java) = crate::android::java() {
                self.player.get_or_init(|| sound::Player::start(java)).play(sound);
            }
        }
    }

    /// Change a family or adult-content setting, asking first where that is called for.
    pub fn request_setting(self: &Arc<Self>, ui: &AppWindow, change: Change) {
        use crumpet_fetch::parental::{to_change_settings, Gate};
        let settings = self.state().settings;
        let has_pin = !settings.pin_hash.is_empty();
        // Switching something off, or asking for no more than is already allowed,
        // needs no PIN: only what lets more in does.
        let stricter = match &change {
            Change::FamilyMode(on) | Change::PinForInstalls(on) => *on,
            // A younger age hides more; no age, or an older one, lets more in.
            Change::FamilyAge(age) => *age > 0 && settings.family_age.is_none_or(|now| *age <= now),
            Change::AdultOnHome(on) | Change::AdultUncovered(on) | Change::AutoUpdate(on) => !on,
            Change::WindowsApps(on) => !on,
            Change::Source(_, on) | Change::Repository(_, on) | Change::Store(_, on) => !on,
            Change::AndroidApps(on) => !on,
            Change::ArchiveSearch(on, unstated) => {
                (!on || !settings.archive_off) && (!unstated || settings.archive_unstated)
            }
            // Another country's board may rate a game for younger children.
            Change::Country(_) => !(settings.family_mode && settings.family_age.is_some()),
            Change::SetUp(..)
            | Change::SetUpWinget
            | Change::SetPin
            | Change::RemovePin
            | Change::AddPlugin(_)
            | Change::AddStore(_)
            | Change::SharedPlugin(_)
            | Change::OpenStore(_)
            | Change::ConnectQbittorrent(..)
            | Change::ConnectIndexers(..) => false,
        };
        if to_change_settings(has_pin, stricter) == Gate::Pin {
            // (What goes in is named: it may have been asked for on an app's page.)
            let goes_in = match &change {
                Change::SetUp(helper, _) => Some(self.first_for(*helper).name),
                Change::SetUpWinget => Some("winget".to_string()), // (not shown)
                _ => None,
            };
            if let Some(name) = goes_in {
                return self.ask_for_a_source(ui, &name, Guarded::Setting(change));
            }
            self.ask(ui, 2, "Enter the PIN", "The PIN guards these settings.", Guarded::Setting(change));
            return;
        }
        // Without a PIN, asking for adult things on the home page is itself the
        // question of being an adult.
        if change == Change::AdultUncovered(true) && !settings.adult_confirmed {
            let text = "This shows things meant for adults as they are, with nothing covered. Are you 18 or over?";
            self.ask(ui, 1, "Adult content", text, Guarded::Setting(change));
            return;
        }
        if change == Change::AdultOnHome(true) && !settings.adult_confirmed {
            let text = "This shows things meant for adults on the home page, covered until chosen. Are you 18 or over?";
            self.ask(ui, 1, "Adult content", text, Guarded::Setting(change));
            return;
        }
        self.apply_setting(ui, change);
    }

    /// At the start: the settings file was not what it should be, and what became of it.
    pub(crate) fn say_how_settings_opened(&self, ui: &AppWindow, opened: &crate::state::Opened) {
        use crate::state::Opened;
        match opened {
            Opened::Read | Opened::Fresh => {}
            Opened::SetAside(aside) => self.toast(
                ui,
                &format!(
                    "Your settings file was damaged, so Crumpet Market started afresh. The old one is kept as {}.",
                    aside.display()
                ),
                true,
            ),
            Opened::Unreadable(why) => self.toast(
                ui,
                &format!("Crumpet Market could not read your settings file ({why}). Nothing will be saved until it can, so that your library and settings in it are not lost."),
                true,
            ),
        }
    }

    /// At the start: the file with Family mode and the PIN could not be read. What
    /// stands in for it is Crumpet Market's own copy, or Family mode where there is none.
    pub(crate) fn say_family_was_unread(&self, ui: &AppWindow) {
        let family = self.state().settings.family();
        let said = match family.family_mode && !family.has_pin() {
            true => "Your Family mode settings could not be read. Family mode is on, and there is no PIN. Set them again in Settings.",
            false => "Your Family mode settings could not be read, so Crumpet Market went back to its own copy of them. Look at them in Settings.",
        };
        self.toast(ui, said, true);
    }

    /// Switch one of the places apps come from on or off.
    pub(crate) fn set_source(self: &Arc<Self>, ui: &AppWindow, name: &str, on: bool) {
        self.update_state(ui, |state| {
            state.settings.disabled_sources.retain(|n| n != name);
            if !on {
                state.settings.disabled_sources.push(name.to_string());
            }
        });
        // F-Droid is nothing without Android apps, so switching it on is asking for them.
        if on && source_named(name).is_some_and(|kind| self.waits_for_android(kind)) {
            return self.set_android_apps(ui, true);
        }
        // What is listed depends on it: build the catalog again and redraw.
        self.rebuild_catalog();
        self.lists_changed(ui);
        self.refresh(ui);
        self.refresh_settings(ui);
    }

    /// Can Windows programs be set up to run here? On the real device, what it needs is
    /// looked for; a stand-in for another says so by offering them at the start.
    pub(crate) fn windows_possible(&self) -> bool {
        match self.real_device {
            true => self.platform.read().unwrap().could_run_windows(),
            false => self.windows_stand_in,
        }
    }

    /// Offer Windows programs where Python was all they lacked and it is here by now: it
    /// may have gone in for something else. True where that is so.
    pub(crate) fn offer_windows_now(self: &Arc<Self>, ui: &AppWindow) -> bool {
        if !self.lacked_python || self.state().settings.hide_windows_apps {
            return false;
        }
        {
            let mut platform = self.platform.write().unwrap();
            if platform.runs_windows() || !platform.could_run_windows() {
                return false;
            }
            platform.offer_windows(true);
        }
        self.offers_changed(ui);
        true
    }

    /// Offer Windows programs on this Linux, or stop.
    fn set_windows_apps(self: &Arc<Self>, ui: &AppWindow, on: bool) {
        if !self.windows_possible() {
            return;
        }
        self.update_state(ui, |state| state.settings.hide_windows_apps = !on);
        self.offer_windows_apps(on);
        self.windows_apps_switched(ui);
        self.offers_changed(ui);
    }

    /// Go by the switch for Windows apps, as it now is.
    fn offer_windows_apps(&self, on: bool) {
        let mut platform = self.platform.write().unwrap();
        match (self.real_device, platform.linux.as_mut()) {
            (true, _) => platform.offer_windows(on),
            (false, Some(linux)) => linux.windows = on,
            (false, None) => {}
        }
    }

    pub(crate) fn apply_setting(self: &Arc<Self>, ui: &AppWindow, change: Change) {
        match change {
            Change::AddPlugin(from) => return self.add_torrent_plugin(ui, &from),
            Change::AddStore(address) => return self.look_at_store(ui, &address),
            Change::Store(id, on) => return self.switch_store(ui, &id, on),
            Change::SharedPlugin(id) => return self.add_shared_plugin(ui, &id),
            Change::OpenStore(file) => return self.open_store_file(ui, &file),
            Change::Repository(id, on) => return self.switch_repository(ui, &id, on),
            Change::ConnectQbittorrent(address, name, password) => {
                return self.connect_qbittorrent(ui, &address, &name, &password)
            }
            Change::ConnectIndexers(address, key) => return self.connect_indexers(ui, &address, &key),
            Change::Source(name, on) => return self.set_source(ui, &name, on),
            Change::AndroidApps(on) => return self.set_android_apps(ui, on),
            Change::ArchiveSearch(on, unstated) => return self.set_archive_search(ui, on, unstated),
            Change::SetUp(helper, page) => return self.set_up(ui, helper, page),
            Change::SetUpWinget => return self.set_up_winget(ui),
            Change::Country(code) => return self.country_chosen(ui, &code),
            Change::WindowsApps(on) => return self.set_windows_apps(ui, on),
            Change::SetPin => {
                *self.pending.lock().unwrap() = None;
                let store = ui.global::<Store>();
                store.set_gate_title(l("Choose a PIN"));
                store.set_gate_text(
                    l("Four digits. It will be asked for to change these settings, to open adult content and to add places apps come from."),
                );
                store.set_gate_error(SharedString::new());
                store.set_gate(3);
                return;
            }
            Change::RemovePin => {
                self.update_state(ui, |state| {
                    let mut family = state.settings.family();
                    family.remove_pin();
                    state.settings.set_family(family);
                });
                self.adult_unlocked.store(false, Ordering::SeqCst);
                self.toast(ui, "The PIN is removed", false);
            }
            Change::FamilyMode(on) => {
                self.update_state(ui, |state| state.settings.family_mode = on);
                let said = if on { "Family mode is on: nothing for adults is shown" } else { "Family mode is off" };
                self.toast(ui, said, false);
            }
            Change::FamilyAge(age) => {
                self.update_state(ui, |state| state.settings.family_age = Some(age).filter(|age| *age > 0));
            }
            Change::AdultOnHome(on) => {
                self.update_state(ui, |state| {
                    state.settings.adult_on_home = on;
                    state.settings.adult_confirmed |= on;
                });
            }
            Change::AdultUncovered(on) => {
                self.update_state(ui, |state| {
                    state.settings.adult_uncovered = on;
                    state.settings.adult_confirmed |= on;
                });
            }
            Change::AutoUpdate(on) => {
                self.update_state(ui, |state| state.settings.auto_update = on);
                self.refresh_settings(ui);
                if on {
                    // Start now with whatever is waiting.
                    self.offered.store(false, Ordering::SeqCst);
                    self.check_everything(ui);
                }
                return;
            }
            Change::PinForInstalls(on) => {
                if on && self.state().settings.pin_hash.is_empty() {
                    self.toast(ui, "Set a PIN first.", true);
                } else {
                    self.update_state(ui, |state| state.settings.pin_for_installs = on);
                }
            }
        }
        self.show_what_may_be_shown(ui);
    }

    /// What is listed depends on Family mode and what is chosen for adults' things:
    /// build the catalog again and redraw.
    pub(crate) fn show_what_may_be_shown(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let open = store.get_details_open().then(|| store.get_app().id.to_string()).filter(|id| !id.is_empty());
        self.rebuild_catalog();
        // (The app whose review Home shows may be one that is hidden now.)
        *self.home_review.lock().unwrap() = None;
        self.home_review_tried.lock().unwrap().clear();
        self.found_again(ui);
        self.lists_changed(ui);
        self.refresh_settings(ui);
        self.refresh(ui);
        self.community_may_be_shown(ui);
        self.listening_may_be_shown(ui);
        // So does an app's open page: put away, and opened again if it may be.
        if let Some(id) = open {
            self.close_details(ui);
            self.choose_source(ui, &id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::platform::PRESETS;

    /// Nothing Crumpet Fetch can find on a device is held back: every source has its page.
    #[test]
    fn every_source_of_a_device_is_asked_as_it_comes() {
        let root = std::env::temp_dir().join(format!("crumpet-all-asked-{}", std::process::id()));
        let dirs = Dirs {
            downloads: root.join("downloads"),
            applications: root.join("applications"),
            menu: root.join("menu"),
            flatpak: root.join("flatpak"),
            elevate: root.join("elevate"),
            terminal: None,
            flatpak_roots: Vec::new(),
            programs: Vec::new(),
            cache: root.join("cache"),
            config: root.join("config"),
            desktop: None,
        };
        let asked_on = |preset: &str| {
            let platform = Platform::preset(preset).unwrap();
            make_catalog(&platform, false, false, &Default::default(), "", &dirs).active_sources()
        };
        use SourceKind::*;
        for (preset, kinds) in [
            ("linux-x64-arch", vec![AddOns, Extensions, Server, HuggingFace, Homebrew, AppImageHub, Fonts]),
            ("linux-x64-debian", vec![DebGet]),
            ("windows-x64", vec![Scoop]),
            ("android-arm64", vec![Obtainium]),
        ] {
            let asked = asked_on(preset);
            for kind in kinds {
                assert!(asked.contains(&kind), "{preset}: {kind:?} is not in {asked:?}");
            }
        }
        assert!(PRESETS.iter().all(|preset| !asked_on(preset).is_empty()));
        let _ = std::fs::remove_dir_all(root);
    }
}
