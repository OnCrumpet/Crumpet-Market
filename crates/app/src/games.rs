//! The person's whole library of games: what they own at a store, what is installed, their own
//! console games and what other launchers on this computer have, each game once.
//!
//! Crumpet Fetch puts it together (`my_games::everything`), which reads many files and may ask
//! the stores for names: that is done away from the interface (`look_at_games`), kept here, and
//! only drawn when the Library is (`show_games`). It is looked at again when something it goes
//! by has changed (`games_if_changed`) and each time the Library is opened.

use crate::state::State;
use crate::text::{initials, l};
use crate::{App, AppCard, AppWindow, Section, Shell, Store};
use crumpet_fetch::games::{shown, Copy, Game, Order, Wanted};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::platform::Os;
use crumpet_fetch::retro::kept::Kept;
use crumpet_fetch::retro::starts::Here;
use crumpet_fetch_accounts::my_games::{self, Everything};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// A card that opens the page here of a game that has none in the catalog, before its id: one
/// of the person's own console games, or a copy that another launcher has.
pub(crate) const GAME_CARD: &str = "game:"; // (not shown)
/// The tile on a TV that opens the list of folders with the person's own games.
pub(crate) const FOLDERS_CARD: &str = "games:folders"; // (not shown)

/// The rows of a TV's Library with what an account owns and is not here: any can be thousands
/// of games long.
pub(crate) const OWNED_ROWS: [&str; 4] = ["Yours on Steam", "Yours on GOG", "Yours on Epic", "Yours on itch.io"];

/// How many games the Library shows before it is asked for all of them.
const FIRST: usize = 12;

/// Which of the games are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Place {
    #[default]
    All,
    Installed,
    Store(SourceKind),
    /// The person's own console games.
    Own,
    /// What other launchers installed.
    Others,
}

impl Place {
    fn has(self, game: &Game) -> bool {
        match self {
            Place::All => true,
            Place::Installed => game.installed(),
            // (One a launcher has bears the id of the store it is from, and is both.)
            Place::Store(kind) => game.copies.iter().any(|copy| copy.id.source == kind),
            Place::Own => game.copies.iter().any(|copy| copy.id.source == SourceKind::Retro),
            Place::Others => game.copies.iter().any(|copy| copy.through.is_some()),
        }
    }

    fn name(self) -> SharedString {
        match self {
            Place::All => l("All"),
            Place::Installed => l("Installed"),
            Place::Store(kind) => kind.label().into(),
            Place::Own => l("Console games"),
            Place::Others => l("Other launchers"),
        }
    }
}

/// What is kept of the games while the app runs.
pub(crate) struct Games {
    pub(crate) all: RwLock<Arc<Everything>>,
    /// What plays console games here.
    pub(crate) here: RwLock<Arc<Here>>,
    /// The folders and programs the person chose, and the same as the file last held it: other
    /// Crumpet apps use that file too.
    pub(crate) kept: Mutex<(Kept, Kept)>,
    pub(crate) file: PathBuf,
    /// In the demo nothing is started, not even what does nothing (which Windows lacks).
    pub(crate) starts_nothing: bool,
    /// For whom `all` was put together: Family mode and its age, as one text.
    whom: Mutex<String>,
    /// What the list was put together from the last time, as one text.
    from: Mutex<String>,
    looking: AtomicBool,
    /// Asked for while it was being looked at: 1 again, 2 again and with the stores asked.
    again: AtomicU8,
    /// The Library is open: the stores are asked for names only that long.
    open: AtomicBool,
    place: Mutex<Place>,
    all_shown: AtomicBool,
    pub(crate) page: Mutex<Option<crate::game_page::OnPage>>,
    pub(crate) list: Mutex<crate::game_folders::List>,
    /// Counts what happens to that sheet: what a slow disk says for an earlier turn is late.
    pub(crate) list_turn: AtomicU64,
    /// What plays each console's games, worked out with the list.
    pub(crate) players: RwLock<Vec<crate::game_folders::Player>>,
    /// The game that was started last, and when: see `game_page`.
    pub(crate) started: Mutex<Option<(String, std::time::Instant)>>,
}

impl Games {
    pub(crate) fn kept_in(file: PathBuf, kept: Kept, was: Kept, starts_nothing: bool) -> Games {
        Games {
            all: Default::default(),
            here: Default::default(),
            kept: Mutex::new((kept, was)),
            file,
            starts_nothing,
            whom: Default::default(),
            from: Default::default(),
            looking: Default::default(),
            again: Default::default(),
            open: Default::default(),
            place: Default::default(),
            all_shown: Default::default(),
            page: Default::default(),
            list: Default::default(),
            list_turn: Default::default(),
            players: Default::default(),
            started: Default::default(),
        }
    }

    /// The copy of this id, and the game it is one of.
    pub(crate) fn copy(&self, id: &str) -> Option<(Copy, Game)> {
        let all = self.all.read().unwrap().clone();
        let game = all.games.iter().find(|game| game.copies.iter().any(|copy| copy.id.to_string() == id))?;
        let copy = game.copies.iter().find(|copy| copy.id.to_string() == id)?;
        Some((copy.clone(), game.clone()))
    }
}

/// Is the page of this copy the one here ([`crate::game_page`]), and not the catalog's?
fn has_its_page_here(copy: &Copy) -> bool {
    copy.through.is_some() || matches!(copy.id.source, SourceKind::Retro | SourceKind::Elsewhere)
}

/// Where a copy is from, in a word or two: its console, or the launcher that has it.
pub(crate) fn where_from(copy: &Copy) -> SharedString {
    match (&copy.through, copy.system) {
        (Some(through), _) => through.launcher.name().into(),
        // (A console's name is the same in every language.)
        (None, "") => copy.id.source.label().into(),
        (None, system) => system.into(),
    }
}

/// The games in the order they are shown: what can be started now, then the rest, of each
/// what was played last first, then by name.
fn in_order(all: &[Game], place: Place) -> Vec<&Game> {
    let (here, not): (Vec<&Game>, Vec<&Game>) = shown(all, &Wanted::default(), Order::Recent)
        .into_iter()
        .filter(|game| place.has(game))
        .partition(|game| game.installed());
    here.into_iter().chain(not).collect()
}

/// The places that have any of these games, for the choice of them.
fn places_of(all: &[Game]) -> Vec<Place> {
    let stores = [
        SourceKind::Steam,
        SourceKind::Gog,
        SourceKind::Epic,
        SourceKind::Itch,
        SourceKind::Amazon,
        SourceKind::Flathub,
    ];
    let each = stores.into_iter().map(Place::Store).chain([Place::Own, Place::Others]);
    let there: Vec<Place> = each.filter(|place| all.iter().any(|game| place.has(game))).collect();
    // (Installed is a choice only where some are not.)
    let some_not = all.iter().any(|game| !game.installed()) && all.iter().any(Game::installed);
    let first = [Some(Place::All), some_not.then_some(Place::Installed)];
    first.into_iter().flatten().chain(there).collect()
}

impl App {
    /// Can this device have the person's own console games? A computer: on a phone Crumpet
    /// knows of no program to start them in.
    pub(crate) fn can_have_own_games(&self) -> bool {
        matches!(self.platform.read().unwrap().os, Os::Linux | Os::Windows | Os::MacOs)
            && !self.catalog().disabled.contains(&SourceKind::Retro)
    }

    /// Put the library of games together again, away from the interface. With `ask` the stores
    /// are asked for the names they have not given yet, while the Library is open.
    pub(crate) fn look_at_games(self: &Arc<Self>, ask: bool) {
        if self.games.looking.swap(true, Ordering::SeqCst) {
            self.games.again.fetch_max(1 + u8::from(ask), Ordering::SeqCst);
            return;
        }
        self.job(
            move |app| {
                let kept = app.games.kept.lock().unwrap().0.clone();
                let whom = app.for_whom();
                let (all, here) = app.gather_games(ask, &kept);
                let players = crate::game_folders::players(&here, &kept, &all.own.games);
                (all, here, players, kept.programs, whom)
            },
            |app, ui, (all, here, players, programs, whom)| {
                for game in &all.games {
                    app.know_its_copies(game);
                }
                *app.games.whom.lock().unwrap() = whom;
                *app.games.all.write().unwrap() = Arc::new(all);
                *app.games.here.write().unwrap() = Arc::new(here);
                *app.games.players.write().unwrap() = players;
                // (Another program was chosen while the folders were read.)
                if app.games.kept.lock().unwrap().0.programs != programs {
                    app.look_at_players(false);
                }
                app.games.looking.store(false, Ordering::SeqCst);
                app.refresh(ui);
                app.game_page_again(ui);
                app.show_game_folders(ui);
                let again = app.games.again.swap(0, Ordering::SeqCst);
                if again > 0 {
                    app.look_at_games(again == 2);
                }
            },
        );
    }

    fn for_whom(&self) -> String {
        format!("{:?}", self.catalog().parental) // (not shown)
    }

    /// The games to show. None in Family mode while the list is still the one from before it
    /// was switched on, or from before another age was chosen.
    pub(crate) fn games_now(&self) -> Arc<Everything> {
        if self.catalog().parental.family_mode && *self.games.whom.lock().unwrap() != self.for_whom() {
            return Default::default();
        }
        self.games.all.read().unwrap().clone()
    }

    fn gather_games(&self, ask: bool, kept: &Kept) -> (Everything, Here) {
        let catalog = self.catalog();
        let library = self.state().shared;
        let going = || ask && self.games.open.load(Ordering::SeqCst);
        // On another device than this one (a trial, a test) nothing of this one is read.
        if !self.real_device && !catalog.is_made_up() {
            let libraries = self.steam_libraries.clone().unwrap_or_default();
            let places = my_games::Places {
                steam: library.steam.as_ref(),
                gog: library.gog.as_ref(),
                epic: library.epic.as_ref(),
                itch: library.itch.as_ref(),
                library: &library.library,
                flatpak_roots: &self.dirs.flatpak_roots,
                steam_roots: &[],
                steam_libraries: &libraries,
                steam_played: &self.steam_played_file(),
                cache: &self.dirs.cache,
                own: &kept.folders,
                retroarch: None,
                elsewhere: None,
            };
            return (self.for_whoever_it_is(my_games::everything(&places, &catalog, &going)), Here::default());
        }
        let here = catalog.players(&self.dirs);
        let all = my_games::everything_here(&catalog, &self.dirs, &library, kept, &here, &going);
        (self.for_whoever_it_is(all), here)
    }

    /// In Family mode, as before there was one list of them all: nothing that is only owned
    /// at Steam, GOG or Epic. The account's list says neither which are for adults nor for
    /// what age each is.
    fn for_whoever_it_is(&self, mut all: Everything) -> Everything {
        // (The demo's shelf is there on a phone too, where nothing could play it.)
        if !self.can_have_own_games() {
            all.own = Default::default();
            all.games.retain(|game| !game.copies.iter().all(|copy| copy.id.source == SourceKind::Retro));
        }
        if self.catalog().parental.family_mode {
            let silent = |copy: &Copy| {
                !copy.installed && matches!(copy.id.source, SourceKind::Steam | SourceKind::Gog | SourceKind::Epic)
            };
            all.games.retain(|game| !game.copies.iter().all(silent));
        }
        all
    }

    /// One game at several stores is one thing, so that the page of each offers the others.
    fn know_its_copies(&self, game: &Game) {
        if game.copies.len() < 2 {
            return;
        }
        let stores = [SourceKind::Steam, SourceKind::Gog, SourceKind::Epic, SourceKind::Itch];
        let known: Vec<AppSummary> = game
            .copies
            .iter()
            .filter(|copy| stores.contains(&copy.id.source))
            .map(|copy| AppSummary::new(copy.id.clone(), copy.name.clone()))
            .collect();
        if known.len() > 1 {
            crumpet_fetch::merge::remember(known.iter());
        }
    }

    /// Look again where something the list goes by is not what it was: an install, an account,
    /// a switch, Family mode. Asked at every refresh, so it only compares.
    pub(crate) fn games_if_changed(&self, state: &State) {
        let catalog = self.catalog();
        let library = &state.shared;
        // (Not how long each was played: that changes every minute a game runs.)
        let entries: Vec<_> = library.library.iter().map(|app| (&app.id, &app.path, app.adult)).collect();
        let from = format!(
            "{entries:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {}",
            library.steam.as_ref().map(|steam| (&steam.steamid, &steam.owned)),
            library.gog.as_ref().map(|gog| &gog.owned),
            library.epic.as_ref().map(|epic| epic.owned.iter().map(|game| &game.namespace).collect::<Vec<_>>()),
            library.itch.as_ref().map(|itch| itch.owned.iter().map(|game| &game.key).collect::<Vec<_>>()),
            catalog.disabled,
            catalog.parental,
            self.elsewhere.read().unwrap().apps,
            // (Their names come after they are known to be owned.)
            self.gog_titles.lock().unwrap().len(),
        );
        let before = std::mem::replace(&mut *self.games.from.lock().unwrap(), from.clone());
        if before == from {
            return;
        }
        if let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) {
            me.look_at_games(self.games.open.load(Ordering::SeqCst));
        }
    }

    /// The Library was opened, or left.
    pub(crate) fn library_shown(self: &Arc<Self>, open: bool) {
        self.games.open.store(open, Ordering::SeqCst);
        if open {
            // (Games come and go without Crumpet Market: a file copied into a folder, a game
            // another launcher installed.)
            self.look_at_games(true);
        }
    }

    /// How a game is shown in a list: as any app where the catalog has its page, else by what
    /// its copy says.
    fn game_card(&self, state: &State, game: &Game) -> AppCard {
        let copy = game.first();
        let id = copy.id.to_string();
        let picture = game.picture().0.to_string();
        let played = crate::library::played_brief_of(game.played(), game.last());
        if has_its_page_here(copy) {
            if !picture.is_empty() {
                self.icon_urls.lock().unwrap().entry(id.clone()).or_insert(picture);
            }
            let from = where_from(copy);
            let said = match played.is_empty() {
                true => from.clone(),
                false => format!("{from}  ·  {played}").into(),
            };
            // (Where it is from is in its words: it is no place one gets apps from, with a
            // colour and a switch of its own.)
            return AppCard {
                initials: initials(game.name()).into(),
                tint: crate::cards::tint_for(&id),
                icon: crate::pictures::picture_for(&id),
                name: game.name().into(),
                summary: said,
                installed: true,
                recent: true,
                id: format!("{GAME_CARD}{id}").into(),
                ..Default::default()
            };
        }
        let mut app = AppSummary::new(copy.id.clone(), game.name().to_string());
        app.categories = vec!["games"];
        app.icon_url = Some(picture).filter(|picture| !picture.is_empty());
        app.adult = state.installed(&id).is_some_and(|entry| entry.adult);
        let mut card = self.card(&app);
        if copy.installed && !card.adult {
            card.installed = true;
            card.summary = played;
        }
        card
    }

    /// Draw the games in the Library of a desk and a phone, and give the rows for a TV's.
    pub(crate) fn show_games(&self, store: &Store, state: &State) -> (Vec<Section>, Vec<Section>) {
        let all = self.games_now();
        let places = places_of(&all.games);
        // (The place that was chosen may have none any more.)
        let place = {
            let mut place = self.games.place.lock().unwrap();
            if !places.contains(&place) {
                *place = Place::All;
            }
            *place
        };
        let names: Vec<SharedString> = places.iter().map(|place| place.name()).collect();
        // (Set only when they differ: the chip just pressed would lose the keyboard.)
        if store.get_your_games_places().iter().ne(names.iter().cloned()) {
            store.set_your_games_places(ModelRc::new(VecModel::from(names)));
        }
        store.set_your_games_place(places.iter().position(|one| *one == place).unwrap_or(0) as i32);
        let games = in_order(&all.games, place);
        let all_shown = self.games.all_shown.load(Ordering::SeqCst);
        store.set_your_games_all(all_shown);
        store.set_your_games_count(games.len() as i32);
        store.set_your_games_total(all.games.len() as i32);
        let most = if all_shown { games.len() } else { FIRST };
        let cards: Vec<AppCard> = games.iter().take(most).map(|game| self.game_card(state, game)).collect();
        if let Some(made) = crate::models::put(store.get_your_games(), cards) {
            store.set_your_games(made);
        }
        let own_games = self.can_have_own_games();
        store.set_own_games_here(own_games);
        let signs_in = store.get_steam_available() || store.get_gog_available() || store.get_epic_available();
        store.set_your_games_offer(if own_games {
            1
        } else if signs_in {
            2
        } else {
            0
        });
        let notes = games_notes(&all);
        // (Nothing on a desk or a phone shows a TV's rows, and an account can own thousands.)
        let rows = match store.get_shell() {
            Shell::Tv => self.tv_games(state, &all.games, own_games, &notes),
            _ => Default::default(),
        };
        if store.get_your_games_notes().iter().ne(notes.iter().cloned()) {
            store.set_your_games_notes(ModelRc::new(VecModel::from(notes)));
        }
        rows
    }

    /// On a TV a row for each place: what is owned at Steam and not here (GOG, Epic and
    /// itch.io have theirs already), the person's console games, and other launchers'. And what
    /// belongs below all of those.
    fn tv_games(
        &self,
        state: &State,
        all: &[Game],
        own_games: bool,
        notes: &[SharedString],
    ) -> (Vec<Section>, Vec<Section>) {
        let row = |title: &str, cards: Vec<AppCard>| Section {
            title: l(title),
            apps: ModelRc::new(VecModel::from(cards)),
            ..Default::default()
        };
        let cards = |place: Place, here: bool| -> Vec<AppCard> {
            let games = in_order(all, place);
            games.iter().filter(|game| game.installed() == here).map(|game| self.game_card(state, game)).collect()
        };
        let steam = cards(Place::Store(SourceKind::Steam), false);
        let mut own = cards(Place::Own, true);
        let no_own = own.is_empty();
        let others = cards(Place::Others, true);
        if own_games {
            own.push(AppCard {
                name: l(if no_own { "Choose a folder with games" } else { "Folders and programs" }),
                summary: l(if no_own { "Games for older consoles, from your own folders" } else { "" }),
                initials: "+".into(),
                tint: crate::cards::tint_for(FOLDERS_CARD),
                id: FOLDERS_CARD.into(),
                ..Default::default()
            });
        }
        let rows = [("Your console games", own), ("From other launchers", others), ("Yours on Steam", steam)];
        let mut rows: Vec<Section> =
            rows.into_iter().filter(|(_, cards)| !cards.is_empty()).map(|(title, cards)| row(title, cards)).collect();
        // What may be missing is said under the first of them.
        if let Some(first) = rows.first_mut() {
            let notes: Vec<String> = notes.iter().map(SharedString::to_string).collect();
            first.note = notes.join("  ·  ").into();
        }
        // (With the way to choose a folder and no more, that row is below what there is.)
        let below = if own_games && no_own { vec![rows.remove(0)] } else { Vec::new() };
        (rows, below)
    }

    /// Another place was chosen, by its number among the choices.
    pub fn show_games_of(&self, ui: &AppWindow, at: i32) {
        let places = places_of(&self.games_now().games);
        *self.games.place.lock().unwrap() =
            usize::try_from(at).ok().and_then(|at| places.get(at)).copied().unwrap_or_default();
        self.games.all_shown.store(false, Ordering::SeqCst);
        self.draw_games(ui);
    }

    pub fn show_all_games(&self, ui: &AppWindow, all: bool) {
        self.games.all_shown.store(all, Ordering::SeqCst);
        self.draw_games(ui);
    }

    fn draw_games(&self, ui: &AppWindow) {
        self.show_games(&ui.global::<Store>(), &self.state());
        if let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) {
            me.load_pictures(ui);
        }
    }

    /// The button of a library without games: to a folder with some, or to signing in.
    pub fn start_your_games(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_your_games_offer() == 1 {
            return self.add_game_folder(ui);
        }
        store.set_settings_section(4);
        store.set_page(3);
    }

    /// Is the TV's layout on screen, where things are chosen with a remote?
    pub(crate) fn on_a_tv(&self, ui: &AppWindow) -> bool {
        ui.global::<Store>().get_shell() == Shell::Tv
    }

    /// The id of the copy that a card of the Library is for.
    pub(crate) fn game_of_card(id: &str) -> Option<&str> {
        id.strip_prefix(GAME_CARD).filter(|id| AppId::parse(id).is_some())
    }
}

/// What is to be said of the list as a whole: launchers whose games could not be read, and
/// folders that are not there now.
fn games_notes(all: &Everything) -> Vec<SharedString> {
    let mut launchers: Vec<&str> = all.unread.iter().map(|(launcher, _)| launcher.name()).collect();
    launchers.dedup();
    let unread = launchers
        .into_iter()
        .map(|name| l(format!("Some games from {name} may be missing: its own list could not be read.")));
    let gone = all
        .own
        .missing
        .iter()
        .map(|folder| l(format!("{} is not there now. Is its drive plugged in?", folder.display())));
    unread.chain(gone).collect()
}

#[cfg(test)]
mod tests;
