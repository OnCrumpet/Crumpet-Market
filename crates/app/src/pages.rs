//! Filling the pages from the catalog and the saved state: home, the library and the
//! lists that load after the window is up.

use crate::cards::{at_the_top, spread_shares, tint_for, version_known};
use crate::home_tabs::{self, HomeTab, Narrowed};
use crate::library::no_more_updates;
use crate::state::{now_unix, InstalledApp};
use crate::text::{counted, initials, kind_of, l, ratings_text};
use crate::{
    categories, i18n, App, AppCard, AppWindow, LibraryRow, Section, Shell, SourceChoice, Store, TvWay, VersionChoice,
};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::index::Section as CoreSection;
use crumpet_fetch::model::{age_label, date_from_unix, AppId, AppSummary, SourceKind};
use crumpet_fetch::picks::Why;
use crumpet_fetch::platform::FormFactor;
use crumpet_fetch::related::Member;
use crumpet_fetch::source::in_a_browser;
use crumpet_fetch_install::ai_models;
use crumpet_fetch_install::install;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Another of an app's sources that has it for less ("$17.99 on GOG"), with its usual price
/// there and how much is off, where that is a sale.
#[derive(Default)]
struct Cheaper {
    said: SharedString,
    was: SharedString,
    off: SharedString,
}

/// How many picks the top of the home page turns through in a day.
const PICKS: usize = 5;

/// Why an app is one of the day's picks, in a few words for its banner. (Nothing of ratings
/// where the person has switched those off since it was chosen.)
fn picked_for(why: &Why, no_ratings: bool) -> SharedString {
    match why {
        Why::Updated | Why::Gem if no_ratings => SharedString::new(),
        Why::Popular => l("Among the most used"),
        Why::Rising(store) => l(format!("On the rise at {store}")),
        Why::Because(name) => l(format!("Because you have {name}")),
        Why::Updated => l("Updated lately and rated well"),
        Why::Gem => l("Known to few, rated very highly"),
        Why::Any => SharedString::new(),
    }
}

/// A pick with all that today's lists say of it. Of a day's picks only what they are is kept
/// (not how many use one, nor its price), so without this a figure would be on the banner
/// when they are chosen and gone when Home is put up again. Its words are in the language of
/// the lists, too, where that was changed since.
fn told_in_full(pick: &AppSummary, own_rows: &[CoreSection], lists: &[CoreSection]) -> AppSummary {
    let mut listed = own_rows.iter().chain(lists).flat_map(|row| &row.apps).filter(|app| app.id == pick.id);
    let Some(mut app) = listed.next().cloned() else { return pick.clone() };
    for other in listed.chain([pick]) {
        crate::cards::filled_from(&mut app, other);
        priced_from(&mut app, other);
        app.adult |= other.adult;
        app.restricted |= other.restricted;
        if app.summary.trim().is_empty() {
            app.summary = other.summary.clone();
        }
        app.icon_url = app.icon_url.take().or_else(|| other.icon_url.clone());
        app.min_age = app.min_age.or(other.min_age);
        if app.categories.is_empty() {
            app.categories = other.categories.clone();
        }
        app.controls.join(other.controls);
    }
    app
}

/// A pick with what its own page said of it: that stays, too, when the lists come after it.
/// Nothing where the page says it is for adults, or for a family to go without: no list had
/// said so when it was chosen, and such a thing is not put forward.
fn with_its_page(mut app: AppSummary, page: Option<&AppSummary>) -> Option<AppSummary> {
    if let Some(page) = page {
        if page.adult || page.restricted {
            return None;
        }
        crate::cards::filled_from(&mut app, page);
        priced_from(&mut app, page);
    }
    Some(app)
}

/// What another entry of the same app says it costs, and what people think of it, where this
/// one says neither. (The price and what it was before belong together.)
fn priced_from(app: &mut AppSummary, other: &AppSummary) {
    if app.price.is_none() {
        app.price = other.price.clone();
        app.discount = other.discount.clone();
    }
    app.rating = app.rating.or(other.rating);
}

/// How one of Crumpet Market's own rows was made, for the line under its title.
fn how_made(title: &str) -> &'static str {
    match title {
        "Made for TV" => "Made to be used on a TV, the most used first",
        "Works on handhelds" => "Works with a handheld’s controls, the most used first",
        "Web apps" => "Websites that open like an app, the most used first",
        "Operating systems" => "Given away by their makers, for another computer",
        _ => "What people use most, kept to what runs here",
    }
}

/// Apps named in a line: "Quill", "Quill and Handoff", "Quill, Handoff and Tunebox",
/// and past three, how many more.
fn names_in_a_line(apps: &[AppCard]) -> SharedString {
    let name = |n: usize| apps[n].name.to_string();
    let said = match apps.len() {
        0 => String::new(),
        1 => name(0),
        2 => i18n::tr("{} and {}").replacen("{}", &name(0), 1).replacen("{}", &name(1), 1),
        3 => l(format!("{}, {} and {}", name(0), name(1), name(2))).to_string(),
        n => i18n::trn("{}, {} and {n} more", "{}, {} and {n} more", n - 2).replacen("{}", &name(0), 1).replacen(
            "{}",
            &name(1),
            1,
        ),
    };
    said.into()
}

/// Where on the TV's Home the row that browses one source stands: after this many of its
/// rows, without the picks.
const TV_BROWSE_AFTER: usize = 3;

/// How often the pages have been made again, and how long that took in all, in
/// thousandths of a millisecond: read by a timed script run (see `script::timings`).
static REFRESHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static REFRESH_MICROS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many times the pages were made again, and the milliseconds it took in all.
pub(crate) fn refreshes() -> (u64, f64) {
    (REFRESHES.load(Ordering::Relaxed), REFRESH_MICROS.load(Ordering::Relaxed) as f64 / 1000.0)
}

/// How far one source has been followed at the end of the home page.
#[derive(Default)]
pub(crate) struct Paging {
    /// The last helping had of it (see `Source::more`); 0 before the first.
    step: usize,
    /// It said it has no more.
    done: bool,
    /// Its next helping has been asked for and has not come.
    busy: bool,
    /// How many times running it could not be had, and when to ask again.
    failures: u32,
    pub(crate) wait_until: Option<std::time::Instant>,
}

impl Paging {
    /// Whoever was asked will not be heard: it may be asked again.
    pub(crate) fn asked_again(&mut self) {
        self.busy = false;
    }
}

/// Between a row's title and its place in a run of rows of that name ("Top sellers
/// on Steam", and its second and third helpings at the end of the home page): never
/// shown, and in no title a source gives.
const NTH: char = '\u{1f}';

/// A row's title without its place in such a run.
pub(crate) fn plain_title(title: &str) -> &str {
    title.split(NTH).next().unwrap_or(title)
}

/// A row's title as it is shown: in the person's language, and with its place in
/// the run where it is not the first.
fn row_title(title: &str) -> SharedString {
    match title.split_once(NTH) {
        Some((name, nth)) => format!("{}  ·  {nth}", l(name)).into(),
        None => l(title),
    }
}

/// What removing an app from the library does, said before it is done (what it does is
/// `App::forget_removed`): a file the store placed is deleted, a web app leaves the
/// person's apps, what Flatpak, Windows, Android or the system's package manager has is
/// uninstalled by them, a home server is taken off the computer it runs on, and anything
/// else is only forgotten here. `kept` is its entry
/// in the library (none for one that something else put on the device); [`App::removal_of`]
/// knows more of one that has one.
pub(crate) fn removal(id: &str, kept: Option<&crate::state::InstalledApp>) -> &'static str {
    removal_on(cfg!(target_os = "android"), id, kept)
}

/// The same, told whether this is Android, where Android takes apps off.
fn removal_on(android: bool, id: &str, kept: Option<&crate::state::InstalledApp>) -> &'static str {
    let source = AppId::parse(id).map(|id| id.source);
    // (Windows' own packages; elsewhere an `.msi` runs in a Windows of its own, which
    // the store placed.)
    let by_windows = kept.is_some_and(|app| app.file.to_lowercase().ends_with(".msi")); // (not shown)
    let purged = kept.is_some_and(|app| app.package.starts_with("apt:")); // (not shown)
                                                                          // (As `App::android_package` finds it: what neither says which app it is on the device
                                                                          // nor comes from a store that names it so can only be forgotten.)
    let androids = kept.is_some_and(|app| app.package.starts_with("android:")) // (not shown)
        || matches!(source, Some(SourceKind::FDroid | SourceKind::GooglePlay | SourceKind::Obtainium));
    let placed = kept.filter(|app| app.store_managed).and_then(|app| app.path.as_deref()).map(Path::new);
    let model = kept.and_then(|app| app.path.as_deref()).is_some_and(|path| ai_models::is_model(path.as_ref()));
    if matches!(source, Some(SourceKind::AddOns | SourceKind::Extensions)) {
        "This takes it out of what it was added to, with anything that only came along with it."
    } else if id.starts_with("server:") {
        // (Which may be another one at home, so not "this device".)
        "This takes it off the computer it runs on. What it kept stays there."
    } else if model && kept.is_some_and(|app| app.store_managed) {
        "This deletes the model from Jan and from this device."
    } else if model {
        "This only forgets the model here. You got it in Jan yourself, and can delete it there."
    } else if android && androids {
        "This uninstalls it from this device."
    } else if purged {
        "This uninstalls it, with the settings it keeps on the system. Your own files stay."
    } else if placed.is_some_and(install::unpacked::is_launcher) {
        // (Its folder goes, and many programs that come in an archive keep things there.)
        "This uninstalls it from this device, with everything you saved in it."
    } else if placed.is_some_and(install::fonts::is_font) {
        "This uninstalls it from this device."
    } else if kept.is_some_and(|app| app.store_managed) {
        "This deletes the app's file from your Applications folder."
    } else if in_a_browser(id, "").is_some() {
        "This removes it from your apps."
    } else if kept.is_some_and(|app| !app.package.is_empty() || !app.flatpak.is_empty())
        || by_windows
        // (Homebrew's programs are taken off by it. Its Mac apps were only opened for the
        // person to put in place, as any `.dmg` is.)
        || AppId::parse(id).is_some_and(|id| {
            id.source == SourceKind::Homebrew && id.key.starts_with(crumpet_fetch::source::linuxbrew::FORMULA)
        })
        || matches!(
            source,
            Some(
                SourceKind::Flathub
                    | SourceKind::FlatpakStore
                    | SourceKind::Steam
                    | SourceKind::Snap
                    | SourceKind::OpenStore
                    | SourceKind::Winget
                    | SourceKind::Scoop
                    | SourceKind::Pacman
                    | SourceKind::Apt
                    | SourceKind::Dnf
                    | SourceKind::Zypper
                    | SourceKind::Apk
            )
        )
    {
        "This uninstalls it from this device."
    } else {
        "This only forgets the app here. To uninstall it, use your system's software manager."
    }
}

/// The main button's "what it needs first" where that is turning Flathub on, not
/// installing a package (see `App::install_helper`).
pub(crate) const TURN_ON_FLATHUB: &str = "turn-on:flathub"; // (not shown)

/// What Fetch says of a Steam game where there is no Steam.
pub(crate) const NO_STEAM: &str = "Steam is not installed on this device.";
/// The same for Arch's multilib (see `installing::turn_on_multilib`).
pub(crate) const TURN_ON_MULTILIB: &str = "turn-on:multilib"; // (not shown)

impl App {
    /// Discover, the TV rows and the library all depend on the same data; redraw them
    /// together so "Installed" and "Update" markers never disagree between pages.
    ///
    /// Several things ending at once (a start-up's worth of lists arriving) each ask
    /// for this. The first asking in a turn of the event loop is done there and
    /// then, so whoever asked sees the pages as they now are; the rest of that turn's
    /// become one more, when the turn is over.
    pub fn refresh(&self, ui: &AppWindow) {
        let me = self.me.get().and_then(std::sync::Weak::upgrade).filter(|_| !self.inline);
        if let Some(me) = me {
            if self.refreshed.swap(true, Ordering::SeqCst) {
                self.refresh_due.store(true, Ordering::SeqCst);
                return;
            }
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                me.refreshed.store(false, Ordering::SeqCst);
                if !me.refresh_due.swap(false, Ordering::SeqCst) {
                    return;
                }
                if let Some(ui) = weak.upgrade() {
                    me.refresh_timed(&ui);
                    me.load_pictures(&ui);
                }
            });
        }
        self.refresh_timed(ui);
    }

    /// Has all come that the day's picks are chosen from? They are settled for the day then.
    pub fn picks_can_settle(&self) -> bool {
        let come = [&self.collections_in, &self.charts_in, &self.ratings_in, &self.looked_through];
        come.iter().all(|come| come.load(Ordering::SeqCst))
    }

    /// The day's picks, as cards that say why each is one (see `crumpet_fetch::picks`).
    fn picks_of_the_day(&self, own_rows: &[CoreSection], demo: bool, here: &Narrowed) -> Vec<AppCard> {
        let mut have: Vec<(AppId, String)> = Vec::new();
        for app in &self.state.lock().unwrap().library {
            have.extend(AppId::parse(&app.id).map(|id| (id, app.name.clone())));
        }
        for (id, name) in &self.elsewhere.read().unwrap().apps {
            have.extend(AppId::parse(id).map(|id| (id, name.clone())));
        }
        let lists = self.collections.lock().unwrap().clone();
        let from = crumpet_fetch::picks::From {
            rows: own_rows,
            lists: &lists,
            all_in: self.picks_can_settle(),
            have: &have,
            all_here: self.looked_through.load(Ordering::SeqCst),
            // (Under test it is always the first day, so the page is the same whenever the
            // tests run.)
            day: if self.inline { 0 } else { now_unix() / (24 * 60 * 60) },
            how_many: PICKS,
        };
        // (The made-up catalog has nothing to say of the days: its apps are not the device's.)
        let kept = (self.real_device && !demo).then_some(self.dirs.cache.as_path());
        let picks = self.catalog().picks_of_the_day(kept, from);
        let no_ratings = self.state.lock().unwrap().settings.hide_ratings;
        picks
            .iter()
            // (The day's are the day's, on every tab: each shows those that belong there.)
            .filter(|pick| here.holds(&pick.app, true))
            .filter_map(|pick| {
                let page = self.pick_listed(&pick.app.id.to_string());
                let app = with_its_page(told_in_full(&pick.app, own_rows, &lists), page.as_ref())?;
                Some(AppCard {
                    picked_for: picked_for(&pick.why, no_ratings),
                    ..self.filled_pick(at_the_top(self.card(&app)))
                })
            })
            // (On the device after all, by what only a card finds out.)
            .filter(|card| !card.installed)
            .collect()
    }

    fn refresh_timed(&self, ui: &AppWindow) {
        let began = std::time::Instant::now();
        self.refresh_now(ui);
        REFRESHES.fetch_add(1, Ordering::Relaxed);
        REFRESH_MICROS.fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    }

    fn refresh_now(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        self.ask_how_played();
        // The bundled starter list first, then the lists the sources keep themselves.
        let mut featured = self.catalog().featured_at_once();
        // Crumpet Market is not recommended in Crumpet Market: whoever sees this page has it.
        for row in &mut featured {
            row.apps.retain(|app| !crumpet_fetch::model::is_itself(&app.id));
        }
        // Crumpet Market's own rows, before the sources' lists join them: what the day's picks
        // are chosen from first, so that they are never simply what a store is selling this week.
        let own_rows = featured.clone();
        // Each app of Crumpet Market's own rows from the source its page would lead
        // with, where it is known at several. (A store's own lists stay that store's.)
        for row in &mut featured {
            for app in &mut row.apps {
                // Installed from another source than the one the row names (Firefox from
                // the snap, where the row has Flathub's): that copy, the one that is here.
                let id = app.id.to_string();
                let here_as = (self.state.lock().unwrap().installed(&id).is_none()
                    && !self.elsewhere.read().unwrap().ids.contains(&id.to_ascii_lowercase()))
                .then(|| self.same_app_here(&id, &app.name))
                .flatten()
                .and_then(|other| AppId::parse(&other));
                if let Some(best) = here_as.or_else(|| self.best_known_source(app)) {
                    let mut moved = app.clone();
                    moved.id = best;
                    moved.installed_version = None;
                    moved.price = None;
                    moved.discount = None;
                    moved.popularity = None;
                    *app = moved;
                }
            }
        }
        let later = self.later.lock().unwrap().clone();
        // The sources' lists say more of many of them than Crumpet Market's own rows do.
        {
            let collections = self.collections.lock().unwrap();
            let listed: HashMap<&AppId, &AppSummary> =
                collections.iter().chain(&later).flat_map(|section| &section.apps).map(|app| (&app.id, app)).collect();
            for app in featured.iter_mut().flat_map(|row| &mut row.apps) {
                if let Some(listed) = listed.get(&app.id) {
                    crate::cards::filled_from(app, listed);
                }
            }
        }
        // What a row above already shows is not shown again further down: the same
        // few well-known apps would otherwise fill the start of every list.
        // Nor is the same thing from another source: a game high on both Steam's and
        // GOG's lists is one card, which says it has both.
        let mut seen = crate::one::Shown::default();
        for app in featured.iter().flat_map(|section| &section.apps) {
            seen.first(app);
        }
        // (Nor in a row what the banner of giveaways has.)
        let given = self.giveaways_left();
        for (one, _) in &given {
            seen.first(&one.app);
        }
        let on_tv = self.platform.read().unwrap().form_factor == FormFactor::Tv;
        for mut section in self.collections.lock().unwrap().iter().cloned().chain(later) {
            section.apps.retain(|app| !crumpet_fetch::model::is_itself(&app.id) && seen.first(app));
            if section.apps.is_empty() {
                continue;
            }
            // A source's list of one kind of app (Flathub's games) joins the row of
            // that kind, after the apps used most.
            match featured.iter_mut().find(|row| row.title == section.title) {
                Some(row) => row.apps.extend(section.apps),
                // Nobody writes code from the sofa: a TV gets no rows it did not have.
                None if on_tv && crumpet_fetch::essentials::is_kind_row(&section.title) => {}
                None => {
                    // Rows of a kind stay together, ahead of "Web apps" and the
                    // sources' own lists of what is popular.
                    let at = match crumpet_fetch::essentials::is_kind_row(&section.title) {
                        true => featured.iter().position(|row| row.title == "Web apps").unwrap_or(featured.len()),
                        // What a games store has on sale goes straight after the games.
                        false if section.title == "On sale" => featured
                            .iter()
                            .position(|row| row.title == "Games")
                            .map_or(featured.len(), |games| games + 1),
                        false => featured.len(),
                    };
                    featured.insert(at, section);
                }
            }
        }
        // The category chosen to browse shows everything in it, not a home page's few.
        let browsing = self.browsing.lock().unwrap().clone();
        if let Some((title, apps)) = browsing.as_ref().filter(|(_, apps)| !apps.is_empty()) {
            if let Some(row) = featured.iter_mut().find(|row| row.title == *title) {
                row.apps = apps.iter().filter(|app| !crumpet_fetch::model::is_itself(&app.id)).cloned().collect();
            }
        }
        // A TV recommends what belongs on a TV (see `AppSummary::suits_tv`); a search
        // there finds the rest.
        if on_tv {
            for row in &mut featured {
                row.apps.retain(|app| app.suits_tv());
            }
            // A row left with a single app is no row: across a room it looks like
            // something failed to load. (The starter list's rows keep to the same.)
            featured.retain(|row| row.apps.len() > 1);
        }
        // Only the apps, or only the games, where the person chose one of the tabs.
        self.show_home_tabs(&store, &featured);
        let tab = self.home_tab(ui);
        let here = Narrowed::new(tab, &featured);
        let titles: HashSet<String> = own_rows.iter().map(|row| row.title.clone()).collect();
        home_tabs::narrow(&mut featured, tab, &titles);
        let to_sections = |list: &[CoreSection]| -> Vec<Section> {
            list.iter()
                .map(|s| {
                    let title = row_title(&s.title);
                    let kind = categories::row_kind(&s.title);
                    Section { apps: self.cards_under(&title, &s.apps), title, kind, ..Default::default() }
                })
                .collect()
        };
        // Built once and shared with the TV's rows below: the same tiles, not a second set.
        let mut home = to_sections(&featured);
        // What a games store has on sale is a banner of its own on a desktop and a phone,
        // saying how many there are and from where; so it is on a TV, with the same line.
        for (row, list) in home.iter_mut().zip(&featured) {
            if list.title == "On sale" {
                let mut from: Vec<String> = Vec::new();
                for app in &list.apps {
                    let name = crate::cards::summary_source_name(app);
                    if !from.contains(&name) {
                        from.push(name);
                    }
                }
                let said =
                    i18n::trn("{n} game you can run, from {}", "{n} games you can run, from {}", list.apps.len());
                row.look = 1;
                row.note = said.replace("{}", &from.join(", ")).into();
            }
        }
        // Every other row says how it was made, under its title: what is most used, and whose
        // lists joined it; or a source's own list, marked in its colour.
        let mut mine_here = own_rows.clone();
        home_tabs::narrow(&mut mine_here, tab, &titles);
        let own: HashMap<&str, HashSet<String>> = mine_here
            .iter()
            .map(|row| (row.title.as_str(), row.apps.iter().map(|app| app.id.to_string()).collect()))
            .collect();
        for (row, list) in home.iter_mut().zip(&featured).filter(|(row, _)| row.note.is_empty()) {
            let mine = own.get(list.title.as_str());
            let mut joined: Vec<String> = Vec::new();
            for app in &list.apps {
                let label = crate::cards::summary_source_name(app);
                if !mine.is_some_and(|ids| ids.contains(&app.id.to_string())) && !joined.contains(&label) {
                    joined.push(label);
                }
            }
            let from = joined.iter().map(|label| i18n::tr(label)).collect::<Vec<_>>().join(", ");
            (row.note, row.marked) = match (mine.is_some(), joined.len()) {
                (true, 0) => (l(how_made(&list.title)), false),
                (true, _) => (l(format!("What people use most, then from {from}")), false),
                (false, 1) => (l(format!("{from}’s own list, kept to what runs here")), true),
                (false, _) => (l(format!("From {from}, kept to what runs here")), false),
            };
        }
        // The games played last, first of all: what the person is most likely to want.
        // (Not in a category being browsed: that page is the category's.)
        if browsing.is_none() {
            // Then what the person bought or saved and has not installed.
            // (A program used through Steam is among what was played, and is no game.)
            let played = self.continue_row().filter(|_| tab != HomeTab::Apps).and_then(|mut row| {
                let cards: Vec<AppCard> = row.apps.iter().filter(|card| here.holds_id(&card.id)).collect();
                row.apps = ModelRc::new(VecModel::from(cards));
                (row.apps.row_count() > 0).then_some(row)
            });
            let mine: Vec<Section> = [played, self.yours_row(&here)].into_iter().flatten().collect();
            home.splice(0..0, mine);
            // What is popular now across the stores, near the top: a chart, not a row.
            if let Some(row) = self.top_row(&here) {
                home.insert(2.min(home.len()), row);
            }
            // A big new version of something the person has, under the first rows.
            if let Some(row) = self.big_update_row(&here) {
                home.insert(2.min(home.len()), row);
            }
            // Apps that do the same job as one the person has, a little further down:
            // something to weigh, not the first thing seen.
            if let Some(row) = self.side_by_side_row(&here) {
                home.insert(3.min(home.len()), row);
            }
            // A store that said to stop asking, and until when: among the first rows,
            // where what it would have added is missing.
            if let Some(row) = self.limit_row(ui, tab) {
                home.insert(3.min(home.len()), row);
            }
        }
        // The panels about the device and about Crumpet Market itself, and what is said of
        // apps of every kind, are the whole page's.
        if browsing.is_none() && tab == HomeTab::Everything {
            // A few things that would make Crumpet Market work better here, as small banners.
            if let Some(row) = self.tips_row(ui) {
                home.insert(1.min(home.len()), row);
            }
            // What the makers of the person's apps wrote lately: a reason to come back
            // to Home besides installing something.
            if let Some(row) = self.home_news_row(ui) {
                home.insert(5.min(home.len()), row);
            }
            // One review of one of the day's picks, further down.
            if let Some(row) = self.home_review_row(ui) {
                home.insert(7.min(home.len()), row);
            }
            // The sources, in their colours, near the end: what the colours on every
            // card mean, and the way to more of them.
            if let Some(row) = self.home_sources_row(ui) {
                home.insert(9.min(home.len()), row);
            }
            // What is taking room, largest first: a way in to removing things.
            if let Some(row) = self.room_row(ui) {
                home.insert(10.min(home.len()), row);
            }
        }
        // On a TV the page opens on the day's picks and the row under them, which is
        // the device's own first row ("Made for TV"): what the person was playing
        // comes next, not first. Across a room the first thing seen is the shop
        // window; on a desk it stays what they are most likely to open.
        if on_tv && browsing.is_none() {
            let first = featured.first().map(|row| l(&row.title));
            if let Some(at) = first.and_then(|title| home.iter().position(|row| row.title == title)) {
                let row = home.remove(at);
                home.insert(0, row);
            }
        }
        // What is given away for a while comes before anything that is there every day, but
        // for what the person was playing (and on a TV the row the page opens on). (Each tab
        // has what belongs under it, as everywhere: these are games so far.)
        let given: Vec<_> = given.into_iter().filter(|(one, _)| here.holds(&one.app, true)).collect();
        if browsing.is_none() {
            if let Some(row) = self.giveaways_row(ui, given) {
                let playing = home.iter().take(2).position(|row| row.title == i18n::tr("Continue playing"));
                let at = playing.map_or(usize::from(on_tv), |at| at + 1);
                home.insert(at.min(home.len()), row);
            }
        }
        // A row of Home's own ("Continue playing") shown in full is no category, and
        // stays chosen.
        let own_row = home.iter().any(|row| row.title == store.get_category());
        if !own_row && !featured.iter().any(|s| i18n::tr(&s.title) == store.get_category().as_str()) {
            store.set_category(SharedString::new());
        }
        let picks = self.picks_of_the_day(&own_rows, store.get_demo(), &here);
        if let Some(made) = crate::models::put(store.get_picks(), picks.clone()) {
            store.set_picks(made);
        }
        // Further down a page that goes on and on, the day's other picks come back one
        // at a time between the rows, every few rows. (Not on a TV, where the picks
        // are a row of their own.)
        let mut shown = home.clone();
        if browsing.is_none() {
            for (n, at) in [4, 9, 14].into_iter().enumerate() {
                let Some(pick) = picks.get(n + 1).filter(|_| at < shown.len()) else { break };
                let one = ModelRc::new(VecModel::from(vec![pick.clone()]));
                shown.insert(
                    at,
                    Section { title: pick.name.clone(), apps: one, look: 4, pick: n as i32 + 1, ..Default::default() },
                );
            }
        }
        // (Rows of apps: the panels among them, the sources' and the room's, are not rows.)
        store.set_home_end_note(self.home_end_note(shown.iter().filter(|section| section.look == 0).count()));
        if let Some(made) = crate::models::put_sections(store.get_sections(), shown) {
            store.set_sections(made);
        }
        crate::pictures::tint_banners(ui);

        let state = self.state();
        let updates = self.updates.lock().unwrap().clone();
        let now = now_unix();
        let mut rows: Vec<LibraryRow> = state
            .library
            .iter()
            .map(|app| {
                // Entries that came from a backup or an older file have no install time.
                let age = if app.installed_at == 0 {
                    String::new()
                } else {
                    age_label(&date_from_unix(app.installed_at as i64), now)
                };
                // The kind of file is on the app's page; here the version and age are enough.
                // (Each put into the person's language by itself: together, with the version
                // first, no text of ours would be known by its pattern.)
                let mut detail = l(app.version_to_show()).to_string();
                if !age.is_empty() {
                    let installed = l(format!("installed {age}"));
                    detail = if detail.is_empty() { installed.into() } else { format!("{detail}  ·  {installed}") };
                }
                let (status, status_text) = match updates.get(&app.id) {
                    // (Nobody looks, so nobody says that it is up to date.)
                    _ if app.without_updates() => (0, no_more_updates(app).to_string()),
                    None => (0, String::new()),
                    Some(UpdateStatus::UpToDate) if app.held => (2, format!("Kept at {}", app.version)),
                    Some(UpdateStatus::UpToDate) if !app.skipped_version.is_empty() => {
                        (2, format!("Up to date  ·  skipping {}", app.skipped_version))
                    }
                    Some(UpdateStatus::UpToDate) => (2, "Up to date".to_string()),
                    Some(UpdateStatus::Available { version, .. }) => (3, format!("Update available: {version}")),
                    Some(UpdateStatus::Unknown(why)) => (4, format!("Couldn't check: {why}")),
                };
                // How long it was played and when last, where it was started from here.
                let played = self.played_text(&app.id);
                if !played.is_empty() {
                    detail = format!("{detail}  ·  {played}");
                }
                LibraryRow {
                    card: self.library_card(app),
                    detail: detail.into(),
                    status,
                    status_text: l(status_text),
                    store_managed: app.store_managed,
                    removal: self.removal_said(app),
                    outside: false,
                }
            })
            .collect();
        // Apps with an update waiting come first; otherwise most recently installed first.
        rows.sort_by_key(|r| r.status != 3);
        let waiting: Vec<AppCard> = rows.iter().filter(|r| r.status == 3).map(|r| r.card.clone()).collect();
        // (With them what is on this device from elsewhere and is updated from here all
        // the same: see `App::looked_after`.)
        let also = self.elsewhere.read().unwrap().apps.clone();
        let also = also.into_iter().filter(|(id, _)| self.newer_outside(id).is_some());
        let update_ready: Vec<AppCard> =
            waiting.iter().cloned().chain(also.map(|(id, name)| self.outside_card(&state, &id, &name))).collect();
        let update_count = update_ready.len();
        store.set_updates_count(update_count as i32);
        store.set_updates_names(names_in_a_line(&update_ready));
        store.set_updates_ready(ModelRc::new(VecModel::from(update_ready.into_iter().take(3).collect::<Vec<_>>())));
        // Everything waiting, whoever looks after it: the library's own, what the
        // system's tools have (firmware too), and what came from the AUR. With more
        // than one, there is an "Update all".
        let system = self.system_check.lock().unwrap().as_ref().map_or(0, |check| check.pending.len());
        let aur = self.aur.lock().unwrap().pending.len();
        store.set_all_waiting((update_count + system + aur) as i32);
        let mut everything = rows.clone();
        if let Some(made) = crate::models::put(store.get_library(), rows) {
            store.set_library(made);
        }
        let favourites: Vec<AppCard> =
            crate::one::once_each(state.favourites.iter().map(|f| self.favourite_card(f)).collect());
        if let Some(made) = crate::models::put(store.get_favourites(), favourites) {
            store.set_favourites(made);
        }
        // How many of them are not on this device yet: "Install them all" is for those.
        store.set_favourites_to_install(
            state.favourites.iter().filter(|f| self.is_missing(&state, &f.id)).count() as i32
        );
        store.set_is_favourite(state.is_favourite(store.get_app().id.as_str()));
        store.set_can_open(self.to_start(store.get_app().id.as_str(), store.get_app().name.as_str()).is_some());
        store.set_in_library(state.installed(store.get_app().id.as_str()).is_some());
        self.show_uninstall_note(&store, state.installed(store.get_app().id.as_str()));
        store.set_some_without_updates(state.library.iter().any(InstalledApp::without_updates));
        store.set_held(state.installed(store.get_app().id.as_str()).is_some_and(|app| app.held));
        store.set_app_auto_update(auto_choice(state.installed(store.get_app().id.as_str())));
        store.set_can_uninstall(self.can_uninstall(&state, &store));
        self.show_outside_update(&store);
        store.set_queued(self.is_queued(store.get_app().id.as_str()));
        let checked = self.last_checked.load(Ordering::SeqCst);
        store.set_last_checked(l(match now.saturating_sub(checked) {
            _ if checked == 0 => String::new(),
            s if s < 90 => "just now".to_string(),
            s if s < 3600 => {
                let minutes = s / 60;
                counted(minutes, "{n} minute ago", "{n} minutes ago")
            }
            s => {
                let hours = s / 3600;
                counted(hours, "{n} hour ago", "{n} hours ago")
            }
        }));
        store.set_recent(ModelRc::new(VecModel::from(
            state.recent_searches.iter().map(SharedString::from).collect::<Vec<_>>(),
        )));

        // Search results keep their markers in sync too.
        let (query, results) = self.results.lock().unwrap().clone();
        // In the order the person asked for, and only what is free where they asked.
        let (order, free_only) = *self.result_refine.lock().unwrap();
        // (Held as they stood for somebody who is among them, they are in none of the orders,
        // and none is marked as chosen: pressing one puts them right.)
        let (order, marked) = if self.out_of_order() { (0, -1) } else { (order, order) };
        store.set_result_order(marked);
        store.set_free_only(free_only);
        store.set_results_found(results.len() as i32);
        self.show_absent(ui);
        let results =
            crumpet_fetch::refine::arrange(results, crumpet_fetch::refine::Order::from_number(order), free_only);
        // The sources that can be browsed by themselves, and the one that is.
        let pinned = *self.pinned.lock().unwrap();
        store.set_pinned_source(pinned.map(|kind| l(kind.label())).unwrap_or_default());
        // (The one being browsed leads, so that it is in sight to be let go of.)
        let mut browsable = self.catalog().active_sources();
        browsable.retain(|kind| !kind.only_updates());
        browsable.sort_by_key(|kind| pinned != Some(*kind));
        store.set_browse_sources(ModelRc::new(VecModel::from(
            browsable
                .into_iter()
                .map(|kind| SourceChoice {
                    id: kind.prefix().into(),
                    label: l(kind.label()),
                    on: pinned == Some(kind),
                    count: 0,
                })
                .collect::<Vec<_>>(),
        )));
        // The sources these results came from, for the filter under the search box.
        let mut found: Vec<(SourceKind, i32)> = Vec::new();
        for app in &results {
            match found.iter_mut().find(|(kind, _)| *kind == app.id.source) {
                Some((_, n)) => *n += 1,
                None => found.push((app.id.source, 1)),
            }
        }
        let filter = self.result_filter.lock().unwrap().filter(|kind| found.iter().any(|(k, _)| k == kind));
        store.set_source_filter(filter.map(|k| k.prefix()).unwrap_or_default().into());
        store.set_result_sources(ModelRc::new(VecModel::from(
            found
                .iter()
                .map(|(kind, n)| SourceChoice { id: kind.prefix().into(), label: l(kind.label()), on: true, count: *n })
                .collect::<Vec<_>>(),
        )));
        // One app from several sources is one result; its page offers the sources.
        let windows = self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Windows;
        let mut groups = crumpet_fetch::merge::group_for(results.clone(), &self.platform.read().unwrap());
        // (Grouping also keeps what it found for every other page: `merge::remember`;
        // and for the next run.)
        self.keep_known_sources();
        self.note_android_apps(&results);
        // Each as its page has it (see `safety::best_here`): where the person asked
        // for the lowest price, the cheapest of its sources that works here leads.
        let system = self.platform.read().unwrap().os_name.clone();
        let candidate = |app: &AppSummary| crumpet_fetch::safety::Candidate {
            kind: Some(app.id.source),
            installed: self.state.lock().unwrap().installed(&app.id.to_string()).is_some()
                || app.installed_version.is_some(),
            owned: self.owns(&app.id),
            unusable: app.install_label.as_deref() == Some(crumpet_fetch::catalog::NOT_HERE),
            through_proton: self.made_elsewhere(&app.id).is_some(),
            picked: false,
            price: app.price.clone().unwrap_or_default(),
            official: app.id.source == SourceKind::Torrent && app.verified,
            third_party: crumpet_fetch::safety::third_party(app, &system),
        };
        // And otherwise too: each result leads with the source its page calls Best
        // here (Ubuntu's own RetroArch over winget's, run through Proton), so that the
        // card and the page agree.
        let mut cheapest_first: std::collections::HashSet<String> = std::collections::HashSet::new();
        let lowest_price = state.settings.best_lowest_price;
        // (On a TV, never to one a TV's list leaves out: the app vanished from it.)
        let on_tv = self.platform.read().unwrap().form_factor == FormFactor::Tv;
        let image = self.platform.read().unwrap().linux.as_ref().is_some_and(|linux| linux.image);
        for group in groups.iter_mut().filter(|group| !group.others.is_empty()) {
            let all: Vec<crumpet_fetch::safety::Candidate> = group.members().map(&candidate).collect();
            let best = crumpet_fetch::safety::best_here_on(&all, lowest_price, image).filter(|(at, _)| *at > 0);
            let best = best.filter(|(at, _)| !on_tv || group.others[at - 1].suits_tv() || !group.lead.suits_tv());
            if let Some((at, because)) = best {
                group.lead_with(at - 1, because, windows);
                if lowest_price {
                    cheapest_first.insert(group.lead.id.to_string());
                }
            }
        }
        // An add-on is shown straight under the game it is for, wherever each would have
        // stood by itself; and which card is whose is kept for further down.
        // (While somebody is among them, what is on screen stays where it is, and an add-on
        // that comes late stands by itself after it.)
        let refine = *self.result_refine.lock().unwrap();
        let laid_out_for = (query.clone(), refine, filter, *self.kind_filter.lock().unwrap());
        let same = std::mem::replace(&mut *self.laid_out_for.lock().unwrap(), laid_out_for.clone()) == laid_out_for;
        let on_screen: Vec<SharedString> = match same && self.results_keep_their_places(ui) {
            true => store.get_results().iter().map(|card| card.id).collect(),
            false => Vec::new(),
        };
        let mut game_of: HashMap<SharedString, SharedString> = HashMap::new();
        let mut of_game = |id: String, under: bool, game: &mut SharedString| match under {
            true => drop(game_of.insert(id.into(), game.clone())),
            false => *game = id.into(),
        };
        let mut game = SharedString::new();
        let results: Vec<AppSummary> = match filter {
            None => results,
            Some(kind) => {
                let of_one = results.into_iter().filter(|app| app.id.source == kind).collect();
                let placed = crumpet_fetch::addons::under_their_games(&query, of_one, |app| vec![app]);
                crate::search::hold(&on_screen, placed, |app| vec![app])
                    .into_iter()
                    .map(|(app, under)| {
                        of_game(app.id.to_string(), under, &mut game);
                        app
                    })
                    .collect()
            }
        };
        let placed = crumpet_fetch::addons::under_their_games(&query, groups, |group| group.members().collect());
        let placed = crate::search::hold(&on_screen, placed, |group| group.members().collect());
        let groups: Vec<crumpet_fetch::merge::Group> = placed
            .into_iter()
            .map(|(group, under)| {
                if filter.is_none() {
                    of_game(group.lead.id.to_string(), under, &mut game);
                }
                group
            })
            .collect();
        // Where another of an app's sources that works here costs less than the one it
        // is shown from, its card says so ("$17.99 on GOG"): the difference is seen
        // without the setting.
        let cheaper = |group: &crumpet_fetch::merge::Group| -> Cheaper {
            let lead = candidate(&group.lead);
            let lead_cents = crumpet_fetch::safety::price_cents(&lead.price);
            if lead.installed || lead.owned || lead_cents.is_none() {
                return Cheaper::default();
            }
            group
                .others
                .iter()
                .filter(|other| {
                    let other = candidate(other);
                    !other.unusable && !other.through_proton
                })
                .filter_map(|other| {
                    let price = other.price.clone()?;
                    let sale = other.discount.as_ref();
                    let off = sale.map(|cut| crate::cards::cut_said(cut, &price)).unwrap_or_default();
                    let was = sale.map(|cut| cut.was.clone()).unwrap_or_default();
                    Some((crumpet_fetch::safety::price_cents(&price)?, price, other.id.source, was, off))
                })
                .filter(|(cents, ..)| Some(*cents) < lead_cents)
                .min_by_key(|(cents, ..)| *cents)
                .map(|(_, price, kind, was, off)| Cheaper {
                    said: crate::i18n::tr("{} on {}")
                        .replacen("{}", &crate::i18n::tr(&price), 1)
                        .replacen("{}", &l(kind.label()), 1)
                        .into(),
                    was: was.into(),
                    off: off.into(),
                })
                .unwrap_or_default()
        };
        // Why each such app's first source is its first: the store's own list
        // names it for this system, or what the grouping itself found.
        let device = self.platform.read().unwrap().clone();
        // (Not in the demo, whose apps are made up, nor with that list switched off.)
        let recommends = !store.get_demo() && !state.settings.hide_essentials;
        *self.lead_why.lock().unwrap() = groups
            .iter()
            .filter(|g| !g.others.is_empty() && !cheapest_first.contains(&g.lead.id.to_string()))
            .map(|g| {
                let named = recommends
                    && g.why == crumpet_fetch::merge::Why::Ranked
                    && crumpet_fetch::essentials::is_essential(&g.lead.id, &device);
                let why = if named { crumpet_fetch::merge::RECOMMENDED } else { g.why.sentence() };
                (g.lead.id.to_string(), why.to_string())
            })
            .collect();
        *self.alternate_versions.lock().unwrap() = groups
            .iter()
            .filter(|g| !g.others.is_empty())
            .flat_map(|g| g.members())
            .filter_map(|m| Some((m.id.to_string(), version_known(&m.id, m.version.as_deref()?).to_string())))
            .filter(|(_, version)| !version.is_empty())
            .collect();
        // The kinds of app these results are, for narrowing them by kind: each app
        // counted under each of its kinds, its card's (which has its sources') kinds.
        // Not on a category's own page, which is all of one kind already.
        let mut kinds: Vec<(&'static str, i32)> = Vec::new();
        if browsing.is_none() {
            for group in &groups {
                for key in &group.lead.categories {
                    match kinds.iter_mut().find(|(seen, _)| seen == key) {
                        Some((_, n)) => *n += 1,
                        None => kinds.push((key, 1)),
                    }
                }
            }
        }
        // In the store's own order of kinds.
        kinds.sort_by_key(|(key, _)| crumpet_fetch::categories::ALL.iter().position(|c| c.key == *key));
        let kind = self.kind_filter.lock().unwrap().filter(|key| kinds.iter().any(|(k, _)| k == key));
        store.set_kind_filter(kind.unwrap_or_default().into());
        store.set_result_kinds(ModelRc::new(VecModel::from(if kinds.len() > 1 {
            kinds
                .iter()
                .filter_map(|(key, n)| {
                    let title = crumpet_fetch::categories::by_key(key)?.title;
                    Some(SourceChoice { id: (*key).into(), label: l(title), on: kind == Some(*key), count: *n })
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        })));
        let of_kind: Option<std::collections::HashSet<String>> = kind.map(|key| {
            groups
                .iter()
                .filter(|group| group.lead.categories.contains(&key))
                .flat_map(|group| group.members().map(|m| m.id.to_string()).collect::<Vec<_>>())
                .collect()
        });
        // Why each matched, said on its card: its name, its maker, its kind, its
        // description, the service named, or only its source's search.
        let named = crumpet_fetch::related::family_named(crumpet_fetch::related::families(), &query);
        let matched = |app: &AppSummary, card: AppCard| -> AppCard {
            let id = app.id.to_string();
            let family = named
                .filter(|family| family.members.iter().any(|m| m.id.eq_ignore_ascii_case(&id)))
                .map(|family| family.name.as_str());
            let (matched, matched_what) = crumpet_fetch::rank::why(&query, app, family)
                .map(|why| crate::cards::matched_text(&why, app))
                .unwrap_or_default();
            let card = crate::cards::under(card, &matched_what);
            AppCard { matched, matched_what, ..card }
        };
        let cards: Vec<AppCard> = match filter {
            // Narrowed to one source, each entry is shown as that source has it.
            // (With no word of its other sources: the person asked for this one's.)
            Some(_) => results
                .iter()
                .map(|app| AppCard { more_sources: 0, more_hues: ModelRc::default(), ..matched(app, self.card(app)) })
                .collect(),
            None => groups
                .iter()
                .map(|group| {
                    let mut card = matched(&group.lead, self.card(&group.lead));
                    // (Which game it is for may be another of its stores' word.)
                    if let Some(to) = group.members().find_map(|app| app.adds_to.as_ref()) {
                        card.adds_to = to.name.as_str().into();
                        if card.adds_as.is_empty() {
                            card.adds_as = l("Add-on");
                        }
                    }
                    // "+N" counts its other sources, all its torrents as one (as its
                    // page has one Torrents tab for them), like the AUR or GitHub.
                    let torrent = |app: &AppSummary| app.id.source == SourceKind::Torrent;
                    let stores = group.others.iter().filter(|other| !torrent(other)).count();
                    let torrents = group.others.iter().any(torrent) && !torrent(&group.lead);
                    card.more_sources = (stores + usize::from(torrents)) as i32;
                    // Only torrents, several: one result called what their names call
                    // it ("SuperTuxKart", not "SuperTuxKart 1.4 (2024) [Linux]"), marked
                    // "Torrents · 2".
                    // (A maker's own are already called what they are of: "Arch Linux".)
                    if torrent(&group.lead) && !group.others.is_empty() && stores == 0 {
                        let title = match group.lead.verified {
                            true => group.lead.name.clone(),
                            false => crumpet_fetch::torrent_match::parse(&group.lead.name).name,
                        };
                        if !title.is_empty() {
                            card.initials = initials(&title).into();
                            card.name = title.into();
                        }
                        card.source = format!("{}  ·  {}", l("Torrents"), group.others.len() + 1).into();
                    }
                    card.more_hues = crate::cards::other_hues(group.lead.id.source, &group.others);
                    let less = cheaper(group);
                    (card.cheaper, card.cheaper_was, card.cheaper_off) = (less.said, less.was, less.off);
                    card
                })
                .collect(),
        };
        let mut cards = cards;
        if let Some(of_kind) = &of_kind {
            cards.retain(|card| of_kind.contains(card.id.as_str()));
        }
        if filter.is_none() {
            // A service was named ("youtube"): where the search found none of the ways
            // to use it, the first that works here is put at the head of the list. Its
            // page leads to the others.
            let available = self.sources_here();
            let families = crumpet_fetch::related::families();
            if let Some(family) = crumpet_fetch::related::family_named(families, &query) {
                let platform = self.platform.read().unwrap().clone();
                let here = family.here(&available, &platform);
                let found = |id: &str| results.iter().any(|app| app.id.to_string().eq_ignore_ascii_case(id));
                if let Some(first) = here.first().filter(|_| !here.iter().any(|m| found(&m.id))) {
                    if let Some(id) = AppId::parse(&first.id) {
                        let mut app = AppSummary::new(id, first.label.clone());
                        app.summary = first.note.clone();
                        let (matched, matched_what) = crate::cards::matched_text(
                            &crumpet_fetch::rank::Matched::Family(family.name.clone()),
                            &app,
                        );
                        cards.insert(0, AppCard { matched, matched_what, ..self.card(&app) });
                    }
                }
            }
        }
        // Everything for adults goes to the end of the list, covered.
        let (mut cards, adult): (Vec<AppCard>, Vec<AppCard>) = cards.into_iter().partition(|card| !card.adult);
        cards.extend(adult);
        crate::cards::mark_under(&mut cards, &game_of);
        let found = cards.clone();
        if let Some(made) = crate::models::put(store.get_results(), cards) {
            store.set_results(made);
        }
        self.show_app_sources(ui);

        // TV: the Library page has updates first, then the rest, then favourites.
        let section = |title: &str, cards: Vec<AppCard>| Section {
            title: l(title),
            apps: ModelRc::new(VecModel::from(cards)),
            ..Default::default()
        };
        let (waiting, current): (Vec<AppCard>, Vec<AppCard>) =
            state.library.iter().map(|a| self.library_card(a)).partition(|card| card.has_update);
        let mut tv_library = Vec::new();
        // What the store is doing right now, and how the last installs ended, as
        // a row of its own: each tile says what is happening to it and opens its
        // page. (Downloads have their row further down.)
        self.show_activity(ui);
        let doing: Vec<AppCard> = store
            .get_activity()
            .iter()
            .filter(|row| row.kind != 2)
            .map(|row| AppCard {
                initials: crate::text::initials(row.name.as_str()).into(),
                tint: tint_for(row.id.as_str()),
                icon: crate::pictures::picture_for(row.id.as_str()),
                name: row.name,
                summary: row.status,
                id: row.id,
                ..Default::default()
            })
            .collect();
        if !doing.is_empty() {
            tv_library.push(section("Activity", doing));
        }
        // The device itself and the store come first: what they run and whether
        // either has an update, whoever installed what.
        let mut device = Vec::new();
        if store.get_system_supported() || !store.get_system_name().is_empty() {
            device.push(self.system_card(ui));
        }
        if !device.is_empty() {
            tv_library.push(section(&store.get_device_name(), device));
        }
        // Everything else on the device, however it got there. What has an update
        // waiting with the tool that installed it comes first, and says so.
        let mut others: Vec<AppCard> = self
            .elsewhere
            .read()
            .unwrap()
            .apps
            .iter()
            .filter(|(id, _)| state.installed(id).is_none())
            .map(|(id, name)| self.outside_card(&state, id, name))
            .collect();
        for card in &mut others {
            if let Some(waiting) = self.outside_update(card.id.as_str()) {
                card.has_update = true;
                card.summary = crate::outside::change_of(&waiting).into();
            } else if let Some(version) = self.newer_outside(card.id.as_str()) {
                card.has_update = true;
                card.summary = version.into();
            }
        }
        others.sort_by_key(|card| !card.has_update);
        store.set_also_installed(ModelRc::new(VecModel::from(others.clone())));
        // The desktop's and the phone's library is one list of them all: those with
        // an update first, then the store's own, then the rest.
        everything.extend(others.iter().map(|card| LibraryRow {
            detail: card.source.clone(),
            status: if card.has_update { 3 } else { 0 },
            // What changes is said where the tool that looks after it said so.
            status_text: match (card.has_update, card.summary.is_empty()) {
                (true, false) => l(format!("Update available: {}", card.summary)),
                (true, true) => l("Update available"),
                (false, _) => SharedString::new(),
            },
            store_managed: false,
            removal: l(removal(&card.id, None)),
            outside: true,
            card: card.clone(),
        }));
        everything.sort_by_key(|row| row.status != 3);
        if let Some(made) = crate::models::put(store.get_everything(), everything) {
            store.set_everything(made);
        }
        // On a TV an update is an update, whoever installed the app.
        let (others_waiting, others): (Vec<AppCard>, Vec<AppCard>) =
            others.into_iter().partition(|card| card.has_update);
        let mut waiting = waiting;
        waiting.extend(others_waiting);
        store.set_updates_waiting(waiting.len() as i32);
        if !waiting.is_empty() {
            tv_library.push(section("Updates available", waiting));
        }
        // One row of what is installed, whoever installed it: the store's own first.
        let mut current = current;
        current.extend(others);
        if !current.is_empty() {
            tv_library.push(section("Installed", current));
        }
        // Torrents the store's own client is fetching or has fetched: each a tile
        // that says how far it is, and opens its page.
        let downloads: Vec<AppCard> = self
            .torrents
            .as_ref()
            .map(|client| client.all())
            .unwrap_or_default()
            .into_iter()
            .map(|(id, progress)| {
                let said = match (progress.finished, progress.waiting || progress.checking) {
                    (true, _) => "Downloaded".to_string(),
                    (_, true) => "Starting…".to_string(),
                    _ => format!("Downloading: {}%", (progress.done * 100.0).floor() as u32),
                };
                let name = if progress.name.is_empty() { id.clone() } else { progress.name };
                AppCard {
                    initials: crate::text::initials(&name).into(),
                    tint: tint_for(&id),
                    name: name.into(),
                    summary: l(said),
                    id: id.into(),
                    download_only: true,
                    ..Default::default()
                }
            })
            .collect();
        if !downloads.is_empty() {
            tv_library.push(section("Downloads", downloads));
        }
        if !state.favourites.is_empty() {
            // First in the row, where some are not here yet: a tile to install them all.
            let mut cards: Vec<AppCard> = Vec::new();
            if state.favourites.iter().any(|f| self.is_missing(&state, &f.id)) {
                let id = crate::cards::INSTALL_ALL_CARD;
                cards.push(AppCard {
                    name: l("Install them all"),
                    initials: "↓".into(),
                    tint: tint_for(id),
                    id: id.into(),
                    ..Default::default()
                });
            }
            cards.extend(crate::one::once_each(state.favourites.iter().map(|f| self.favourite_card(f)).collect()));
            tv_library.push(section("Favourites", cards));
        }
        // What the person owns on GOG and has not installed: each opens its page,
        // where its installer is fetched with their sign-in.
        let yours = self.gog_owned_cards(&state);
        if !yours.is_empty() {
            tv_library.push(section("Yours on GOG", yours.clone()));
        }
        if let Some(made) = crate::models::put(store.get_owned(), yours) {
            store.set_owned(made);
        }
        // And on Epic, in the same way.
        let yours = self.epic_owned_cards(&state);
        if !yours.is_empty() {
            tv_library.push(section("Yours on Epic", yours.clone()));
        }
        if let Some(made) = crate::models::put(store.get_owned_epic(), yours) {
            store.set_owned_epic(made);
        }
        if let Some(made) = crate::models::put_sections(store.get_tv_library_rows(), tv_library) {
            store.set_tv_library_rows(made);
        }
        // On the Games page and each kind's: the kinds of game, each a way to narrow it.
        let on_its_page = browsing.as_ref().filter(|_| self.browsing_page.load(Ordering::SeqCst));
        let narrowing = on_its_page.map(|(title, _)| game_kinds(title)).unwrap_or_default();
        store.set_game_kinds(ModelRc::new(VecModel::from(
            narrowing.iter().map(|(label, opens)| kind_card(label, opens)).collect::<Vec<_>>(),
        )));
        // The category or kind of game whose page this is, for what heads it.
        let shown = on_its_page.filter(|(title, _)| !categories::row_kind(title).is_empty());
        store.set_browsed(shown.map(|(title, _)| categories::card_of(title)).unwrap_or_default());
        // The kinds of app there are, each one a way in to all of that kind. They have a
        // page of their own, behind a button at the top: they are not a row among the rows.
        let mut kinds: Vec<AppCard> =
            self.catalog().categories().iter().map(|title| categories::card_of(title)).collect();
        // Among them radio and podcasts, after the three that come first (videos, music and
        // games: a TV's first line).
        if self.listens() && !kinds.is_empty() {
            let games = kinds.iter().position(|kind| kind.id == categories::card_of("Games").id);
            kinds.insert(games.map_or(kinds.len(), |at| at + 1), categories::card_of(categories::LISTENING));
        }
        if store.get_tv_categories().iter().ne(kinds.iter().cloned()) {
            self.decode_ahead(&kinds);
            store.set_tv_categories(ModelRc::new(VecModel::from(kinds)));
        }
        // TV home: search results, then the store.
        // TV: a search is the whole page. The likeliest few first, then the rest by
        // kind, so a game is not buried under packages or the other way round.
        let mut tv = Vec::new();
        // (Not under a search begun there that found nothing: Home's rows stand under that.)
        let its_page = self.browsing_page.load(Ordering::SeqCst) && store.get_page() == 1;
        let browsed = browsing.filter(|_| its_page && found.is_empty());
        if store.get_searching() && found.is_empty() {
            // A search is under way: the page waits for it, empty, however often the
            // rest of the store is redrawn meanwhile (a picture arriving does that).
            // (What the first sources found stays while the rest are asked: it went at
            // every such redraw, and the remote was back at the first result.)
        } else if let Some((title, apps)) = browsed {
            // A category in full. A game's kinds first, each a way to narrow it; then
            // a row for each source's list, under what its order is, the first also
            // under the category's name.
            let kinds = game_kinds(&title);
            if !kinds.is_empty() {
                let tiles: Vec<AppCard> = kinds.iter().map(|(label, opens)| kind_card(label, opens)).collect();
                tv.push(Section {
                    title: l("Kinds of game"),
                    apps: ModelRc::new(VecModel::from(tiles)),
                    look: 16,
                    ..Default::default()
                });
            }
            let lists = self.browsing_lists.lock().unwrap().clone();
            if lists.is_empty() {
                // A home page's row by this name: row after row of it.
                let cards = self.cards_under(&l(&title), &apps);
                let all: Vec<AppCard> = cards.iter().collect();
                for (n, row) in all.chunks(8).enumerate() {
                    tv.push(Section {
                        title: if n == 0 { l(&title) } else { SharedString::new() },
                        kind: if n == 0 { categories::row_kind(&title) } else { SharedString::new() },
                        apps: ModelRc::new(VecModel::from(row.to_vec())),
                        ..Default::default()
                    });
                }
            }
            let heading = l(&title);
            for (n, list) in lists.iter().enumerate() {
                let order = l(&list.title);
                let kind = if n == 0 { categories::row_kind(&title) } else { SharedString::new() };
                // Crumpet Market's own picks are simply the category's; a source's list says whose
                // it is and in what order.
                let title = match n {
                    0 if list.title == crumpet_fetch::catalog::Catalog::PICKS => l(&title),
                    0 => format!("{} · {order}", l(&title)).into(),
                    _ => order,
                };
                tv.push(Section { title, kind, apps: self.cards_under(&heading, &list.apps), ..Default::default() });
            }
        } else if found.is_empty() {
            // The day's picks above everything, turning on their own; the remote starts on
            // the row under them, and Up reaches them. Not on the search page, which has
            // these rows where a search found nothing: the banner is drawn on the home
            // page alone, and the remote was on something nobody could see.
            if !picks.is_empty() && store.get_page() != 1 {
                tv.push(Section {
                    title: l("Today’s picks"),
                    apps: ModelRc::new(VecModel::from(picks)),
                    look: 3,
                    ..Default::default()
                });
            }
            // (A section of no apps, the sources' panel, is shown by the TV's own row
            // of sources to browse.)
            // What is on sale is chosen right there, game by game; the whole list is
            // one press more, at the end of it.
            tv.extend(home.into_iter().filter(|row| row.apps.row_count() > 0).map(|mut row| {
                if row.look == 1 && row.apps.row_count() > 4 {
                    let mut apps: Vec<AppCard> = row.apps.iter().collect();
                    let count = apps.len();
                    apps.push(AppCard {
                        id: format!("{}On sale", crate::cards::CATEGORY_CARD).into(), // (not shown)
                        name: l(format!("See all {count}")),
                        ..Default::default()
                    });
                    row.apps = ModelRc::new(VecModel::from(apps));
                }
                row
            }));
            let known: Vec<AppCard> = tv.iter().flat_map(|row| row.apps.iter()).collect();
            // What was searched for lately, to search for again with one press: a
            // remote types slowly. (The desk and the phone have these on their
            // search page.)
            let recent: Vec<AppCard> = self
                .state
                .lock()
                .unwrap()
                .recent_searches
                .iter()
                .take(8)
                .map(|query| {
                    let id = format!("{}{query}", crate::cards::RECENT_CARD);
                    AppCard {
                        initials: crate::text::initials(query).into(),
                        tint: tint_for(&id),
                        name: query.into(),
                        summary: l("Search again"),
                        id: id.into(),
                        ..Default::default()
                    }
                })
                .collect();
            // Both of these are among the first rows: at the end of the page they could never be
            // reached, for it grows as the remote comes near its end. (Counted without the
            // picks, which may come after the rest.)
            let at = (tv.iter().filter(|row| row.look == 3).count() + TV_BROWSE_AFTER).min(tv.len());
            if !recent.is_empty() {
                tv.insert(
                    at,
                    Section {
                        title: l("Recent searches"),
                        apps: ModelRc::new(VecModel::from(recent)),
                        ..Default::default()
                    },
                );
            }
            if let Some(row) = self.tv_browse_row(ui, pinned, &known) {
                tv.insert(at, row);
            }
            // The end of the page, once every source has no more: a way back up, and
            // one to fetch it all afresh.
            if store.get_home_ended() {
                let button = |id: &str, name: &str| AppCard { name: l(name), id: id.into(), ..Default::default() };
                let rows = tv.len();
                tv.push(Section {
                    title: l("You have reached the end"),
                    note: self.home_end_note(rows),
                    // One band, with its two buttons (see `ui/tv.slint`).
                    look: 12,
                    apps: ModelRc::new(VecModel::from(vec![
                        button(crate::cards::HOME_TOP_CARD, "Back to top"),
                        button(crate::cards::HOME_REFRESH_CARD, "Refresh"),
                    ])),
                    ..Default::default()
                });
            }
        } else {
            const TOP: usize = 6;
            // An add-on is not among the games in the first row: it is in the row right
            // under it, which says whose it is.
            let (added, found): (Vec<AppCard>, Vec<AppCard>) =
                found.into_iter().partition(|card| card.under && !card.adult);
            // Things for adults are never among the top results or the other rows:
            // they have a row of their own, last, each one covered.
            let (adult, found): (Vec<AppCard>, Vec<AppCard>) = found.into_iter().partition(|card| card.adult);
            let top: Vec<AppCard> = found.iter().take(TOP).cloned().collect();
            if !top.is_empty() {
                tv.push(Section {
                    // (One source being browsed has no words that were searched for.)
                    title: match (query.is_empty(), pinned) {
                        (true, Some(kind)) => l(format!("What {} puts forward", kind.label())),
                        // (Nor has a tag's page: the line above it says whose games they are.)
                        (true, None) => l("Best match"),
                        _ if marked == -1 => l(format!("Results for “{query}”")),
                        _ => l(format!("Top results for “{query}”")),
                    },
                    apps: ModelRc::new(VecModel::from(top)),
                    ..Default::default()
                });
            }
            let kinds_from = tv.len();
            let mut games: Vec<(&SharedString, Vec<AppCard>)> = Vec::new();
            for card in &added {
                match games.iter_mut().find(|(game, _)| *game == &card.adds_to) {
                    Some((_, cards)) => cards.push(card.clone()),
                    None => games.push((&card.adds_to, vec![card.clone()])),
                }
            }
            tv.extend(games.into_iter().map(|(game, cards)| Section {
                title: i18n::tr("Add-ons for {}").replacen("{}", game, 1).into(),
                apps: ModelRc::new(VecModel::from(cards)),
                ..Default::default()
            }));
            // Under the likeliest: the orders to sort by, only what is free, and only
            // what one source gave, as tiles the remote presses like any other.
            let tile = |id: String, name: &str, on: bool, said: String| AppCard {
                initials: if on { "✓".into() } else { crate::text::initials(name).into() },
                tint: tint_for(&id),
                name: l(name),
                summary: if on { l("Chosen") } else { said.into() },
                id: id.into(),
                ..Default::default()
            };
            let mut narrow: Vec<AppCard> = ["Best match", "Most popular", "Lowest price", "Highest price"]
                .iter()
                .enumerate()
                .map(|(n, name)| {
                    tile(format!("{}{n}", crate::cards::SORT_CARD), name, marked == n as i32, l("Sort by").to_string())
                })
                .collect();
            narrow.push(tile(crate::cards::FREE_CARD.to_string(), "Free only", free_only, String::new()));
            if pinned.is_none() {
                let mut per_source: Vec<(SourceKind, usize)> = Vec::new();
                for app in &results {
                    match per_source.iter_mut().find(|(kind, _)| *kind == app.id.source) {
                        Some((_, n)) => *n += 1,
                        None => per_source.push((app.id.source, 1)),
                    }
                }
                if per_source.len() > 1 {
                    narrow.push(tile(
                        crate::cards::SOURCE_CARD.to_string(),
                        "All sources",
                        filter.is_none(),
                        String::new(),
                    ));
                    for (kind, n) in per_source {
                        let id = format!("{}{}", crate::cards::SOURCE_CARD, kind.prefix());
                        narrow.push(tile(id, kind.label(), filter == Some(kind), n.to_string()));
                    }
                }
            }
            let kinds = store.get_result_kinds();
            if kinds.row_count() > 1 {
                narrow.push(tile(crate::cards::KIND_CARD.to_string(), "All kinds", kind.is_none(), String::new()));
                for choice in kinds.iter() {
                    let id = format!("{}{}", crate::cards::KIND_CARD, choice.id);
                    let title = crumpet_fetch::categories::by_key(&choice.id).map(|c| c.title).unwrap_or_default();
                    narrow.push(tile(id, title, choice.on, choice.count.to_string()));
                }
            }
            tv.push(Section {
                title: l("Sort and narrow"),
                apps: ModelRc::new(VecModel::from(narrow)),
                ..Default::default()
            });
            tv.extend(self.tv_browse_row(ui, pinned, &found).filter(|_| pinned.is_some()));
            for kind in [
                "Apps",
                "Games",
                "Add-ons",
                "Web apps",
                "From your own sources",
                "From developers",
                "System packages",
                "Adult",
            ] {
                let of_kind: Vec<AppCard> = if kind == "Adult" {
                    adult.clone()
                } else {
                    found.iter().skip(TOP).filter(|card| kind_of(card.id.as_str()) == kind).take(24).cloned().collect()
                };
                if !of_kind.is_empty() {
                    tv.push(Section {
                        title: l(kind),
                        apps: ModelRc::new(VecModel::from(of_kind)),
                        ..Default::default()
                    });
                }
            }
            // The remote is among them while the rest of the sources answer: a row that is
            // new comes last, and moves no row that is there.
            if self.results_keep_their_places(ui) {
                let shown: Vec<SharedString> = store.get_tv_rows().iter().map(|row| row.title).collect();
                crate::search::in_their_places(&shown, &mut tv[kinds_from..], |row| &row.title);
            }
        }
        // (The one row that is lower than the rest: `row-y` in tv.slint.)
        store.set_tv_tips_row(tv.iter().position(|row| row.look == 14).map_or(-1, |at| at as i32));
        if let Some(made) = crate::models::put_sections(store.get_tv_rows(), tv) {
            store.set_tv_rows(made);
        }
        crate::pictures::tint_banners(ui);
        self.show_activity(ui);
        self.show_tips(ui);
    }

    /// A TV's row of the sources that can be browsed by themselves: one tile each,
    /// and first, while one is being browsed, the way back to all of them. What
    /// each tile says besides its name is in `Store.browse-tiles`, in the same
    /// order: what the source is, what it does for the person, and the pictures of
    /// a few things from it, taken from `known` (the cards already on the page:
    /// nothing is fetched for a tile).
    fn tv_browse_row(&self, ui: &AppWindow, pinned: Option<SourceKind>, known: &[AppCard]) -> Option<Section> {
        let store = ui.global::<Store>();
        let mut sources = self.catalog().active_sources();
        sources.retain(|kind| !kind.only_updates());
        if sources.len() < 2 {
            if let Some(made) = crate::models::put_by(store.get_browse_tiles(), Vec::new(), crate::library::same_tile) {
                store.set_browse_tiles(made);
            }
            return None;
        }
        let card = |id: String, name: &str| AppCard {
            initials: crate::text::initials(name).into(),
            tint: tint_for(&id),
            name: l(name),
            id: id.into(),
            ..Default::default()
        };
        let mut cards = Vec::new();
        let mut tiles = Vec::new();
        if pinned.is_some() {
            cards.push(card(crate::cards::BROWSE_CARD.to_string(), "All sources"));
            tiles.push(crate::SourceTile {
                name: l("All sources"),
                about: l("Everything, from every source this device uses"),
                ..Default::default()
            });
        }
        for (kind, mut tile) in sources.iter().zip(self.source_tiles(ui, &sources, &self.everything_mine())) {
            let mut card = card(format!("{}{}", crate::cards::BROWSE_CARD, kind.prefix()), kind.label());
            // What the top of the page says of the tile pointed at.
            card.summary = tile.about.clone();
            tile.on = pinned == Some(*kind);
            // (An app is on the page in several rows: its picture once.)
            let mut seen = HashSet::new();
            let icons: Vec<slint::Image> = known
                .iter()
                .filter(|app| app.source_hue == tile.hue && app.icon.size().width > 0 && !app.adult)
                // (By name: the same app from a second source, or under another
                // spelling of its id, has the same picture.)
                .filter(|app| seen.insert(app.name.to_lowercase()))
                .map(|app| app.icon.clone())
                .take(3)
                .collect();
            tile.icons = ModelRc::new(VecModel::from(icons));
            cards.push(card);
            tiles.push(tile);
        }
        if let Some(made) = crate::models::put_by(store.get_browse_tiles(), tiles, crate::library::same_tile) {
            store.set_browse_tiles(made);
        }
        Some(Section {
            title: l("Browse one source"),
            apps: ModelRc::new(VecModel::from(cards)),
            look: 11,
            ..Default::default()
        })
    }

    /// Show how much of GitHub's hourly allowance is left, once GitHub has told us.
    pub(crate) fn refresh_quota(&self, ui: &AppWindow) {
        let text = self.catalog().quota().map(|q| q.describe(now_unix())).unwrap_or_default();
        ui.global::<Store>().set_quota_text(l(text));
        self.show_tips(ui);
    }

    /// Put the open app's sources beside its button, when it has more than one.
    pub(crate) fn show_app_sources(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let members = self.sources_of(&id);
        let choices: Vec<SourceChoice> = members
            .iter()
            .map(|(app, label)| SourceChoice {
                id: app.as_str().into(),
                label: l(label.as_str()),
                on: app.eq_ignore_ascii_case(&id),
                count: 0,
            })
            .collect();
        // For a remote, which has one button for it: the sources in a line, the one
        // the page is on first, and the one a press goes to.
        let here = members.iter().position(|(app, _)| app.eq_ignore_ascii_case(&id));
        let (mut line, mut next) = (String::new(), String::new());
        if let (Some(here), true) = (here, members.len() > 1) {
            let turned: Vec<&(String, String)> = members.iter().cycle().skip(here).take(members.len()).collect();
            line = turned.iter().map(|(_, label)| l(label.as_str()).to_string()).collect::<Vec<_>>().join("  ·  ");
            next = turned[1].0.clone();
        }
        store.set_sources_line(line.into());
        store.set_next_source(next.into());
        store.set_app_sources(ModelRc::new(VecModel::from(choices)));
        self.show_source_comparison(&store);
        // A package's page opened by a link learns of the store's entry only now: it
        // is named as that names it from here. (A torrent's was named when it opened.)
        if !id.starts_with("torrent:") {
            let mut card = store.get_app();
            let before = (card.name.clone(), card.author.clone());
            self.as_its_app(&mut card);
            if (card.name.clone(), card.author.clone()) != before {
                store.set_app(card);
            }
            // And what kind of thing it is, which the package's repository gives no
            // word of ("Arcade Game", "Race" from Flathub's entry).
            if store.get_app_tags().row_count() == 0 && members.len() > 1 {
                if let (Some(me), Some(own)) = (self.me.get().and_then(std::sync::Weak::upgrade), AppId::parse(&id)) {
                    me.load_tags(own, self.details_generation.load(std::sync::atomic::Ordering::SeqCst));
                }
            }
        }

        // The app as one version of a service (VacuumTube, of YouTube): the versions
        // this device can use, to choose between.
        let available = self.sources_here();
        let families = crumpet_fetch::related::families();
        // The page may be showing the app from a source the list does not name (its AUR
        // package, say): then it is known by one of its other sources.
        let known_as = std::iter::once(id.clone())
            .chain(store.get_app_sources().iter().map(|source| source.id.to_string()))
            .find(|id| crumpet_fetch::related::family_of(families, id).is_some())
            .unwrap_or_else(|| id.clone());
        let family = crumpet_fetch::related::family_of(families, &known_as);
        // One entry per app, however many sources have it: the one being shown, or
        // the first this device can use.
        let device = self.platform.read().unwrap().clone();
        let here = family.map(|family| family.here(&available, &device)).unwrap_or_default();
        let own = family.and_then(|family| family.members.iter().find(|m| m.id.eq_ignore_ascii_case(&known_as)));
        let showing = own.map(|m| m.label.as_str());
        // The other ways to use the service: on the service's own app, everything
        // else; on an app someone else made, the service's own. Never the app being
        // shown, from whichever source: that is a choice of source, made elsewhere.
        let versions: Vec<VersionChoice> = family
            .map(|family| family.others(&known_as, &available, &device))
            .unwrap_or_default()
            .into_iter()
            .filter(|member| !store.get_app_sources().iter().any(|source| source.id.eq_ignore_ascii_case(&member.id)))
            .map(|member| VersionChoice {
                id: member.id.as_str().into(),
                name: member.label.as_str().into(),
                note: l(member.note.as_str()),
                official: member.official,
                on: false,
            })
            .collect();
        // The other sources of the app being shown, when a search has not already said.
        if store.get_app_sources().row_count() == 0 {
            let same: Vec<SourceChoice> = here
                .iter()
                .filter(|m| showing == Some(m.label.as_str()))
                .filter_map(|m| {
                    let source = AppId::parse(&m.id)?.source.label();
                    Some(SourceChoice {
                        id: m.id.as_str().into(),
                        label: l(source),
                        on: m.id.eq_ignore_ascii_case(&id),
                        count: 0,
                    })
                })
                .collect();
            if same.len() > 1 {
                store.set_app_sources(ModelRc::new(VecModel::from(same)));
                self.show_source_comparison(&store);
            }
        }
        self.show_source_tabs(&store);
        store.set_app_family_name(family.map(|f| f.name.as_str()).unwrap_or_default().into());
        store.set_app_family(ModelRc::new(VecModel::from(versions)));
        // A TV lists them behind a button beside the main one, each with its picture and
        // the few facts of it: all of them, whichever one the page is of.
        let ways = match own.filter(|_| store.get_shell() == Shell::Tv) {
            Some(own) => self.ways_of(&store, own, &here, &id),
            None => Vec::new(),
        };
        store.set_tv_ways(ModelRc::new(VecModel::from(ways)));

        // What installing it puts in first, which is not here: Steam for a Steam game, the
        // launcher another maker's game is played through. Its button says so, and does
        // both (see `first`).
        let mut helper = (String::new(), String::new());
        let mut helper_name = String::new();
        if let Some(first) = self.page_needs_first(&id) {
            if let Some(from) = first.any.first() {
                helper = (from.to_string(), "Install".to_string());
            }
            helper_name = first.name;
        }
        self.name_launcher_button(&store, &id, &helper_name);
        // Not for this device until a source it needs is set up or turned on (Flatpak,
        // snapd on Ubuntu, a Flathub that is off): doing that is the main button. Which
        // reasons have a way out, and which, is Fetch's to say (`compat::fix_for`).
        if helper.0.is_empty() {
            use crumpet_fetch::told::{Action, Helper, Switched};
            // (Kept apart from `current`, which the page's own drawing holds while it
            // asks for this: locked again here, the two waited on each other for good.)
            let reason = self.page_reason.lock().unwrap().clone();
            let platform = self.platform.read().unwrap().clone();
            match reason.as_deref().and_then(crumpet_fetch::compat::fix_for) {
                Some(Action::Install(what @ (Helper::Flatpak | Helper::Snapd))) => {
                    if let Some(package) = crumpet_fetch_install::needs::to_install(&platform, what).first() {
                        helper = (package.to_string(), "Install".to_string());
                        helper_name = crumpet_fetch_install::first::name_of(what).to_string();
                    }
                }
                // (Nothing to install: the button turns it on. See `install_helper`.)
                Some(Action::TurnOn(Switched::Flathub)) => {
                    helper = (TURN_ON_FLATHUB.to_string(), "Turn on Flathub".to_string());
                    helper_name = "Flathub".to_string();
                }
                Some(Action::TurnOn(Switched::Multilib)) => {
                    helper = (TURN_ON_MULTILIB.to_string(), "Turn on multilib".to_string());
                    helper_name = "multilib".to_string(); // (not shown)
                }
                _ => {}
            }
        }
        // (A web app on a computer needs nothing first: it opens in the browser chosen
        // for them, said beside its button with a way to change it. See `browsers`.)
        // An AppImage on a system that lacks what AppImages need to start: said before
        // it is downloaded, with the package that provides it one press away.
        let mut need_note = String::new();
        let mut need_more = String::new();
        // "Restart now", where what it needs is in and waits for a restart.
        let mut need_restart = false;
        // It needs FUSE, whether or not there is anything to say: unpacked, it is
        // one of the steps.
        let mut lacks = false;
        let mut needed = None;
        // The store's own page: it is running, so its kind of file starts here. It is
        // never unpacked or given a requirement on the way to updating itself.
        let own_page = crate::updates::is_own(self.store_app.as_ref(), &id);
        // Installed here as something other than an AppImage (its Flatpak, or already
        // unpacked): what runs needs no FUSE, so there is nothing to say about it.
        let mut another_kind = false;
        if helper.0.is_empty() && !own_page {
            let running = self.launchable(&id);
            let placed = running.as_ref().and_then(|path| crumpet_fetch_install::needs::as_appimage(path));
            another_kind = running.is_some() && placed.is_none();
            let offered = store.get_options().row_data(0).is_some_and(|option| option.label.contains("AppImage"));
            if placed.is_some() || offered {
                let platform = self.platform.read().unwrap().clone();
                let catalog = self.catalog();
                let in_repositories = |package: &AppId| catalog.source_summary(package).is_ok();
                if let Some(need) = crumpet_fetch_install::needs::for_appimage(
                    &platform,
                    *self.fuse.read().unwrap(),
                    placed.as_deref(),
                    &in_repositories,
                ) {
                    let name = store.get_app().name.to_string();
                    let named = |text: &str| i18n::tr(&text.replace(crumpet_fetch_install::needs::NAME, &name));
                    lacks = true;
                    need_note = named(&need.why);
                    need_more = named(&need.detail);
                    // Unpacked to run without it: said among its steps, not warned of.
                    if need.package.is_none() && self.layering.is_none() {
                        self.add_step(&store, "AppImage", crumpet_fetch_install::needs::UNPACKED);
                    }
                    // Installed along with the app, or just before it is opened: the
                    // person is told, not sent to fetch it.
                    needed = need.package;
                    // A read-only system takes it on top of its image, from a restart on.
                    if self.layering.is_some() {
                        needed = None;
                        (need_note, need_more, need_restart) = match self.fuse_staged.load(Ordering::SeqCst) {
                            true => (
                                named("Restart this device to run {name}."),
                                i18n::tr("FUSE 2, which this app needs, has been added and starts working after a restart."),
                                true,
                            ),
                            false => (
                                named("{name} needs FUSE. Crumpet Market adds it, then asks you to restart."),
                                i18n::tr("FUSE 2, which this app needs, is added to this system's image. It starts working after a restart, which Crumpet Market offers once it is added."),
                                false,
                            ),
                        };
                    }
                }
            }
        }
        // Kept for installing: choosing the AppImage from the list of files still gets
        // what it needs. The notice itself is only for when the AppImage is the choice.
        self.lacks_fuse.store(lacks, Ordering::SeqCst);
        if another_kind {
            need_note.clear();
            need_more.clear();
            need_restart = false;
        }
        store.set_need_note(need_note.into());
        store.set_need_more(need_more.into());
        store.set_need_restart(need_restart);
        *self.needed.lock().unwrap() = needed;
        // The button says that Steam goes in first: "Steam is not installed on this device."
        // beside it said one thing twice. (What else there is to know of it stays.)
        if helper_name == "Steam" {
            let warned = store.get_warning().to_string();
            let no_steam = i18n::tr(NO_STEAM);
            let besides: Vec<&str> = warned.split('\n').filter(|line| *line != no_steam).collect();
            store.set_warning(besides.join("\n").into());
        }
        store.set_helper_id(helper.0.into());
        store.set_helper_label(l(helper.1));
        store.set_helper_name(helper_name.into());
        self.show_first(&store);
    }

    /// What installing the open page's app would put in first, by its best file.
    fn page_needs_first(&self, id: &str) -> Option<crumpet_fetch::told::First> {
        let option = self.page_option.lock().unwrap().clone().filter(|(of, _)| of.eq_ignore_ascii_case(id))?.1;
        self.missing_for(id, &option)
    }

    /// The button of a game played through its maker's launcher: "Open in Battle.net" with
    /// the launcher here, "Install with Battle.net" while that goes in first (`missing`).
    fn name_launcher_button(&self, store: &Store, id: &str, missing: &str) {
        use crumpet_fetch_install::install::Action;
        let option = self.page_option.lock().unwrap().clone();
        let Some((_, option)) =
            option.filter(|(of, option)| of.eq_ignore_ascii_case(id) && option.plan.action == Action::OpenLauncher)
        else {
            return;
        };
        let options = store.get_options();
        let Some(mut row) = options.row_data(0) else { return };
        let words = match missing {
            "" => option.plan.verb,
            name => format!("Install with {name}"),
        };
        // (Not over what is said of one that is part of the system.)
        if row.label == row.verb {
            (row.label, row.verb) = (l(&words), l(&words));
            options.set_row_data(0, row);
        }
    }

    /// Every way to use a service on this device: the app the page is of (`own`, its
    /// entry), then the others in the service's order, each once however many sources have
    /// it. Nothing where there is no other. (Never `own` by its name alone: a volunteer's
    /// package of an app is called as its maker's is.)
    fn ways_of(&self, store: &Store, own: &Member, here: &[&Member], id: &str) -> Vec<TvWay> {
        let way = |member: &Member, id: &str, here: bool| {
            let id = AppId::parse(id)?;
            let mut app = AppSummary::new(id, &member.label);
            app.summary = i18n::tr(&member.note);
            // (Its picture large, as the one the remote is on is drawn.)
            let card = self.card(&app);
            let card = if card.adult { card } else { at_the_top(card) };
            Some(TvWay { card, official: member.official, here })
        };
        let mut names = vec![own.label.as_str()];
        let mut ways: Vec<TvWay> = way(own, id, true).into_iter().collect();
        for member in here {
            let same = names.contains(&member.label.as_str())
                || store.get_app_sources().iter().any(|source| source.id.eq_ignore_ascii_case(&member.id));
            if !same {
                names.push(&member.label);
                ways.extend(way(member, &member.id, false));
            }
        }
        if ways.len() < 2 {
            ways.clear();
        }
        ways
    }

    /// One more step, said last, for each of the page's files of a kind ("AppImage"):
    /// what Crumpet Market does about this system that the file's plan cannot know.
    fn add_step(&self, store: &Store, kind: &str, step: &str) {
        let options = store.get_options();
        let step = l(step);
        for at in 0..options.row_count() {
            let Some(mut option) = options.row_data(at) else { continue };
            let mut steps: Vec<SharedString> = option.steps.iter().collect();
            if !option.label.contains(kind) || steps.contains(&step) {
                continue;
            }
            steps.push(step.clone());
            option.steps = ModelRc::new(VecModel::from(steps));
            options.set_row_data(at, option);
        }
    }

    /// Fetch the lists the sources keep (what is popular on Flathub and the like) and
    /// add them to the home page. The page is usable before they arrive.
    pub fn load_collections(self: &Arc<Self>, ui: &AppWindow) {
        // What is fetched at the end of the page belonged to the lists as they were.
        self.later.lock().unwrap().clear();
        self.later_asked.store(false, Ordering::SeqCst);
        self.later_paging.lock().unwrap().clear();
        self.later_empty.store(0, Ordering::SeqCst);
        self.load_giveaways();
        // (By the same settings: the language, the stores that are on, what is recommended.)
        self.load_charts(ui);
        // The kinds of app the person has: their sources' lists of those come first
        // at the end of the page.
        self.catalog().set_interests(self.interests());
        let asked = self.collections_asked.fetch_add(1, Ordering::SeqCst) + 1;
        self.job(
            |app| app.catalog().collections(24),
            move |app, ui, sections| {
                // Asked for again meanwhile (Family mode switched on, then an age chosen):
                // these are by the settings as they were, and the later ones are on the way.
                if app.collections_asked.load(Ordering::SeqCst) != asked {
                    return;
                }
                *app.collections.lock().unwrap() = sections;
                app.collections_in.store(true, Ordering::SeqCst);
                app.refresh(ui);
                // The person had come to the end before: its lists again, at once.
                if app.later_wanted.load(Ordering::SeqCst) {
                    app.load_later_collections(ui);
                }
            },
        );
    }

    /// The kinds of app the person has, as the store names them: those of Crumpet
    /// Store's own rows (its categories) that hold something in their library, and
    /// games where they have games from a games store.
    fn interests(&self) -> Vec<String> {
        let state = self.state();
        let mut kinds: Vec<String> = Vec::new();
        for row in self.catalog().featured() {
            let has = row.apps.iter().any(|app| state.installed(&app.id.to_string()).is_some());
            let key = crumpet_fetch::categories::ALL.iter().find(|c| c.title == row.title).map(|c| c.key);
            if let (true, Some(key)) = (has, key) {
                kinds.push(key.to_string());
            }
        }
        let games = state
            .library
            .iter()
            .any(|app| ["steam:", "gog:", "epic:", "amazon:"].iter().any(|shop| app.id.starts_with(shop)));
        if games && !kinds.iter().any(|kind| kind == "games") {
            kinds.insert(0, "games".to_string());
        }
        kinds
    }

    /// The person has come to the end of the home page: every source that may have
    /// more to show there is asked for its next helping (see `Source::more`), and the
    /// rows are added after the last. Again at each coming to the end, until every
    /// source has said it has no more; the page then simply ends.
    ///
    /// The sources are not hammered: one request each per coming to the end, none
    /// while its last is still out, and one that failed is left alone for a while
    /// (half a minute, doubling to ten) and asked again after, not given up on.
    pub fn load_later_collections(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        self.later_wanted.store(true, Ordering::SeqCst);
        self.later_asked.store(true, Ordering::SeqCst);
        let asked_of = self.catalog();
        let now = std::time::Instant::now();
        let mut asking: Vec<(SourceKind, usize)> = Vec::new();
        {
            let mut paging = self.later_paging.lock().unwrap();
            for kind in asked_of.active_sources() {
                let at = paging.entry(kind).or_default();
                if at.done || at.busy || at.wait_until.is_some_and(|until| until > now) {
                    continue;
                }
                at.busy = true;
                if at.step == 0 {
                    self.later_starts.fetch_add(1, Ordering::SeqCst);
                }
                asking.push((kind, at.step + 1));
            }
        }
        if asking.is_empty() {
            self.show_home_end(ui);
            return;
        }
        self.job(
            move |_| {
                // All at once: the page waits as long as the slowest, not their sum.
                let answers = std::thread::scope(|scope| {
                    let asked: Vec<_> = asking
                        .iter()
                        .map(|(kind, step)| {
                            let catalog = &asked_of;
                            (*kind, *step, scope.spawn(move || catalog.more_collections(*kind, *step, 24)))
                        })
                        .collect();
                    asked
                        .into_iter()
                        .map(|(kind, step, answer)| {
                            let answer = answer.join().unwrap_or(Ok(None)).map_err(|e| e.to_string());
                            (kind, step, answer)
                        })
                        .collect::<Vec<_>>()
                });
                (answers, asked_of)
            },
            |app, ui, (answers, asked_of)| {
                // The catalog was made anew meanwhile (a source switched off): what the
                // old one answered is not shown, and the new one is asked from its start.
                if !Arc::ptr_eq(&asked_of, &app.catalog()) {
                    return;
                }
                let now = std::time::Instant::now();
                let mut more_to_come = false;
                {
                    let mut paging = app.later_paging.lock().unwrap();
                    let mut later = app.later.lock().unwrap();
                    let own: Vec<String> = app.collections.lock().unwrap().iter().map(|s| s.title.clone()).collect();
                    for (kind, step, answer) in answers {
                        let at = paging.entry(kind).or_default();
                        at.busy = false;
                        match answer {
                            Ok(Some(rows)) => {
                                at.step = step;
                                at.failures = 0;
                                more_to_come = true;
                                for mut row in rows.into_iter().filter(|row| !row.apps.is_empty()) {
                                    // A list goes on under its own name: told apart from
                                    // what came before by its place in the run.
                                    let plain = |title: &str| plain_title(title) == row.title;
                                    let before = own.iter().filter(|title| plain(title)).count()
                                        + later.iter().filter(|section| plain(&section.title)).count();
                                    if before > 0 {
                                        row.title = format!("{}{NTH}{}", row.title, before + 1);
                                    }
                                    later.push(row);
                                }
                            }
                            Ok(None) => at.done = true,
                            Err(_) => {
                                at.failures += 1;
                                let wait = 30u64.saturating_mul(1 << at.failures.min(6).saturating_sub(1)).min(600);
                                at.wait_until = Some(now + std::time::Duration::from_secs(wait));
                            }
                        }
                    }
                }
                let store = ui.global::<Store>();
                let last = |store: &Store| store.get_sections().iter().last().map(|row| row.title);
                let was = last(&store);
                app.refresh_timed(ui);
                // Nothing new came to be shown (a helping of things the page has, or
                // that do not run here) and the person is still at the end, where no
                // row will come into view to ask again: the next helping, a few times. (More under
                // a tab, where whole helpings are of the other kind.)
                app.show_home_end(ui);
                let shown_more = last(&store) != was;
                let empty = if shown_more { 0 } else { app.later_empty.fetch_add(1, Ordering::SeqCst) + 1 };
                if shown_more {
                    app.later_empty.store(0, Ordering::SeqCst);
                } else if more_to_come && empty < if app.home_tab(ui) == HomeTab::Everything { 4 } else { 12 } {
                    app.load_later_collections(ui);
                }
            },
        );
    }

    /// Say so once the home page has no more to bring: every source in use has
    /// answered that it has none left. (One that failed is waited for and asked
    /// again: the page has not ended while it may yet have more.) The page then
    /// closes with "Back to top" and "Refresh".
    fn show_home_end(&self, ui: &AppWindow) {
        let ended = {
            let paging = self.later_paging.lock().unwrap();
            let sources = self.catalog().active_sources();
            !sources.is_empty() && sources.iter().all(|kind| paging.get(kind).is_some_and(|at| at.done))
        };
        let store = ui.global::<Store>();
        if store.get_home_ended() != ended {
            store.set_home_ended(ended);
            // A TV's closing row is one of its rows: drawn with them.
            self.refresh_timed(ui);
        }
    }

    /// Under "You have reached the end": how much there was, and what Refresh does.
    pub(crate) fn home_end_note(&self, rows: usize) -> SharedString {
        let sources = self.catalog().active_sources().len();
        let rows = i18n::trn("{n} row", "{n} rows", rows);
        let sources = i18n::trn("{n} source", "{n} sources", sources);
        let refresh = i18n::tr("Refresh asks every source again from the start.");
        format!("{rows}  ·  {sources}. {refresh}").into()
    }

    /// "Refresh" at the end of the home page: every source's lists fetched afresh,
    /// from the beginning, and the page at its top.
    pub fn home_refresh(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_home_ended(false);
        self.seen_rows.lock().unwrap().clear();
        // From the beginning: the first lists again, and nothing more until the
        // person has come to the end of those.
        self.later_wanted.store(false, Ordering::SeqCst);
        self.load_collections(ui);
        self.refresh_timed(ui);
        store.set_home_top_tick(store.get_home_top_tick() + 1);
    }

    /// For tests: how far each source has been followed at the end of the home page,
    /// and whether it has said it has no more.
    #[doc(hidden)]
    pub fn later_followed(&self) -> Vec<(SourceKind, usize, bool)> {
        self.later_paging.lock().unwrap().iter().map(|(kind, at)| (*kind, at.step, at.done)).collect()
    }

    /// For tests: how many times a source has been asked for its first further
    /// helping. Refresh starts every source over, so each is counted again after it.
    #[doc(hidden)]
    pub fn later_starts(&self) -> usize {
        self.later_starts.load(Ordering::SeqCst)
    }

    /// For tests: whether the lists fetched at the end of the home page were asked for.
    #[doc(hidden)]
    pub fn later_lists_asked(&self) -> bool {
        self.later_asked.load(Ordering::SeqCst)
    }

    /// Fetch star ratings in the background (at most once a day), unless turned off.
    /// Fetch the list of games whose anti-cheat keeps them from Linux again, when the
    /// copy kept is more than a day old, and mark what is shown by it.
    pub fn load_anticheat(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        // Only marked on Linux; a preview of another device makes do with the list
        // that came with Crumpet Market.
        if !self.real_device || self.platform.read().unwrap().os != crumpet_fetch::platform::Os::Linux {
            return;
        }
        if !self.state().settings.asks(crate::information::ANTICHEAT) {
            return;
        }
        self.job(
            |app| crumpet_fetch::anticheat::load(app.catalog().http().as_ref(), &app.dirs.cache),
            |app, ui, loaded| {
                if loaded {
                    app.refresh(ui);
                }
            },
        );
    }

    /// What the sources need before a search, fetched now, so that the first search
    /// does not wait for it.
    pub fn warm_up_sources(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        if self.real_device {
            self.job(
                |app| {
                    app.catalog().warm_up();
                    // Worked out here, so that the page shown next has it ready.
                    app.catalog().featured();
                },
                |app, ui, ()| app.refresh(ui),
            );
        }
        // On an Arch with multilib off: its list, fetched from the system's own mirror,
        // so that Steam is shown from there with the way to turn it on.
        let multilib_off = self.platform.read().unwrap().linux.as_ref().is_some_and(|linux| linux.multilib_off);
        if self.real_device && multilib_off {
            self.job(
                |app| {
                    let into = app.dirs.cache.join(crumpet_fetch::source::system::OFF_LISTS);
                    crumpet_fetch::source::system::fetch_multilib_list(app.catalog().http().as_ref(), &into)
                        .unwrap_or(false)
                },
                |app, ui, fetched| {
                    if fetched {
                        app.rebuild_catalog();
                        app.refresh(ui);
                    }
                },
            );
        }
    }

    /// On a TV, which websites Crumpet Browser shows in their own TV interface (its
    /// site profiles, read at most once a day): those are TV ready.
    pub fn load_browser_profiles(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        if self.platform.read().unwrap().form_factor != FormFactor::Tv {
            return;
        }
        self.job(
            |app| app.catalog().load_browser_profiles(&app.dirs.cache),
            |app, ui, known: usize| {
                if known > 0 {
                    app.refresh(ui);
                    // A website's page already open: its mark and checks catch up.
                    let store = ui.global::<Store>();
                    let mut card = store.get_app();
                    if let Some(id) = AppId::parse(card.id.as_str()).filter(|id| id.source == SourceKind::Web) {
                        let summary = crumpet_fetch::model::AppSummary::new(id, card.name.to_string());
                        let mut tv = app.platform.read().unwrap().clone();
                        tv.form_factor = FormFactor::Tv;
                        let code = crate::cards::fit_code(&summary, &tv);
                        if card.fit != code {
                            card.fit = code;
                            store.set_app(card);
                            app.show_glance(&store);
                        }
                    }
                }
            },
        );
    }

    /// Bring the stores' numbers of how much each app is used up to date, where the copy kept
    /// is old, and put the home page in their order (see `crumpet_fetch::charts`). Nothing is
    /// fetched for a made-up device or catalog.
    pub fn load_charts(self: &Arc<Self>, ui: &AppWindow) {
        if !self.real_device || ui.global::<Store>().get_demo() {
            self.charts_in.store(true, Ordering::SeqCst);
            return;
        }
        self.job(
            |app| app.catalog().load_charts(&app.dirs.cache),
            |app, ui, changed| {
                let first = !app.charts_in.swap(true, Ordering::SeqCst);
                if changed || first {
                    app.refresh(ui);
                }
            },
        );
    }

    pub fn load_ratings(self: &Arc<Self>, ui: &AppWindow) {
        let _ = ui;
        if self.state().settings.hide_ratings {
            self.ratings_in.store(true, Ordering::SeqCst);
            return;
        }
        self.job(
            |app| app.catalog().load_ratings(&app.dirs.cache),
            |app, ui, loaded| {
                // (The day's picks go by them, and are settled once they have come, or have not.)
                let first = !app.ratings_in.swap(true, Ordering::SeqCst);
                let hidden = app.state().settings.hide_ratings;
                if hidden {
                    // Switched off while they were on their way.
                    app.catalog().drop_ratings();
                }
                if first || (loaded && !hidden) {
                    app.refresh(ui);
                }
                if loaded && !hidden {
                    let store = ui.global::<Store>();
                    // Only where the ratings service knows the app: a rating its own
                    // store gave it (Steam's, the Microsoft Store's) is left as it is.
                    let open = AppId::parse(store.get_app().id.as_str());
                    if let Some(rating) = open.and_then(|id| app.catalog().rating_for(&id)) {
                        let mut card = store.get_app();
                        card.rating = crumpet_fetch::ratings::stars_text(rating).into();
                        card.rating_count = ratings_text(rating.count).into();
                        card.rating_spread = spread_shares(rating);
                        store.set_app(at_the_top(card));
                    }
                }
            },
        );
    }
}

/// The kinds of game to narrow the Games page by: what each is called and the page it
/// opens. All of them first, then each kind. Nothing for any other page.
fn game_kinds(title: &str) -> Vec<(&'static str, &'static str)> {
    use crumpet_fetch::categories::GAME_KINDS;
    let games = crumpet_fetch::categories::by_key("games").map(|c| c.title).unwrap_or("Games");
    if title != games && !GAME_KINDS.iter().any(|kind| kind.title == title) {
        return Vec::new();
    }
    let mut kinds = vec![("All games", games)];
    kinds.extend(GAME_KINDS.iter().map(|kind| (kind.title, kind.title)));
    kinds
}

/// The tile of one of them.
fn kind_card(label: &str, opens: &str) -> AppCard {
    AppCard { name: l(label), ..categories::card_of(opens) }
}

/// An app's own word on updating with nobody asked, as the interface counts it: 0 as
/// Settings says, 1 always, 2 never.
pub(crate) fn auto_choice(app: Option<&crate::state::InstalledApp>) -> i32 {
    match app.and_then(|app| app.auto_update) {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_is_told_as_what_it_does() {
        let said = |android, id| removal_on(android, id, None);
        assert_eq!(said(true, "fdroid:org.example.Harbor"), "This uninstalls it from this device.");
        let entry = r#"{"id": "github:harbor/harbor", "name": "Harbor", "version": "1.0", "label": "", "file": "",
            "package": "android:org.example.harbor", "installed_at": 0}"#;
        let app: crate::state::InstalledApp = serde_json::from_str(entry).unwrap();
        assert_eq!(removal_on(true, "github:harbor/harbor", Some(&app)), "This uninstalls it from this device.");
        // An AI model: put into Jan from here, or got there by the person.
        let entry = r#"{"id": "hf:heronmark/Heron", "name": "Heron", "version": "1", "label": "", "file": "",
            "path": "/h/Jan/llamacpp/models/heronmark/Heron/model.yml", "store_managed": true, "installed_at": 0}"#;
        let mut model: crate::state::InstalledApp = serde_json::from_str(entry).unwrap();
        assert!(removal_on(false, "hf:heronmark/Heron", Some(&model)).contains("from Jan and from this device"));
        model.store_managed = false;
        assert!(removal_on(false, "hf:heronmark/Heron", Some(&model)).contains("only forgets the model here"));
        assert!(said(true, "github:harbor/harbor").starts_with("This only forgets the app here."));
        assert_eq!(said(true, "web:example.org"), "This removes it from your apps.");
        for add_on in ["addon:balatro-mod-index/balatro/Steamodded/smods", "ext:open-vsx/a/b"] {
            assert!(said(false, add_on).starts_with("This takes it out of what it was added to"), "{add_on}");
        }
        assert!(said(false, "github:harbor/harbor").starts_with("This only forgets the app here."));
        assert_eq!(said(false, "brew:formula/ripgrep"), "This uninstalls it from this device.");
        assert!(
            said(false, "brew:rectangle").starts_with("This only forgets the app here."),
            "a Mac app of Homebrew's"
        );
        assert_eq!(said(false, "scoop:main/jq"), "This uninstalls it from this device.");
        assert_eq!(said(true, "obtainium:org.example.harbor"), "This uninstalls it from this device.");
    }

    /// What the banner says of a pick is the same when the day's picks are read back as when
    /// they were chosen, though only what they are is kept.
    #[test]
    fn a_picks_figures_stay_when_home_is_put_up_again() {
        use crumpet_fetch::{model::Discount, Catalog, Platform};
        let app = |key: &str, name: &str| AppSummary::new(AppId::new(SourceKind::Flathub, key), name);
        let row = |title: &str, apps| CoreSection { title: title.into(), apps };
        // One of our own rows, which knows little more than names, and a store's list.
        let rows = [row("Most popular", vec![app("org.example.Quill", "Quill"), app("org.example.Harbor", "Harbor")])];
        let mut quill = app("org.example.Quill", "Quill");
        (quill.popularity, quill.author, quill.summary) = (Some(120_000), "Ann".into(), "Schreiben".into());
        let mut lantern = app("org.example.Lantern", "Lantern");
        (lantern.price, lantern.discount) = (Some("$4.99".into()), Some(Discount { percent: 50, was: "$9.99".into() }));
        lantern.popularity = Some(9_000);
        let lists = [row("Trending on Flathub", vec![quill, lantern])];
        let dir = std::env::temp_dir().join(format!("crumpet-picks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let platform = Platform::preset("linux-x64-debian").unwrap();
        let picks = || {
            // (A Market started anew each time: what it knows of the day is what was kept.)
            let from = crumpet_fetch::picks::From {
                rows: &rows,
                lists: &lists,
                all_in: true,
                have: &[],
                all_here: true,
                day: 20_000,
                how_many: PICKS,
            };
            Catalog::demo(platform.clone()).picks_of_the_day(Some(&dir), from)
        };
        let told = |picks: Vec<crumpet_fetch::picks::Pick>| -> Vec<_> {
            let all = picks.iter().map(|pick| told_in_full(&pick.app, &rows, &lists));
            all.map(|app| (app.name, app.author, app.summary, app.popularity, app.price, app.discount)).collect()
        };
        let (chosen, read_back) = (picks(), picks());
        for name in ["Quill", "Lantern"] {
            assert!(chosen.iter().any(|pick| pick.app.name == name), "{name}: {chosen:?}");
        }
        assert!(read_back.iter().all(|pick| pick.app.popularity.is_none()), "only what it is, is kept");
        let chosen = told(chosen);
        assert_eq!(chosen, told(read_back));
        let quill = chosen.iter().find(|app| app.0 == "Quill").unwrap();
        assert_eq!((quill.1.as_str(), quill.2.as_str(), quill.3), ("Ann", "Schreiben", Some(120_000)));
        let _ = std::fs::remove_dir_all(&dir);
        // One in no list any more is told of by what was kept.
        let gone = app("org.example.Gone", "Gone");
        assert_eq!(told_in_full(&gone, &rows, &lists).name, "Gone");
        // The price and what it was come together, also from a list after one without them.
        let bare = app("org.example.Lantern", "Lantern");
        let lantern = told_in_full(&bare, &[row("Most popular", vec![bare.clone()])], &lists);
        assert_eq!((lantern.price.as_deref(), lantern.discount.map(|cut| cut.percent)), (Some("$4.99"), Some(50)));
    }

    /// What only a pick's own page knows is for adults, or not for a family, is a pick no more.
    #[test]
    fn a_pick_whose_page_says_it_is_for_adults_is_put_forward_no_more() {
        let pick = AppSummary::new(AppId::new(SourceKind::Flathub, "org.example.Harbor"), "Harbor");
        let mut page = pick.clone();
        page.installed_size = Some(48_000_000);
        page.price = Some("$4.99".into());
        assert_eq!(with_its_page(pick.clone(), None).unwrap().installed_size, None);
        let told = with_its_page(pick.clone(), Some(&page)).unwrap();
        assert_eq!((told.installed_size, told.price.as_deref()), (Some(48_000_000), Some("$4.99")));
        assert!(with_its_page(pick.clone(), Some(&AppSummary { adult: true, ..page.clone() })).is_none());
        assert!(with_its_page(pick, Some(&AppSummary { restricted: true, ..page })).is_none());
    }

    /// With ratings switched off, no pick says that it is there for them.
    #[test]
    fn a_pick_says_nothing_of_ratings_that_are_switched_off() {
        for why in [Why::Gem, Why::Updated] {
            assert!(!picked_for(&why, false).is_empty());
            assert!(picked_for(&why, true).is_empty());
        }
        assert!(!picked_for(&Why::Popular, true).is_empty());
    }
}
