//! The Library's pages of what the person owns: one for each store they are signed in to,
//! with every game there, whether it is on this device or not.
//!
//! An account can own thousands of games. So the page is a grid with letters to jump to and a
//! search, as little as is shown of each is kept for it, and the layouts draw (and have
//! pictures fetched of) only what is on the screen (`ui/shelf.slint`, `ui/tv-shelf.slint`).

use crate::listen_tv::key;
use crate::state::State;
use crate::text::l;
use crate::{App, AppCard, AppWindow, Shelf, ShelfGame, ShelfLetter, ShelfTab, Shell, Store};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use slint::{ComponentHandle, Model, SharedString};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The stores that have a page, in the order of their tabs; `Shelf.tab` counts from 1, as 0
/// is this device.
const STORES: [SourceKind; 3] = [SourceKind::Steam, SourceKind::Gog, SourceKind::Epic];

/// What stands beside the games to jump to: everything that begins with no letter of these,
/// then the alphabet.
const LETTERS: &str = "#ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// What `Shelf.tv-key` leaves to the layout.
pub(crate) mod then {
    pub const NOTHING: i32 = 0;
    /// Up from the tabs: to the bar at the top.
    pub const UP: i32 = 1;
    /// Down from the tab of this device: into the page under it.
    pub const DOWN: i32 = 2;
    /// The keyboard, to type what to look for.
    pub const TYPE: i32 = 3;
    /// A game was opened.
    pub const OPENED: i32 = 4;
}

/// What is known of the names of an account's games.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Names {
    Asking,
    Here,
    Failed,
}

/// Where the remote is on the page (`Shelf.tv-place`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Place {
    #[default]
    Tabs,
    Find,
    Order,
    Letters,
    Games,
    /// "Try again", where names of games did not come.
    Again,
}

/// Where "Try again" is: nowhere, in the place of the games when no name has come, or beside
/// the order when some have not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Again {
    Nowhere,
    Under,
    Beside,
}

/// What a key of the remote comes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Went {
    To(Place),
    Game(usize),
    /// To the tab, or the letter with a game, before (false) or after.
    Tab(bool),
    Letter(bool),
    Press,
    Back,
    Leave(i32),
    Nowhere,
}

/// One of the games, as much as its place in the list takes.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Owned {
    id: AppId,
    name: String,
    /// The name as it is looked for and put in order: small letters without their accents.
    plain: String,
    here: bool,
    /// When it was played last, where its store says; 0 where not.
    last: u64,
}

impl Owned {
    fn new(id: AppId, name: String, here: bool, last: u64) -> Owned {
        Owned { plain: plain(&name), id, name, here, last }
    }

    /// Its place in [`LETTERS`].
    fn letter(&self) -> usize {
        let first = self.plain.chars().next().unwrap_or(' ').to_ascii_uppercase();
        LETTERS.chars().position(|letter| letter == first).unwrap_or(0)
    }
}

/// The page as it stands.
#[derive(Default)]
pub(crate) struct Kept {
    store: Option<SourceKind>,
    /// Put in order by name, rather than as the store's page opens.
    by_name: bool,
    /// What the list shows, in its order.
    games: Vec<Owned>,
    place: Place,
    /// The game the remote is on, or the first one on the screen.
    at: usize,
    top: usize,
    across: usize,
    fits: usize,
    /// From which game on they are drawn, and how many; and the first really in view.
    seen: (usize, usize),
    first_seen: usize,
}

/// Small letters, without the accents a Latin letter may have: "Écran" is found by "ecran"
/// and stands under E.
fn plain(name: &str) -> String {
    name.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|letter| match letter {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'į' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ś' | 'š' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ł' => 'l',
            other => other,
        })
        .collect()
}

/// As the page of a store opens: what Steam knows to be played last, and elsewhere, as no
/// other store tells when that was, what is installed. Then, or `by_name`, A to Z.
fn put_in_order(games: &mut [Owned], store: SourceKind, by_name: bool) {
    games.sort_by(|one, other| {
        let first = match (by_name, store) {
            (true, _) => std::cmp::Ordering::Equal,
            (false, SourceKind::Steam) => Reverse(one.last).cmp(&Reverse(other.last)),
            (false, _) => Reverse(one.here).cmp(&Reverse(other.here)),
        };
        first
            .then_with(|| (one.letter() > 0).cmp(&(other.letter() > 0)))
            .then_with(|| one.plain.cmp(&other.plain))
            .then_with(|| one.id.key.cmp(&other.id.key))
    });
}

/// Does a name hold every word typed?
fn holds(game: &Owned, words: &str) -> bool {
    plain(words).split_whitespace().all(|word| game.plain.contains(word))
}

/// A store as it is called on its tab and in a sentence ("your Epic games").
fn short(store: SourceKind) -> &'static str {
    match store {
        SourceKind::Epic => "Epic", // (not shown)
        other => other.label(),
    }
}

/// The games in the library from other stores than `store`, by the key that tells the same
/// game at two stores.
fn from_elsewhere(state: &State, store: SourceKind) -> HashMap<String, AppSummary> {
    let others = state.library.iter().filter_map(|app| {
        let id = AppId::parse(&app.id).filter(|id| id.source != store)?;
        let summary = AppSummary::new(id, app.name.clone());
        Some((crumpet_fetch::merge::game_key(&summary)?, summary))
    });
    others.collect()
}

/// The row at the top of the screen, so that `row` is on it: as few rows further as will do.
fn scrolled(top: usize, row: usize, fits: usize) -> usize {
    top.clamp((row + 1).saturating_sub(fits.max(1)), row)
}

/// Where a key takes the remote, from `place` and the game `at`, of `many` in rows of `across`.
fn moved(place: Place, pressed: i32, on_store: bool, at: usize, many: usize, across: usize, again: Again) -> Went {
    let across = across.max(1);
    // Under the search and the order: the games, or what stands in their place.
    let under = match (many > 0, again) {
        (true, _) => Went::To(Place::Games),
        (false, Again::Under) => Went::To(Place::Again),
        (false, _) => Went::Nowhere,
    };
    match (place, pressed) {
        (Place::Tabs, key::LEFT | key::RIGHT) => Went::Tab(pressed == key::RIGHT),
        (Place::Tabs, key::UP | key::BACK) => Went::Leave(then::UP),
        (Place::Tabs, _) if !on_store => Went::Leave(then::DOWN),
        (Place::Tabs, _) => Went::To(Place::Find),
        (_, key::BACK) => Went::Back,
        (Place::Find, key::RIGHT) => Went::To(Place::Order),
        (Place::Order, key::LEFT) => Went::To(Place::Find),
        (Place::Order, key::RIGHT) if again == Again::Beside => Went::To(Place::Again),
        (Place::Again, key::LEFT) if again == Again::Beside => Went::To(Place::Order),
        (Place::Again, key::UP) if again == Again::Beside => Went::To(Place::Tabs),
        (Place::Again, key::DOWN) if again == Again::Beside => under,
        (Place::Find | Place::Order, key::UP) => Went::To(Place::Tabs),
        (Place::Find | Place::Order, key::DOWN) => under,
        (Place::Letters, key::UP | key::DOWN) => Went::Letter(pressed == key::DOWN),
        (Place::Letters, key::RIGHT | key::OK) => Went::To(Place::Games),
        (Place::Again, key::UP) => Went::To(Place::Find),
        (Place::Games, key::LEFT) if at.is_multiple_of(across) => Went::To(Place::Letters),
        (Place::Games, key::LEFT) => Went::Game(at - 1),
        (Place::Games, key::RIGHT) if at % across + 1 < across && at + 1 < many => Went::Game(at + 1),
        (Place::Games, key::UP) if at < across => Went::To(Place::Find),
        (Place::Games, key::UP) => Went::Game(at - across),
        // (From above a last row that is short, to its last game.)
        (Place::Games, key::DOWN) if at / across < many.saturating_sub(1) / across => {
            Went::Game((at + across).min(many - 1))
        }
        (_, key::OK) => Went::Press,
        _ => Went::Nowhere,
    }
}

impl App {
    /// The games an account owns at one of the stores, each once; `None` where nobody is
    /// signed in there, and for all of them in Family mode: an account's list does not say
    /// which are for adults, nor for what age each is.
    fn owned_at(&self, state: &State, store: SourceKind) -> Option<Vec<AppSummary>> {
        if state.settings.family_mode {
            return None;
        }
        let game = |id: String, name: &str, picture: &str| {
            let mut app = AppSummary::new(AppId::new(store, id), name.to_string());
            app.categories = vec!["games"];
            app.icon_url = Some(picture.to_string()).filter(|picture| !picture.is_empty());
            app
        };
        match store {
            // (Its pages are Steam's own: with that source off there is nothing to open.)
            SourceKind::Steam => {
                self.steam.read().unwrap().as_ref()?;
                self.catalog().active_sources().contains(&store).then_some(())?;
                let titles = self.steam_titles.lock().unwrap();
                // (Where its picture is, is asked of Steam for those on the screen.)
                let games = titles.iter().filter(|title| title.is_a_game());
                Some(games.map(|title| game(title.id.to_string(), &title.title, "")).collect())
            }
            SourceKind::Gog => {
                self.gog.read().unwrap().as_ref()?;
                let titles = self.gog_titles.lock().unwrap();
                let games = titles.iter().filter(|title| title.is_a_game());
                Some(games.map(|title| game(title.id.to_string(), &title.title, &title.picture)).collect())
            }
            SourceKind::Epic => {
                self.epic.read().unwrap().as_ref()?;
                Some(self.epic_owned())
            }
            _ => None,
        }
    }

    /// Show the tabs, and the games of the one chosen. (For every refresh: the games are gone
    /// through only while one of the stores is chosen.)
    pub(crate) fn show_shelf(&self, ui: &AppWindow) {
        let shelf = ui.global::<Shelf>();
        let state = self.state();
        let tv = ui.global::<Store>().get_shell() == Shell::Tv;
        let mut owned: HashMap<SourceKind, Vec<AppSummary>> =
            STORES.into_iter().filter_map(|store| Some((store, self.owned_at(&state, store)?))).collect();
        // A game here from one store and owned at another is one game: remembered whichever page
        // is open, so that its card and its page say so too.
        for (store, games) in &owned {
            let others = from_elsewhere(&state, *store);
            if others.is_empty() {
                continue;
            }
            for app in games {
                if let Some(same) = crumpet_fetch::merge::game_key(app).and_then(|key| others.get(&key)) {
                    crumpet_fetch::merge::remember([same, app]);
                }
            }
        }
        let mut tabs = Vec::new();
        for (at, store) in STORES.into_iter().enumerate() {
            let Some(games) = owned.get(&store) else { continue };
            let label = short(store);
            let (name, told) = match games.len() {
                0 => (label.to_string(), label.to_string()),
                many => (format!("{label} · {many}"), format!("{label}, {}", crate::text::plural(many, "game"))),
            };
            tabs.push(ShelfTab { id: at as i32 + 1, name: name.into(), told: told.into() });
        }
        if !tabs.is_empty() {
            let here = if tv { l("On this TV") } else { l("On this device") };
            tabs.insert(0, ShelfTab { id: 0, name: here.clone(), told: here });
        }
        if let Some(made) = crate::models::put(shelf.get_tabs(), tabs) {
            shelf.set_tabs(made);
        }
        let chosen = self.shelf.lock().unwrap().store;
        let Some((store, games)) = chosen.and_then(|store| owned.remove_entry(&store)) else {
            // (This device's page, whose own part here is the tabs: the remote is on them. Or
            // signed out meanwhile, or Family mode was turned on.)
            *self.shelf.lock().unwrap() = Kept { ..self.shelf_measures() };
            shelf.set_query(SharedString::new());
            shelf.set_some(SharedString::new());
            shelf.set_some_again(false);
            shelf.set_failed(false);
            shelf.set_asking(false);
            if let Some(made) = crate::models::put(shelf.get_games(), Vec::new()) {
                shelf.set_games(made);
            }
            self.tell_shelf(ui);
            return;
        };
        let words = shelf.get_query();
        let all = self.with_what_is_here(&state, store, games);
        let mut froms = [-1; LETTERS.len()];
        {
            let mut in_order: Vec<usize> = all.iter().map(Owned::letter).collect();
            in_order.sort_unstable();
            in_order.iter().enumerate().rev().for_each(|(at, letter)| froms[*letter] = at as i32);
        }
        let many = all.len();
        let mut shown: Vec<Owned> = all.into_iter().filter(|game| holds(game, &words)).collect();
        {
            let mut kept = self.shelf.lock().unwrap();
            put_in_order(&mut shown, store, kept.by_name);
            // Something else may come first now (a game was played): the remote stays on its game.
            let on = kept.games.get(kept.at).map(|game| game.id.clone());
            if let Some(at) = on.and_then(|on| shown.iter().position(|game| game.id == on)) {
                kept.at = at;
            }
            kept.at = kept.at.min(shown.len().saturating_sub(1));
            kept.games = shown;
        }
        let names = self.names.lock().unwrap().get(&store).copied();
        let count = self.shelf.lock().unwrap().games.len();
        let asking_rest = l(format!("Asking {} what the rest of your games are called…", short(store)));
        let note = match (many, count, names) {
            // (Epic tells the names with the games. Of the others nothing is known until the
            // names are here, so not that there is nothing.)
            (0, _, None) if store != SourceKind::Epic => SharedString::new(),
            (0, _, Some(Names::Asking)) => l(format!("Asking {} what your games are called…", short(store))),
            (0, _, Some(Names::Failed)) => {
                l(format!("{} could not be asked what your games are called.", short(store)))
            }
            (0, _, _) => l(format!("There are no games in your {} account.", short(store))),
            (_, 0, Some(Names::Asking)) => asking_rest.clone(),
            (_, 0, Some(Names::Failed)) => l(format!(
                "Some of your {} games could not be named, and none of the others has that in its name.",
                short(store)
            )),
            (_, 0, _) => l(format!("None of your {} games has that in its name.", short(store))),
            _ => SharedString::new(),
        };
        shelf.set_asking(many == 0 && names == Some(Names::Asking));
        shelf.set_failed(many == 0 && names == Some(Names::Failed));
        // (Said also while they are asked for again: what is shown is not all there is.)
        shelf.set_some(match names {
            Some(Names::Failed) if many > 0 => l(format!("Some of your {} games could not be named.", short(store))),
            Some(Names::Asking) if many > 0 => asking_rest,
            _ => SharedString::new(),
        });
        shelf.set_some_again(many > 0 && names == Some(Names::Failed));
        shelf.set_note(note);
        shelf.set_count(if count == 0 { SharedString::new() } else { crate::text::plural(count, "game").into() });
        shelf.set_search_words(l(format!("Search your {} games", short(store))));
        let letters = LETTERS.chars().zip(froms);
        let letters = letters.map(|(letter, from)| ShelfLetter { letter: letter.to_string().into(), from }).collect();
        if let Some(made) = crate::models::put(shelf.get_letters(), letters) {
            shelf.set_letters(made);
        }
        let rows: Vec<ShelfGame> =
            self.shelf.lock().unwrap().games.iter().map(|game| self.shelf_game(store, game)).collect();
        if let Some(made) = crate::models::put(shelf.get_games(), rows) {
            shelf.set_games(made);
        }
        self.tell_shelf(ui);
    }

    /// The games with whether each is on this device, from whichever store it came, and when
    /// it was played.
    fn with_what_is_here(&self, state: &State, store: SourceKind, games: Vec<AppSummary>) -> Vec<Owned> {
        // (What the Steam app itself installed is not in Crumpet Market's library.)
        let elsewhere: HashSet<String> =
            self.elsewhere.read().unwrap().apps.iter().map(|(id, _)| id.to_lowercase()).collect();
        let installed: HashSet<String> = state.library.iter().map(|app| app.id.to_lowercase()).collect();
        let others = from_elsewhere(state, store);
        let mut pictures = self.icon_urls.lock().unwrap();
        games
            .into_iter()
            .map(|app| {
                let id = app.id.to_string();
                if let Some(picture) = &app.icon_url {
                    pictures.insert(id.clone(), picture.clone());
                }
                let mut here = installed.contains(&id.to_lowercase()) || elsewhere.contains(&id.to_lowercase());
                // The same game from another store: here already.
                here |= crumpet_fetch::merge::game_key(&app).is_some_and(|key| others.contains_key(&key));
                // (Only Steam says when: the others' games have what was counted here, which
                // is no order for a whole list.)
                let last = if store == SourceKind::Steam { self.played_and_last(&id).1 } else { 0 };
                Owned::new(app.id, app.name, here, last)
            })
            .collect()
    }

    fn shelf_game(&self, store: SourceKind, game: &Owned) -> ShelfGame {
        let id = game.id.to_string();
        let played = if store == SourceKind::Steam { self.played_brief(&id) } else { SharedString::new() };
        ShelfGame {
            line: match (played.is_empty(), game.here) {
                (false, _) => played,
                (true, true) => l("Installed"),
                (true, false) => l("Not on this device"),
            },
            here: game.here,
            initials: crate::text::initials(&game.name).into(),
            tint: crate::cards::tint_for(&id),
            icon: crate::pictures::picture_for(&id),
            name: game.name.as_str().into(),
            id: id.into(),
        }
    }

    /// What is measured stays when the page is put away.
    fn shelf_measures(&self) -> Kept {
        let kept = self.shelf.lock().unwrap();
        // (How many are drawn too: the layout says it again only when that changes.)
        Kept { across: kept.across, fits: kept.fits, seen: (0, kept.seen.1), ..Kept::default() }
    }

    /// Say where on the page the person is.
    fn tell_shelf(&self, ui: &AppWindow) {
        let shelf = ui.global::<Shelf>();
        let tv = ui.global::<Store>().get_shell() == Shell::Tv;
        let mut kept = self.shelf.lock().unwrap();
        let (across, many) = (kept.across.max(1), kept.games.len());
        // What it was on may have gone.
        match kept.place {
            Place::Games | Place::Letters if many == 0 => {
                kept.place = if shelf.get_failed() { Place::Again } else { Place::Find }
            }
            // (Not to a game: a second OK in haste would open it.)
            Place::Again if !shelf.get_failed() && !shelf.get_some_again() => kept.place = Place::Order,
            _ => {}
        }
        kept.top = match many {
            0 => 0,
            _ => scrolled(kept.top, kept.at / across, kept.fits),
        };
        let tab = kept.store.and_then(|store| STORES.iter().position(|one| *one == store)).map_or(0, |at| at + 1);
        shelf.set_tab(tab as i32);
        shelf.set_order(match (kept.by_name, kept.store) {
            (true, _) => l("A to Z"),
            (false, Some(SourceKind::Steam)) => l("Played last"),
            (false, _) => l("Installed first"),
        });
        shelf.set_tv_place(kept.place as i32);
        shelf.set_tv_at(kept.at as i32);
        shelf.set_tv_top(kept.top as i32);
        // In another order the letter of one game says nothing of where the list is, unless
        // the remote is among the letters.
        let at = if tv { kept.at } else { kept.first_seen };
        let lit = (kept.by_name || kept.place == Place::Letters).then(|| kept.games.get(at).map(Owned::letter));
        let lit = lit.flatten();
        shelf.set_lit(lit.map_or(-1, |lit| lit as i32));
        let letters = shelf.get_letters();
        let with_games = |at: &usize| letters.row_data(*at).is_some_and(|letter| letter.from >= 0);
        let after = (lit.map_or(0, |lit| lit + 1)..letters.row_count()).find(with_games);
        let before = (0..lit.unwrap_or(0)).rev().find(with_games);
        shelf.set_next_letter(after.map_or(-1, |at| at as i32));
        shelf.set_letter_before(before.map_or(-1, |at| at as i32));
    }

    /// Turn the Library to one of its tabs, from its top.
    pub(crate) fn choose_shelf(self: &Arc<Self>, ui: &AppWindow, tab: i32) {
        let store = usize::try_from(tab - 1).ok().and_then(|at| STORES.get(at)).copied();
        let same = self.shelf.lock().unwrap().store == store;
        if !same {
            let place = self.shelf.lock().unwrap().place;
            *self.shelf.lock().unwrap() = Kept { store, place, ..self.shelf_measures() };
            ui.global::<Shelf>().set_query(SharedString::new());
        }
        self.show_shelf(ui);
        self.shelf_goes_to(ui, 0);
        self.ask_names(ui);
    }

    /// Put a game at the top of the screen, and the remote on it.
    fn shelf_goes_to(self: &Arc<Self>, ui: &AppWindow, at: usize) {
        {
            let mut kept = self.shelf.lock().unwrap();
            kept.at = at.min(kept.games.len().saturating_sub(1));
            kept.top = kept.at / kept.across.max(1);
        }
        let shelf = ui.global::<Shelf>();
        shelf.set_go_to(at as i32);
        shelf.set_went(shelf.get_went() + 1);
        self.tell_shelf(ui);
        self.load_pictures_soon(ui);
    }

    /// Only the games with these words in their name.
    pub(crate) fn search_shelf(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        ui.global::<Shelf>().set_query(words.into());
        self.show_shelf(ui);
        self.shelf_goes_to(ui, 0);
    }

    /// As the store's page opens, or A to Z.
    pub(crate) fn turn_shelf(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut kept = self.shelf.lock().unwrap();
            kept.by_name = !kept.by_name;
        }
        self.show_shelf(ui);
        self.shelf_goes_to(ui, 0);
    }

    /// To the first game of a letter: A to Z from then on, and no longer only what was
    /// searched for.
    pub(crate) fn jump_shelf(self: &Arc<Self>, ui: &AppWindow, letter: i32) {
        let shelf = ui.global::<Shelf>();
        let letter = usize::try_from(letter).ok().and_then(|at| shelf.get_letters().row_data(at));
        let Some(from) = letter.and_then(|letter| usize::try_from(letter.from).ok()) else { return };
        self.shelf.lock().unwrap().by_name = true;
        shelf.set_query(SharedString::new());
        self.show_shelf(ui);
        self.shelf_goes_to(ui, from);
    }

    pub(crate) fn open_on_shelf(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let Ok(at) = usize::try_from(at) else { return };
        let id = {
            let mut kept = self.shelf.lock().unwrap();
            let Some(id) = kept.games.get(at).map(|game| game.id.to_string()) else { return };
            (kept.at, kept.place) = (at, Place::Games);
            id
        };
        self.tell_shelf(ui);
        ui.global::<Store>().invoke_open(id.into());
    }

    /// What a page says of a game at once, opened from here: no other list may have it.
    pub(crate) fn shelf_card(&self, id: &str) -> Option<AppCard> {
        let kept = self.shelf.lock().unwrap();
        let game = kept.games.iter().find(|game| game.id.to_string().eq_ignore_ascii_case(id))?;
        let mut app = AppSummary::new(game.id.clone(), game.name.clone());
        drop(kept);
        app.categories = vec!["games"];
        Some(self.card(&app))
    }

    /// These are on the screen: their pictures are wanted.
    pub(crate) fn shelf_seen(self: &Arc<Self>, ui: &AppWindow, first: i32, many: i32, top: i32) {
        let seen = (first.max(0) as usize, many.max(0) as usize);
        self.shelf.lock().unwrap().first_seen = top.max(0) as usize;
        self.tell_shelf(ui);
        if std::mem::replace(&mut self.shelf.lock().unwrap().seen, seen) != seen {
            self.load_pictures_soon(ui);
        }
    }

    /// The games whose pictures are wanted: those on the screen, while a store's page is.
    pub(crate) fn on_the_shelf(&self) -> Vec<String> {
        let kept = self.shelf.lock().unwrap();
        kept.games.iter().skip(kept.seen.0).take(kept.seen.1).map(|game| game.id.to_string()).collect()
    }

    /// Pictures have come: those on the screen that have one now show it.
    pub(crate) fn repaint_shelf(&self, ui: &AppWindow) {
        let games = ui.global::<Shelf>().get_games();
        let (first, many) = self.shelf.lock().unwrap().seen;
        for at in first..(first + many).min(games.row_count()) {
            let Some(game) = games.row_data(at) else { continue };
            let icon = crate::pictures::picture_for(&game.id);
            if icon.size().width > 0 && icon != game.icon {
                games.set_row_data(at, ShelfGame { icon, ..game });
            }
        }
    }

    /// The Library was opened, or a store's tab chosen: what the account's games are called is
    /// asked for where that isn't known. Steam tells an account only their numbers; the names are
    /// on its public listing, asked without the person's sign-in and kept (`steam_titles`).
    pub(crate) fn ask_names(self: &Arc<Self>, ui: &AppWindow) {
        if self.state().settings.family_mode {
            return;
        }
        if self.names.lock().unwrap().get(&SourceKind::Gog) == Some(&Names::Failed) {
            self.name_gog_games();
            self.show_shelf(ui);
        }
        let asked = matches!(self.names.lock().unwrap().get(&SourceKind::Steam), Some(Names::Asking | Names::Here));
        let Some(owned) = self.steam.read().unwrap().as_ref().map(|account| account.owned.clone()) else { return };
        if asked || !self.catalog().active_sources().contains(&SourceKind::Steam) {
            return;
        }
        self.names.lock().unwrap().insert(SourceKind::Steam, Names::Asking);
        self.show_shelf(ui);
        let generation = self.steam_generation.load(Ordering::SeqCst);
        self.job(
            move |app| {
                let kept = app.dirs.cache.join("steam-owned.json"); // (not shown)
                let still = || app.steam_generation.load(Ordering::SeqCst) == generation;
                let titles = crumpet_fetch::steam_titles::of(app.catalog().http().as_ref(), &kept, &owned, &still);
                (titles, owned)
            },
            move |app, ui, (titles, owned)| {
                // Signed out, or in as someone else, meanwhile: not theirs to show. Nor is it the
                // answer when what the account owns has been asked again since.
                let same = app.steam.read().unwrap().as_ref().is_some_and(|account| account.owned == owned);
                if !same || app.steam_generation.load(Ordering::SeqCst) != generation {
                    // (A new sign-in was begun and given up: still the same account, and its
                    // names are still to come.)
                    if same {
                        app.names_again(ui);
                    }
                    return;
                }
                let owned: HashSet<u32> = owned.into_iter().collect();
                app.names_came(SourceKind::Steam, titles.len(), owned.len());
                *app.steam_titles.lock().unwrap() = titles;
                app.refresh(ui);
                app.load_pictures(ui);
            },
        );
    }

    /// So many of the names asked for have come. (With some missing, the rest is asked for the
    /// next time the Library is opened.)
    pub(crate) fn names_came(&self, store: SourceKind, named: usize, asked: usize) {
        let how = if named < asked { Names::Failed } else { Names::Here };
        self.names.lock().unwrap().insert(store, how);
    }

    /// What the Steam account owns was asked again: its names are asked for when the Library is
    /// opened next, at once if its page is open, and those known stay until then.
    pub(crate) fn names_again(self: &Arc<Self>, ui: &AppWindow) {
        self.names.lock().unwrap().remove(&SourceKind::Steam);
        let open = ui.global::<Store>().get_page() == 2 && self.shelf.lock().unwrap().store == Some(SourceKind::Steam);
        if open {
            self.ask_names(ui);
        }
    }

    /// Nobody is signed in there any more.
    pub(crate) fn forget_names(&self, store: SourceKind) {
        self.names.lock().unwrap().remove(&store);
        if store == SourceKind::Steam {
            self.steam_titles.lock().unwrap().clear();
        }
    }

    // ---- with a remote ----

    /// How many games the TV has side by side, and how many rows of them fit.
    fn measure_shelf(self: &Arc<Self>, ui: &AppWindow, across: i32, fits: i32) {
        {
            let mut kept = self.shelf.lock().unwrap();
            (kept.across, kept.fits) = (across.max(1) as usize, fits.max(1) as usize);
        }
        self.tell_shelf(ui);
    }

    /// The remote comes to the page from the bar above it, or back to it: on the tabs.
    fn enter_shelf(&self, ui: &AppWindow) {
        self.shelf.lock().unwrap().place = Place::Tabs;
        self.tell_shelf(ui);
    }

    /// A key of the remote on the page. Answers what is left to the layout ([`then`]).
    fn shelf_key(self: &Arc<Self>, ui: &AppWindow, pressed: i32) -> i32 {
        let shelf = ui.global::<Shelf>();
        let (went, place, at) = {
            let kept = self.shelf.lock().unwrap();
            let on_store = kept.store.is_some();
            let many = kept.games.len();
            let again = match (shelf.get_failed(), shelf.get_some_again()) {
                (true, _) => Again::Under,
                (false, true) => Again::Beside,
                (false, false) => Again::Nowhere,
            };
            let went = moved(kept.place, pressed, on_store, kept.at, many, kept.across, again);
            (went, kept.place, kept.at)
        };
        let to = |place: Place| {
            self.shelf.lock().unwrap().place = place;
            self.tell_shelf(ui);
        };
        match went {
            Went::To(place) => to(place),
            Went::Game(at) => {
                self.shelf.lock().unwrap().at = at;
                self.tell_shelf(ui);
            }
            Went::Tab(next) => {
                let tabs: Vec<i32> = shelf.get_tabs().iter().map(|tab| tab.id).collect();
                let on = tabs.iter().position(|tab| *tab == shelf.get_tab()).unwrap_or(0);
                let to = if next { Some(on + 1) } else { on.checked_sub(1) };
                if let Some(tab) = to.and_then(|to| tabs.get(to)) {
                    self.choose_shelf(ui, *tab);
                }
            }
            Went::Letter(next) => match if next { shelf.get_next_letter() } else { shelf.get_letter_before() } {
                // (Up from the first, as from the first row of games.)
                -1 if !next => to(Place::Find),
                -1 => {}
                letter => self.jump_shelf(ui, letter),
            },
            Went::Press => match place {
                Place::Find => return then::TYPE,
                Place::Order => self.turn_shelf(ui),
                Place::Again => self.ask_names(ui),
                Place::Games => {
                    self.open_on_shelf(ui, at as i32);
                    return then::OPENED;
                }
                Place::Tabs | Place::Letters => {}
            },
            // What was searched for is put away first.
            Went::Back if !shelf.get_query().is_empty() => {
                self.search_shelf(ui, "");
                to(Place::Find);
            }
            Went::Back => to(Place::Tabs),
            Went::Leave(how) => return how,
            Went::Nowhere => {}
        }
        then::NOTHING
    }
}

/// Connect what the page can ask for.
pub(crate) fn wire(ui: &AppWindow, app: &Arc<App>) {
    let shelf = ui.global::<Shelf>();
    macro_rules! on {
        ($setter:ident, |$app:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {
            shelf.$setter({
                let ($app, weak) = (app.clone(), ui.as_weak());
                move |$($arg),*| {
                    if let Some(ui) = weak.upgrade() {
                        let $ui = &ui;
                        $body
                    }
                }
            })
        };
    }
    on!(on_opened, |app, ui| app.ask_names(ui));
    on!(on_choose, |app, ui, tab| app.choose_shelf(ui, tab));
    on!(on_search, |app, ui, words| app.search_shelf(ui, &words));
    on!(on_turn_order, |app, ui| app.turn_shelf(ui));
    on!(on_jump, |app, ui, letter| app.jump_shelf(ui, letter));
    on!(on_open, |app, ui, at| app.open_on_shelf(ui, at));
    on!(on_ask_again, |app, ui| app.ask_names(ui));
    on!(on_seen, |app, ui, first, many, top| app.shelf_seen(ui, first, many, top));
    on!(on_tv_measured, |app, ui, across, fits| app.measure_shelf(ui, across, fits));
    on!(on_tv_enter, |app, ui| app.enter_shelf(ui));
    shelf.on_tv_key({
        let (app, weak) = (app.clone(), ui.as_weak());
        move |key| weak.upgrade().map_or(0, |ui| app.shelf_key(&ui, key))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(key: &str, name: &str, here: bool, last: u64) -> Owned {
        Owned::new(AppId::new(SourceKind::Steam, key), name.to_string(), here, last)
    }

    fn names(games: &[Owned]) -> Vec<&str> {
        games.iter().map(|game| game.name.as_str()).collect()
    }

    #[test]
    fn a_page_opens_with_what_its_store_can_tell_and_then_goes_by_name() {
        let mut games = vec![
            game("1", "zephyr", false, 0),
            game("2", "Écho", true, 5),
            game("3", "Amber", false, 9),
            game("4", "3 Kettles", false, 0),
            game("5", "Éclair", true, 0),
        ];
        put_in_order(&mut games, SourceKind::Steam, false);
        assert_eq!(names(&games), ["Amber", "Écho", "3 Kettles", "Éclair", "zephyr"]);
        put_in_order(&mut games, SourceKind::Gog, false);
        assert_eq!(names(&games), ["Écho", "Éclair", "3 Kettles", "Amber", "zephyr"]);
        put_in_order(&mut games, SourceKind::Steam, true);
        assert_eq!(names(&games), ["3 Kettles", "Amber", "Écho", "Éclair", "zephyr"]);
        // What begins with no letter of the alphabet stands together, before A.
        let mut others =
            vec![game("1", "Ярмарка", false, 0), game("2", "Amber", false, 0), game("3", "7 Keys", false, 0)];
        put_in_order(&mut others, SourceKind::Steam, true);
        assert_eq!(names(&others), ["7 Keys", "Ярмарка", "Amber"]);
        assert_eq!(others.iter().map(Owned::letter).collect::<Vec<_>>(), [0, 0, 1]);
    }

    #[test]
    fn a_name_is_found_by_its_words_without_their_accents() {
        let game = game("1", "Écho of the Café", false, 0);
        assert!(holds(&game, "cafe ÉCHO") && holds(&game, "") && holds(&game, " ca "));
        assert!(!holds(&game, "echo tea"));
    }

    #[test]
    fn the_remote_gets_everywhere_and_out_again() {
        // Twelve games, five to a row: the last row has two.
        let go = |place, key, at| moved(place, key, true, at, 12, 5, Again::Nowhere);
        assert_eq!(go(Place::Games, key::LEFT, 5), Went::To(Place::Letters));
        assert_eq!(go(Place::Games, key::RIGHT, 4), Went::Nowhere);
        assert_eq!(go(Place::Games, key::RIGHT, 11), Went::Nowhere);
        assert_eq!(go(Place::Games, key::DOWN, 8), Went::Game(11));
        assert_eq!(go(Place::Games, key::DOWN, 10), Went::Nowhere);
        assert_eq!(go(Place::Games, key::UP, 7), Went::Game(2));
        assert_eq!(go(Place::Games, key::UP, 2), Went::To(Place::Find));
        assert_eq!(go(Place::Find, key::UP, 2), Went::To(Place::Tabs));
        assert_eq!(go(Place::Find, key::DOWN, 2), Went::To(Place::Games));
        assert_eq!(go(Place::Letters, key::RIGHT, 2), Went::To(Place::Games));
        assert_eq!(go(Place::Tabs, key::UP, 2), Went::Leave(then::UP));
        assert_eq!(go(Place::Tabs, key::DOWN, 2), Went::To(Place::Find));
        assert_eq!(moved(Place::Tabs, key::DOWN, false, 0, 0, 5, Again::Nowhere), Went::Leave(then::DOWN));
        // With no game to go to, nothing is lost under the search.
        assert_eq!(moved(Place::Order, key::DOWN, true, 0, 0, 5, Again::Nowhere), Went::Nowhere);
        assert_eq!(moved(Place::Order, key::DOWN, true, 0, 0, 5, Again::Under), Went::To(Place::Again));
        // Along the search and the order, and to "Try again" beside them where some names are
        // missing, and on from there to the games.
        assert_eq!(go(Place::Find, key::RIGHT, 0), Went::To(Place::Order));
        assert_eq!(go(Place::Order, key::LEFT, 0), Went::To(Place::Find));
        assert_eq!(go(Place::Order, key::OK, 0), Went::Press);
        assert_eq!(go(Place::Order, key::RIGHT, 0), Went::Nowhere);
        let beside = |place, key| moved(place, key, true, 0, 12, 5, Again::Beside);
        assert_eq!(beside(Place::Order, key::RIGHT), Went::To(Place::Again));
        assert_eq!(beside(Place::Again, key::LEFT), Went::To(Place::Order));
        assert_eq!(beside(Place::Again, key::UP), Went::To(Place::Tabs));
        assert_eq!(beside(Place::Again, key::DOWN), Went::To(Place::Games));
        for place in [Place::Find, Place::Order, Place::Letters, Place::Games, Place::Again] {
            assert_eq!(go(place, key::BACK, 3), Went::Back);
        }
    }

    #[test]
    fn the_page_moves_no_further_than_it_must() {
        assert_eq!((scrolled(0, 1, 2), scrolled(0, 2, 2), scrolled(5, 2, 2), scrolled(3, 4, 2)), (0, 1, 2, 3));
        assert_eq!(scrolled(0, 7, 0), 7);
    }
}
