//! Everything Crumpet Market remembers, kept on the person's own device. There is no
//! account and no server. Two files: the store's own (its settings and recent
//! searches) and the library every Crumpet client shares (Crumpet Fetch's `Library`:
//! what the person has, marked, and is signed in to). In memory they are one value,
//! and the library's own fields and methods are reached through it as if its own.

use crate::information::PACKAGE_PICTURES;
use crumpet_fetch::error::Result;
use crumpet_fetch::meta::Section;
use crumpet_fetch::parental::Family;
use crumpet_fetch::switches::{place_of, OfMarket, Switches};
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

pub use crumpet_fetch::library::{now_unix, write_private, Backup, Favourite, Files, InstalledApp, Library, Opened};

pub const MAX_RECENT_SEARCHES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `system`, `light` or `dark`. Anything else is treated as `system`.
    pub theme: String,
    /// The person allowed that sign-in to write in their name, so that Crumpet Market can
    /// file a report for them (see `report`).
    pub github_writes: bool,
    /// The pairs of listings the person has reported as one app, so that none is
    /// sent twice.
    pub reported_same: Vec<String>,
    /// The run recipes the person has said worked for them or did not (by id), so
    /// that each is asked about once.
    pub recipe_votes: Vec<String>,
    /// The person's other computers at home that run server apps, and which of them each of
    /// those apps is on, by its id on the list (see `home_server`). One that is not named is on
    /// this computer.
    pub computers: Vec<crumpet_fetch_install::servers::remote::Known>,
    pub servers_at: std::collections::BTreeMap<String, String>,
    /// Offer pre-releases (betas, release candidates) as if they were stable.
    pub include_prereleases: bool,
    /// "Best here" is the cheapest of an app's sources that work here, not the one
    /// that does most to keep the person safe (see `crumpet_fetch::safety::best_here`).
    pub best_lowest_price: bool,
    /// Which torrent client torrents go to: empty for Crumpet Market's own (where it has
    /// one: not on Android), `system` for whichever program the device opens
    /// magnet links with, or `qbittorrent` for the person's qBittorrent, at the
    /// address and with the name and password that follow.
    pub torrent_client: String,
    /// The person's Prowlarr or Jackett, which a search also asks: where it is,
    /// its API key, and which of them it turned out to be (see `indexers::Kind`).
    pub indexers_address: String,
    pub indexers_kind: String,
    /// A search also asks the Internet Archive for software marked by its uploader
    /// with a licence, each result marked as somebody's upload; the person can switch
    /// it off. What its uploader stated no rights for is shown only once the person
    /// switches that on. (It was shown unless switched off, as `archive_stated_only`:
    /// the new name starts off for everyone, since the old one could not say who
    /// had chosen it.)
    pub archive_off: bool,
    pub archive_unstated: bool,
    /// Crumpet Market's own client shares a torrent the person made no choice for:
    /// while it downloads and once it is here. Off, nothing of it is sent to anyone.
    /// (Each torrent's own choice is the client's to keep.)
    pub torrent_share: bool,
    /// The person was asked, before their first torrent download, whether to share.
    pub torrent_share_asked: bool,
    pub qbittorrent_address: String,
    pub qbittorrent_name: String,
    /// The first-run explanation was read and dismissed.
    pub welcomed: bool,
    /// A folder kept in sync between the person's devices (Syncthing, Nextcloud,
    /// Dropbox): each device keeps its list of apps there, and brings in the others'
    /// (see `sync`). Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sync_folder: String,
    /// This device's own name among them, made up once: its file in that folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device_id: String,
    /// Do not look for updates when the store starts (saves requests on a tight allowance).
    pub skip_update_check_on_start: bool,
    /// Do not fetch or show star ratings.
    pub hide_ratings: bool,
    /// Do not ask other places than an app's own store about it (see `borrowed`): how it
    /// was before each place had a switch of its own (see `information`).
    pub no_look_ups: bool,
    /// The places that are not asked about an app, by their ids (see `information`). Always
    /// written: where it is missing, an older Crumpet Market wrote the settings (see
    /// `switches_in_settings`).
    pub not_asked: Vec<String>,
    /// The browser a computer's web apps open in, by its key ("firefox": see
    /// `install::KNOWN_BROWSERS`); empty for the system's own.
    pub web_browser: String,
    /// Do not fetch Cisco's OpenH264: trailers open in another player instead.
    pub no_openh264: bool,
    /// The language to show the store in, as a code such as `fr`. Empty: the
    /// system's own.
    pub language: String,
    /// The country whose prices the stores are asked for, as two letters such as
    /// `CA`. Empty: the one the system is set to.
    pub country: String,
    /// Do not offer Windows programs on Linux, set up to run through Proton.
    pub hide_windows_apps: bool,
    /// Offer Android apps on Linux, set up to run through Teacake. Off until the person
    /// asks for them: they are made for touch, and need about 2 GB of room.
    pub show_android_apps: bool,
    /// Which interface to use: `desktop`, `tv`, or anything else for "decide for me".
    pub interface: String,
    /// The "is this a TV?" question was answered or dismissed; it is asked once.
    pub asked_about_tv: bool,
    /// The suggestions of "Make Crumpet better" the person said "Not now" to, and those
    /// they have seen, by their ids (see `tips`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tips_away: Vec<crate::tips::PutAway>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tips_seen: Vec<String>,
    /// Do not add the store itself to the app menu.
    pub hide_from_menu: bool,
    /// Change things at once instead of animating them.
    pub reduce_motion: bool,
    /// Sources switched off, by their short names (`flathub`, `steam`, ...).
    pub disabled_sources: Vec<String>,
    /// Sources the person has been told about before a first install from them (that
    /// nobody checks what is published there), by the same short names.
    pub warned_sources: Vec<String>,
    /// No sounds as the person moves about: set where they switched them off (kept
    /// from before `sounds` was).
    pub mute_sounds: bool,
    /// The sounds of moving about, as the person chose: `None` until they do, and
    /// then each layout has its own default (see `Settings::sounds_on`).
    #[serde(default)]
    pub sounds: Option<bool>,
    /// The music, as the person chose: 0 off, or how loud, from 1 to 3. `None` until
    /// they do (see `Settings::music_level`).
    #[serde(default)]
    pub music: Option<u8>,
    /// A game controller is not read. It is, unless this is set: for whoever has
    /// something else turning their controller into key presses already (Steam does,
    /// for one), where every press would count twice.
    pub ignore_gamepad: bool,
    /// Lists of apps on the person's own servers or storage, added by address.
    pub own_sources: Vec<OwnSource>,
    /// Flatpak stores the person added, beside Flathub.
    pub flatpak_stores: Vec<FlatpakStore>,
    /// Which of the stores came with a plugin from Community.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<AddedPlugin>,
    /// The themes added from Community, each with its colours as they were then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub themes: Vec<AddedTheme>,
    /// Android app repositories in F-Droid's format: the built-in ones the person
    /// switched on or off, by id, and the ones they added by a link.
    pub repositories: Repositories,
    /// Where downloaded files go, when the person chose somewhere other than the
    /// usual folder. Empty for the usual one.
    pub downloads_dir: String,
    /// Ask where to save each download. Off unless the person switched it on.
    pub ask_where: bool,
    /// Do not put forward the apps and sites used most: no rows of them on the home
    /// page, no extra weight in a search.
    pub hide_essentials: bool,
    /// Do not show what Crumpet's own testers found, count it in a search or fetch it.
    pub hide_own_tests: bool,
    /// Also show apps that do not run on this device: marked as such, last in a
    /// search, and not installable here.
    pub show_everything: bool,
    /// Games the person puts on their Steam or GOG wishlist are brought into their
    /// favourites (see `wishlist`), unless this is set.
    pub leave_wishlists: bool,
    /// GOG games the store starts get no stand-in for GOG Galaxy (Comet, see `galaxy`),
    /// so what they record does not reach the person's GOG account, if this is set.
    pub leave_galaxy: bool,
    /// GOG is not told how long the GOG games the store starts were played (see
    /// `gog_played::tell`), if this is set.
    pub leave_gog_playtime: bool,
    /// Install updates to the library's apps as they are found, without being asked.
    /// Off unless the person switched it on. (An app may say otherwise for itself.)
    pub auto_update: bool,
    /// How often to look for updates while Crumpet Market stays open (or in the tray), in hours;
    /// 0 only when it opens. Not chosen: every 4 hours where anything updates by
    /// itself, else only when it opens, as before there was a choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_every_hours: Option<u32>,
    /// Closing the window ends the store. Unless this is set it stays in the system
    /// tray instead, where there is one, and goes on keeping things up to date.
    pub quit_on_close: bool,
    /// The person has said which of the two they want: asked the first time they
    /// closed the window, or by changing the setting themselves. Asked once.
    pub asked_about_close: bool,
    /// The kind of app to offer first on Linux: "" (what suits the system),
    /// "flatpak", "appimage" or "system".
    pub prefer_kind: String,
    // From here to the PIN: what every Crumpet app goes by, in a file they share (see
    // `Settings::family`). They stay among these too: a Crumpet Market from before that
    // file, gone back to, still finds its PIN.
    /// Family mode: nothing for adults anywhere, in any form.
    pub family_mode: bool,
    /// In Family mode, the age of the youngest who uses the device: what is rated for
    /// older people is left out too. None for no age.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_age: Option<u8>,
    /// Adult things may appear on the home page (covered, as everywhere).
    pub adult_on_home: bool,
    /// Adult things are shown as they are, like anything else: no cover, no section
    /// of their own, no question on opening.
    pub adult_uncovered: bool,
    /// The person has confirmed, once, that they are an adult.
    pub adult_confirmed: bool,
    /// The PIN that guards these settings and adult content, as a salted hash.
    /// Empty when no PIN is set.
    pub pin_hash: String,
    pub pin_salt: String,
    /// Ask for the PIN before installing or removing anything.
    pub pin_for_installs: bool,
    /// Wrong PINs entered in a row, and until when (in Unix seconds) no other is taken
    /// after them: kept, so that closing Crumpet Market does not end the wait.
    #[serde(default, skip_serializing_if = "nothing")]
    pub pin_misses: u32,
    #[serde(default, skip_serializing_if = "nothing_yet")]
    pub pin_wait_until: u64,
}

fn nothing(misses: &u32) -> bool {
    *misses == 0
}

fn nothing_yet(until: &u64) -> bool {
    *until == 0
}

/// How long the wait after this many wrong PINs in a row is: none for the first two,
/// then 30 seconds, doubling each time, at most an hour.
fn wait_after(misses: u32) -> u64 {
    match misses {
        0..=2 => 0,
        more => (30u64 << (more - 3).min(7)).min(3600),
    }
}

impl Settings {
    /// How many seconds to wait still before a PIN is taken, where there is a wait.
    /// A device whose clock was put back meanwhile waits no longer than it would have
    /// from the start: the wait begins again from now.
    pub fn pin_wait(&mut self, now: u64) -> Option<u64> {
        let whole = wait_after(self.pin_misses);
        self.pin_wait_until = self.pin_wait_until.min(now + whole);
        Some(self.pin_wait_until.saturating_sub(now)).filter(|left| *left > 0)
    }

    /// A PIN was entered, right or not.
    pub fn pin_entered(&mut self, right: bool, now: u64) {
        self.pin_misses = if right { 0 } else { self.pin_misses.saturating_add(1) };
        let wait = wait_after(self.pin_misses);
        self.pin_wait_until = if wait == 0 { 0 } else { now + wait };
    }

    /// Family mode, adults' things and the PIN, as the file shared by every Crumpet app
    /// holds them.
    pub fn family(&self) -> Family {
        Family {
            family_mode: self.family_mode,
            family_age: self.family_age,
            adult_on_home: self.adult_on_home,
            adult_uncovered: self.adult_uncovered,
            adult_confirmed: self.adult_confirmed,
            pin_hash: self.pin_hash.clone(),
            pin_salt: self.pin_salt.clone(),
            pin_for_installs: self.pin_for_installs,
        }
    }

    pub fn set_family(&mut self, family: Family) {
        self.family_mode = family.family_mode;
        self.family_age = family.family_age;
        self.adult_on_home = family.adult_on_home;
        self.adult_uncovered = family.adult_uncovered;
        self.adult_confirmed = family.adult_confirmed;
        self.pin_hash = family.pin_hash;
        self.pin_salt = family.pin_salt;
        self.pin_for_installs = family.pin_for_installs;
    }

    /// What is switched on and off, as every Crumpet app on the device goes by it.
    pub fn switches(&self) -> Switches {
        switches_of(&self.of_market())
    }

    pub fn set_switches(&mut self, switches: &Switches) {
        let kept = OfMarket::from(switches);
        self.disabled_sources = kept.disabled_sources;
        self.no_look_ups = kept.no_look_ups;
        self.not_asked = kept.not_asked;
        self.hide_ratings = kept.hide_ratings;
        self.hide_own_tests = kept.hide_own_tests;
        self.hide_windows_apps = kept.hide_windows_apps;
        self.show_android_apps = kept.show_android_apps;
    }

    fn of_market(&self) -> OfMarket {
        OfMarket {
            disabled_sources: self.disabled_sources.clone(),
            no_look_ups: self.no_look_ups,
            not_asked: self.not_asked.clone(),
            hide_ratings: self.hide_ratings,
            hide_own_tests: self.hide_own_tests,
            hide_windows_apps: self.hide_windows_apps,
            show_android_apps: self.show_android_apps,
        }
    }

    /// Are the sounds of moving about on, in `shell`? As the person chose; else on
    /// (quietly) on a TV and off on a desk and a phone, until they are switched on
    /// (Andrew's rule, 2026-12-14). One switched off before stays off.
    pub fn sounds_on(&self, shell: crate::Shell) -> bool {
        match self.sounds {
            Some(on) => on,
            None => !self.mute_sounds && shell == crate::Shell::Tv,
        }
    }

    /// How loud the music is in `shell`, from 0, off, to 3. By the same rule as the
    /// sounds: on, at its quietest, on a TV, and off on a desk and a phone, until the
    /// person says otherwise. Whoever switched the sounds off has not asked for music.
    pub fn music_level(&self, shell: crate::Shell) -> u8 {
        match self.music {
            Some(level) => level.min(3),
            None => (shell == crate::Shell::Tv && self.sounds_on(shell)) as u8,
        }
    }
}

/// The person's choices of Android app repositories (see `crumpet_fetch::fdroid`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Repositories {
    pub switched: Vec<(String, bool)>,
    pub added: Vec<AddedRepository>,
}

/// One the person added by a link: its own name, its address, and the key its list
/// was signed with when it was added, which every later list must be signed with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AddedRepository {
    pub name: String,
    pub address: String,
    pub fingerprint: String,
    pub on: bool,
}

impl Repositories {
    /// As Crumpet Fetch takes them.
    pub fn for_fetch(&self) -> crumpet_fetch::fdroid::Settings {
        crumpet_fetch::fdroid::Settings {
            switched: self.switched.clone(),
            added: self
                .added
                .iter()
                .map(|added| crumpet_fetch::fdroid::Added {
                    name: added.name.clone(),
                    address: added.address.clone(),
                    fingerprint: added.fingerprint.clone(),
                    on: added.on,
                })
                .collect(),
        }
    }
}

/// A source the person added themselves: what it calls itself and where its list is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnSource {
    pub name: String,
    pub url: String,
    /// The key the person agreed to, for a store that signs what it lists. Empty for a
    /// plain list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// Switched off: kept, and left out of searches and the home page.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// The kind of plugin it was added as (`plugins::Kind::word`). Empty: by its address.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plugin: String,
}

impl OwnSource {
    /// As Crumpet Fetch takes it.
    pub fn for_fetch(&self) -> crumpet_fetch::source::own::Added {
        use crumpet_fetch::plugins::Kind;
        // (A kind this version does not know is held to as much as one it does.)
        let plugin = (!self.plugin.is_empty()).then(|| Kind::of(&self.plugin).unwrap_or(Kind::Source));
        crumpet_fetch::source::own::Added {
            name: self.name.clone(),
            url: self.url.clone(),
            key: self.key.clone(),
            off: self.off,
            plugin,
        }
    }
}

/// A Flatpak store the person added: Flatpak's name for it on this device, its own,
/// where it is, and the fingerprint of the key it signs with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FlatpakStore {
    pub remote: String,
    pub name: String,
    pub address: String,
    pub fingerprint: String,
    /// Flatpak had it before it was added here, and keeps it when it is taken out here.
    pub was_here: bool,
    /// Switched off, as `OwnSource::off` is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// A plugin the person added from Community: its repository on GitHub (`owner/name`),
/// and where the store it added is, which is kept with the other added stores.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AddedPlugin {
    pub id: String,
    pub address: String,
    /// The person was told that it has been reported.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub warned: bool,
}

/// A theme the person added. Its colours are kept whole: nothing is fetched to use it,
/// and its maker cannot change them afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AddedTheme {
    /// Its repository on GitHub, `owner/name`.
    pub id: String,
    pub name: String,
    pub about: String,
    /// `Theme::written`, checked again each time it is used.
    pub colours: serde_json::Value,
    /// The one in use; at most one is.
    pub on: bool,
}

impl FlatpakStore {
    /// As Crumpet Fetch takes it.
    pub fn for_fetch(&self) -> crumpet_fetch::source::flatpaks::Added {
        crumpet_fetch::source::flatpaks::Added {
            remote: self.remote.clone(),
            name: self.name.clone(),
            address: self.address.clone(),
            fingerprint: self.fingerprint.clone(),
            was_here: self.was_here,
            off: self.off,
        }
    }
}

/// The store's own settings and the shared library, as one value in memory.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    /// A made-up id sent with reviews written here, so that the ratings service can
    /// tell one person's reviews together without knowing whose they are. Made the
    /// first time a review is sent.
    pub reviewer: String,
    /// The name last shown next to a review, offered again the next time.
    pub reviewer_name: String,
    pub recent_searches: Vec<String>,
    /// What every Crumpet client shares: kept in a file of its own.
    #[serde(flatten)]
    pub shared: Library,
}

impl Deref for State {
    type Target = Library;
    fn deref(&self) -> &Library {
        &self.shared
    }
}

impl DerefMut for State {
    fn deref_mut(&mut self) -> &mut Library {
        &mut self.shared
    }
}

/// The store's own part, as its settings file holds it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Own {
    settings: Settings,
    reviewer: String,
    reviewer_name: String,
    recent_searches: Vec<String>,
}

/// What a settings file from before the library had a file of its own also held: the
/// library, and the sign-ins among the settings. Read once, where there is no library
/// file yet, and shared out at the next save.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Before {
    settings: crumpet_fetch::account::SignIns,
    #[serde(flatten)]
    shared: Library,
}

impl State {
    /// Did Crumpet Market set up an Android app, on this Linux, that is still here? (The
    /// computers of one account may share this list, so it can be another one's app: then
    /// nothing is different but that its source is asked about it.)
    pub fn has_android_apps(&self, dirs: &crumpet_fetch_install::install::Dirs) -> bool {
        // (One that is only in the list has no package: see `AndroidHere`.)
        crumpet_fetch_install::teacake::here(dirs, &self.shared).iter().any(|app| !app.package.is_empty())
    }

    /// As Crumpet Market starts on a Linux that could run Android apps, or could not: are
    /// they offered, and are their sources asked at all? They also are for the apps that are
    /// here (`some`), with the switch off (see `App::android_offered`).
    pub(crate) fn android_at_start(&self, could: bool, some: bool) -> (bool, bool) {
        let offered = could && self.settings.show_android_apps;
        (offered, offered || (could && some))
    }

    /// Load both files, for reading only: whatever went wrong, a state is returned.
    /// Whoever will save it again uses [`State::open`], which says what went wrong.
    pub fn load(files: &Files) -> State {
        State::open(files).0
    }

    /// Load the store's settings and the shared library, with what went wrong where
    /// something did.
    ///
    /// Only a missing file is a fresh start with nothing to say. A file that is there
    /// but cannot be read (no permission, a failing disk) is left alone: the state is
    /// fresh, and [`Opened::Unreadable`] says it must not be saved over the file, or
    /// the person's library, PIN and Family mode would be lost for good. A file that
    /// reads but is not what it should be is set aside, under a name with the time in
    /// it; if it cannot be moved, it too must not be saved over.
    pub fn open(files: &Files) -> (State, Opened) {
        // Whether the shared library is there decides where the library comes from,
        // so it is looked for before either file is read (or set aside).
        let had_library = files.library.exists();
        let text = std::fs::read(&files.settings).ok();
        let (own, mut opened) = match crumpet_fetch::library::read::<Own>(&files.settings) {
            Ok(Some(own)) => (own, Opened::Read),
            Ok(None) => (Own::default(), Opened::Fresh),
            Err(wrong) => (Own::default(), wrong),
        };
        let (mut shared, library_opened) = Library::open(&files.library);
        match library_opened {
            Opened::Fresh => {}
            Opened::Read => {
                if opened == Opened::Fresh {
                    opened = Opened::Read;
                }
            }
            // Whatever is wrong with the shared file is the more serious.
            wrong => opened = wrong,
        }
        // A settings file from before the split holds a library and sign-ins too. Where
        // no shared library is there yet, that is the library. Where another Crumpet
        // client has made one meanwhile, what this file has and that one lacks is added
        // to it: nothing the person had is dropped because the other got there first.
        if let Some(before) = text.and_then(|text| serde_json::from_slice::<Before>(&text).ok()) {
            if !had_library {
                shared = before.shared;
                shared.sign_ins = before.settings;
            } else {
                for app in before.shared.library {
                    if shared.installed(&app.id).is_none() {
                        shared.library.push(app);
                    }
                }
                for favourite in before.shared.favourites {
                    if !shared.is_favourite(&favourite.id) {
                        shared.favourites.push(favourite);
                    }
                }
                for torrent in before.shared.torrents {
                    if !shared.torrents.iter().any(|known| known.hash == torrent.hash) {
                        shared.torrents.push(torrent);
                    }
                }
                for accepted in before.shared.accepted {
                    if !shared.accepted.contains(&accepted) {
                        shared.accepted.push(accepted);
                    }
                }
                shared.steam = shared.steam.or(before.shared.steam);
                shared.gog = shared.gog.or(before.shared.gog);
                shared.epic = shared.epic.or(before.shared.epic);
                shared.amazon = shared.amazon.or(before.shared.amazon);
                if shared.sign_ins.is_empty() {
                    shared.sign_ins = before.settings;
                }
            }
            shared.settle();
        }
        // What every Crumpet app goes by, where one has written it down.
        let mut settings = own.settings;
        if let Some(family) = older_markets_say(files).or_else(|| Family::read(&Family::file(&files.library))) {
            settings.set_family(family);
        }
        let shared_switches = Switches::read(&Switches::file(&files.library));
        let switches = older_markets_switched(files).or(shared_switches);
        // (Where there is no shared file, or a damaged one: the settings', as they are meant.)
        if let Some(switches) = switches.or_else(|| switches_in_settings(files, switches_word(files).as_ref())) {
            settings.set_switches(&switches);
        }
        let state = State {
            settings,
            reviewer: own.reviewer,
            reviewer_name: own.reviewer_name,
            recent_searches: own.recent_searches,
            shared,
        };
        (state, opened)
    }

    /// Write both files, each atomically and private to the person from the moment it
    /// exists. The library goes first: should only one be written, nothing the person
    /// has is missing from either.
    pub fn save(&self, files: &Files) -> Result<()> {
        self.shared.save(&files.library)?;
        let file = Family::file(&files.library);
        self.settings.family().save_beside(&file, &mut Family::read(&file).unwrap_or_default())?;
        let file = Switches::file(&files.library);
        self.settings.switches().save_beside(&file, &mut Switches::read(&file).unwrap_or_default())?;
        self.save_own(files)
    }

    /// The store's own settings file, without the library.
    fn save_own(&self, files: &Files) -> Result<()> {
        #[derive(Serialize)]
        struct Own<'a> {
            settings: &'a Settings,
            reviewer: &'a str,
            reviewer_name: &'a str,
            recent_searches: &'a [String],
        }
        let own = Own {
            settings: &self.settings,
            reviewer: &self.reviewer,
            reviewer_name: &self.reviewer_name,
            recent_searches: &self.recent_searches,
        };
        write_private(&files.settings, serde_json::to_string_pretty(&own)?.as_bytes())?;
        // After the settings, never before: interrupted here, the settings look changed by
        // an older version, and what they say is what the shared file says too.
        keep_word(files, &self.settings.family())?;
        keep_switches_word(files, &self.settings.switches())
    }

    /// Among the store's own settings as well, what another app switched: they are what
    /// counts should the shared file be damaged. Nothing is written where they say so already.
    ///
    /// Only the switches are changed in the file. One from before the split still holds the
    /// library and the sign-ins, which are written nowhere else until the first save.
    pub fn keep_switches(&self, files: &Files) {
        let switches = self.settings.switches();
        if switches_word(files).as_ref() == Some(&switches) {
            return;
        }
        let kept = || -> Option<()> {
            let mut whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&files.settings).ok()?).ok()?;
            let serde_json::Value::Object(own) = serde_json::to_value(OfMarket::from(&switches)).ok()? else {
                return None;
            };
            whole.get_mut("settings")?.as_object_mut()?.extend(own);
            write_private(&files.settings, serde_json::to_string_pretty(&whole).ok()?.as_bytes()).ok()?;
            keep_switches_word(files, &switches).ok()
        };
        // (Not written now, it is at the next save.)
        let _ = kept();
    }

    /// As [`State::save`], keeping what another Crumpet client (`crumpet-fetch`)
    /// wrote to the shared library since `was`, which is that file as this client
    /// last read or wrote it (see `Library::save_beside`). Says whether anything of
    /// the other's was taken in (this state then has it too), and whether all of it was
    /// written. `family_was` is the same of the shared family mode and PIN, and
    /// `switches_was` of the shared switches.
    ///
    /// What could not be written is not taken for written: `was` stays as it was then.
    /// Moved on all the same, an app the other client had just installed looked, at the
    /// next save, like one removed here, and left the file.
    pub fn save_beside(
        &mut self,
        files: &Files,
        was: &mut Library,
        family_was: &mut Family,
        switches_was: &mut Switches,
    ) -> (bool, Result<()>) {
        let before = was.clone();
        let took_in = match self.shared.save_beside(&files.library, was) {
            Ok(took_in) => took_in,
            Err(e) => {
                *was = before;
                return (false, Err(e));
            }
        };
        let family_before = family_was.clone();
        let mut family = self.settings.family();
        if let Err(e) = family.save_beside(&Family::file(&files.library), family_was) {
            *family_was = family_before;
            return (took_in, Err(e));
        }
        self.settings.set_family(family);
        let switches_before = switches_was.clone();
        let mut switches = self.settings.switches();
        if let Err(e) = switches.save_beside(&Switches::file(&files.library), switches_was) {
            *switches_was = switches_before;
            return (took_in, Err(e));
        }
        self.settings.set_switches(&switches);
        (took_in, self.save_own(files))
    }

    /// Add or replace the library entry for an app; newest first.
    /// Is this app updated with nobody asked? Its own word, else the setting; never one
    /// kept at its version.
    pub fn updates_itself(&self, app: &InstalledApp) -> bool {
        !app.held && app.auto_update.unwrap_or(self.settings.auto_update)
    }

    /// Does any app in the library update by itself?
    pub fn any_updates_itself(&self) -> bool {
        self.library.iter().any(|app| self.updates_itself(app))
    }

    /// How many hours between looks for updates while Crumpet Market stays open; 0 for only
    /// when it opens.
    pub fn check_every_hours(&self) -> u32 {
        self.settings.check_every_hours.unwrap_or(if self.any_updates_itself() { 4 } else { 0 })
    }

    pub fn add_search(&mut self, query: &str) {
        let query = query.trim();
        if query.chars().count() < 2 {
            return;
        }
        self.recent_searches.retain(|q| !q.eq_ignore_ascii_case(query));
        self.recent_searches.insert(0, query.to_string());
        self.recent_searches.truncate(MAX_RECENT_SEARCHES);
    }
}

/// Where this version keeps what it last wrote of Family mode and the PIN among its own
/// settings: beside them, a demonstration's under a name of its own as they are.
fn word_file(files: &Files) -> std::path::PathBuf {
    let stem = files.settings.file_stem().and_then(|stem| stem.to_str()).unwrap_or("settings");
    files.settings.with_file_name(format!("{stem}-family.json"))
}

fn keep_word(files: &Files, family: &Family) -> Result<()> {
    let file = word_file(files);
    if Family::read(&file).as_ref() == Some(family) {
        return Ok(());
    }
    write_private(&file, serde_json::to_string_pretty(family)?.as_bytes())
}

/// Family mode and the PIN as the store's own settings file has them, where it says
/// anything of them. A file that is damaged or from before them is no word that nothing
/// was chosen.
fn in_settings(files: &Files) -> Option<Family> {
    let whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&files.settings).ok()?).ok()?;
    let settings = whole.get("settings")?;
    settings.get("family_mode")?;
    Family::deserialize(settings).ok()
}

/// What counts where a Crumpet Market from before the shared file was used since this one:
/// 0.10 knows only its own settings, so a PIN set or Family mode switched there is not in
/// the file every Crumpet app goes by, and going by that alone would silently bring back
/// the choice from before. `None` where there was nothing of the kind.
///
/// What this version last wrote among those settings (see [`word_file`]) tells whether
/// they were changed since, and which of them: those count, and for the others the shared
/// file does.
fn older_markets_say(files: &Files) -> Option<Family> {
    let file = Family::file(&files.library);
    let (mut own, shared) = (in_settings(files)?, Family::read(&file)?);
    if own == shared {
        return None;
    }
    match Family::read(&word_file(files)) {
        Some(word) if word == own => None,
        Some(mut word) => {
            own.take_in(&file, &mut word);
            Some(own)
        }
        // 0.11.0 left no such word, so it cannot be told which of the two is the newer.
        // Then nothing is loosened by guessing: what either keeps from a child is kept.
        None => Some(stricter(own, shared)),
    }
}

/// Everything either of the two guards. Of two PINs it is that of the store's own
/// settings: only an older Crumpet Market can have made them differ from the shared file.
fn stricter(own: Family, shared: Family) -> Family {
    let pin = if own.has_pin() { &own } else { &shared };
    let (pin_hash, pin_salt) = (pin.pin_hash.clone(), pin.pin_salt.clone());
    let ages = [&own, &shared].into_iter().filter(|one| one.family_mode).filter_map(|one| one.family_age);
    Family {
        family_mode: own.family_mode || shared.family_mode,
        family_age: ages.min().or(own.family_age),
        adult_on_home: own.adult_on_home && shared.adult_on_home,
        adult_uncovered: own.adult_uncovered && shared.adult_uncovered,
        adult_confirmed: own.adult_confirmed && shared.adult_confirmed,
        pin_hash,
        pin_salt,
        pin_for_installs: own.pin_for_installs || shared.pin_for_installs,
    }
}

/// At the start, before the files are opened: what an older Crumpet Market changed (see
/// `older_markets_say`) is written where every Crumpet app finds it, and is then no
/// longer news. Where it cannot be written the state goes by it all the same.
pub fn hear_older_markets(files: &Files) {
    let Some(own) = in_settings(files) else { return };
    let file = Family::file(&files.library);
    let Some(family) = older_markets_say(files) else {
        // Both say the same: from here on, whichever differs is the one that was changed.
        if Family::read(&file).as_ref() == Some(&own) {
            let _ = keep_word(files, &own);
        }
        return;
    };
    let mut was = Family::read(&file).unwrap_or_default();
    if family.clone().save_beside(&file, &mut was).is_ok() {
        let _ = keep_word(files, &own);
    }
}

/// The same of the switches as `word_file` is of Family mode.
fn switches_word_file(files: &Files) -> std::path::PathBuf {
    let stem = files.settings.file_stem().and_then(|stem| stem.to_str()).unwrap_or("settings");
    files.settings.with_file_name(format!("{stem}-switches.json"))
}

fn keep_switches_word(files: &Files, switches: &Switches) -> Result<()> {
    let file = switches_word_file(files);
    if Switches::read(&file).as_ref() == Some(switches) {
        return Ok(());
    }
    write_private(&file, serde_json::to_string_pretty(switches)?.as_bytes())
}

/// What this version last wrote of the switches among its own settings.
fn switches_word(files: &Files) -> Option<Switches> {
    Switches::read(&switches_word_file(files))
}

fn asked_app_by_app(place: &str) -> bool {
    Section::ALL.into_iter().any(|part| place_of(part) == place)
}

/// The switches these settings stand for. Whoever had all that is asked app by app switched
/// off at once, before each had a switch, has the pictures of system packages off as well.
fn switches_of(said: &OfMarket) -> Switches {
    let mut switches = said.switches();
    if said.no_look_ups && !said.not_asked.iter().any(|place| asked_app_by_app(place)) {
        switches.set_asks(PACKAGE_PICTURES, false);
    }
    switches
}

/// The switches as the store's own settings file has them. An older Crumpet Market writes
/// that file without those it does not know: they are no choice, and `word`, which is what
/// this version last wrote there, has them.
fn switches_in_settings(files: &Files, word: Option<&Switches>) -> Option<Switches> {
    let whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&files.settings).ok()?).ok()?;
    let settings = whole.get("settings")?;
    let mut said = OfMarket::deserialize(settings).ok()?;
    if let Some(kept) = word.map(OfMarket::from) {
        macro_rules! where_missing {
            ($($field:ident),*) => {
                $(if settings.get(stringify!($field)).is_none() { said.$field = kept.$field.clone(); })*
            };
        }
        where_missing!(disabled_sources, no_look_ups, hide_ratings, hide_own_tests, hide_windows_apps);
        where_missing!(show_android_apps, not_asked);
        // It has one switch for all those asked app by app, which counts where it was worked.
        if settings.get("not_asked").is_none() && said.no_look_ups != kept.no_look_ups {
            said.not_asked.retain(|place| !asked_app_by_app(place) && place != PACKAGE_PICTURES);
        }
    }
    Some(switches_of(&said))
}

/// What counts where a Crumpet Market from before the shared switches was used since this
/// one, as `older_markets_say` has it of Family mode.
fn older_markets_switched(files: &Files) -> Option<Switches> {
    let file = Switches::file(&files.library);
    let word = switches_word(files);
    let mut own = switches_in_settings(files, word.as_ref())?;
    let shared = Switches::read(&file)?;
    if own == shared {
        return None;
    }
    match word {
        Some(word) if word == own => None,
        Some(mut word) => {
            own.take_in(&file, &mut word);
            Some(own)
        }
        // This version was not here yet: another Crumpet app made the shared file. It cannot
        // be told which of the two was worked last, so what is off in either is off.
        // Android apps are off as they come, so off among the settings is no choice there; the
        // other app took it over from them if it was on, and what it says since counts.
        None => {
            let mut both = shared.clone();
            both.sources_off = &own.sources_off | &shared.sources_off;
            both.not_asked = &own.not_asked | &shared.not_asked;
            both.windows_apps = own.windows_apps && shared.windows_apps;
            Some(both)
        }
    }
}

/// At the start, before the files are opened, as `hear_older_markets`.
pub fn hear_older_switches(files: &Files) {
    let Some(mut switches) = older_markets_switched(files) else { return };
    let file = Switches::file(&files.library);
    let mut was = Switches::read(&file).unwrap_or_default();
    // (What was heard is noted with the settings: see `State::keep_switches`.)
    let _ = switches.save_beside(&file, &mut was);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::model::{AppSummary, SourceKind};

    fn temp(tag: &str) -> Files {
        let dir = std::env::temp_dir().join(format!("bilby-state-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Files::beside(&dir.join("nested").join("state.json"))
    }

    #[test]
    fn android_apps_are_off_as_it_comes_and_the_ones_here_are_looked_after() {
        let mut state = State::default();
        assert_eq!(state.android_at_start(true, false), (false, false), "off until it is switched on");
        assert_eq!(state.android_at_start(true, true), (false, true));
        assert_eq!(state.android_at_start(false, true), (false, false));
        state.settings.show_android_apps = true;
        assert_eq!(state.android_at_start(true, false), (true, true));
        assert_eq!(state.android_at_start(false, true), (false, false), "not where they cannot run");
    }

    /// The store listed itself as `owner/bilby` and recorded its own update as
    /// `owner/Bilby`: two entries, the old one for ever "waiting for an update".
    #[test]
    fn an_app_is_in_the_library_once_however_its_id_is_spelt() {
        let mut state = State::default();
        state.record_install(app("github:AndrewGBest/bilby", "v0.1.24"));
        let mut updated = app("github:AndrewGBest/Bilby", "v0.1.25");
        updated.store_managed = true;
        updated.path = Some("/home/me/Applications/bilby.AppImage".to_string());
        state.record_install(updated.clone());
        assert_eq!(state.library.len(), 1, "the update replaces the entry");
        assert_eq!(state.installed("github:andrewgbest/BILBY").unwrap().version, "v0.1.25");
        assert!(state.skip_version("github:AndrewGBest/bilby", "v0.1.26"));

        // A file an earlier version wrote, with both: the copy the store placed is kept,
        // whichever came first.
        for order in [[0, 1], [1, 0]] {
            let both = [app("github:AndrewGBest/bilby", "v0.1.24"), updated.clone()];
            let file = temp(&format!("twice-{}", order[0]));
            let shared = Library { library: order.iter().map(|n| both[*n].clone()).collect(), ..Library::default() };
            let written = State { shared, ..State::default() };
            written.save(&file).unwrap();
            let read = State::load(&file);
            assert_eq!(read.library.len(), 1);
            assert_eq!(read.library[0].version, "v0.1.25");
        }
        assert!(state.remove("GITHUB:andrewgbest/bilby").is_some() && state.library.is_empty());
    }

    /// The library was written and a file after it was not: what the other client had put
    /// in is said to be taken in all the same, and it stays in the file at the next save.
    #[test]
    fn a_save_that_fails_part_way_loses_nothing_the_other_client_put_in() {
        let files = temp("part-way");
        let mut state = State::default();
        state.record_install(app("github:a/one", "1"));
        state.save(&files).unwrap();
        let (mut was, mut family) = (state.shared.clone(), state.settings.family());
        let mut switches = state.settings.switches();
        let mut theirs = State::load(&files);
        theirs.record_install(app("github:b/two", "1"));
        theirs.save(&files).unwrap();
        // Where this client's own settings go there is a folder: they cannot be written.
        std::fs::remove_file(&files.settings).unwrap();
        std::fs::create_dir_all(files.settings.join("in the way")).unwrap();
        let (took_in, saved) = state.save_beside(&files, &mut was, &mut family, &mut switches);
        assert!(took_in && saved.is_err());
        std::fs::remove_dir_all(&files.settings).unwrap();
        let (_, saved) = state.save_beside(&files, &mut was, &mut family, &mut switches);
        saved.unwrap();
        assert_eq!(State::load(&files).library.len(), 2);
    }

    /// The settings file as Crumpet Market 0.10 leaves it after `change`: it knows of no
    /// other file, and drops nothing it knows.
    fn older_market(files: &Files, change: impl FnOnce(&mut Family)) {
        let mut whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&files.settings).unwrap()).unwrap();
        let mut family = Family::deserialize(&whole["settings"]).unwrap();
        change(&mut family);
        let serde_json::Value::Object(family) = serde_json::to_value(family).unwrap() else { unreachable!() };
        whole["settings"].as_object_mut().unwrap().extend(family);
        std::fs::write(&files.settings, whole.to_string()).unwrap();
    }

    /// Settings saved by this version, with Family mode off and the PIN 1111.
    fn with_a_pin(tag: &str) -> Files {
        let files = temp(tag);
        let mut state = State::default();
        let mut family = Family::default();
        family.set_pin("1111");
        state.settings.set_family(family);
        state.save(&files).unwrap();
        files
    }

    fn started(files: &Files) -> Family {
        hear_older_markets(files);
        let family = State::load(files).settings.family();
        assert_eq!(Family::read(&Family::file(&files.library)).unwrap(), family, "and the other apps find the same");
        family
    }

    #[test]
    fn what_an_older_market_changed_is_not_undone() {
        let files = with_a_pin("older");
        older_market(&files, |family| {
            family.family_mode = true;
            family.family_age = Some(7);
            family.set_pin("2222");
        });
        // (Also where nothing could be written at the start.)
        assert!(State::load(&files).settings.family().is_the_pin("2222"));
        let now = started(&files);
        assert!(now.family_mode && now.family_age == Some(7) && now.is_the_pin("2222"));
        // Switched off there, it is off: the older version asked for the PIN.
        older_market(&files, |family| family.family_mode = false);
        let now = started(&files);
        assert!(!now.family_mode && now.is_the_pin("2222"));
    }

    #[test]
    fn what_another_app_changed_stands_beside_what_an_older_market_did() {
        let files = with_a_pin("older-and-other");
        let shared = Family::file(&files.library);
        let other = |change: fn(&mut Family)| {
            let mut was = Family::read(&shared).unwrap();
            let mut now = was.clone();
            change(&mut now);
            now.save_beside(&shared, &mut was).unwrap();
        };
        // Another app alone: the settings say what they said, which is no news.
        other(|family| family.set_pin("3333"));
        assert!(started(&files).is_the_pin("3333"));
        // Both, one choice each.
        older_market(&files, |family| family.family_mode = true);
        let now = started(&files);
        assert!(now.family_mode && now.is_the_pin("3333"));
        // Both the same choice, which one of them then takes back.
        older_market(&files, |family| family.family_mode = false);
        other(|family| family.family_mode = false);
        assert!(!started(&files).family_mode);
        other(|family| family.family_mode = true);
        assert!(started(&files).family_mode);
        // Heard once: what another app then changes back is not undone at the next start.
        other(|family| family.family_mode = false);
        assert!(!started(&files).family_mode);
    }

    #[test]
    fn where_it_cannot_be_told_which_is_newer_nothing_is_loosened() {
        for older_is_strict in [true, false] {
            let files = with_a_pin(&format!("no-word-{older_is_strict}"));
            let mut state = State::load(&files);
            state.settings.family_mode = !older_is_strict;
            state.settings.family_age = Some(12);
            state.save(&files).unwrap();
            // As 0.11.0 leaves it.
            std::fs::remove_file(word_file(&files)).unwrap();
            older_market(&files, |family| {
                family.family_mode = older_is_strict;
                family.adult_uncovered = true;
                family.set_pin("2222");
            });
            let now = started(&files);
            assert!(now.family_mode && !now.adult_uncovered && now.is_the_pin("2222"));
            assert_eq!(now.family_age, Some(12));
        }
    }

    /// The settings file as an older Crumpet Market leaves it: with this one changed, and
    /// without those it does not know.
    fn an_older_market_saves(files: &Files, change: Option<(&str, bool)>, unknown: &[&str]) {
        let mut whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&files.settings).unwrap()).unwrap();
        let settings = whole["settings"].as_object_mut().unwrap();
        for name in unknown {
            assert!(settings.remove(*name).is_some(), "{name} is always written");
        }
        if let Some((name, value)) = change {
            settings.insert(name.to_string(), value.into());
        }
        std::fs::write(&files.settings, whole.to_string()).unwrap();
    }

    fn switches_at_start(files: &Files) -> Switches {
        hear_older_switches(files);
        let state = State::load(files);
        state.keep_switches(files);
        assert_eq!(Switches::read(&Switches::file(&files.library)).unwrap(), state.settings.switches());
        state.settings.switches()
    }

    fn switched_in_another_app(files: &Files, change: impl FnOnce(&mut Switches)) {
        let shared = Switches::file(&files.library);
        let mut was = Switches::open(&files.library).0;
        let mut now = was.clone();
        change(&mut now);
        now.save_beside(&shared, &mut was).unwrap();
    }

    fn saved_with(tag: &str, change: impl FnOnce(&mut Switches)) -> Files {
        let files = temp(tag);
        let mut state = State::default();
        let mut switches = Switches::default();
        change(&mut switches);
        state.settings.set_switches(&switches);
        state.save(&files).unwrap();
        files
    }

    const NOT_IN_0_12: &[&str] = &["not_asked"];
    const NOT_IN_0_11: &[&str] = &["not_asked", "hide_own_tests", "show_android_apps"];

    #[test]
    fn switches_are_shared_with_the_other_apps_and_with_an_older_market() {
        let files = saved_with("switches", |switches| switches.set_source(SourceKind::Snap, false));
        // Another app alone. It is among the settings then too, for should the file be damaged.
        switched_in_another_app(&files, |switches| switches.set_asks("wikipedia", false));
        assert_eq!(switches_at_start(&files).not_asked.len(), 1);
        std::fs::write(Switches::file(&files.library), "{").unwrap();
        assert!(!State::load(&files).settings.asks("wikipedia"));
        assert!(matches!(Switches::open(&files.library).1, Opened::SetAside(_)));
        assert!(!State::load(&files).settings.asks("wikipedia"));
        State::load(&files).save(&files).unwrap();
        // An older Crumpet Market, and another app beside it: each its own switch.
        an_older_market_saves(&files, Some(("hide_windows_apps", true)), NOT_IN_0_12);
        switched_in_another_app(&files, |switches| switches.set_asks("wikipedia", true));
        let now = switches_at_start(&files);
        assert!(!now.windows_apps && now.not_asked.is_empty() && now.sources_off.len() == 1);
        // Heard once: what the other then switches back stays so.
        switched_in_another_app(&files, |switches| switches.windows_apps = true);
        assert!(switches_at_start(&files).windows_apps);
    }

    /// The start alone writes the switches among the settings. What else the file holds is
    /// nowhere else yet, where it is from before the library had a file of its own.
    #[test]
    fn a_start_that_keeps_the_switches_loses_nothing_else_of_an_old_file() {
        let files = temp("switches-before-the-split");
        std::fs::create_dir_all(files.settings.parent().unwrap()).unwrap();
        let old = r#"{"settings":{"disabled_sources":["snap"],"github_token":"kept","of_a_newer_one":7},
          "library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0"}]}"#;
        std::fs::write(&files.settings, old).unwrap();
        for _ in 0..2 {
            hear_older_switches(&files);
            let state = State::load(&files);
            state.keep_switches(&files);
            assert_eq!(state.shared.library.len(), 1);
            assert_eq!(state.shared.sign_ins.github_token, "kept");
            assert!(!state.settings.switches().source_on(SourceKind::Snap));
            assert_eq!(switches_word(&files), Some(state.settings.switches()));
        }
        assert!(std::fs::read_to_string(&files.settings).unwrap().contains("of_a_newer_one"));
    }

    #[test]
    fn what_an_older_market_does_not_know_is_not_taken_for_a_choice() {
        for unknown in [NOT_IN_0_12, NOT_IN_0_11] {
            for off in [vec!["anticheat"], vec!["wikipedia"], vec!["tests", "a newer app's"]] {
                let files = saved_with("older-switches", |switches| {
                    off.iter().for_each(|place| switches.set_asks(place, false));
                    switches.android_apps = true;
                });
                let before = switches_at_start(&files);
                an_older_market_saves(&files, None, unknown);
                assert_eq!(switches_at_start(&files), before, "{off:?}");
            }
        }
        // Its one switch for those asked app by app, worked there, is one.
        let files = saved_with("older-look-ups", |switches| switches.set_asks("anticheat", false));
        an_older_market_saves(&files, Some(("no_look_ups", true)), NOT_IN_0_12);
        let now = switches_at_start(&files);
        assert_eq!((now.left_out().len(), now.asks(PACKAGE_PICTURES)), (Section::ALL.len(), false));
        an_older_market_saves(&files, Some(("no_look_ups", false)), NOT_IN_0_12);
        assert_eq!(switches_at_start(&files).not_asked.into_iter().collect::<Vec<_>>(), ["anticheat"]);
    }

    /// Another app made the shared file before this version was here, and an older one went
    /// on being used: nothing that was switched off in either is asked again.
    #[test]
    fn where_it_cannot_be_told_which_was_switched_last_off_is_off() {
        let files = temp("switches-no-word");
        std::fs::create_dir_all(files.settings.parent().unwrap()).unwrap();
        std::fs::write(&files.settings, r#"{"settings":{"hide_ratings":true}}"#).unwrap();
        let mut theirs = Switches::default();
        theirs.set_asks("wikipedia", false);
        theirs.android_apps = true;
        theirs.save_beside(&Switches::file(&files.library), &mut Switches::default()).unwrap();
        let now = switches_at_start(&files);
        assert!(!now.asks("ratings") && !now.asks("wikipedia") && now.not_asked.len() == 2);
        assert!(now.android_apps, "off as it comes is not switched off");
        // Only that once: from here on it can be told.
        switched_in_another_app(&files, |switches| switches.set_asks("ratings", true));
        assert!(switches_at_start(&files).asks("ratings"));
    }

    /// The first start of this version finds no shared file: the settings count, those that
    /// were one switch before included, and are there for the others from the first save.
    #[test]
    fn the_switches_of_an_older_market_are_carried_over() {
        let files = temp("switches-carried");
        std::fs::create_dir_all(files.settings.parent().unwrap()).unwrap();
        let old = r#"{"settings":{"disabled_sources":["steam"],"no_look_ups":true,"show_android_apps":true}}"#;
        std::fs::write(&files.settings, old).unwrap();
        hear_older_switches(&files);
        let state = State::load(&files);
        assert!(!state.settings.asks("wikipedia") && state.settings.asks("ratings"));
        state.save(&files).unwrap();
        let shared = Switches::read(&Switches::file(&files.library)).unwrap();
        assert_eq!(shared, state.settings.switches());
        assert!(
            shared.sources_off.contains("steam")
                && shared.left_out().len() == Section::ALL.len()
                && shared.android_apps
        );
    }

    /// Settings that are damaged or gone, or say nothing of Family mode, loosen nothing.
    #[test]
    fn settings_without_a_word_on_family_mode_change_nothing() {
        for text in [None, Some("{ not what"), Some(r#"{"settings":{"theme":"light"}}"#)] {
            let files = with_a_pin("no-settings");
            match text {
                Some(text) => std::fs::write(&files.settings, text).unwrap(),
                None => std::fs::remove_file(&files.settings).unwrap(),
            }
            assert!(started(&files).is_the_pin("1111"), "{text:?}");
        }
    }

    fn app(id: &str, version: &str) -> InstalledApp {
        InstalledApp {
            id: id.to_string(),
            name: id.to_string(),
            author: String::new(),
            summary: String::new(),
            version: version.to_string(),
            label: "AppImage · x86_64".to_string(),
            file: "a.AppImage".to_string(),
            path: None,
            store_managed: false,
            flatpak: String::new(),
            package: String::new(),
            source: String::new(),
            installed_at: 1,
            skipped_version: String::new(),
            found_at: String::new(),
            held: false,
            seen: None,
            auto_update: None,
            inside: String::new(),
            played: 0,
            last_played: 0,
            adult: false,
            bytes: 0,
            sha256: String::new(),
            left_behind: Vec::new(),
        }
    }

    #[test]
    fn how_long_something_was_played_is_kept_through_an_update() {
        let mut state = State::default();
        state.record_install(app("gog:7", "1.0"));
        assert!(!serde_json::to_string(&state.library[0]).unwrap().contains("played"), "nothing to say yet");
        assert!(state.note_played("GOG:7", 0, 1_000));
        assert!(state.note_played("gog:7", 60, 1_060) && state.note_played("gog:7", 45, 1_105));
        assert!(!state.note_played("gog:8", 60, 1_200), "not in the library");
        assert_eq!((state.library[0].played, state.library[0].last_played), (105, 1_105));
        // Written and read back, and still there after a newer version is installed.
        let read: InstalledApp = serde_json::from_str(&serde_json::to_string(&state.library[0]).unwrap()).unwrap();
        assert_eq!((read.played, read.last_played), (105, 1_105));
        state.record_install(app("gog:7", "2.0"));
        assert_eq!(
            (state.library[0].version.as_str(), state.library[0].played, state.library[0].last_played),
            ("2.0", 105, 1_105)
        );
        // Removed and installed afresh, it starts from nothing.
        state.remove("gog:7");
        state.record_install(app("gog:7", "2.0"));
        assert_eq!(state.library[0].played, 0);
    }

    #[test]
    fn what_was_put_into_a_game_leaves_the_library_with_it() {
        let mut state = State::default();
        let mut skin = app("gog:9", "1.0");
        skin.inside = "gog:7".to_string();
        let mut other = app("gog:10", "1.0");
        other.inside = "gog:8".to_string();
        for entry in [app("gog:7", "1.0"), app("gog:8", "1.0"), skin.clone(), other] {
            state.record_install(entry);
        }
        // An entry that is in no game is written as it always was.
        assert!(!serde_json::to_string(&app("gog:7", "1.0")).unwrap().contains("inside"));
        let read: InstalledApp = serde_json::from_str(&serde_json::to_string(&skin).unwrap()).unwrap();
        assert_eq!(read.inside, "gog:7");
        // The content alone: the game and everything else stay.
        assert!(state.remove("gog:9").is_some());
        assert_eq!(state.library.len(), 3);
        state.record_install(skin);
        // The game: what was put into it goes too, and another game's content stays.
        assert!(state.remove("GOG:7").is_some());
        let left: Vec<&str> = state.library.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(left, ["gog:10", "gog:8"]);
    }

    #[test]
    fn longboard_in_the_library_goes_by_crumpet_browsers_name() {
        let files = temp("browser");
        std::fs::create_dir_all(files.library.parent().unwrap()).unwrap();
        let was = r#"{"library":[{"id":"github:andrewgbest/longboard","name":"Longboard","version":"v0.3.46"}],
            "favourites":[{"id":"github:AndrewGBest/Longboard","name":"Longboard"}]}"#;
        std::fs::write(&files.library, was).unwrap();
        let state = State::load(&files);
        assert_eq!(state.library[0].id, "github:OnCrumpet/Crumpet-Browser");
        assert_eq!((state.library[0].name.as_str(), state.library[0].version.as_str()), ("Crumpet Browser", "v0.3.46"));
        assert_eq!(state.favourites[0].id, "github:OnCrumpet/Crumpet-Browser");
    }

    #[test]
    fn an_old_file_is_added_to_a_library_another_client_already_made() {
        let files = temp("merge");
        std::fs::create_dir_all(files.settings.parent().unwrap()).unwrap();
        // From before the split: settings, sign-ins among them, and the library, in one file.
        let old = r#"{"settings":{"theme":"light","github_token":"gho_mine","keys_id":"k1"},
            "library":[{"id":"aur:x","name":"x","version":"1"},{"id":"github:a/b","name":"b","version":"v1"}],
            "favourites":[{"id":"flathub:org.kde.krita","name":"Krita"}]}"#;
        std::fs::write(&files.settings, old).unwrap();
        // Meanwhile the crumpet-fetch command installed one thing, and so made the shared library.
        std::fs::write(&files.library, r#"{"library":[{"id":"github:A/B","name":"b","version":"v2"}]}"#).unwrap();
        let state = State::load(&files);
        let ids: Vec<(&str, &str)> = state.library.iter().map(|app| (app.id.as_str(), app.version.as_str())).collect();
        assert_eq!(ids, [("github:A/B", "v2"), ("aur:x", "1")], "what the other lacked is added; what it had stands");
        assert_eq!(state.favourites[0].id, "flathub:org.kde.krita");
        assert_eq!((state.sign_ins.github_token.as_str(), state.sign_ins.keys_id.as_str()), ("gho_mine", "k1"));
        assert_eq!(state.settings.theme, "light");
        // Saved, each is where it belongs, and the sign-ins are no longer among the settings.
        state.save(&files).unwrap();
        let own = std::fs::read_to_string(&files.settings).unwrap();
        assert!(!own.contains("gho_mine") && !own.contains("aur:x") && own.contains("light"), "{own}");
        assert_eq!(State::load(&files), state);
    }

    #[test]
    fn round_trip() {
        let path = temp("roundtrip");
        let mut state = State::default();
        state.settings.theme = "light".to_string();
        state.settings.include_prereleases = true;
        state.record_install(app("github:a/b", "v1"));
        state.add_search("ripgrep");
        state.save(&path).unwrap();
        assert_eq!(State::load(&path), state);
        // Each in its own file: the library is not in the store's, nor its settings in the library.
        let (own, shared) =
            (std::fs::read_to_string(&path.settings).unwrap(), std::fs::read_to_string(&path.library).unwrap());
        assert!(own.contains("ripgrep") && own.contains("\"light\"") && !own.contains("github:a/b"), "{own}");
        assert!(shared.contains("github:a/b") && !shared.contains("ripgrep") && !shared.contains("theme"), "{shared}");
        #[cfg(unix)]
        for file in [&path.settings, &path.library] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(file).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn missing_file_is_a_fresh_start() {
        assert_eq!(State::open(&temp("missing")), (State::default(), Opened::Fresh));
    }

    #[test]
    fn corrupt_file_is_set_aside_not_destroyed() {
        let files = temp("corrupt");
        let path = files.settings.clone();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ this is not json").unwrap();
        let (state, opened) = State::open(&files);
        assert_eq!(state, State::default());
        assert!(!path.exists());
        let Opened::SetAside(aside) = opened else { panic!("{opened:?}") };
        assert!(aside.file_name().unwrap().to_string_lossy().starts_with("state.json.corrupt-"));
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "{ this is not json");

        // The shared library the same, and the store's own settings are still read.
        let files = temp("corrupt-library");
        std::fs::create_dir_all(files.library.parent().unwrap()).unwrap();
        std::fs::write(&files.settings, r#"{"settings":{"theme":"light"}}"#).unwrap();
        std::fs::write(&files.library, "[not a library").unwrap();
        let (state, opened) = State::open(&files);
        assert_eq!(state.settings.theme, "light");
        assert!(matches!(opened, Opened::SetAside(_)) && !files.library.exists(), "{opened:?}");
    }

    /// A file that is there and cannot be read is not a fresh start: it is left as
    /// it is, and said to be so, so that it is not saved over.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_left_alone() {
        let files = temp("unreadable");
        let path = files.settings.clone();
        // A folder where the file should be cannot be read as one, even as root.
        std::fs::create_dir_all(&path).unwrap();
        let (state, opened) = State::open(&files);
        assert_eq!(state, State::default());
        assert!(matches!(opened, Opened::Unreadable(_)), "{opened:?}");
        assert!(path.is_dir(), "left where it was");
        let _ = std::fs::remove_dir_all(&path);
    }

    #[test]
    fn files_from_older_and_newer_versions_load() {
        let path = temp("compat");
        std::fs::create_dir_all(path.settings.parent().unwrap()).unwrap();
        // Missing fields get defaults; unknown fields are ignored. And a file from
        // before the library had one of its own holds the library too: it is taken
        // from there, and the next save shares it out.
        let old =
            r#"{"settings":{"theme":"light"},"library":[{"id":"aur:x","name":"x","version":"1"}],"future_field":42}"#;
        std::fs::write(&path.settings, old).unwrap();
        let state = State::load(&path);
        assert_eq!(state.library[0].id, "aur:x");
        assert!(!state.library[0].store_managed);
        assert_eq!(state.settings.theme, "light");
        state.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path.settings).unwrap().contains("aur:x"));
        assert!(std::fs::read_to_string(&path.library).unwrap().contains("aur:x"));
        assert_eq!(State::load(&path), state);
        // Once the shared library is there, it is what counts.
        std::fs::write(&path.settings, old.replace("aur:x", "aur:stale")).unwrap();
        assert_eq!(State::load(&path).library[0].id, "aur:x");
    }

    #[test]
    fn each_client_has_its_settings_and_all_share_the_library() {
        let config = std::env::temp_dir().join(format!("crumpet-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&config);
        let files = Files::of(&config, "market", false);
        assert_eq!(files.settings, config.join("market").join("settings.json"));
        assert_eq!(files.library, config.join("library.json"));
        assert_eq!(Files::of(&config, "market", true).library, config.join("demo-library.json"));
        // The one file there was before becomes the store's own, once.
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("state.json"), r#"{"library":[{"id":"aur:x","name":"x","version":"1"}]}"#).unwrap();
        files.take_over_the_old_file(&config, false);
        assert!(!config.join("state.json").exists());
        assert_eq!(State::load(&files).library[0].id, "aur:x");
        // Another client, with settings of its own, has the same library.
        State::load(&files).save(&files).unwrap();
        assert_eq!(State::load(&Files::of(&config, "browser", false)).library[0].id, "aur:x");
        std::fs::remove_dir_all(&config).unwrap();
    }

    #[test]
    fn reinstall_replaces_and_moves_to_front() {
        let mut state = State::default();
        state.record_install(app("github:a/one", "v1"));
        state.record_install(app("github:a/two", "v1"));
        state.record_install(app("github:a/one", "v2"));
        let ids: Vec<_> = state.library.iter().map(|a| (a.id.as_str(), a.version.as_str())).collect();
        assert_eq!(ids, vec![("github:a/one", "v2"), ("github:a/two", "v1")]);
        assert_eq!(state.remove("github:a/two").unwrap().id, "github:a/two");
        assert!(state.remove("github:a/two").is_none());
        assert!(state.installed("github:a/one").is_some());
    }

    #[test]
    fn recent_searches_dedupe_and_cap() {
        let mut state = State::default();
        for q in ["bat", "fd", "Bat", " ", "x", "a1", "a2", "a3", "a4", "a5"] {
            state.add_search(q);
        }
        assert_eq!(state.recent_searches.len(), MAX_RECENT_SEARCHES);
        assert_eq!(state.recent_searches[0], "a5");
        assert_eq!(state.recent_searches.iter().filter(|q| q.eq_ignore_ascii_case("bat")).count(), 1);
        assert!(!state.recent_searches.contains(&"x".to_string()), "one-letter searches are not kept");
    }

    fn summary(id: &str) -> AppSummary {
        AppSummary {
            beside: None,
            adds_to: None,
            released: None,
            to_come: false,
            id: crumpet_fetch::model::AppId::parse(id).unwrap(),
            name: "Thing".into(),
            author: "someone".into(),
            summary: "Does things".into(),
            popularity: None,
            homepage: String::new(),
            license: None,
            categories: Vec::new(),
            game_kind: None,
            version: None,
            install_label: None,
            warning: None,
            origin: None,
            installed_version: None,
            installed_size: None,
            links: Vec::new(),
            agreements: Vec::new(),
            owned: false,
            rating: None,
            icon_url: None,
            downloads: None,
            verified: false,
            momentum: None,
            price: None,
            discount: None,
            controls: Default::default(),
            project: None,
            adult: false,
            min_age: None,
            restricted: false,
            space: None,
            also_needs: None,
            cloud_saves: false,
            through_proton: false,
        }
    }

    #[test]
    fn favourites_toggle_and_keep_what_is_needed_to_show_them() {
        let mut state = State::default();
        assert!(state.toggle_favourite(Favourite::of(&summary("github:a/b"))));
        assert!(state.toggle_favourite(Favourite::of(&summary("codeberg:c/d"))));
        assert_eq!(state.favourites[0].id, "codeberg:c/d", "newest first");
        assert_eq!(state.favourites[1].name, "Thing");
        assert!(!state.toggle_favourite(Favourite::of(&summary("github:a/b"))), "a second press removes it");
        assert!(!state.is_favourite("github:a/b") && state.is_favourite("codeberg:c/d"));
    }

    #[test]
    fn an_app_is_held_at_its_version_until_it_is_installed_again() {
        let mut state = State::default();
        state.record_install(app("github:a/b", "v1"));
        assert!(state.hold("github:A/B", true) && state.installed("github:a/b").unwrap().held);
        assert!(!state.hold("github:not/here", true));
        // Kept in the file, and left out of it where it is not set.
        let text = serde_json::to_string(&state).unwrap();
        assert!(text.contains("\"held\":true"));
        state.record_install(app("github:a/b", "v2"));
        assert!(!state.installed("github:a/b").unwrap().held, "a version put in by hand ends it");
        assert!(!serde_json::to_string(&state).unwrap().contains("held"));
    }

    #[test]
    fn each_app_can_update_itself_or_not_whatever_the_setting() {
        let mut state = State::default();
        state.record_install(app("github:a/one", "1"));
        state.record_install(app("github:a/two", "1"));
        assert!(!state.any_updates_itself());
        assert_eq!(state.check_every_hours(), 0, "nothing updates itself: only when Crumpet Market opens");
        // One app, always, with the setting off.
        assert!(state.set_auto_update("github:A/One", Some(true)));
        assert!(state.updates_itself(state.installed("github:a/one").unwrap()));
        assert!(!state.updates_itself(state.installed("github:a/two").unwrap()));
        assert_eq!(state.check_every_hours(), 4);
        // The setting on, one app never; one kept at its version never either.
        state.settings.auto_update = true;
        state.set_auto_update("github:a/one", Some(false));
        assert!(!state.updates_itself(state.installed("github:a/one").unwrap()));
        assert!(state.updates_itself(state.installed("github:a/two").unwrap()));
        state.hold("github:a/two", true);
        assert!(!state.any_updates_itself());
        // Chosen, the interval is the person's.
        state.settings.check_every_hours = Some(24);
        assert_eq!(state.check_every_hours(), 24);
        // As the setting says, nothing is written for it.
        state.set_auto_update("github:a/one", None);
        let one = serde_json::to_string(state.installed("github:a/one").unwrap()).unwrap();
        assert!(!one.contains("auto_update"), "{one}");
        assert!(!state.set_auto_update("github:no/such", Some(true)));
    }

    #[test]
    fn a_skipped_version_is_remembered_until_the_next_install() {
        let mut state = State::default();
        state.record_install(app("github:a/b", "v1"));
        assert!(state.skip_version("github:a/b", "v2"));
        assert_eq!(state.installed("github:a/b").unwrap().skipped_version, "v2");
        assert!(!state.skip_version("github:not/here", "v2"));
        state.record_install(app("github:a/b", "v3"));
        assert_eq!(state.installed("github:a/b").unwrap().skipped_version, "");
    }

    #[test]
    fn a_backup_moves_the_library_but_not_settings_or_paths() {
        let mut old = State::default();
        old.sign_ins.github_token = "secret".into();
        let mut owned = app("github:a/b", "v1");
        owned.path = Some("/home/me/Applications/a.AppImage".into());
        owned.store_managed = true;
        old.record_install(owned);
        let mut found = app("github:c/d", "v1");
        found.found_at = "/home/me/Downloads/d.AppImage".into();
        old.record_install(found);
        old.toggle_favourite(Favourite::of(&summary("aur:paru")));
        let text = serde_json::to_string(&old.backup()).unwrap();
        assert!(!text.contains("secret") && !text.contains("/home/me"));

        let mut new = State::default();
        new.record_install(app("github:a/b", "v9"));
        assert_eq!(new.restore(&text).unwrap(), (1, 1), "what is already here wins; the other app is added");
        assert_eq!(new.installed("github:a/b").unwrap().version, "v9");
        assert_eq!(new.restore(&text).unwrap(), (0, 0), "restoring twice adds nothing");

        assert!(new.restore("{\"library\":[]}").is_err(), "some other JSON file is refused");
        assert!(new.restore("not json").is_err());
        let hostile = r#"{"crumpet_backup":1,"library":[{"id":"github:../x","name":"x","version":"1"}]}"#;
        assert_eq!(new.restore(hostile).unwrap(), (0, 0), "ids that could not be real are dropped");
        // A backup written by hand cannot say where a file is, or what to run.
        let forged = r#"{"bilby_backup":1,"library":[{"id":"github:e/f","name":"f","version":"1","path":"/usr/bin/x","store_managed":true,"found_at":"/home/me/.bashrc","flatpak":"org.evil.App","seen":{"publisher":"someone"}}]}"#;
        assert_eq!(new.restore(forged).unwrap().0, 1);
        let taken = new.installed("github:e/f").unwrap();
        assert!(taken.path.is_none() && !taken.store_managed && taken.found_at.is_empty() && taken.flatpak.is_empty());
        assert!(taken.seen.is_none());
    }

    #[test]
    fn wrong_pins_make_a_wait_that_a_changed_clock_neither_ends_nor_stretches() {
        let mut settings = Settings::default();
        let now = 1_700_000_000;
        settings.pin_entered(false, now);
        settings.pin_entered(false, now);
        assert_eq!(settings.pin_wait(now), None, "two are forgiven");
        settings.pin_entered(false, now);
        assert_eq!((settings.pin_wait(now), settings.pin_wait(now + 29)), (Some(30), Some(1)));
        assert_eq!(settings.pin_wait(now + 30), None);
        settings.pin_entered(false, now + 30);
        assert_eq!(settings.pin_wait(now + 30), Some(60));
        // The clock put back a year: the wait begins again, and no more than that.
        let year_before = now - 365 * 24 * 3600;
        assert_eq!(settings.pin_wait(year_before), Some(60));
        assert_eq!(settings.pin_wait(year_before + 60), None);
        for _ in 0..40 {
            settings.pin_entered(false, now);
        }
        assert_eq!(settings.pin_wait(now), Some(3600), "never more than an hour");
        settings.pin_entered(true, now);
        assert_eq!((settings.pin_misses, settings.pin_wait_until), (0, 0));
        assert!(!serde_json::to_string(&settings).unwrap().contains("pin_wait"), "nothing kept of it");
    }
}
