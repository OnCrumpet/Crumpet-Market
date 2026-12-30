//! Plugins: what Crumpet Market is made of. That is the places apps come from, the ones
//! it has of its own and the ones the person added, each with a page; the person's
//! themes; and what other people share on GitHub. What a plugin may be and why one is hidden is
//! Crumpet Fetch's (`crumpet_fetch::plugins`); this shows it.

use crate::cards::{source_hue, tint_for};
use crate::gate::Guarded;
use crate::i18n;
use crate::information::{self, INFORMATION};
use crate::settings::{source_named, Change};
use crate::state::{AddedPlugin, AddedTheme};
use crate::text::{initials, l};
use crate::{App, AppWindow, CommunityRow, HiddenPlugin, PluginGroup, PluginRow, Shell, Store, StoreRow};
use crate::{Theme, ThemeSample};
use crumpet_fetch::library::now_unix;
use crumpet_fetch::model::{age_label, SourceGroup, SourceKind};
use crumpet_fetch::plugins::{self, Community, Kind, Look, Order, Plugin, Reported};
use crumpet_fetch::safety;
use crumpet_fetch::stores::Accepted;
use crumpet_fetch::themes::{Colours, Theme as Palette};
use crumpet_fetch::Error;
use crumpet_kit::ui::ThemeColours;
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Plugins (`Store.page`).
pub(crate) const PAGE: i32 = 6;

/// What the pages of Plugins show (`Store.plugins-view`).
pub(crate) mod view {
    pub const YOURS: i32 = 0;
    pub const COMMUNITY: i32 = 1;
    /// One of the person's own.
    pub const ONE: i32 = 2;
    /// One somebody shares, before it is added.
    pub const SHARED: i32 = 3;
    pub const BY_ADDRESS: i32 = 4;
}

/// The tab "Plugin" of an app's page (`tab` in ui/details.slint).
const PLUGIN_TAB: i32 = 10;

/// What tells the rows of added stores and repositories from the sources Crumpet Market
/// has of its own, whose id is their short name.
pub(crate) const STORE: &str = "store:"; // (not shown)
pub(crate) const REPOSITORY: &str = "repo:"; // (not shown)
pub(crate) const THEME: &str = "theme:"; // (not shown)
/// What runs apps made for other systems.
const RUNNER: &str = "run:"; // (not shown)
const TEACAKE: &str = "run:teacake"; // (not shown)
const PROTON: &str = "run:proton"; // (not shown)

/// What is known of other people's plugins while Crumpet Market is open.
#[derive(Default)]
pub(crate) struct Shared {
    community: Mutex<Option<Community>>,
    /// The one being looked at, once it has been fetched and read.
    look: Mutex<Option<Look>>,
    /// The same for a theme, which has nothing to fetch.
    theme: Mutex<Option<Plugin>>,
    /// Counts up with each one looked at, so that an earlier answer is known for late.
    turn: AtomicU64,
    /// When `community` was read, by the clock.
    community_at: AtomicU64,
    asking_community: AtomicBool,
    /// Those whose store is being added: each is remembered once its store is there.
    adding: Mutex<Vec<AddedPlugin>>,
    reported: Mutex<Option<Reported>>,
    /// When `reported` was read and last asked for, by the clock, and whether it is
    /// being asked for now.
    reported_at: AtomicU64,
    reported_tried: AtomicU64,
    asking_reported: AtomicBool,
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// Is what people share read again as Community is opened? After an hour; and after a
/// few minutes where the list of reported ones could not be read with it. (GitHub
/// answers only so many searches a minute.)
fn read_again(read_at: u64, unchecked: bool, now: u64) -> bool {
    passed(read_at, now, if unchecked { 5 * MINUTE } else { HOUR })
}

/// Has this long passed since? Also where that lies ahead: the clock was put back, and
/// would hold everything up until it is there again.
fn passed(since: u64, now: u64, long: u64) -> bool {
    since > now || now - since >= long
}

/// Is the list of reported plugins read again? One kept open for weeks, as on a TV,
/// has to hear of a report too. One that failed is tried again a few minutes later.
fn reports_again(read_at: u64, tried_at: u64, now: u64) -> bool {
    passed(read_at, now, 6 * HOUR) && passed(tried_at, now, 5 * MINUTE)
}

/// `Store.community-state` in Family mode.
const NOT_FOR_FAMILIES: i32 = 4;

fn list<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Where an added store is, as `AddedPlugin::address` remembers it.
pub(crate) fn address_of(accepted: &Accepted) -> &str {
    match accepted {
        Accepted::List(list) => &list.url,
        Accepted::Flatpak(store) => &store.address,
        Accepted::Repository(repository) => &repository.address,
    }
}

fn same_place(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// Nine colours as the interface takes them.
fn painted(colours: &Colours) -> ThemeColours {
    let [page, card, raised, line, outline, text, quiet_text, accent, on_accent] =
        colours.all().map(|[r, g, b]| Color::from_rgb_u8(r, g, b));
    ThemeColours { page, card, raised, line, outline, text, quiet_text, accent, on_accent }
}

/// A theme, for the small pictures of it.
fn sample(theme: Option<&Palette>) -> ThemeSample {
    let Some(theme) = theme else { return ThemeSample::default() };
    let side = |side: &Option<Colours>| side.as_ref().map(painted).unwrap_or_default();
    ThemeSample {
        has_light: theme.light.is_some(),
        has_dark: theme.dark.is_some(),
        light: side(&theme.light),
        dark: side(&theme.dark),
    }
}

/// An added theme as the plugin it came as. (When it was put on GitHub is not kept.)
fn as_plugin(kept: &AddedTheme) -> Plugin {
    Plugin {
        id: kept.id.clone(),
        kind: Kind::Theme,
        name: kept.name.clone(),
        about: kept.about.clone(),
        by: kept.id.split('/').next().unwrap_or_default().to_string(),
        page: format!("https://github.com/{}", kept.id), // (not shown)
        stars: 0,
        created: String::new(),
        updated: String::new(),
        licence: None,
        address: String::new(),
        theme: Palette::read(&kept.colours).ok(),
        unchecked: false,
    }
}

/// What the switch of a source is called: as the source, but for the games that are the
/// person's own already, which are no place to get anything from.
pub(crate) fn name_of(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Retro => "Your own console games",
        SourceKind::Elsewhere => "Games from other launchers",
        kind => kind.label(),
    }
}

impl App {
    // ---- the person's themes ----

    /// Put the colours of the theme in use in place of Crumpet Market's own, or take them
    /// away again where none is.
    pub(crate) fn wear_theme(&self, ui: &AppWindow) {
        // (Read again each time: the file they are kept in may have been changed, and a
        // later Crumpet Market may ask more of a theme.)
        let used = self.state().settings.themes.into_iter().find(|theme| theme.on);
        let theme = used.and_then(|theme| Palette::read(&theme.colours).ok()).unwrap_or_default();
        let look = ui.global::<Theme>();
        look.set_light_colours(theme.light.as_ref().map(painted).unwrap_or_default());
        look.set_dark_colours(theme.dark.as_ref().map(painted).unwrap_or_default());
        look.set_themed_light(theme.light.is_some());
        look.set_themed_dark(theme.dark.is_some());
    }

    /// Use this theme, and so no other; or go back to Crumpet Market's own colours.
    fn use_theme(&self, ui: &AppWindow, id: &str, on: bool) {
        self.update_state(ui, |state| {
            for theme in &mut state.settings.themes {
                theme.on = if theme.id == id { on } else { theme.on && !on };
            }
        });
        self.themes_changed(ui);
    }

    fn themes_changed(&self, ui: &AppWindow) {
        self.wear_theme(ui);
        self.show_plugins(&ui.global::<Store>());
    }

    /// Keep a shared theme and wear it.
    fn add_theme(self: &Arc<Self>, ui: &AppWindow, plugin: Plugin) {
        let Some(theme) = &plugin.theme else { return };
        let (id, name, about) = (plugin.id.clone(), plugin.name.clone(), plugin.about.clone());
        let kept = AddedTheme { id: id.clone(), name, about, colours: theme.written(), on: false };
        self.update_state(ui, |state| {
            state.settings.themes.retain(|theme| theme.id != id);
            state.settings.themes.push(kept);
            state.settings.plugins.retain(|kept| kept.id != id);
            // (Among the plugins as well, so that one reported later is told of.)
            let address = format!("{THEME}{id}");
            state.settings.plugins.push(AddedPlugin { id: id.clone(), address, warned: false });
        });
        self.use_theme(ui, &id, true);
        self.show_plugins_view(ui, view::YOURS);
        self.toast(ui, &format!("{} is in use.", plugin.name), false);
    }

    fn remove_theme(&self, ui: &AppWindow, id: &str) {
        self.update_state(ui, |state| {
            state.settings.themes.retain(|theme| theme.id != id);
            state.settings.plugins.retain(|plugin| plugin.id != id);
        });
        self.themes_changed(ui);
    }

    fn theme_rows(&self) -> Vec<PluginRow> {
        let row = |theme: AddedTheme| {
            let id = format!("{THEME}{}", theme.id);
            let refused = Palette::read(&theme.colours).err();
            let mut row = self.added_row(id.clone(), &theme.name, theme.about.as_str().into(), &id, theme.on);
            row.kind = 3;
            if let Some(refused) = refused {
                (row.status, row.mark) = (l(refused.why()), 2);
            }
            row
        };
        self.state().settings.themes.into_iter().map(row).collect()
    }

    // ---- the person's own ----

    /// The places the person added are off as a whole: how Settings had it before each
    /// had a switch of its own.
    fn all_off(&self, kind: SourceKind) -> bool {
        self.state().settings.disabled_sources.iter().any(|name| name == kind.prefix())
    }

    /// The plugin an added store came with, where it came from Community.
    pub(crate) fn plugin_at(&self, address: &str) -> Option<AddedPlugin> {
        self.state().settings.plugins.into_iter().find(|plugin| same_place(&plugin.address, address))
    }

    /// Why the plugin an added store came with was reported, where it was.
    fn why_reported(&self, plugin: &AddedPlugin) -> Option<&'static str> {
        self.shared_plugins.reported.lock().unwrap().as_ref()?.why(&plugin.id)
    }

    /// The same, in the person's language, for what was added from this address.
    pub(crate) fn warning_at(&self, address: &str) -> SharedString {
        self.plugin_at(address).and_then(|plugin| self.why_reported(&plugin)).map(l).unwrap_or_default()
    }

    /// The row of an added store or repository.
    fn added_row(&self, id: String, name: &str, about: SharedString, address: &str, on: bool) -> PluginRow {
        let plugin = self.plugin_at(address);
        let reported = plugin.as_ref().and_then(|plugin| self.why_reported(plugin));
        self.dressed(PluginRow {
            tint: tint_for(&format!("x:{name}")), // (not shown)
            id: id.into(),
            name: name.into(),
            letters: initials(name).into(),
            about,
            status: match (reported, &plugin) {
                (Some(_), _) => l("Reported"),
                (None, Some(_)) => l("From the community"),
                _ => SharedString::new(),
            },
            mark: if reported.is_some() { 2 } else { 0 },
            on,
            kind: 1,
            ..Default::default()
        })
    }

    fn dressed(&self, mut row: PluginRow) -> PluginRow {
        self.dress(&mut row);
        row
    }

    /// What a source is doing for the person, in a few words, whether that is good news,
    /// and whether they are signed in to it (`PluginRow.account`).
    fn source_status(&self, store: &Store, kind: SourceKind) -> (SharedString, i32, i32) {
        let signed_in = match kind {
            SourceKind::Steam if store.get_steam_available() => store.get_steam_signed_in(),
            SourceKind::Gog if store.get_gog_available() => store.get_gog_signed_in(),
            SourceKind::Epic if store.get_epic_available() => store.get_epic_signed_in(),
            SourceKind::Itch if store.get_itch_available() => store.get_itch_signed_in(),
            SourceKind::GitHub => store.get_has_token(),
            SourceKind::Torrent => {
                let n = store.get_torrent_plugins().row_count();
                let said = if n > 0 { i18n::trn("{n} search plugin", "{n} search plugins", n) } else { String::new() };
                return (said.into(), 0, 0);
            }
            kind if self.waits_for_android(kind) => return (l("Android apps are off"), 0, 0),
            _ => return Default::default(),
        };
        if signed_in && kind == SourceKind::Steam && !store.get_steam_note().is_empty() {
            // (Steam no longer knows the sign-in: there is one to make again.)
            (store.get_steam_note(), 2, 1)
        } else if signed_in {
            (l("Signed in"), 1, 2)
        } else {
            (l("Not signed in"), 0, 1)
        }
    }

    /// Everything on "Yours", in its groups.
    pub(crate) fn show_plugins(&self, store: &Store) {
        let settings = self.state().settings;
        let mut kinds = self.sources_with_a_switch();
        // Which repositories there are is chosen on this source's page, also while none is in use.
        if store.get_repositories_here() && !kinds.contains(&SourceKind::Repo) {
            kinds.push(SourceKind::Repo);
        }
        let active = self.catalog().active_sources();
        let mut rows: Vec<(SourceGroup, PluginRow)> = Vec::new();
        for kind in kinds {
            if kind.group() == SourceGroup::Added {
                continue;
            }
            let (status, mark, account) = self.source_status(store, kind);
            let hue = source_hue(kind);
            rows.push((
                kind.group(),
                self.dressed(PluginRow {
                    id: kind.prefix().into(),
                    name: l(name_of(kind)),
                    about: l(kind.about()),
                    // (Of itch.io's name, not of its address: "Ii" reads as nothing.)
                    letters: initials(kind.label().trim_end_matches(".io")).into(), // (not shown)
                    tint: tint_for(&format!("x:{}", kind.prefix())),                // (not shown)
                    hue,
                    status,
                    mark,
                    on: self.source_is_on(&settings, kind),
                    kind: 0,
                    account,
                    browse: active.len() > 1 && active.contains(&kind),
                    ..Default::default()
                }),
            ));
        }
        for added in store.get_added_stores().iter() {
            let (address, on) = (self.store_at(&added.id).0, !added.off);
            let mut row =
                self.added_row(format!("{STORE}{}", added.id), &added.name, added.about.clone(), &address, on);
            row.account = added.account;
            if row.status.is_empty() && added.account > 0 {
                (row.status, row.mark) = if added.account == 2 { (l("Signed in"), 1) } else { (l("Not signed in"), 0) };
            }
            rows.push((SourceGroup::Added, row));
        }
        if store.get_repositories_here() {
            for listed in crumpet_fetch::fdroid::listed(&settings.repositories.for_fetch()) {
                if !listed.built_in {
                    let id = format!("{REPOSITORY}{}", listed.id);
                    let about = l(crumpet_fetch::stores::REPOSITORY);
                    let row = self.added_row(id, &listed.name, about, &listed.address, listed.on);
                    rows.push((SourceGroup::Added, PluginRow { kind: 2, ..row }));
                }
            }
        }
        let open = store.get_plugin().id;
        let mut still_there = false;
        let themes = self.theme_rows();
        let information = self.information_rows(store);
        let runners = self.runner_rows(store);
        for row in rows.iter().map(|(_, row)| row).chain(&runners).chain(&information).chain(&themes) {
            if row.id == open {
                still_there = true;
                store.set_plugin(row.clone());
            }
        }
        let groups = SourceGroup::ALL.into_iter().filter_map(|group| {
            let of_group: Vec<PluginRow> =
                rows.iter().filter(|(of, _)| *of == group).map(|(_, row)| row.clone()).collect();
            (!of_group.is_empty()).then(|| PluginGroup {
                title: l(group.label()),
                accounts: of_group.iter().any(|row| row.account == 1),
                rows: list(of_group),
            })
        });
        let mut groups: Vec<PluginGroup> = groups.collect();
        if !runners.is_empty() {
            groups.push(PluginGroup {
                title: l("Apps made for other systems"),
                rows: list(runners.clone()),
                accounts: false,
            });
        }
        groups.push(PluginGroup { title: information::title(), rows: list(information), accounts: false });
        let themes = self.theme_rows();
        if !themes.is_empty() {
            groups.push(PluginGroup { title: l("Themes"), rows: list(themes.clone()), accounts: false });
        }
        // (The stores the person added have rows of their own on a TV.)
        let accounts = rows.iter().map(|(_, row)| row).filter(|row| row.kind == 0 && row.account > 0);
        store.set_account_plugins(list(accounts.cloned().collect()));
        let apps = rows.iter().map(|(_, row)| row).filter(|row| !row.app.is_empty());
        store.set_app_plugins(list(apps.cloned().collect()));
        let source = |id: &str| rows.iter().map(|(_, row)| row).find(|row| row.id == id).cloned().unwrap_or_default();
        store.set_source_plugins(list(store.get_sources().iter().map(|choice| source(&choice.id)).collect()));
        store.set_plugin_groups(list(groups));
        store.set_my_themes(list(themes));
        store.set_runner_plugins(list(runners));
        if still_there {
            self.show_one_plugin(store, &open);
        } else if store.get_plugins_view() == view::ONE {
            // It was removed from its own page.
            store.set_plugin(PluginRow::default());
            store.set_plugins_view(view::YOURS);
        }
        self.show_community(store);
    }

    /// What runs apps made for other systems here, one row for each. (On a TV each is found
    /// by its place in this order: ui/tv.slint.)
    fn runner_rows(&self, store: &Store) -> Vec<PluginRow> {
        let row = |id: &str, name: &str, about: &str, on: bool| {
            let mut row = PluginRow {
                id: id.into(),
                name: name.into(),
                about: l(about),
                letters: initials(name).into(),
                tint: tint_for(id),
                on,
                kind: 5,
                ..Default::default()
            };
            self.dress(&mut row);
            row
        };
        let mut rows = Vec::new();
        if self.android_possible {
            let name = "Teacake"; // (not shown)
            let about = "Runs apps made for Android on this computer";
            rows.push(row(TEACAKE, name, about, store.get_android_apps()));
        }
        if store.get_windows_possible() {
            let name = "Proton"; // (not shown)
            let about = "Runs apps and games made for Windows on this computer";
            rows.push(row(PROTON, name, about, store.get_windows_apps()));
        }
        rows
    }

    /// Where an added store is, and whether it is in use.
    pub(crate) fn store_at(&self, id: &str) -> (String, bool) {
        let settings = self.state().settings;
        if let Some(remote) = id.strip_prefix(crate::added::FLATPAK) {
            let kept = settings.flatpak_stores.iter().find(|kept| kept.remote == remote);
            return kept.map_or_else(Default::default, |kept| {
                (kept.address.clone(), !kept.off && !self.all_off(SourceKind::FlatpakStore))
            });
        }
        let off = settings.own_sources.iter().any(|own| own.url == id && own.off);
        (id.to_string(), !off && !self.all_off(SourceKind::Own))
    }

    /// The page of one of them: how safe it is, and what can be done with it.
    fn show_one_plugin(&self, store: &Store, id: &str) {
        self.show_plugin_details(store, id);
        store.set_plugin_theme(ThemeSample::default());
        if let Some(theme) = id.strip_prefix(THEME) {
            let settings = self.state().settings;
            let Some(plugin) = settings.themes.iter().find(|kept| kept.id == theme).map(as_plugin) else { return };
            let (mut facts, know) = plugins::look_at_theme(&plugin, now_unix());
            facts.extend(know);
            store.set_plugin_facts(crate::safety::rows(&facts));
            store.set_plugin_tally(crate::safety::tally(&facts));
            store.set_plugin_store(StoreRow::default());
            store.set_plugin_theme(sample(plugin.theme.as_ref()));
            store.set_plugin_warning(self.warning_at(id));
            store.set_plugin_page(plugin.page.into());
            return;
        }
        if id.starts_with(INFORMATION) || id.starts_with(RUNNER) {
            store.set_plugin_facts(ModelRc::default());
            store.set_plugin_store(StoreRow::default());
            store.set_plugin_warning(SharedString::new());
            store.set_plugin_page(SharedString::new());
            return;
        }
        let (mut row, mut address) = (StoreRow::default(), None);
        let kind = if let Some(added) = id.strip_prefix(STORE) {
            row = store.get_added_stores().iter().find(|row| row.id == added).unwrap_or_default();
            address = Some(self.store_at(added).0);
            match added.starts_with(crate::added::FLATPAK) {
                true => SourceKind::FlatpakStore,
                false => SourceKind::Own,
            }
        } else if let Some(added) = id.strip_prefix(REPOSITORY) {
            let listed = crumpet_fetch::fdroid::listed(&self.state().settings.repositories.for_fetch());
            address = listed.into_iter().find(|listed| listed.id == added).map(|listed| listed.address);
            SourceKind::Repo
        } else {
            let Some(kind) = source_named(id) else { return };
            kind
        };
        let plugin = address.as_deref().and_then(|address| self.plugin_at(address));
        let facts = safety::of_source(kind, &self.platform.read().unwrap().os_name);
        store.set_plugin_facts(crate::safety::rows(&facts));
        store.set_plugin_tally(crate::safety::tally(&facts));
        store.set_plugin_store(row);
        store.set_plugin_warning(
            plugin.as_ref().and_then(|plugin| self.why_reported(plugin)).map(l).unwrap_or_default(),
        );
        let page = plugin.map(|plugin| format!("https://github.com/{}", plugin.id)).unwrap_or_default(); // (not shown)
        store.set_plugin_page(page.into());
    }

    /// The page of one of them. One that is an app has its switch, its account and its
    /// settings on the app's own page, under "Plugin".
    pub fn open_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        if let Some(app) = self.plugin_app(id) {
            return self.open_at(ui, &app.to_string(), PLUGIN_TAB);
        }
        store.set_plugin(PluginRow { id: id.into(), ..Default::default() });
        store.set_plugins_view(view::ONE);
        self.show_plugins(&store);
        self.load_plugin_details(ui, id);
    }

    /// What is known of one, for a TV, which shows it beside the list and not on a page.
    pub(crate) fn tell_of_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        store.set_plugin(PluginRow { id: id.into(), ..Default::default() });
        self.show_plugins(&store);
        self.load_plugin_details(ui, id);
    }

    /// Switch one on or off. Only switching on needs the PIN, where there is one.
    pub fn switch_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        // (Colours are nobody's to lock.)
        if let Some(theme) = id.strip_prefix(THEME) {
            return self.use_theme(ui, theme, on);
        }
        // (Nor does any of these bring in an app.)
        if let Some(place) = id.strip_prefix(INFORMATION) {
            return self.ask_place(ui, place, on);
        }
        let change = if let Some(added) = id.strip_prefix(STORE) {
            Change::Store(added.to_string(), on)
        } else if let Some(added) = id.strip_prefix(REPOSITORY) {
            Change::Repository(added.to_string(), on)
        } else if id == TEACAKE {
            Change::AndroidApps(on)
        } else if id == PROTON {
            Change::WindowsApps(on)
        } else {
            Change::Source(id.to_string(), on)
        };
        self.request_setting(ui, change);
    }

    /// Sign in from a plugin's own card, or on a TV from its row; pressed again while that
    /// is under way, stop. Elsewhere than on a TV its page is opened, which says how it
    /// goes on.
    pub fn plugin_sign_in(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        let on_tv = store.get_shell() == Shell::Tv;
        if !on_tv {
            self.open_plugin(ui, id);
        }
        if let Some(added) = id.strip_prefix(STORE) {
            if store.get_store_signin_id() != added {
                self.store_signin(ui, added);
            }
            return;
        }
        let Some(kind) = source_named(id) else { return };
        let under_way = match kind {
            SourceKind::GitHub => store.get_signin_state() != 0,
            SourceKind::Steam => store.get_steam_state() != 0,
            SourceKind::Gog => store.get_gog_state() != 0,
            SourceKind::Epic => store.get_epic_state() != 0,
            SourceKind::Itch => store.get_itch_state() != 0,
            _ => return,
        };
        match kind {
            _ if under_way && !on_tv => {}
            SourceKind::GitHub if under_way => self.github_cancel(ui),
            SourceKind::Steam if under_way => self.steam_cancel(ui),
            SourceKind::Gog if under_way => self.gog_cancel(ui),
            SourceKind::Epic if under_way => self.epic_cancel(ui),
            SourceKind::Itch if under_way => self.itch_cancel(ui),
            // (Not by way of Settings, where its codes are shown elsewhere.)
            SourceKind::GitHub => self.github_signin(ui),
            // There are two ways to, both on its page.
            SourceKind::Steam if !on_tv => {}
            _ => self.sign_in_to(ui, kind),
        }
    }

    pub fn plugin_sign_out(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        match source_named(id) {
            Some(SourceKind::GitHub) => store.invoke_save_token(SharedString::new()),
            Some(SourceKind::Steam) => self.steam_signout(ui),
            Some(SourceKind::Gog) => self.gog_signout(ui),
            Some(SourceKind::Epic) => self.epic_signout(ui),
            Some(SourceKind::Itch) => self.itch_signout(ui),
            _ => {}
        }
    }

    /// Switch one of the added stores on or off. It stays added, and so does what was
    /// installed from it.
    pub(crate) fn switch_store(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        let remote = id.strip_prefix(crate::added::FLATPAK);
        let kind = if remote.is_some() { SourceKind::FlatpakStore } else { SourceKind::Own };
        // All of them were off as one: from here on each is, but for the one switched on.
        let all_off = self.all_off(kind);
        self.update_state(ui, |state| {
            let settings = &mut state.settings;
            settings.disabled_sources.retain(|name| name != kind.prefix());
            match remote {
                Some(remote) => settings.flatpak_stores.iter_mut().for_each(|kept| {
                    let this = kept.remote == remote;
                    kept.off = if this { !on } else { kept.off || all_off };
                }),
                None => settings.own_sources.iter_mut().for_each(|own| {
                    let this = own.url == id;
                    own.off = if this { !on } else { own.off || all_off };
                }),
            }
        });
        self.stores_changed(ui);
    }

    /// Take away the added store or repository whose page is open.
    pub fn remove_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if let Some(added) = id.strip_prefix(STORE) {
            self.remove_store(ui, added);
        } else if let Some(added) = id.strip_prefix(REPOSITORY) {
            self.remove_repository(ui, added);
        } else if let Some(theme) = id.strip_prefix(THEME) {
            self.remove_theme(ui, theme);
        }
    }

    /// Show one of the pages of Plugins.
    pub fn show_plugins_view(self: &Arc<Self>, ui: &AppWindow, to: i32) {
        let store = ui.global::<Store>();
        if store.get_plugins_view() == view::SHARED && to != view::SHARED {
            self.stop_looking(&store);
        }
        // A source that was being looked through is let go of: they are all here to choose from.
        if self.pinned.lock().unwrap().is_some() {
            self.forget_search(&store);
            self.refresh(ui);
        }
        store.set_plugins_view(to);
        self.load_plugin_pictures(ui);
        if to == view::COMMUNITY {
            self.ask_community(ui, false);
        }
        self.check_reported();
    }

    /// One step back within Plugins. `false` where there is none left to take.
    pub fn plugins_back(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        match store.get_plugins_view() {
            view::ONE | view::BY_ADDRESS => self.show_plugins_view(ui, view::YOURS),
            view::SHARED => self.show_plugins_view(ui, view::COMMUNITY),
            _ => {}
        }
    }

    // ---- other people's ----

    /// Ask GitHub what people have shared: when the person opens Community, and never
    /// before. `again` where they press "Try again".
    pub fn ask_community(self: &Arc<Self>, ui: &AppWindow, again: bool) {
        let store = ui.global::<Store>();
        self.show_community(&store);
        let state = store.get_community_state();
        if state == 1 || state == NOT_FOR_FAMILIES || (state == 2 && !again && !self.community_is_old()) {
            return;
        }
        if self.shared_plugins.asking_community.swap(true, Ordering::SeqCst) {
            return;
        }
        // (What there is stays in sight while it is read again.)
        if !self.has_community() {
            store.set_community_state(1);
        }
        self.job(
            |app| app.catalog().community_plugins(),
            |app, ui, found| {
                app.shared_plugins.asking_community.store(false, Ordering::SeqCst);
                let store = ui.global::<Store>();
                match found {
                    Ok(found) => {
                        *app.shared_plugins.community.lock().unwrap() = Some(found);
                        app.shared_plugins.community_at.store(now_unix(), Ordering::SeqCst);
                        store.set_community_state(2);
                    }
                    // (An hour old is better than nothing.)
                    Err(_) if app.has_community() => store.set_community_state(2),
                    Err(e) => {
                        let told = e.told("");
                        store.set_community_said(l(&told.summary));
                        store.set_community_state(3);
                    }
                }
                app.show_community(&store);
                app.load_plugin_pictures(ui);
            },
        );
    }

    /// Is there anything in what was read of Community?
    fn has_community(&self) -> bool {
        self.shared_plugins.community.lock().unwrap().as_ref().is_some_and(|found| !found.plugins.is_empty())
    }

    fn community_is_old(&self) -> bool {
        let unchecked = self.shared_plugins.community.lock().unwrap().as_ref().is_none_or(|found| !found.reports_read);
        read_again(self.shared_plugins.community_at.load(Ordering::SeqCst), unchecked, now_unix())
    }

    /// Family mode came on or went off, here or in another Crumpet app.
    pub(crate) fn community_may_be_shown(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if self.state().settings.family_mode {
            // (What it asks about is gone: its "Add" would do nothing, and not say so.)
            if self.asking_of_a_shared_plugin() {
                self.gate_cancel(ui);
            }
        } else if store.get_page() == PAGE
            && store.get_plugins_view() == view::COMMUNITY
            && store.get_community_state() == 0
        {
            self.ask_community(ui, false);
        }
    }

    /// Has the person added this one, and is what it added still there?
    fn has_plugin(&self, id: &str) -> bool {
        let settings = self.state().settings;
        if settings.themes.iter().any(|theme| theme.id.eq_ignore_ascii_case(id)) {
            return true;
        }
        settings.plugins.iter().filter(|plugin| plugin.id.eq_ignore_ascii_case(id)).any(|plugin| {
            let own = settings.own_sources.iter().map(|own| &own.url);
            let flatpaks = settings.flatpak_stores.iter().map(|kept| &kept.address);
            let repositories = settings.repositories.added.iter().map(|added| &added.address);
            own.chain(flatpaks).chain(repositories).any(|address| same_place(address, &plugin.address))
        })
    }

    fn community_row(&self, plugin: &Plugin, now: u64) -> CommunityRow {
        CommunityRow {
            id: plugin.id.as_str().into(),
            name: plugin.name.as_str().into(),
            about: plugin.about.as_str().into(),
            kind: l(plugin.kind.label()),
            // (Too short to be known again once the name is in it.)
            by: i18n::tr("by {}").replace("{}", &plugin.by).into(),
            when: l(format!("Updated {}", l(age_label(&plugin.updated, now)))),
            stars: plugin.stars.min(i32::MAX as u64) as i32,
            letters: initials(&plugin.name).into(),
            tint: tint_for(&format!("x:{}", plugin.name)), // (not shown)
            added: self.has_plugin(&plugin.id),
            icon: self.plugin_picture(&plugin.id),
        }
    }

    pub(crate) fn show_community(&self, store: &Store) {
        // Nobody has looked at what strangers write there, or said what age it is for.
        if self.state().settings.family_mode {
            if store.get_plugins_view() == view::SHARED {
                store.set_plugins_view(view::COMMUNITY);
            }
            self.stop_looking(store);
            store.set_community(ModelRc::default());
            store.set_community_hidden(ModelRc::default());
            store.set_community_reasons(SharedString::new());
            store.set_community_more(false);
            store.set_community_unchecked(false);
            store.set_community_said(l("This is not available while Family mode is on."));
            store.set_community_state(NOT_FOR_FAMILIES);
            return;
        }
        let community = self.shared_plugins.community.lock().unwrap();
        if store.get_community_state() == NOT_FOR_FAMILIES {
            store.set_community_state(if community.is_some() { 2 } else { 0 });
        }
        let Some(community) = community.as_ref() else { return };
        let order = Order::ALL.get(store.get_community_order() as usize).copied().unwrap_or(Order::Updated);
        let mut plugins = community.plugins.clone();
        order.sort(&mut plugins);
        let now = now_unix();
        store.set_community(list(plugins.iter().map(|plugin| self.community_row(plugin, now)).collect()));
        let hidden = community.hidden.iter().map(|hidden| HiddenPlugin {
            name: if hidden.name.is_empty() { hidden.id.as_str() } else { hidden.name.as_str() }.into(),
            why: l(&hidden.why),
            page: hidden.page.as_str().into(),
        });
        let hidden: Vec<HiddenPlugin> = hidden.collect();
        let reasons: Vec<String> = hidden.iter().map(|hidden| format!("{}: {}", hidden.name, hidden.why)).collect(); // (not shown)
        store.set_community_reasons(reasons.join("\n").into());
        store.set_community_hidden(list(hidden));
        store.set_community_more(community.more);
        store.set_community_unchecked(!community.reports_read);
    }

    pub fn order_community(self: &Arc<Self>, ui: &AppWindow, order: i32) {
        let store = ui.global::<Store>();
        store.set_community_order(order);
        self.show_community(&store);
        // (A TV has no page to open: this row is where the person looks at them anew.)
        if read_again(self.shared_plugins.community_at.load(Ordering::SeqCst), false, now_unix()) {
            self.ask_community(ui, false);
        }
    }

    /// Fetch what a plugin would add, and show what it can do and what to know first.
    /// Nothing is added by this.
    pub fn look_at_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let found = self.shared_plugins.community.lock().unwrap();
        let Some(plugin) =
            found.as_ref().and_then(|found| found.plugins.iter().find(|plugin| plugin.id == id)).cloned()
        else {
            return;
        };
        drop(found);
        let store = ui.global::<Store>();
        self.stop_looking(&store);
        let turn = self.shared_plugins.turn.load(Ordering::SeqCst);
        let now = now_unix();
        store.set_shared_plugin(self.community_row(&plugin, now));
        store.set_shared_page(plugin.page.as_str().into());
        store.set_shared_since(l(age_label(&plugin.created, now)));
        store.set_shared_licence(plugin.licence.as_deref().unwrap_or_default().into());
        store.set_shared_from(crate::added::place(&plugin.address).into());
        store.set_shared_theme(sample(plugin.theme.as_ref()));
        if store.get_shell() != Shell::Tv {
            store.set_plugins_view(view::SHARED);
        }
        if self.has_plugin(&plugin.id) {
            // (It would be refused as one the person has already.)
            store.set_shared_state(4);
            if store.get_shell() == Shell::Tv {
                self.toast(ui, "You have added this one. It is with your plugins.", false);
            }
            return;
        }
        if plugin.kind == Kind::Theme {
            let (can, know) = plugins::look_at_theme(&plugin, now);
            store.set_shared_can(crate::safety::rows(&can));
            store.set_shared_risks(crate::safety::rows(&know));
            store.set_shared_state(2);
            if store.get_shell() == Shell::Tv {
                self.ask_to_add(ui, &plugin, &can, &know);
            }
            *self.shared_plugins.theme.lock().unwrap() = Some(plugin);
            return;
        }
        store.set_shared_state(1);
        let have = self.stores_had();
        self.job(
            move |app| app.catalog().look_at_plugin(&plugin, &have),
            move |app, ui, looked| {
                let store = ui.global::<Store>();
                // A TV has no page for it: what there is to know is in the question.
                let tv = store.get_shell() == Shell::Tv;
                if !app.still_looking(&store, turn) {
                    if let Ok(look) = looked {
                        app.forget_accepted(&look.offer.accepted);
                    }
                    return;
                }
                match looked {
                    // (Another question may be on screen by now, and by the time that is
                    // answered the person may be somewhere else.)
                    Ok(look) if tv => {
                        app.when_answered(ui, move |app, ui| match app.still_looking(&ui.global::<Store>(), turn) {
                            true => app.ask_about_look(ui, look),
                            false => app.forget_accepted(&look.offer.accepted),
                        })
                    }
                    Ok(look) => app.show_look(&store, look),
                    Err(e) => {
                        let told = match &e {
                            // (Asked about where the person gives the address themselves.)
                            Error::PlainHttp { .. } => l("Its apps aren't on a secure (https) address."),
                            _ => l(&app.why_not_added(&e).summary),
                        };
                        if tv {
                            app.toast(ui, &told, true);
                        }
                        store.set_shared_said(told);
                        store.set_shared_state(3);
                    }
                }
            },
        );
    }

    /// Is the person still waiting for what was asked for on this turn? On a TV they are
    /// while they are in Plugins, where its row is.
    fn still_looking(&self, store: &Store, turn: u64) -> bool {
        let this = self.shared_plugins.turn.load(Ordering::SeqCst) == turn;
        let gone = store.get_shell() == Shell::Tv && (store.get_page() != PAGE || store.get_details_open());
        if this && gone {
            self.stop_looking(store);
        }
        this && !gone
    }

    fn show_look(&self, store: &Store, look: Look) {
        store.set_shared_can(crate::safety::rows(&look.can));
        store.set_shared_risks(crate::safety::rows(&look.risks));
        let count = |n: Option<u64>| n.map_or(-1, |n| n.min(i32::MAX as u64) as i32);
        store.set_shared_here(count(look.here));
        store.set_shared_all(count(look.offer.apps));
        store.set_shared_key(look.offer.fingerprint.as_deref().map(crate::added::in_groups).unwrap_or_default().into());
        store.set_shared_state(2);
        *self.shared_plugins.look.lock().unwrap() = Some(look);
    }

    fn ask_about_look(self: &Arc<Self>, ui: &AppWindow, look: Look) {
        self.show_look(&ui.global::<Store>(), look.clone());
        self.ask_to_add(ui, &look.plugin, &look.can, &look.risks);
    }

    /// The question a TV asks in place of a page: what the plugin can do, and what to know.
    fn ask_to_add(self: &Arc<Self>, ui: &AppWindow, plugin: &Plugin, can: &[safety::Fact], risks: &[safety::Fact]) {
        let store = ui.global::<Store>();
        let (id, title) = (plugin.id.clone(), format!("Add {}?", plugin.name));
        let words =
            |facts: &[safety::Fact]| facts.iter().map(|fact| i18n::tr(&fact.text)).collect::<Vec<_>>().join(" ");
        let (can, risks) = (words(can), words(risks));
        let apps = match (store.get_shared_here(), store.get_shared_all()) {
            (here @ 0.., all) => i18n::tr(&format!("Apps for this device: {here} of {all}")),
            _ => String::new(),
        };
        self.ask(ui, 1, &title, "", Guarded::SharedPlugin(id));
        let text: Vec<String> = [can, risks, apps].into_iter().filter(|line| !line.is_empty()).collect();
        store.set_gate_text(text.join("\n\n").into());
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Add"));
    }

    /// The answer to it.
    pub(crate) fn answer_look(self: &Arc<Self>, ui: &AppWindow, id: &str, yes: bool) {
        if yes {
            self.request_setting(ui, Change::SharedPlugin(id.to_string()));
        } else {
            self.stop_looking(&ui.global::<Store>());
        }
    }

    /// The PIN that adding it asks for was not given. A TV shows it nowhere any more;
    /// elsewhere its page is still open.
    pub(crate) fn look_cancelled(&self, store: &Store) {
        if store.get_shell() == Shell::Tv {
            self.stop_looking(store);
        }
    }

    /// What was fetched to look at a repository the person then did not add goes.
    fn forget_accepted(&self, accepted: &Accepted) {
        if let Accepted::Repository(repository) = accepted {
            self.catalog().forget_repository(repository);
        }
    }

    fn stop_looking(&self, store: &Store) {
        self.shared_plugins.turn.fetch_add(1, Ordering::SeqCst);
        store.set_shared_state(0);
        store.set_shared_said(SharedString::new());
        store.set_shared_here(-1);
        store.set_shared_all(-1);
        store.set_shared_key(SharedString::new());
        *self.shared_plugins.theme.lock().unwrap() = None;
        if let Some(look) = self.shared_plugins.look.lock().unwrap().take() {
            self.forget_accepted(&look.offer.accepted);
        }
    }

    /// Add the plugin being looked at. What to know was on its page, beside the button.
    pub(crate) fn add_shared_plugin(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let theme = self.shared_plugins.theme.lock().unwrap().take_if(|plugin| plugin.id == id);
        if let Some(theme) = theme {
            return self.add_theme(ui, theme);
        }
        let look = self.shared_plugins.look.lock().unwrap().take_if(|look| look.plugin.id == id);
        let Some(look) = look else { return };
        let added =
            AddedPlugin { id: look.plugin.id, address: address_of(&look.offer.accepted).to_string(), warned: false };
        if let Accepted::Repository(repository) = &look.offer.accepted {
            // One of those listed already is switched on instead. (It is Crumpet Market's
            // own from then on, and not remembered as a plugin.)
            if let Some(id) = repository.built_in {
                self.catalog().forget_repository(repository);
                self.switch_repository(ui, id, true);
                return self.show_plugins_view(ui, view::YOURS);
            }
        }
        self.shared_plugins.adding.lock().unwrap().push(added);
        *self.store_offer.lock().unwrap() = Some(look.offer);
        self.answer_store(ui, true);
        self.show_plugins_view(ui, view::YOURS);
    }

    /// The store at this address was added, or was not: the plugin that it came with,
    /// where it came with one, is remembered only with its store.
    pub(crate) fn plugin_settled(&self, ui: &AppWindow, address: &str, there: bool) {
        let mut adding = self.shared_plugins.adding.lock().unwrap();
        let of_it: Vec<AddedPlugin> = adding.extract_if(.., |one| same_place(&one.address, address)).collect();
        drop(adding);
        let Some(added) = of_it.into_iter().next_back().filter(|_| there) else { return };
        self.update_state(ui, |state| {
            state.settings.plugins.retain(|kept| kept.id != added.id && !same_place(&kept.address, &added.address));
            state.settings.plugins.push(added);
        });
    }

    /// An added store is taken away: the plugin it came with goes too.
    pub(crate) fn forget_plugin(&self, ui: &AppWindow, address: &str) {
        self.update_state(ui, |state| state.settings.plugins.retain(|kept| !same_place(&kept.address, address)));
    }

    /// Where the person has plugins from Community, read the public list of those
    /// reported, now and then while Crumpet Market is open, and say if one of theirs is on
    /// it. It is not switched off for them: that is theirs to decide.
    pub(crate) fn check_reported(self: &Arc<Self>) {
        let none = self.state().settings.plugins.is_empty();
        let shared = &self.shared_plugins;
        if none
            || !reports_again(
                shared.reported_at.load(Ordering::SeqCst),
                shared.reported_tried.load(Ordering::SeqCst),
                now_unix(),
            )
            || shared.asking_reported.swap(true, Ordering::SeqCst)
        {
            return;
        }
        self.job(
            |app| {
                app.shared_plugins.reported_tried.store(now_unix(), Ordering::SeqCst);
                app.catalog().reported_plugins()
            },
            |app, ui, reported| {
                app.shared_plugins.asking_reported.store(false, Ordering::SeqCst);
                let Some(reported) = reported else { return };
                app.shared_plugins.reported_at.store(now_unix(), Ordering::SeqCst);
                *app.shared_plugins.reported.lock().unwrap() = Some(reported);
                let kept = app.state().settings.plugins;
                let found: Vec<AddedPlugin> =
                    kept.into_iter().filter(|kept| !kept.warned && app.why_reported(kept).is_some()).collect();
                if let Some(first) = found.first() {
                    let name = first.id.rsplit('/').next().unwrap_or_default();
                    let said = match found.len() {
                        1 => i18n::tr(&format!("The plugin {name} was reported. See Plugins.")),
                        // (Which ones, each of them says for itself there.)
                        n => i18n::trn(
                            "{n} of your plugins was reported. See Plugins.",
                            "{n} of your plugins were reported. See Plugins.",
                            n,
                        ),
                    };
                    app.toast(ui, &said, true);
                    app.update_state(ui, |state| {
                        let kept = state.settings.plugins.iter_mut();
                        kept.filter(|kept| found.iter().any(|found| found.id == kept.id))
                            .for_each(|kept| kept.warned = true);
                    });
                }
                // (The stores' own rows, which a TV shows, say it too.)
                app.refresh_settings(ui);
            },
        );
    }

    /// Open the guide to making a plugin, or GitHub's form for reporting one.
    pub fn plugin_guide(&self, ui: &AppWindow, report: bool) {
        self.open_address(ui, if report { plugins::REPORT } else { plugins::HOW_TO });
    }
}

#[cfg(test)]
mod tests;
