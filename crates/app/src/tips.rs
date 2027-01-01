//! "Make Crumpet better", its "For you" half: a few things that would make Crumpet
//! Market work better for the person, each with one button that does it. Worked out on
//! the device from what Crumpet Market already knows. Nothing is sent or asked of anyone.
//!
//! [`for_you`] decides, from what was noticed and what the person put away, and can be
//! tested by itself; the rest shows it. (Here and not in Crumpet Fetch: every one of
//! them is about a setting or a page of Crumpet Market's own.)

use crate::i18n;
use crate::state::now_unix;
use crate::text::l;
use crate::{App, AppCard, AppWindow, Change, Section, Shell, Store, Tip};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::SourceKind;
use crumpet_fetch::platform::{FormFactor, Os};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, SharedString};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The page's number (see `Store.page`).
pub(crate) const PAGE: i32 = 5;

/// How many are shown at once on the page. [Chosen: Andrew asked for a fuller page than the
/// four there were.]
const AT_ONCE: usize = 12;

/// How many of the first of them Home has, as small banners.
const ON_HOME: usize = 3;

/// How many of the plugins other people share are recommended by name.
const SHARED: usize = 2;

/// What the id of a shared plugin's suggestion starts with; its own id follows.
const PLUGIN: &str = "plugin:"; // (not shown)

/// How long "Not now" puts one away, in seconds: 30 days. [Chosen, not measured.]
const AWAY_FOR: u64 = 30 * 24 * 60 * 60;

/// How many times "Not now" is said before it means never.
const FOR_GOOD: u32 = 2;

/// What a suggestion is about, which its picture says (`Tip.kind`).
const ACCOUNT: i32 = 0;
const PLUGINS: i32 = 1;
const DEVICE: i32 = 2;
const MORE: i32 = 3;
/// (4 is the page of all of them.)
const LIKES: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Suggestion {
    Taste,
    GitHub,
    Updates,
    TvLayout,
    Steam,
    Gog,
    Epic,
    Flatpak,
    Flathub,
    Kernel,
    Keyring,
    Browser,
    Community,
    Multilib,
    Android,
    Sync,
    Family,
    Music,
}

/// What each is kept under in the settings, and pressed by.
const NAMED: [(Suggestion, &str); 18] = [
    (Suggestion::Taste, "taste"),         // (not shown)
    (Suggestion::GitHub, "github"),       // (not shown)
    (Suggestion::Updates, "updates"),     // (not shown)
    (Suggestion::TvLayout, "tv"),         // (not shown)
    (Suggestion::Steam, "steam"),         // (not shown)
    (Suggestion::Gog, "gog"),             // (not shown)
    (Suggestion::Epic, "epic"),           // (not shown)
    (Suggestion::Flatpak, "flatpak"),     // (not shown)
    (Suggestion::Flathub, "flathub"),     // (not shown)
    (Suggestion::Kernel, "kernel"),       // (not shown)
    (Suggestion::Keyring, "keyring"),     // (not shown)
    (Suggestion::Browser, "browser"),     // (not shown)
    (Suggestion::Community, "community"), // (not shown)
    (Suggestion::Multilib, "multilib"),   // (not shown)
    (Suggestion::Android, "android"),     // (not shown)
    (Suggestion::Sync, "sync"),           // (not shown)
    (Suggestion::Family, "family"),       // (not shown)
    (Suggestion::Music, "music"),         // (not shown)
];

impl Suggestion {
    fn id(self) -> &'static str {
        NAMED.iter().find(|(one, _)| *one == self).map(|(_, id)| *id).unwrap_or_default()
    }

    fn named(id: &str) -> Option<Suggestion> {
        NAMED.iter().find(|(_, known)| *known == id).map(|(one, _)| *one)
    }
}

/// One the person said "Not now" to: when they last did, and how often.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PutAway {
    pub tip: String,
    pub since: u64,
    pub times: u32,
}

impl PutAway {
    /// Still away at `now`? (Put away "in the future", by a clock that was since put
    /// right, is not: it would stay away for as long as the clock had been wrong.)
    fn is_away(&self, now: u64) -> bool {
        self.times >= FOR_GOOD || (self.since <= now && now - self.since < AWAY_FOR)
    }
}

/// What was noticed about this device and its settings.
#[derive(Debug, Clone, Default)]
pub(crate) struct Noticed {
    /// Nobody has said yet whether suggestions may go by what the person likes.
    pub taste: bool,
    /// GitHub is searched, and nobody is signed in to it.
    pub github_unsigned: bool,
    /// Few of the hour's requests to it are left.
    pub github_low: bool,
    /// Apps with an update waiting that would install by itself with the setting on. (Not
    /// one the person keeps as it is, or gave a choice of its own.)
    pub updates_by_hand: usize,
    /// A controller is attached to a computer with the desktop layout, and the question
    /// whether this is a TV was neither answered nor is on screen.
    pub controller: bool,
    /// The stores in use whose games run here, with nobody signed in: those with games of
    /// theirs on this device or among the favourites, and the others.
    pub played_unsigned: Vec<Suggestion>,
    pub other_unsigned: Vec<Suggestion>,
    /// What this device could have and has not, each a press away: more places apps come
    /// from, a second kernel to fall back on, a keyring for the sign-ins kept in a file.
    pub flatpak: bool,
    pub flathub: bool,
    pub multilib: bool,
    pub kernel: bool,
    pub keyring: bool,
    /// Android apps could be offered, and are not.
    pub android: bool,
    /// A TV that opens websites in Crumpet Browser, which is not here yet.
    pub browser: bool,
    /// Nothing of what other people share has been added.
    pub no_plugins: bool,
    /// A few apps are here, and the list of them is kept nowhere else.
    pub unsynced: bool,
    /// Neither Family mode nor a PIN.
    pub family: bool,
    /// A TV with the music off, which nobody chose.
    pub silent: bool,
}

/// What would help, what changes most first.
fn all(noticed: &Noticed) -> Vec<Suggestion> {
    let when = |helps: bool, one: Suggestion| helps.then_some(one);
    let first = [
        // (A question, asked once: it is out of the way as soon as it is answered.)
        when(noticed.taste, Suggestion::Taste),
        when(noticed.github_unsigned && noticed.github_low, Suggestion::GitHub),
        when(noticed.updates_by_hand > 0, Suggestion::Updates),
        when(noticed.controller, Suggestion::TvLayout),
        when(noticed.flatpak, Suggestion::Flatpak),
        when(noticed.flathub, Suggestion::Flathub),
    ];
    let then = [
        when(noticed.github_unsigned && !noticed.github_low, Suggestion::GitHub),
        when(noticed.browser, Suggestion::Browser),
        when(noticed.kernel, Suggestion::Kernel),
        when(noticed.keyring, Suggestion::Keyring),
        when(noticed.no_plugins, Suggestion::Community),
        when(noticed.multilib, Suggestion::Multilib),
    ];
    let last = [
        when(noticed.android, Suggestion::Android),
        when(noticed.unsynced, Suggestion::Sync),
        when(noticed.family, Suggestion::Family),
        when(noticed.silent, Suggestion::Music),
    ];
    (first.into_iter().flatten())
        .chain(noticed.played_unsigned.iter().copied())
        .chain(then.into_iter().flatten())
        .chain(noticed.other_unsigned.iter().copied())
        .chain(last.into_iter().flatten())
        .collect()
}

/// What to show, and how many more would be there had the person not put them away.
/// Those in `on_page` are being looked at: they keep their places, and what comes up
/// meanwhile goes under them, never where somebody is about to press.
pub(crate) fn for_you(noticed: &Noticed, away: &[PutAway], on_page: &[String], now: u64) -> (Vec<Suggestion>, usize) {
    let (hidden, mut shown): (Vec<_>, Vec<_>) =
        all(noticed).into_iter().partition(|one| away.iter().any(|put| put.tip == one.id() && put.is_away(now)));
    shown.sort_by_key(|one| on_page.iter().position(|id| id == one.id()).unwrap_or(usize::MAX));
    shown.truncate(AT_ONCE);
    (shown, hidden.len())
}

/// "Not now" was said to `id`.
fn put_away(away: &mut Vec<PutAway>, id: &str, now: u64) {
    match away.iter_mut().find(|put| put.tip == id) {
        Some(put) => {
            put.times = put.times.saturating_add(1);
            put.since = now;
        }
        None => away.push(PutAway { tip: id.to_string(), since: now, times: 1 }),
    }
}

impl App {
    fn notice(&self, ui: &AppWindow) -> Noticed {
        let store = ui.global::<Store>();
        let updates = self.updates.lock().unwrap().clone();
        let state = self.state.lock().unwrap();
        let settings = &state.settings;
        let used = |kind: SourceKind| !settings.disabled_sources.iter().any(|name| name == kind.prefix());
        let catalog = self.catalog();
        // (A token from the environment is a sign-in too, though none is kept.)
        let github_signed = !state.sign_ins.github_token.trim().is_empty() || catalog.http().github_signed_in();
        let elsewhere = self.elsewhere.read().unwrap();
        let has = |kind: SourceKind, program: &str| {
            let of_it = |id: &str| id.split_once(':').is_some_and(|(from, _)| from.eq_ignore_ascii_case(kind.prefix()));
            state.library.iter().any(|app| of_it(&app.id) || app.name.eq_ignore_ascii_case(program))
                || state.favourites.iter().any(|app| of_it(&app.id))
                || elsewhere.apps.iter().any(|(id, name)| of_it(id) || name.eq_ignore_ascii_case(program))
        };
        let platform = self.platform.read().unwrap();
        // Their libraries are of use where their games run.
        let plays = matches!(platform.os, Os::Windows | Os::MacOs | Os::Linux);
        // Each store's account: whether it can be signed in to here with nobody signed in, and
        // the program of its own whose being here says its games are played.
        use Suggestion::{Epic, Gog, Steam};
        let accounts = [
            (Steam, SourceKind::Steam, store.get_steam_available() && self.steam.read().unwrap().is_none(), "Steam"), // (not shown)
            (Gog, SourceKind::Gog, store.get_gog_available() && self.gog.read().unwrap().is_none(), "GOG GALAXY"), // (not shown)
            (
                Epic,
                SourceKind::Epic,
                store.get_epic_available() && self.epic.read().unwrap().is_none(),
                "Epic Games Launcher",
            ), // (not shown)
        ];
        let unsigned = accounts.into_iter().filter(|(_, kind, open, _)| plays && *open && used(*kind));
        let (played, other): (Vec<_>, Vec<_>) = unsigned.partition(|(_, kind, _, program)| has(*kind, program));
        let named = |of: Vec<(Suggestion, SourceKind, bool, &str)>| of.into_iter().map(|one| one.0).collect();
        let on_tv = store.get_shell() == Shell::Tv;
        let browser_here = |name: &str| name.eq_ignore_ascii_case("Crumpet Browser"); // (not shown)
        Noticed {
            taste: self.taste_unasked(settings.family_mode),
            github_unsigned: used(SourceKind::GitHub) && !github_signed,
            github_low: catalog.quota().is_some_and(|quota| {
                quota.resets_at > now_unix() && quota.remaining < quota.limit / 3
                // (as Crumpet Fetch has it)
            }),
            updates_by_hand: state
                .library
                .iter()
                .filter(|app| !settings.auto_update && app.auto_update.is_none() && !app.held)
                .filter(|app| matches!(updates.get(&app.id), Some(UpdateStatus::Available { .. })))
                .count(),
            controller: self.controller.load(Ordering::SeqCst)
                && !platform.handheld
                && platform.form_factor == FormFactor::Desktop
                && store.get_shell() != Shell::Tv
                && settings.interface.is_empty()
                && !settings.asked_about_tv
                && !store.get_ask_tv(),
            played_unsigned: named(played),
            other_unsigned: named(other),
            flatpak: store.get_can_set_up_flatpak(),
            flathub: store.get_can_turn_on_flathub(),
            multilib: store.get_can_turn_on_multilib(),
            kernel: !store.get_fallback_kernel().is_empty(),
            keyring: store.get_keys_in_file() && store.get_keyring_apps(),
            android: store.get_android_possible() && !store.get_android_apps(),
            browser: on_tv
                && platform.os == Os::Linux
                && platform.form_factor == FormFactor::Tv
                && !state.library.iter().any(|app| browser_here(&app.name))
                && !elsewhere.apps.iter().any(|(_, name)| browser_here(name)),
            no_plugins: settings.plugins.is_empty() && settings.themes.is_empty() && !settings.family_mode,
            unsynced: state.library.len() >= 3 && settings.sync_folder.is_empty(),
            family: !store.get_family_mode() && !store.get_has_pin(),
            silent: on_tv && settings.music.is_none() && store.get_music() == 0,
        }
    }

    /// Put the suggestions on their page, and how many are new since it was last looked
    /// at beside its name. Costs nothing but memory: called wherever what they rest on
    /// may have changed.
    pub(crate) fn show_tips(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let noticed = self.notice(ui);
        let (away, seen) = {
            let state = self.state.lock().unwrap();
            (state.settings.tips_away.clone(), state.settings.tips_seen.clone())
        };
        // While the page is open, what is on it is being looked at.
        let looking = store.get_page() == PAGE && !store.get_details_open();
        let on_page: Vec<String> = match looking {
            true => store.get_tips().iter().map(|tip| tip.id.to_string()).collect(),
            false => Vec::new(),
        };
        let (shown, hidden) = for_you(&noticed, &away, &on_page, now_unix());
        let mut tips: Vec<Tip> = shown.into_iter().map(|one| self.tip(one, &noticed)).collect();
        // Under them, the plugins other people share that most people like: once Community
        // was opened, as nothing is asked of anyone for this page.
        let (shared, away_too) = self.shared_tips(&store, &away);
        tips.extend(shared);
        let new = tips.iter().filter(|tip| !seen.iter().any(|id| *id == tip.id.as_str())).count();
        store.set_tips_new(if looking { 0 } else { new as i32 });
        store.set_tips_away((hidden + away_too) as i32);
        if let Some(made) = crate::models::put(store.get_tips(), tips) {
            store.set_tips(made);
        }
        if looking {
            self.tips_were_seen(ui);
        }
    }

    /// The plugins other people share that are recommended by name, most liked first, and
    /// how many of them were put away.
    fn shared_tips(&self, store: &Store, away: &[PutAway]) -> (Vec<Tip>, usize) {
        if store.get_family_mode() || store.get_community_state() != 2 {
            return (Vec::new(), 0);
        }
        let mut best: Vec<_> =
            store.get_community().iter().filter(|plugin| !plugin.added && plugin.stars > 0).collect();
        best.sort_by_key(|plugin| std::cmp::Reverse(plugin.stars));
        best.truncate(SHARED);
        let id = |plugin: &crate::CommunityRow| format!("{PLUGIN}{}", plugin.id);
        let is_away =
            |plugin: &crate::CommunityRow| away.iter().any(|put| put.tip == id(plugin) && put.is_away(now_unix()));
        let (hidden, shown): (Vec<_>, Vec<_>) = best.into_iter().partition(is_away);
        let tip = |plugin: crate::CommunityRow| Tip {
            id: id(&plugin).into(),
            // (Its maker's own words, in the language they were written in.)
            about: format!("{}  ·  {}", plugin.about, plugin.by).into(),
            title: plugin.name,
            action: l("Look at it"),
            kind: PLUGINS,
            no: SharedString::new(),
        };
        (shown.into_iter().map(tip).collect(), hidden.len())
    }

    /// Home's row of the first few of them, each a small banner, and on a TV the way to all.
    pub(crate) fn tips_row(&self, ui: &AppWindow) -> Option<Section> {
        // (As they are now, not as they were when the page was last made.)
        self.show_tips(ui);
        let store = ui.global::<Store>();
        let on_tv = store.get_shell() == Shell::Tv;
        let tips: Vec<Tip> = store.get_tips().iter().collect();
        // The question is there by itself until it is answered, with room for the whole of it.
        // (A TV says a tile's words above the row, and has both answers a press away.)
        let asks = !on_tv && tips.first().is_some_and(|tip| tip.id == Suggestion::Taste.id());
        let mut cards: Vec<AppCard> = (tips.iter().take(if asks { 1 } else { ON_HOME }))
            .map(|tip| AppCard {
                id: format!("{}{}", crate::cards::TIP_CARD, tip.id).into(),
                name: tip.title.clone(),
                summary: tip.about.clone(),
                // (A TV's tile leads to where both answers are, and answers nothing itself.)
                badge: if on_tv && tip.id == Suggestion::Taste.id() { l("Look at it") } else { tip.action.clone() },
                icon: crate::pictures::own_icon(),
                // Which picture it has (see `Tip.kind`).
                fit: tip.kind,
                ..Default::default()
            })
            .collect();
        if cards.is_empty() {
            return None;
        }
        if on_tv && tips.len() > cards.len() {
            cards.push(AppCard {
                id: crate::cards::TIP_CARD.into(),
                name: l(format!("See all {}", tips.len())),
                summary: l("Worked out on this device from what Crumpet Market already knows. Nothing is sent."),
                icon: crate::pictures::own_icon(),
                ..Default::default()
            });
        }
        Some(Section {
            title: l("Make Crumpet better"),
            apps: slint::ModelRc::new(slint::VecModel::from(cards)),
            look: 14,
            marked: asks,
            ..Default::default()
        })
    }

    fn tip(&self, one: Suggestion, noticed: &Noticed) -> Tip {
        let (title, about, action, kind): (SharedString, SharedString, SharedString, i32) = match one {
            Suggestion::Taste => (
                l("Suggest things you may like?"),
                l("It can go by what you like, have and play. That stays on this device: none of it is ever sent to us, and we make no money from your data. You can see, change and delete all of it in Settings."),
                l("Yes, suggest things"),
                LIKES,
            ),
            Suggestion::GitHub => {
                let mut about = i18n::tr("A search then checks up to 20 projects there instead of 5, and GitHub answers 5,000 requests an hour instead of 60. Crumpet Market asks for no access to your account.");
                if let Some(quota) = self.catalog().quota().filter(|_| noticed.github_low) {
                    about = format!("{about} {}", l(quota.describe(now_unix())));
                }
                (l("Sign in to GitHub"), about.into(), l("Sign in"), ACCOUNT)
            }
            Suggestion::Updates => (
                l("Update apps automatically"),
                l("Updates are waiting for you. Crumpet Market can install them as it finds them. Those that need your password or open an installer still wait for you in the Library."),
                l("Switch it on"),
                DEVICE,
            ),
            Suggestion::TvLayout => (
                l("A controller is connected"),
                l("There is a layout with large text for the sofa, which works entirely with a controller or a remote. To come back from it, open This TV at the top of its screen."),
                l("Use the TV layout"),
                DEVICE,
            ),
            Suggestion::Steam => (
                l("Sign in to Steam"),
                l("Games you already own are marked as yours instead of showing a price, with how long you have played them. Crumpet Market keeps that list on this device."),
                l("Sign in"),
                ACCOUNT,
            ),
            Suggestion::Gog => (
                l("Sign in to GOG"),
                l("Games you already own are marked as yours instead of showing a price. Crumpet Market keeps that list on this device."),
                l("Sign in"),
                ACCOUNT,
            ),
            Suggestion::Epic => (
                l("Sign in to Epic"),
                l("Your Epic games, the free ones you collected too, show up here to install and start. Your password goes to Epic alone."),
                l("Sign in"),
                ACCOUNT,
            ),
            Suggestion::Flatpak => (
                l("Add thousands of apps with Flatpak"),
                l("This system can run Flatpak apps and has no Flatpak yet. With it come the apps of Flathub, each kept apart from the rest of the system."),
                l("Set it up"),
                MORE,
            ),
            Suggestion::Flathub => (
                l("Switch on Flathub"),
                l("Flatpak is here without Flathub, the store most Flatpak apps are in. Switched on, its apps are searched and installed like any others."),
                l("Switch it on"),
                MORE,
            ),
            Suggestion::Kernel => (
                l("Keep a second kernel"),
                l("If an update ever stops this computer from starting, it can start from the second one. It takes a little room and nothing else."),
                l("Look at it"),
                DEVICE,
            ),
            Suggestion::Keyring => (
                l("Keep your sign-ins encrypted"),
                l("This system has no keyring, so your sign-ins are in a private file. A keyring keeps them encrypted and opens with your login."),
                l("Find a keyring app"),
                DEVICE,
            ),
            Suggestion::Browser => (
                l("Watch websites on this TV"),
                l("Crumpet Browser opens websites full screen and works with the remote. Signing in to a store on this TV uses it too."),
                l("Look at it"),
                MORE,
            ),
            Suggestion::Community => (
                l("See what other people made"),
                l("Plugins add places to get apps from, and themes change how Crumpet Market looks. Each says who made it before you add it."),
                l("Look around"),
                PLUGINS,
            ),
            Suggestion::Multilib => (
                l("Switch on the multilib repository"),
                l("Steam and other 32-bit programs come from this repository of Arch Linux's own. It is switched off on this system."),
                l("Switch it on"),
                MORE,
            ),
            Suggestion::Android => (
                l("Use Android apps here"),
                l("Free apps and games from F-Droid and from their makers, set up through Teacake and kept apart from your files. The first one needs up to about 650 MB of downloads."),
                l("Switch it on"),
                MORE,
            ),
            Suggestion::Sync => (
                l("Keep your list of apps safe"),
                l("In a folder you keep in sync, your list of apps is there for your next device, and each of your devices sees the others'."),
                l("Choose a folder"),
                DEVICE,
            ),
            Suggestion::Family => (
                l("Do children use this device?"),
                l("Family mode shows nothing for adults anywhere, and can leave out what is rated for older children. A PIN keeps it that way."),
                l("Set it up"),
                DEVICE,
            ),
            Suggestion::Music => (
                l("Soft music while you look about"),
                l("It steps back while something plays and is silent when another window is in front. It is fetched once, 8 MB."),
                l("Switch it on"),
                DEVICE,
            ),
        };
        let no = if one == Suggestion::Taste { l("No thanks") } else { SharedString::new() };
        Tip { id: one.id().into(), title, about, action, kind, no }
    }

    /// The page was opened: look again for a controller (one plugged in after the start),
    /// and note what is on the page as seen.
    pub fn open_tips(&self, ui: &AppWindow) {
        self.close_details(ui);
        self.look_for_controller();
        // Put in order first, and then open: from there on each keeps its place.
        self.show_tips(ui);
        ui.global::<Store>().set_page(PAGE);
        self.show_tips(ui);
    }

    fn tips_were_seen(&self, ui: &AppWindow) {
        let unseen: Vec<String> = {
            let state = self.state.lock().unwrap();
            let seen = &state.settings.tips_seen;
            let on_page = ui.global::<Store>().get_tips();
            on_page.iter().map(|tip| tip.id.to_string()).filter(|id| !seen.contains(id)).collect()
        };
        if !unseen.is_empty() {
            self.update_state(ui, |state| state.settings.tips_seen.extend(unseen));
        }
    }

    fn look_for_controller(&self) {
        let here =
            self.controller_given.unwrap_or_else(|| self.real_device && crumpet_fetch::platform::controller_attached());
        self.controller.store(here, Ordering::SeqCst);
    }

    /// Is this the second half of a double press? Where one is gone the next stands in
    /// its place, and was not what was pressed.
    fn pressed_twice(&self, id: &str) -> bool {
        let mut last = self.tip_pressed.lock().unwrap();
        let twice = last.as_ref().is_some_and(|(was, at)| was != id && at.elapsed().as_millis() < 500);
        if !twice {
            *last = Some((id.to_string(), std::time::Instant::now()));
        }
        twice
    }

    /// The button on one was pressed.
    pub fn take_tip(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if self.pressed_twice(id) {
            return;
        }
        if let Some(plugin) = id.strip_prefix(PLUGIN) {
            self.open_community(ui);
            return self.look_at_plugin(ui, plugin);
        }
        let store = ui.global::<Store>();
        match Suggestion::named(id) {
            // (From a TV's Home, to where both answers are: a tile there has one press.)
            Some(Suggestion::Taste) if store.get_shell() == Shell::Tv && store.get_page() != PAGE => self.open_tips(ui),
            Some(Suggestion::Taste) => {
                self.set_taste(ui, true);
                self.tip_answered(id);
            }
            // Where the code, the window or what went wrong is shown.
            Some(Suggestion::GitHub) => self.github_signin_shown(ui),
            Some(Suggestion::Steam) => self.sign_in_from_a_tip(ui, SourceKind::Steam, store.get_steam_state()),
            Some(Suggestion::Gog) => self.sign_in_from_a_tip(ui, SourceKind::Gog, store.get_gog_state()),
            Some(Suggestion::Epic) => self.sign_in_from_a_tip(ui, SourceKind::Epic, store.get_epic_state()),
            // (Each as its own button in Settings does it, with whatever it asks first.)
            Some(Suggestion::Flatpak) => store.invoke_set_up("flatpak".into()), // (not shown)
            Some(Suggestion::Flathub) => store.invoke_set_up("flathub".into()), // (not shown)
            Some(Suggestion::Multilib) => store.invoke_set_up("multilib".into()), // (not shown)
            Some(Suggestion::Kernel) => store.invoke_see_fallback_kernel(),
            Some(Suggestion::Keyring) => self.find_keyring(ui),
            Some(Suggestion::Android) => self.request_setting(ui, Change::AndroidApps(true)),
            Some(Suggestion::Browser) => self.open(ui, "github:OnCrumpet/Crumpet-Browser"), // (not shown)
            Some(Suggestion::Community) => self.open_community(ui),
            Some(Suggestion::Sync) => self.show_settings(ui, 8, 11),
            Some(Suggestion::Family) => self.show_settings(ui, 6, 6),
            Some(Suggestion::Music) => {
                self.set_music(ui, 1);
                self.refresh(ui);
            }
            Some(Suggestion::TvLayout) => self.set_interface(ui, 2),
            // (As its switch in Settings does: behind the PIN, where there is one.)
            Some(Suggestion::Updates) => self.request_setting(ui, Change::AutoUpdate(true)),
            None => {}
        }
    }

    /// Where its sign-in is, and the sign-in itself begun (one that is under way goes on: a
    /// second would put an end to it).
    fn sign_in_from_a_tip(self: &Arc<Self>, ui: &AppWindow, kind: SourceKind, state: i32) {
        self.show_settings(ui, 4, if kind == SourceKind::Steam { 9 } else { 4 });
        if state == 0 {
            self.sign_in_to(ui, kind);
        }
    }

    /// What other people share, where this layout has it.
    fn open_community(self: &Arc<Self>, ui: &AppWindow) {
        self.close_details(ui);
        let store = ui.global::<Store>();
        if store.get_shell() == Shell::Tv {
            // (Where its remote goes there: see `Store.tv-settings-at`.)
            store.set_tv_settings_at(10);
        }
        store.set_page(crate::plugins::PAGE);
        self.show_plugins_view(ui, crate::plugins::view::COMMUNITY);
        self.ask_community(ui, false);
    }

    /// "Not now": away for a while, and the second time for good.
    pub fn put_tip_away(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        // (Home's banners say which by their card.)
        let id = id.strip_prefix(crate::cards::TIP_CARD).unwrap_or(id);
        if (Suggestion::named(id).is_none() && !id.starts_with(PLUGIN)) || self.pressed_twice(id) {
            return;
        }
        // (A question answered with No is answered: for good, and for every Crumpet app here.)
        if id == Suggestion::Taste.id() {
            self.set_taste(ui, false);
            return self.tip_answered(id);
        }
        self.update_state(ui, |state| {
            put_away(&mut state.settings.tips_away, id, now_unix());
            // Come back, it is new again.
            state.settings.tips_seen.retain(|seen| seen != id);
        });
        self.show_tips(ui);
        // Home's banners of them.
        self.refresh(ui);
        self.tip_answered(id);
    }

    /// Counted from when the next one is there to be pressed: drawing Home can take a slow
    /// device longer than a double press does.
    fn tip_answered(&self, id: &str) {
        *self.tip_pressed.lock().unwrap() = Some((id.to_string(), std::time::Instant::now()));
    }

    /// Bring back all that were put away, also for good.
    pub fn bring_tips_back(self: &Arc<Self>, ui: &AppWindow) {
        // (No suggestion has an empty name. Its button comes up where the last was put away.)
        if self.pressed_twice("") {
            return;
        }
        self.update_state(ui, |state| state.settings.tips_away.clear());
        // (In their usual order, not under those that were left.)
        ui.global::<Store>().set_tips(Default::default());
        self.show_tips(ui);
        self.refresh(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everything() -> Noticed {
        Noticed {
            github_unsigned: true,
            github_low: false,
            updates_by_hand: 3,
            controller: true,
            played_unsigned: vec![Suggestion::Steam, Suggestion::Gog],
            other_unsigned: vec![Suggestion::Epic],
            family: true,
            ..Noticed::default()
        }
    }

    #[test]
    fn what_changes_most_comes_first_and_a_spent_allowance_before_all() {
        use Suggestion::*;
        assert_eq!(for_you(&Noticed::default(), &[], &[], 0), (vec![], 0));
        assert_eq!(for_you(&everything(), &[], &[], 0).0, [Updates, TvLayout, Steam, Gog, GitHub, Epic, Family]);
        let low = Noticed { github_low: true, ..everything() };
        assert_eq!(for_you(&low, &[], &[], 0).0, [GitHub, Updates, TvLayout, Steam, Gog, Epic, Family]);
        // An allowance spent by somebody who is signed in is no reason to sign in.
        assert_eq!(for_you(&Noticed { github_low: true, ..Noticed::default() }, &[], &[], 0).0, []);
    }

    #[test]
    fn not_now_is_thirty_days_and_the_second_time_for_good() {
        let noticed = Noticed { github_unsigned: true, ..Noticed::default() };
        let start = 1_800_000_000;
        let mut away = Vec::new();
        put_away(&mut away, "github", start);
        assert_eq!(for_you(&noticed, &away, &[], start), (vec![], 1));
        assert_eq!(for_you(&noticed, &away, &[], start + AWAY_FOR - 1), (vec![], 1));
        assert_eq!(for_you(&noticed, &away, &[], start + AWAY_FOR), (vec![Suggestion::GitHub], 0));
        put_away(&mut away, "github", start + AWAY_FOR);
        assert_eq!(away.len(), 1);
        assert_eq!(for_you(&noticed, &away, &[], start + 100 * AWAY_FOR), (vec![], 1));
        // What was put away and would not be shown anyway is not counted.
        assert_eq!(for_you(&Noticed::default(), &away, &[], start), (vec![], 0));
    }

    #[test]
    fn a_clock_that_was_wrong_does_not_keep_one_away() {
        let noticed = Noticed { github_unsigned: true, ..Noticed::default() };
        let mut away = Vec::new();
        put_away(&mut away, "github", 4_000_000_000);
        assert_eq!(for_you(&noticed, &away, &[], 1_800_000_000).0, [Suggestion::GitHub]);
    }

    #[test]
    fn what_comes_up_while_the_page_is_open_goes_last() {
        use Suggestion::*;
        let on_page = ["steam", "github"].map(String::from);
        let noticed =
            Noticed { github_unsigned: true, played_unsigned: vec![Steam], updates_by_hand: 1, ..Noticed::default() };
        assert_eq!(for_you(&noticed, &[], &[], 0).0, [Updates, Steam, GitHub]);
        assert_eq!(for_you(&noticed, &[], &on_page, 0).0, [Steam, GitHub, Updates]);
        // The page is full: one more, however pressing, takes no one's place.
        let full = Noticed {
            flatpak: true,
            browser: true,
            kernel: true,
            keyring: true,
            no_plugins: true,
            multilib: true,
            ..everything()
        };
        let there: Vec<String> =
            (all(&full).iter().filter(|one| **one != Updates)).map(|one| one.id().to_string()).collect();
        assert_eq!(there.len(), AT_ONCE);
        let shown = for_you(&full, &[], &there, 0).0;
        assert_eq!((shown.len(), shown.contains(&Updates)), (AT_ONCE, false));
    }
}
