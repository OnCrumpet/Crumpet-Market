//! The folders with the person's own console games, and the program that plays each console's:
//! chosen on the page of that plugin on a desk and a phone, and from the Library's row on a TV.
//!
//! What is asked in a list (a folder where there is no dialog of the system's to choose one
//! with, a file, a program) is one sheet for every layout (`List`), over whatever page is
//! open. On a TV the folders themselves are such a list.

use crate::games::Games;
use crate::options::Picked;
use crate::settings::Change;
use crate::text::{counted, l};
use crate::{App, AppWindow, GameConsole, GameFolder, ListRow, Shell, Store};
use crumpet_fetch::retro::{self, kept::Kept};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What choosing a row of the sheet does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The file in a game's folder that starts it.
    File(String, String),
    /// What plays a game or, by its key, a console's games: a program's id.
    Program(String, String),
    /// Look into a folder; `None` is where to begin.
    Look(Option<PathBuf>),
    /// The folder looked into is the one.
    Use(PathBuf),
    /// The list of the folders, for a TV.
    Folders,
    Add,
    /// What can be done with one of them.
    Folder(PathBuf),
    Remove(PathBuf),
    /// The programs that play this console's games.
    Console(String),
}

/// The sheet that is open, or was last.
#[derive(Default)]
pub(crate) struct List {
    pub(crate) title: SharedString,
    pub(crate) text: SharedString,
    pub(crate) rows: Vec<(ListRow, Pick)>,
    /// What Back goes to, where it does not put the sheet away.
    pub(crate) back: Option<Pick>,
}

fn row(name: impl Into<SharedString>, note: impl Into<SharedString>) -> ListRow {
    ListRow { name: name.into(), note: note.into(), on: false }
}

/// The last part of a path, or all of one that has no name.
fn name_of(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// The person's own folder, where looking for games begins.
fn home_folder() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|home| !home.is_empty());
    var("HOME").or_else(|| var("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
    // (not shown)
}

/// What the demo's made-up computer has chosen before anybody chose: where its games are,
/// and a drive that is not plugged in.
pub(crate) fn made_up_choice() -> Kept {
    let mut kept = Kept::default();
    for folder in ["/home/ada/Games", "/run/media/ada/Drive"] {
        kept.add(Path::new(folder)); // (not shown)
    }
    kept
}

/// The folders of the demo's made-up computer, below `folder`: nothing of this one is shown.
fn made_up_folders(folder: &Path) -> Vec<PathBuf> {
    let there =
        ["/home/ada/Documents", "/home/ada/Games", "/home/ada/Games/gb", "/home/ada/Games/snes", "/home/ada/Music"]; // (not shown)
    there.iter().map(PathBuf::from).filter(|one| one.parent() == Some(folder)).collect()
}

impl Games {
    /// Is it one of the folders chosen?
    fn has_folder(&self, folder: &Path) -> bool {
        self.kept.lock().unwrap().0.folders.iter().any(|one| one == folder)
    }
}

impl App {
    /// Put the sheet up, or show the next one in its place.
    pub(crate) fn show_list(&self, ui: &AppWindow, list: List) {
        let store = ui.global::<Store>();
        let rows: Vec<ListRow> = list.rows.iter().map(|(row, _)| row.clone()).collect();
        store.set_list_title(list.title.clone());
        store.set_list_text(list.text.clone());
        store.set_list_goes_back(list.back.is_some());
        store.set_list_rows(ModelRc::new(VecModel::from(rows)));
        // (A sheet that takes the place of another starts at its first row.)
        store.set_list_turn(store.get_list_turn() + 1);
        store.set_list_open(true);
        *self.games.list.lock().unwrap() = list;
    }

    pub fn close_list(&self, ui: &AppWindow) {
        ui.global::<Store>().set_list_open(false);
    }

    /// Back: to the sheet before, or out of it.
    pub fn list_back(self: &Arc<Self>, ui: &AppWindow) {
        let back = self.games.list.lock().unwrap().back.clone();
        match back {
            Some(pick) => self.pick(ui, pick),
            None => self.close_list(ui),
        }
    }

    pub fn pick_from_list(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let rows = usize::try_from(at).ok();
        let pick = rows.and_then(|at| self.games.list.lock().unwrap().rows.get(at).map(|(_, pick)| pick.clone()));
        if let Some(pick) = pick {
            self.pick(ui, pick);
        }
    }

    fn pick(self: &Arc<Self>, ui: &AppWindow, pick: Pick) {
        let tv = self.on_a_tv(ui);
        match pick {
            Pick::File(game, file) => {
                self.close_list(ui);
                self.change_kept(ui, |kept| drop(kept.files.insert(game, file)));
                self.play_as_chosen(ui);
            }
            Pick::Program(of, program) => {
                self.close_list(ui);
                let console = retro::system(&of).is_some();
                self.change_kept(ui, |kept| kept.choose(&of, Some(&program)));
                self.page_as_chosen(ui);
                self.show_game_folders(ui);
                if console && tv {
                    self.list_game_folders(ui);
                }
            }
            Pick::Look(folder) => self.look_into(ui, folder),
            Pick::Use(folder) => {
                self.close_list(ui);
                self.request_setting(ui, Change::GameFolder(folder.display().to_string()));
            }
            Pick::Folders => self.list_game_folders(ui),
            Pick::Add => self.add_game_folder(ui),
            Pick::Folder(folder) => self.show_list(
                ui,
                List {
                    title: name_of(&folder).into(),
                    text: folder.display().to_string().into(),
                    rows: vec![(row(l("Remove from the list"), l("The files stay")), Pick::Remove(folder))],
                    back: Some(Pick::Folders),
                },
            ),
            Pick::Remove(folder) => {
                self.close_list(ui);
                self.remove_game_folder(ui, &folder.display().to_string());
            }
            Pick::Console(key) => self.choose_console_program(ui, &key),
        }
    }

    /// Change what the person chose for their own games, and write it down beside what other
    /// Crumpet apps changed in it.
    pub(crate) fn change_kept(self: &Arc<Self>, ui: &AppWindow, change: impl FnOnce(&mut Kept)) {
        let _ = ui;
        change(&mut self.games.kept.lock().unwrap().0);
        self.job(
            |app| {
                let mut both = app.games.kept.lock().unwrap();
                let (kept, was) = &mut *both;
                kept.save_beside(&app.games.file, was)
            },
            |app, ui, saved| match saved {
                // (Another app chose a folder meanwhile.)
                Ok(true) => app.look_at_games(false),
                Ok(false) => {}
                Err(e) => app.toast(ui, &format!("Your choice could not be saved: {e}"), true),
            },
        );
    }

    /// Choose a folder with games: in the system's own dialog, or here, a folder at a time,
    /// where there is a remote or a finger, or no such dialog.
    pub fn add_game_folder(self: &Arc<Self>, ui: &AppWindow) {
        if ui.global::<Store>().get_shell() != Shell::Desktop || self.games.starts_nothing {
            return self.look_into(ui, None);
        }
        let start = home_folder();
        let title = crate::i18n::tr("Choose a folder with games");
        self.job(
            move |app| (app.picker)(&start, &title),
            |app, ui, picked| match picked {
                Picked::Folder(folder) => app.request_setting(ui, Change::GameFolder(folder.display().to_string())),
                Picked::Cancelled => {}
                Picked::NoDialog => app.look_into(ui, None),
            },
        );
    }

    /// The folders to choose from, here and in no dialog of the system's.
    pub fn show_folders_to_choose(self: &Arc<Self>, ui: &AppWindow) {
        self.look_into(ui, None);
    }

    /// Show what folders are in this one, to go into or to choose.
    fn look_into(self: &Arc<Self>, ui: &AppWindow, folder: Option<PathBuf>) {
        let _ = ui;
        let made_up = self.catalog().is_made_up();
        self.job(
            move |_| {
                let begin = match made_up {
                    true => vec![PathBuf::from("/home/ada")], // (not shown)
                    false => retro::places(&home_folder()),
                };
                let inside = match &folder {
                    None => begin.clone(),
                    Some(folder) if made_up => made_up_folders(folder),
                    Some(folder) => retro::folders_in(folder),
                };
                (folder, inside, begin)
            },
            |app, ui, (folder, inside, begin)| {
                let look = |folder: PathBuf| Pick::Look(Some(folder));
                let list = match folder {
                    None => List {
                        title: l("Choose a folder with games"),
                        text: l("Its subfolders are looked through too."),
                        rows: inside
                            .into_iter()
                            .enumerate()
                            .map(|(at, place)| {
                                let name = if at == 0 { l("Home folder") } else { name_of(&place).into() };
                                (row(name, place.display().to_string()), look(place))
                            })
                            .collect(),
                        back: app
                            .on_a_tv(ui)
                            .then_some(Pick::Folders)
                            .filter(|_| !app.games.kept.lock().unwrap().0.folders.is_empty()),
                    },
                    Some(folder) => {
                        // (Up as far as where the looking began.)
                        let up = folder.parent().filter(|_| !begin.contains(&folder)).map(Path::to_path_buf);
                        let this = (row(l("Use this folder"), ""), Pick::Use(folder.clone()));
                        let others = inside.into_iter().map(|one| (row(name_of(&one), ""), look(one)));
                        List {
                            title: name_of(&folder).into(),
                            text: folder.display().to_string().into(),
                            rows: std::iter::once(this).chain(others).collect(),
                            back: Some(Pick::Look(up)),
                        }
                    }
                };
                app.show_list(ui, list);
            },
        );
    }

    /// The folder was chosen, and the PIN given where one guards these settings.
    pub(crate) fn take_game_folder(self: &Arc<Self>, ui: &AppWindow, folder: &str) {
        let folder = PathBuf::from(folder);
        if self.games.has_folder(&folder) {
            return self.toast(ui, "That folder is in the list already.", false);
        }
        let mut added = false;
        self.change_kept(ui, |kept| added = kept.add(&folder));
        if !added {
            return self.toast(ui, "That folder's name can't be written down. Rename it, or choose another.", true);
        }
        self.toast(ui, "Looking for games in that folder…", false);
        self.look_at_games(false);
        self.show_game_folders(ui);
        if self.on_a_tv(ui) {
            self.list_game_folders(ui);
        }
    }

    /// Look in it no longer. Nothing in it is touched.
    pub fn remove_game_folder(self: &Arc<Self>, ui: &AppWindow, folder: &str) {
        self.change_kept(ui, |kept| {
            kept.remove(Path::new(folder));
        });
        self.toast(ui, "The folder is no longer in the list. Its files are still there.", false);
        self.look_at_games(false);
        self.show_game_folders(ui);
        if self.on_a_tv(ui) && !self.games.kept.lock().unwrap().0.folders.is_empty() {
            self.list_game_folders(ui);
        }
    }

    pub fn choose_console_program(&self, ui: &AppWindow, key: &str) {
        let Some(system) = retro::system(key) else { return };
        let all = self.games.all.read().unwrap().clone();
        let Some(game) = all.own.games.iter().find(|game| game.system.key == key) else { return };
        let kept = self.games.kept.lock().unwrap().0.clone();
        let choices = self.games.here.read().unwrap().choices(&kept, game);
        self.show_list(
            ui,
            List {
                title: l(format!("What plays {} games", system.name)),
                text: l("A game with a program of its own keeps that."),
                rows: crate::game_page::programs(key, choices),
                back: self.on_a_tv(ui).then_some(Pick::Folders),
            },
        );
    }

    /// Each folder, with how many games are in it, or that it is not there now.
    fn game_folders(&self) -> Vec<GameFolder> {
        let all = self.games.all.read().unwrap().clone();
        let kept = self.games.kept.lock().unwrap().0.clone();
        kept.folders
            .into_iter()
            .map(|folder| {
                let gone = all.own.missing.contains(&folder);
                let games = all.own.games.iter().filter(|game| game.path.starts_with(&folder)).count();
                GameFolder {
                    path: folder.display().to_string().into(),
                    note: match gone {
                        true => l("Not there now. Is its drive plugged in?"),
                        false => l(counted(games as u64, "{n} game", "{n} games")),
                    },
                    gone,
                }
            })
            .collect()
    }

    /// The consoles whose games more than one program here plays, and which does.
    fn game_consoles(&self) -> Vec<GameConsole> {
        let all = self.games.all.read().unwrap().clone();
        let here = self.games.here.read().unwrap().clone();
        let kept = self.games.kept.lock().unwrap().0.clone();
        let mut consoles: Vec<GameConsole> = Vec::new();
        for game in &all.own.games {
            if consoles.iter().any(|console| console.key == game.system.key) {
                continue;
            }
            let choices = here.choices(&kept, game);
            if choices.len() > 1 {
                let now = choices.iter().find(|choice| choice.now).map_or("", |choice| choice.name);
                consoles.push(GameConsole {
                    key: game.system.key.into(),
                    name: game.system.name.into(),
                    program: now.into(),
                });
            }
        }
        consoles.sort_by_key(|console| console.name.to_lowercase());
        consoles
    }

    /// In one line, what in the folders is no game Crumpet knows of, and what was not read.
    fn game_folders_note(&self) -> SharedString {
        let all = self.games.all.read().unwrap().clone();
        let unknown = match all.own.unknown.len() {
            0 => None,
            files => Some(l(counted(
                files as u64,
                "{n} file is of no console Crumpet Market knows.",
                "{n} files are of no console Crumpet Market knows.",
            ))),
        };
        let more = all.own.too_many.then(|| l("There are more games in these folders than can be shown."));
        let said: Vec<String> = unknown.into_iter().chain(more).map(String::from).collect();
        said.join(" ").into()
    }

    /// On the plugin's page: the folders, what was made of them, and the programs.
    pub(crate) fn show_game_folders(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let (folders, consoles) = (self.game_folders(), self.game_consoles());
        if store.get_game_folders().iter().ne(folders.iter().cloned()) {
            store.set_game_folders(ModelRc::new(VecModel::from(folders)));
        }
        if store.get_game_consoles().iter().ne(consoles.iter().cloned()) {
            store.set_game_consoles(ModelRc::new(VecModel::from(consoles)));
        }
        store.set_game_folders_note(self.game_folders_note());
    }

    /// The same on a TV, as a list to choose from.
    pub fn list_game_folders(&self, ui: &AppWindow) {
        let folders = self.game_folders().into_iter().map(|folder| {
            let pick = Pick::Folder(PathBuf::from(folder.path.as_str()));
            (row(folder.path, folder.note), pick)
        });
        let consoles = self.game_consoles().into_iter().map(|console| {
            let pick = Pick::Console(console.key.to_string());
            (row(l(format!("What plays {} games", console.name)), console.program), pick)
        });
        let add = (row(l("Add a folder"), ""), Pick::Add);
        let said = self.game_folders_note();
        let text = match said.is_empty() {
            true => l("Crumpet Market looks for games of older consoles in these folders. It moves and changes nothing in them."),
            false => said,
        };
        self.show_list(
            ui,
            List {
                title: l("Folders with your own games"),
                text,
                rows: std::iter::once(add).chain(folders).chain(consoles).collect(),
                back: None,
            },
        );
    }
}
