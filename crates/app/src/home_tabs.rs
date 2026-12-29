//! The tabs at the top of the home page: everything, or only one kind of thing.

use crate::one::Shown;
use crate::pages::plain_title;
use crate::text::l;
use crate::{App, AppWindow, HomeTabChoice, Shell, Store};
use crumpet_fetch::index::Section as CoreSection;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The row of games among Crumpet Market's own rows, and the stores' offers on them.
const GAMES_ROW: &str = "Games";
const ON_SALE: &str = "On sale";
/// (Its number is from Crumpet Fetch's list of Steam's programs, `merge::is_shop_game`.)
const RETROARCH_AT_STEAM: &str = "1118310"; // (not shown)

/// What the home page is narrowed to (`Store.home-tab`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HomeTab {
    Everything,
    Apps,
    Games,
}

impl HomeTab {
    pub(crate) fn from_number(number: i32) -> HomeTab {
        match number {
            1 => HomeTab::Apps,
            2 => HomeTab::Games,
            // (The tabs of movies and TV and of music are pages of their own over the rows, which
            // stay as they are under them: see `watch.rs` and `albums.rs`.)
            _ => HomeTab::Everything,
        }
    }

    /// Does this app stand under the tab?
    pub(crate) fn holds(self, app: &AppSummary) -> bool {
        match self {
            HomeTab::Everything => true,
            HomeTab::Apps => !is_a_game(app),
            HomeTab::Games => is_a_game(app),
        }
    }

    /// Is a store that said to wait missed under this tab? (Few games come from GitHub, and
    /// nothing but games from a shop of them.)
    pub(crate) fn misses(self, store: &str) -> bool {
        match self {
            HomeTab::Everything => true,
            HomeTab::Apps => !SourceKind::ALL.iter().any(|kind| kind.label() == store && from_a_games_shop(*kind)),
            HomeTab::Games => store != SourceKind::GitHub.label(),
        }
    }
}

/// The tab the home page is on, and what its lists say each app in them is: for what is known
/// by too little to tell by itself, such as an app in the library.
pub(crate) struct Narrowed {
    pub(crate) tab: HomeTab,
    games: HashSet<String>,
    apps: HashSet<String>,
}

impl Narrowed {
    pub(crate) fn new(tab: HomeTab, rows: &[CoreSection]) -> Narrowed {
        let listed =
            rows.iter().flat_map(|row| row.apps.iter().map(move |app| (is_of_games(row) || is_a_game(app), app)));
        let (games, apps): (Vec<_>, Vec<_>) = listed.partition(|(game, _)| *game);
        let ids = |of: Vec<(bool, &AppSummary)>| of.into_iter().map(|(_, app)| app.id.to_string()).collect();
        Narrowed { tab, games: ids(games), apps: ids(apps) }
    }

    /// Does this app stand under the tab? `known`: its source has said what it is. One that
    /// neither its source nor the lists call a game or an app stands under neither tab.
    pub(crate) fn holds(&self, app: &AppSummary, known: bool) -> bool {
        let id = app.id.to_string();
        // (What the lists say comes first: a summary kept from before may say less.)
        let listed = self.apps.contains(&id) && !self.games.contains(&id);
        let game = !listed && (is_a_game(app) || self.games.contains(&id));
        match self.tab {
            HomeTab::Everything => true,
            HomeTab::Apps => !game && (known || listed),
            HomeTab::Games => game,
        }
    }

    /// The same of an app of which only the id is known, such as one in the library: one
    /// that nothing calls a game is an app.
    pub(crate) fn holds_id(&self, id: &str) -> bool {
        self.tab == HomeTab::Everything
            || AppId::parse(id).is_some_and(|id| self.holds(&AppSummary::new(id, String::new()), true))
    }
}

/// Something to play, or to play with (a launcher, an emulator): what the row of games holds.
/// Not a program that Steam also has (Blender, OBS Studio), whatever that files it under;
/// but RetroArch, which is one of those, plays games from there as it does from anywhere.
pub(crate) fn is_a_game(app: &AppSummary) -> bool {
    match app.id.source {
        SourceKind::Steam => {
            crumpet_fetch::merge::is_shop_game(app) || app.game_kind.is_some() || app.id.key == RETROARCH_AT_STEAM
        }
        source => from_a_games_shop(source) || app.game_kind.is_some() || app.categories.contains(&"games"),
    }
}

fn from_a_games_shop(source: SourceKind) -> bool {
    source.has_only_games() || source == SourceKind::Retro
}

/// A row of nothing but games, or a later helping of one ("Games", its second).
fn is_of_games(row: &CoreSection) -> bool {
    [GAMES_ROW, ON_SALE].contains(&plain_title(&row.title))
}

/// Leave in the home page's rows what stands under `tab`. `own` are the titles of Crumpet
/// Market's own rows: the games in those (one among the most used of all) lead the row of
/// games, as a row of one or two would look like something had failed to load.
pub(crate) fn narrow(rows: &mut Vec<CoreSection>, tab: HomeTab, own: &HashSet<String>) {
    match tab {
        HomeTab::Everything => return,
        HomeTab::Apps => {
            rows.retain(|row| !is_of_games(row));
            rows.iter_mut().for_each(|row| row.apps.retain(|app| tab.holds(app)));
        }
        HomeTab::Games => {
            let mut leading: Vec<AppSummary> = Vec::new();
            for row in rows.iter_mut().filter(|row| !is_of_games(row)) {
                row.apps.retain(|app| tab.holds(app));
                if own.contains(&row.title) {
                    leading.append(&mut row.apps);
                }
            }
            match rows.iter_mut().find(|row| row.title == GAMES_ROW) {
                Some(games) => {
                    // (Shown in full, that row has them already.)
                    let mut shown = Shown::default();
                    games.apps.iter().for_each(|app| {
                        shown.first(app);
                    });
                    leading.retain(|app| shown.first(app));
                    games.apps.splice(0..0, leading);
                }
                None => rows.insert(0, CoreSection { title: GAMES_ROW.to_string(), apps: leading }),
            }
        }
    }
    rows.retain(|row| !row.apps.is_empty());
}

impl App {
    /// The tab the home page is on. A TV has none: its bar and its categories do that.
    pub(crate) fn home_tab(&self, ui: &AppWindow) -> HomeTab {
        let store = ui.global::<Store>();
        match store.get_shell() {
            Shell::Tv => HomeTab::Everything,
            _ => HomeTab::from_number(store.get_home_tab()),
        }
    }

    /// The tabs there are, each only while it has something to show.
    pub(crate) fn show_home_tabs(&self, store: &Store, rows: &[CoreSection]) {
        // (As `narrow` leaves them: a program among a store's games on sale is no page of apps.)
        let apps = rows.iter().filter(|row| !is_of_games(row)).any(|row| row.apps.iter().any(|app| !is_a_game(app)));
        let games = rows.iter().any(|row| is_of_games(row) || row.apps.iter().any(is_a_game));
        let mut tabs: Vec<HomeTabChoice> = Vec::new();
        // (Those of movies and of music ask nobody before they are opened, so what they have is
        // not known here: if it cannot be had, they say so themselves.)
        let all = [
            (apps, 1, "Apps"),
            (games, 2, "Games"),
            (true, crate::watch::TAB, "Movies & TV"),
            (true, crate::albums::TAB, "Music"),
        ];
        for (any, id, name) in all {
            if any {
                tabs.push(HomeTabChoice { id, name: l(name) });
            }
        }
        // One alone is no choice: nothing of the store is here yet.
        if tabs.len() < 2 {
            tabs.clear();
        }
        // The tab it is on has gone (its source was turned off, say): back to everything,
        // rather than to a page with nothing on it. (Not while the lists are being fetched.)
        if !rows.is_empty() && !tabs.iter().any(|tab| tab.id == store.get_home_tab()) {
            store.set_home_tab(0);
        }
        // Set only when they differ: the tab just pressed would lose the keyboard's focus.
        if store.get_home_tabs().iter().ne(tabs.iter().cloned()) {
            store.set_home_tabs(ModelRc::new(VecModel::from(tabs)));
        }
    }

    /// Turn the home page to a tab, from its top: the one it is on already, or 0, is back
    /// to everything.
    pub fn show_home_tab(self: &Arc<Self>, ui: &AppWindow, number: i32) {
        let store = ui.global::<Store>();
        // (From one of its own pages, a tab of that kind leads to its front page first.)
        if number == crate::watch::TAB && store.get_home_tab() == number && self.leave_watch() {
            return self.open_watch(ui);
        }
        if number == crate::albums::TAB && store.get_home_tab() == number && self.leave_albums() {
            return self.open_albums(ui);
        }
        store.set_home_tab(if store.get_home_tab() == number { 0 } else { number });
        store.set_category(SharedString::new());
        *self.browsing.lock().unwrap() = None;
        // (What was looked for in one of them stands in the search box no longer.)
        if self.leave_watch() | self.leave_albums() {
            store.set_query(SharedString::new());
        }
        if store.get_home_tab() == crate::watch::TAB {
            return self.open_watch(ui);
        }
        if store.get_home_tab() == crate::albums::TAB {
            return self.open_albums(ui);
        }
        // (The end of this one is a new end: see `load_later_collections`.)
        self.later_empty.store(0, Ordering::SeqCst);
        self.refresh(ui);
        store.set_home_top_tick(store.get_home_top_tick() + 1);
        self.load_pictures(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, categories: &[&'static str]) -> AppSummary {
        let mut app = AppSummary::new(AppId::parse(id).unwrap(), id.to_string());
        app.categories = categories.to_vec();
        app
    }

    fn rows() -> Vec<CoreSection> {
        let row = |title: &str, apps: Vec<AppSummary>| CoreSection { title: title.to_string(), apps };
        vec![
            row("Most popular", vec![app("flathub:org.a.Player", &["video"]), app("flathub:org.a.Blocks", &["games"])]),
            row("Games", vec![app("steam:1", &[]), app("web:play.example", &[])]),
            row("On sale", vec![app("steam:2", &[])]),
            row("Popular on Flathub", vec![app("flathub:org.a.Chess", &["games"]), app("flathub:org.a.Mail", &[])]),
        ]
    }

    fn told(rows: &[CoreSection]) -> Vec<(String, Vec<String>)> {
        rows.iter().map(|row| (row.title.clone(), row.apps.iter().map(|app| app.id.to_string()).collect())).collect()
    }

    fn row(title: &str, apps: &[&str]) -> (String, Vec<String>) {
        (title.to_string(), apps.iter().map(|app| app.to_string()).collect())
    }

    #[test]
    fn every_app_stands_under_one_tab() {
        let own = HashSet::from(["Most popular".to_string(), "Games".to_string()]);
        let (mut apps, mut games) = (rows(), rows());
        narrow(&mut apps, HomeTab::Apps, &own);
        narrow(&mut games, HomeTab::Games, &own);
        assert_eq!(
            told(&apps),
            [row("Most popular", &["flathub:org.a.Player"]), row("Popular on Flathub", &["flathub:org.a.Mail"])]
        );
        // (A website among the games says nothing of being one: its row does.)
        assert_eq!(
            told(&games),
            [
                row("Games", &["flathub:org.a.Blocks", "steam:1", "web:play.example"]),
                row("On sale", &["steam:2"]),
                row("Popular on Flathub", &["flathub:org.a.Chess"])
            ]
        );
        let mut all = rows();
        narrow(&mut all, HomeTab::Everything, &own);
        assert_eq!(told(&all), told(&rows()));
    }

    #[test]
    fn games_with_no_row_of_their_own_get_one() {
        let mut few = rows();
        few.remove(1);
        narrow(&mut few, HomeTab::Games, &HashSet::from(["Most popular".to_string()]));
        assert_eq!(told(&few)[0], row("Games", &["flathub:org.a.Blocks"]));
        let mut none = vec![rows().remove(3)];
        none[0].apps.remove(0);
        narrow(&mut none, HomeTab::Games, &HashSet::new());
        assert!(none.is_empty(), "no empty row");
    }

    /// The second helping of a source's games, and the row of games shown in full, which holds
    /// what leads the page as well.
    #[test]
    fn games_are_told_by_their_row_and_shown_once() {
        let mut more = rows();
        let unsaid = app("flathub:org.a.Unsaid", &[]);
        more.push(CoreSection { title: "Games\u{1f}2".to_string(), apps: vec![unsaid] });
        let own = HashSet::from(["Most popular".to_string()]);
        more[1].apps.push(app("flathub:org.a.Blocks", &["games"]));
        let (mut apps, mut games) = (more.clone(), more);
        narrow(&mut apps, HomeTab::Apps, &own);
        narrow(&mut games, HomeTab::Games, &own);
        assert!(!told(&apps).iter().any(|(_, ids)| ids.contains(&"flathub:org.a.Unsaid".to_string())));
        assert!(told(&games).contains(&row("Games\u{1f}2", &["flathub:org.a.Unsaid"])));
        assert_eq!(told(&games)[0], row("Games", &["steam:1", "web:play.example", "flathub:org.a.Blocks"]));
    }

    #[test]
    fn an_app_of_the_library_is_told_by_its_shop_or_by_the_lists() {
        let on = |tab: HomeTab| Narrowed::new(tab, &rows());
        assert!(on(HomeTab::Games).holds_id("gog:77") && on(HomeTab::Games).holds_id("web:play.example"));
        assert!(on(HomeTab::Apps).holds_id("flathub:org.a.Mail") && !on(HomeTab::Apps).holds_id("steam:9"));
        // Of one that no list names, nothing says that it is a game.
        assert!(on(HomeTab::Apps).holds_id("github:any/one") && !on(HomeTab::Games).holds_id("github:any/one"));
        // A favourite whose source has not said what it is: a game the lists know is one all
        // the same, and any other is called neither.
        let (known, unknown) = (app("flathub:org.a.Chess", &[]), app("flathub:org.a.New", &[]));
        assert!(on(HomeTab::Games).holds(&known, false) && !on(HomeTab::Apps).holds(&known, false));
        assert!(!on(HomeTab::Games).holds(&unknown, false) && !on(HomeTab::Apps).holds(&unknown, false));
        assert!(on(HomeTab::Apps).holds(&unknown, true) && on(HomeTab::Everything).holds(&unknown, false));
    }

    #[test]
    fn a_program_from_steam_is_an_app() {
        // (Steam files Krita under what it has, and its number is one of the known programs.)
        let krita = app("steam:280680", &["games"]);
        assert!(!is_a_game(&krita) && is_a_game(&app("steam:1", &[])) && is_a_game(&app("retro:a", &[])));
        assert!(HomeTab::Apps.holds(&krita) && !HomeTab::Games.holds(&krita));
        assert!(is_a_game(&app("steam:1118310", &[])), "RetroArch, from there as from Flathub");
        // One the lists have as a program is one, though a pick kept since yesterday says less.
        let mut listed = app("steam:431960", &[]);
        listed.beside = Some(crumpet_fetch::model::Beside::Program);
        let row = CoreSection { title: "New on Steam".to_string(), apps: vec![listed] };
        let kept = app("steam:431960", &[]);
        let on = |tab: HomeTab| Narrowed::new(tab, std::slice::from_ref(&row));
        assert!(on(HomeTab::Apps).holds(&kept, true) && !on(HomeTab::Games).holds(&kept, true));
    }

    #[test]
    fn a_store_that_waits_is_told_of_where_it_is_missed() {
        assert!(HomeTab::Apps.misses("GitHub") && !HomeTab::Games.misses("GitHub"));
        assert!(HomeTab::Games.misses("Steam") && !HomeTab::Apps.misses("Steam"));
        assert!(HomeTab::Games.misses("Flathub") && HomeTab::Apps.misses("Flathub"));
        assert!(HomeTab::Everything.misses("GitHub") && HomeTab::Everything.misses("Steam"));
    }
}
