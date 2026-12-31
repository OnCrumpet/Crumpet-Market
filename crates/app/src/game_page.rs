//! The page of a game the catalog has none for: one of the person's own console games, or a
//! copy another launcher on this computer has. What it is, how long it was played, and the
//! button that plays it; where something is in the way, what that is and the button that puts
//! it right.
//!
//! What starts a console game, and what is missing, Crumpet Fetch says (`retro::starts`,
//! `elsewhere::start`). It reads the disk for that, so it is asked away from the interface.

use crate::first::Then;
use crate::game_folders::{List, Pick};
use crate::games::{where_from, GAME_CARD};
use crate::text::{initials, l};
use crate::{App, AppCard, AppWindow, Fact, GameButton, GameEngine, GamePage, ListRow, Store};
use crumpet_fetch::elsewhere;
use crumpet_fetch::games::{Copy, Game};
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::retro::facts::Facts;
use crumpet_fetch::retro::starts::{Choice, Missing};
use crumpet_fetch::told::First;
use crumpet_fetch::Error;
use crumpet_fetch_install::{first, install};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Whom the facts about console games are from, as their licence asks.
const FACTS_FROM: &str = "libretro-database, CC BY-SA 4.0"; // (not shown)

// What a button of the page does, by its number in `GameButton`.
const PLAY: i32 = 0;
const MEND: i32 = 1;
const PLAY_WITH: i32 = 2;
const STORE_PAGE: i32 = 3;
const RETROARCH: i32 = 4;
const OTHER_FILE: i32 = 5;
const CANCEL: i32 = 6;

/// Presses of Play closer together than this are one.
const ONE_PRESS: Duration = Duration::from_secs(3);

/// The game whose page is open.
pub(crate) struct OnPage {
    id: String,
    copy: Copy,
    game: Game,
    /// What was found out for it; `None` until then.
    look: Option<Look>,
}

/// What would put right what is in the way.
#[derive(Debug, Clone)]
enum Mend {
    Install(First),
    /// Several files could start it.
    Choose(Vec<String>),
}

/// What starts a game.
enum Begin {
    Program(PathBuf, Vec<String>),
    Through(elsewhere::Start),
}

#[derive(Debug, Clone, Default)]
struct Look {
    /// What is in the way of playing it, "" where nothing is.
    trouble: String,
    mend: Option<Mend>,
    /// RetroArch is here and has a menu that fetches what it lacks.
    retroarch: Option<(PathBuf, Vec<String>)>,
    /// Worth knowing before it is started.
    note: String,
    /// What plays it.
    program: String,
    choices: Vec<Choice>,
    facts: Option<Facts>,
}

impl App {
    /// Open the page of the game a card of the Library is for. False where it is no such card.
    pub(crate) fn open_game(self: &Arc<Self>, ui: &AppWindow, card: &str) -> bool {
        if card == crate::games::FOLDERS_CARD {
            if self.games.kept.lock().unwrap().0.folders.is_empty() {
                self.add_game_folder(ui);
            } else {
                self.list_game_folders(ui);
            }
            return true;
        }
        let Some(id) = App::game_of_card(card).map(str::to_string) else { return false };
        let store = ui.global::<Store>();
        let Some((copy, game)) = self.games.copy(&id) else {
            // (Gone since the list was made.)
            self.close_details(ui);
            self.toast(ui, "This game is not here any more.", true);
            return true;
        };
        // Whatever page was being read is not to come up over this one.
        self.details_generation.fetch_add(1, Ordering::SeqCst);
        self.stop_video(ui);
        store.set_install_state(0);
        store.set_is_favourite(false);
        store.set_app(AppCard {
            id: card.into(),
            name: copy.name.as_str().into(),
            initials: initials(&copy.name).into(),
            tint: crate::cards::tint_for(&id),
            icon: crate::pictures::large_picture_for(&id),
            installed: true,
            ..Default::default()
        });
        *self.games.page.lock().unwrap() = Some(OnPage { id, copy, game, look: None });
        store.set_game_open(true);
        self.show_first(&store);
        store.set_details_open(true);
        self.look_at_page(ui);
        true
    }

    /// The list of games is new: the open page follows.
    pub(crate) fn game_page_again(self: &Arc<Self>, ui: &AppWindow) {
        if !ui.global::<Store>().get_game_open() {
            return;
        }
        let id = self.games.page.lock().unwrap().as_ref().map(|page| page.id.clone());
        let Some((copy, game)) = id.and_then(|id| self.games.copy(&id)) else { return };
        if let Some(page) = self.games.page.lock().unwrap().as_mut() {
            (page.copy, page.game) = (copy, game);
        }
        self.show_game(&ui.global::<Store>());
        self.look_at_page(ui);
    }

    /// Find out what plays it, what is in the way, and what is known of it.
    fn look_at_page(self: &Arc<Self>, ui: &AppWindow) {
        let Some(copy) = self.games.page.lock().unwrap().as_ref().map(|page| page.copy.clone()) else { return };
        let whole = self.on_a_tv(ui);
        let id = copy.id.to_string();
        self.job(
            move |app| app.how_it_starts(&copy, whole).1,
            move |app, ui, look| {
                match app.games.page.lock().unwrap().as_mut().filter(|page| page.id == id) {
                    Some(page) => page.look = Some(look),
                    None => return,
                }
                app.show_game(&ui.global::<Store>());
            },
        );
    }

    /// What starts this copy, or what is in the way. Reads the disk.
    fn how_it_starts(&self, copy: &Copy, whole_screen: bool) -> (Option<Begin>, Look) {
        match &copy.through {
            Some(through) => {
                let places = elsewhere::Places::here(&self.dirs);
                match elsewhere::start(&places, through) {
                    Ok(start) => (Some(Begin::Through(start)), Look::default()),
                    Err(error) => (None, self.in_the_way(error)),
                }
            }
            None => self.how_an_own_one_starts(copy, whole_screen),
        }
    }

    fn in_the_way(&self, error: Error) -> Look {
        let platform = self.platform.read().unwrap().clone();
        let first = first::missing_after_all(&error, &platform, &self.catalog().available_sources());
        let mend = first.map(|first| self.or_stand_in(first)).filter(|first| !first.any.is_empty()).map(Mend::Install);
        let trouble = match error {
            Error::Told(told) if !told.detail.is_empty() => {
                format!("{} {}", crate::i18n::tr(&told.summary), crate::i18n::tr(&told.detail))
            }
            other => crate::i18n::tr(&other.to_string()),
        };
        Look { trouble, mend, ..Default::default() }
    }

    fn how_an_own_one_starts(&self, copy: &Copy, whole_screen: bool) -> (Option<Begin>, Look) {
        let all = self.games.all.read().unwrap().clone();
        let found = all.own.games.iter().find(|found| found.path.display().to_string() == copy.id.key);
        let Some(found) = found else {
            let trouble = crate::i18n::tr("This game is not here any more.");
            return (None, Look { trouble, ..Default::default() });
        };
        let kept = self.games.kept.lock().unwrap().0.clone();
        // (Anew: a program may have been put in since.)
        let catalog = self.catalog();
        let here = match self.real_device || catalog.is_made_up() {
            true => Arc::new(catalog.players(&self.dirs)),
            false => self.games.here.read().unwrap().clone(),
        };
        *self.games.here.write().unwrap() = here.clone();
        let mut look =
            Look { choices: here.choices(&kept, found), facts: catalog.facts_of(found), ..Default::default() };
        let missing = match here.start(&kept, found, whole_screen) {
            Ok(start) => {
                look.program = start.name.to_string();
                look.note = crate::i18n::tr(&start.note);
                return (Some(Begin::Program(start.program, start.args)), look);
            }
            Err(missing) => missing,
        };
        // (In the demo nothing is ever really put on this device: what was installed there
        // plays the game from then on.)
        let installed = missing.get().filter(|get| self.state().installed(&get.app.to_string()).is_some());
        if let Some(get) = installed.filter(|_| catalog.is_made_up()) {
            look.program = get.name.to_string();
            return (Some(Begin::Program(PathBuf::from("true"), Vec::new())), look);
            // (not shown)
        }
        look.trouble = crate::i18n::tr(&missing.words());
        look.mend = first::for_own_game(&missing).map(|first| Mend::Install(self.or_stand_in(first)));
        match missing {
            Missing::Which(files) => look.mend = Some(Mend::Choose(files)),
            Missing::Core { in_retroarch: true, .. } => {
                look.retroarch = here.retroarch.as_ref().map(|retroarch| retroarch.open());
            }
            _ => {}
        }
        (None, look)
    }

    /// Draw the open page from what is known of its game now.
    pub(crate) fn show_game(&self, store: &Store) {
        let page = self.games.page.lock().unwrap();
        let Some(OnPage { copy, game, look, .. }) = page.as_ref() else { return };
        let loading = look.is_none();
        let look = look.clone().unwrap_or_default();
        let known = |name: &str, value: SharedString| (!value.is_empty()).then(|| Fact { name: l(name), value });
        let said = look.facts.as_ref();
        let players = match said.map_or(0, |facts| facts.players) {
            0 => SharedString::new(),
            1 => "1".into(),
            most => l(format!("Up to {most}")),
        };
        let year = said.map_or(0, |facts| facts.year);
        let folder = match (&copy.through, copy.id.source) {
            (Some(through), _) => through.folder.as_ref().map(|folder| folder.display().to_string()),
            (None, SourceKind::Retro) => Some(copy.id.key.clone()),
            _ => None,
        };
        let facts: Vec<Fact> = [
            known("Kind of game", said.map(|facts| l(facts.genre)).unwrap_or_default()),
            known("Made by", said.map(|facts| facts.maker.as_str().into()).unwrap_or_default()),
            known("Year", if year == 0 { SharedString::new() } else { year.to_string().into() }),
            known("Players", players),
            known("Starts with", look.program.as_str().into()),
            known("Where it is", folder.unwrap_or_default().into()),
        ]
        .into_iter()
        .flatten()
        .collect();
        store.set_game(GamePage {
            from: where_from(copy),
            trouble: look.trouble.as_str().into(),
            note: look.note.as_str().into(),
            kept_by: copy.kept_by().map(l).unwrap_or_default(),
            played: crate::library::played_said(game.played(), game.last(), true),
            credit: if said.is_some() { FACTS_FROM.into() } else { SharedString::new() },
            loading,
        });
        if store.get_game_facts().iter().ne(facts.iter().cloned()) {
            store.set_game_facts(ModelRc::new(VecModel::from(facts)));
        }
        let buttons = self.game_buttons(store, copy, &look);
        if store.get_game_buttons().iter().ne(buttons.iter().cloned()) {
            store.set_game_buttons(ModelRc::new(VecModel::from(buttons)));
        }
    }

    fn game_buttons(&self, store: &Store, copy: &Copy, look: &Look) -> Vec<GameButton> {
        let blocked = !look.trouble.is_empty();
        let going = store.get_helper_going();
        let button = |what: i32, text: SharedString| GameButton { what, text, enabled: true, ..Default::default() };
        let play = match copy.through.as_ref().filter(|through| through.only_page) {
            Some(through) => l(format!("Open in {}", through.launcher.name())),
            None => l("Play now"),
        };
        let mut buttons = vec![GameButton { primary: !blocked, enabled: !blocked, ..button(PLAY, play) }];
        match &look.mend {
            _ if going => buttons.push(button(CANCEL, l("Cancel"))),
            Some(Mend::Install(first)) => {
                buttons.push(GameButton { primary: true, ..button(MEND, l(format!("Install {}", first.name))) })
            }
            Some(Mend::Choose(_)) => {
                buttons.push(GameButton { primary: true, ..button(MEND, l("Choose what starts it")) })
            }
            None => {}
        }
        if look.retroarch.is_some() {
            buttons.push(button(RETROARCH, l("Open RetroArch")));
        }
        if look.choices.len() > 1 {
            buttons.push(button(PLAY_WITH, l("Play with another program")));
        }
        if !blocked && self.games.kept.lock().unwrap().0.files.contains_key(&copy.id.key) {
            buttons.push(button(OTHER_FILE, l("Start it with another file")));
        }
        if copy.through.is_some() && matches!(copy.id.source, SourceKind::Epic | SourceKind::Itch) {
            buttons.push(button(STORE_PAGE, l(format!("Its page on {}", copy.id.source.label()))));
        }
        // What puts it right comes first: Play can't be pressed until that is done.
        if blocked && buttons.len() > 1 {
            buttons.swap(0, 1);
        }
        buttons
    }

    /// One of the page's buttons was pressed.
    pub fn press_game(self: &Arc<Self>, ui: &AppWindow, what: i32) {
        let (copy, look) = match self.games.page.lock().unwrap().as_ref() {
            Some(page) => (page.copy.clone(), page.look.clone().unwrap_or_default()),
            None => return,
        };
        match what {
            PLAY if look.trouble.is_empty() => self.play_game(ui, copy),
            MEND => match look.mend {
                Some(Mend::Install(first)) => self.install_for_game(ui, first, copy),
                Some(Mend::Choose(files)) => self.choose_file(ui, &copy, files),
                None => {}
            },
            PLAY_WITH => self.choose_program(ui, &copy, look.choices),
            // (Chosen anew: what was chosen is forgotten, and asked for again.)
            OTHER_FILE => {
                self.change_kept(ui, |kept| drop(kept.files.remove(&copy.id.key)));
                self.look_at_page(ui);
            }
            STORE_PAGE => self.open(ui, &copy.id.to_string()),
            RETROARCH => {
                let Some((program, words)) = look.retroarch else { return };
                match (self.runner)(&program, &words) {
                    Ok(()) => self.toast_opening(ui, "RetroArch"),
                    Err(e) => self.toast(ui, &format!("Couldn't open it. {e}"), true),
                }
            }
            CANCEL => ui.global::<Store>().invoke_cancel_install(),
            _ => {}
        }
    }

    /// Install what the game needs, by the road of every other install, and play it then: if
    /// its page is still open. Nothing starts by surprise once the person is elsewhere.
    fn install_for_game(self: &Arc<Self>, ui: &AppWindow, first: First, copy: Copy) {
        let page = format!("{GAME_CARD}{}", copy.id);
        let name = first.name.clone();
        let here = page.clone();
        let then = move |app: &Arc<App>, ui: &AppWindow| {
            app.look_at_games(false);
            let store = ui.global::<Store>();
            if store.get_game_open() && store.get_app().id == here.as_str() {
                app.play_game(ui, copy);
            } else {
                app.toast(ui, &format!("{name} is installed. {} can be played now.", copy.name), false);
            }
        };
        self.ask_first(ui, first, page, Then::Do(Box::new(then)));
    }

    fn play_game(self: &Arc<Self>, ui: &AppWindow, copy: Copy) {
        if !self.may_start(&copy) {
            return;
        }
        #[cfg(target_os = "linux")]
        self.vouch_for_next(ui);
        let whole = self.on_a_tv(ui);
        let (id, name) = (copy.id.to_string(), copy.name.clone());
        self.job(
            move |app| {
                let (begin, look) = app.how_it_starts(&copy, whole);
                let started = match begin {
                    _ if app.games.starts_nothing => Ok(()),
                    None => Ok(()),
                    Some(Begin::Program(program, words)) => (app.runner)(&program, &words),
                    // (One of the demo's, handed to a test's stand-in.)
                    Some(Begin::Through(elsewhere::Start::Program { program, args, .. }))
                        if app.catalog().is_made_up() =>
                    {
                        (app.runner)(&program, &args)
                    }
                    Some(Begin::Through(start)) => install::launch_through(&start),
                };
                (look, started)
            },
            move |app, ui, (look, started)| {
                let trouble = look.trouble.clone();
                // (One that did not start can be tried again at once.)
                if started.is_err() || !trouble.is_empty() {
                    *app.games.started.lock().unwrap() = None;
                }
                if let Some(page) = app.games.page.lock().unwrap().as_mut().filter(|page| page.id == id) {
                    page.look = Some(look);
                }
                app.show_game(&ui.global::<Store>());
                match started {
                    // (What is in the way is on the page, with what puts it right.)
                    _ if !trouble.is_empty() => {}
                    Ok(()) => app.toast_opening(ui, &name),
                    Err(e) => app.toast(ui, &format!("Couldn't open it. {e}"), true),
                }
            },
        );
    }

    /// Pressed twice quickly, a game starts once: its window takes a moment to show, and until
    /// then nothing but a line of text says that the first press was heard.
    fn may_start(&self, copy: &Copy) -> bool {
        let id = copy.id.to_string();
        let mut started = self.games.started.lock().unwrap();
        let again = started.as_ref().is_some_and(|(last, at)| *last == id && at.elapsed() < ONE_PRESS);
        if !again {
            *started = Some((id, Instant::now()));
        }
        !again
    }

    fn choose_file(&self, ui: &AppWindow, copy: &Copy, files: Vec<String>) {
        let rows = files
            .into_iter()
            .map(|file| {
                let row = ListRow { name: file.as_str().into(), ..Default::default() };
                (row, Pick::File(copy.id.key.clone(), file))
            })
            .collect();
        self.show_list(
            ui,
            List {
                title: l("Which one starts the game?"),
                text: l("Several programs are in its folder. Your choice is remembered."),
                rows,
                back: None,
            },
        );
    }

    fn choose_program(&self, ui: &AppWindow, copy: &Copy, choices: Vec<Choice>) {
        self.show_list(
            ui,
            List {
                title: l("Play with another program"),
                text: l(format!("For {} only. Your choice is remembered.", copy.name)),
                rows: programs(&copy.id.key, choices),
                back: None,
            },
        );
    }

    /// What was chosen for the open game stands: it is tried with that at once.
    pub(crate) fn play_as_chosen(self: &Arc<Self>, ui: &AppWindow) {
        let copy = self.games.page.lock().unwrap().as_ref().map(|page| page.copy.clone());
        if let Some(copy) = copy.filter(|_| ui.global::<Store>().get_game_open()) {
            self.play_game(ui, copy);
        }
    }

    /// The page shows what was chosen, and starts nothing.
    pub(crate) fn page_as_chosen(self: &Arc<Self>, ui: &AppWindow) {
        if ui.global::<Store>().get_game_open() {
            self.look_at_page(ui);
        }
    }

    /// On the page of a game at Steam or GOG: the free programs that play it with its own files.
    pub(crate) fn show_engines(&self, store: &Store, id: &str) {
        let engines = AppId::parse(id).map(|id| crumpet_fetch::open_engines::of(&id)).unwrap_or_default();
        let rows: Vec<GameEngine> = engines
            .iter()
            .map(|engine| GameEngine {
                name: engine.name.as_str().into(),
                licence: engine.licence.as_str().into(),
                needs: l(engine.needs()),
                here: self.offered_engine(engine).is_some(),
            })
            .collect();
        store.set_engines(ModelRc::new(VecModel::from(rows)));
    }

    /// The engine as an app that can be installed from here.
    fn offered_engine(&self, engine: &crumpet_fetch::open_engines::Engine) -> Option<AppId> {
        engine.app.clone().filter(|app| self.catalog().available_sources().contains(&app.source))
    }

    /// One of them was pressed: its page here, where it can be installed, or its own.
    pub fn open_engine(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let store = ui.global::<Store>();
        let engines = AppId::parse(store.get_app().id.as_str())
            .map(|id| crumpet_fetch::open_engines::of(&id))
            .unwrap_or_default();
        let Some(engine) = usize::try_from(at).ok().and_then(|at| engines.get(at)) else { return };
        match self.offered_engine(engine) {
            Some(app) => self.open(ui, &app.to_string()),
            None => store.invoke_open_url(engine.page.as_str().into()),
        }
    }
}

/// The programs to choose between, for a game or (by its system's key) a whole console.
pub(crate) fn programs(of: &str, choices: Vec<Choice>) -> Vec<(ListRow, Pick)> {
    choices
        .into_iter()
        .map(|choice| {
            let row = ListRow { name: choice.name.into(), on: choice.now, ..Default::default() };
            (row, Pick::Program(of.to_string(), choice.id.to_string()))
        })
        .collect()
}
