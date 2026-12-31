//! Whether this computer is strong enough for a game: what its page at Steam asks for,
//! beside what is in this computer (see Crumpet Fetch's `needs`). Said among the few
//! things beside the main button, with every part compared one press away.

use crate::i18n::tr;
use crate::{App, Store};
use crumpet_fetch::computer::Computer;
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::needs::{Answer, Needs, Overall, Verdict};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The disk a game is on or would go to: its room and its kind are compared too.
#[derive(Debug, PartialEq)]
enum Disk {
    /// The game is in this folder, and has its room.
    Taken(PathBuf),
    /// It would go to one of these: the one with the most room first.
    Free(Vec<PathBuf>),
    /// Its own launcher asks where to put it.
    Asked,
    /// It is here, and nobody says where.
    Unknown,
}

/// Which disk that is, for a game of `source`: `found` is the folder it is in, `installed`
/// whether it is here at all, `libraries` Steam's, and `own` the folder Crumpet Market puts games in.
/// `room` measures a folder's disk ([`crate::room::disk_space`]).
fn disk_of(
    source: SourceKind,
    found: Option<PathBuf>,
    installed: bool,
    libraries: Vec<PathBuf>,
    own: PathBuf,
    room: impl Fn(&Path) -> Option<(u64, u64)>,
) -> Disk {
    if let Some(folder) = found {
        return Disk::Taken(folder);
    }
    if installed {
        return Disk::Unknown;
    }
    if matches!(source, SourceKind::Launchers | SourceKind::MicrosoftStore) {
        return Disk::Asked;
    }
    let libraries = if source == SourceKind::Steam { libraries } else { Vec::new() };
    let mut measured: Vec<(Option<(u64, u64)>, PathBuf)> = Vec::new();
    for folder in libraries.into_iter().filter(|folder| folder.is_dir()) {
        // (Two libraries on one disk are one answer, and reading a computer takes a while.)
        let disk = room(&folder);
        if disk.is_none() || measured.iter().all(|(other, _)| *other != disk) {
            measured.push((disk, folder));
        }
    }
    measured.sort_by_key(|(disk, _)| std::cmp::Reverse(*disk));
    match measured.is_empty() {
        true => Disk::Free(vec![own]),
        false => Disk::Free(measured.into_iter().map(|(_, folder)| folder).collect()),
    }
}

/// Hold a game's needs against this computer, which `read` tells for a folder. Of several
/// disks the one that serves the game best counts: the person picks it in Steam. (The one
/// with the most room may be a hard disk, and the game need a solid-state drive.)
fn compare(needs: Needs, disk: &Disk, read: impl Fn(&Path) -> Option<Computer>, own: &Path) -> Option<Answer> {
    match disk {
        // (On a hard disk where a solid-state drive is asked for, the disk is not enough, and
        // the computer may be: a game can be moved.)
        Disk::Taken(folder) => {
            let mut here = read(folder)?;
            here.ssd = here.ssd.filter(|ssd| *ssd);
            Some(needs.once_installed().on(&here))
        }
        // (On this disk where that will do. Where it will not, there may be another.)
        Disk::Asked => {
            let mut here = read(own)?;
            here.free = here.free.filter(|free| needs.minimum.space.is_none_or(|space| *free >= space));
            here.ssd = here.ssd.filter(|ssd| *ssd);
            Some(needs.on(&here))
        }
        Disk::Unknown => Some(needs.once_installed().on(&Computer { free: None, ssd: None, ..read(own)? })),
        Disk::Free(folders) => {
            let answers = folders.iter().filter_map(|folder| Some(needs.on(&read(folder)?)));
            answers.min_by_key(|answer| match &answer.overall {
                Overall::RunsWell => (0, 0),
                Overall::ShouldRun => (1, 0),
                Overall::CannotTell(parts) => (2, parts.len()),
                Overall::NoRoom => (3, 0),
                Overall::TooWeak(parts) => (4, parts.len()),
            })
        }
    }
}

impl App {
    /// Ask what the open page's game needs, and compare. Nothing is said on a phone or a
    /// TV box, of a game played in the cloud, or where Steam does not know the game.
    pub(crate) fn load_needs(self: &Arc<Self>, id: AppId, generation: u64) {
        // (A test's machine is anyone's: what it holds is told to `show_can_run` there.)
        if self.inline {
            return;
        }
        let shown = id.to_string();
        let at_steam = if id.source == SourceKind::XboxCloud {
            None
        } else if id.source == SourceKind::Steam {
            Some(id.clone())
        } else {
            // (Not while Steam is switched off: it is none of the game's sources then.)
            let sources = self.sources_of(&shown);
            sources.iter().filter_map(|(member, _)| AppId::parse(member)).find(|one| one.source == SourceKind::Steam)
        };
        let Some(at_steam) = at_steam else {
            // (What was said while the page was on another of its sources.)
            if self.can_run.lock().unwrap().is_some() {
                let Some(ui) = self.ui.upgrade() else { return };
                self.show_can_run(&ui.global::<Store>(), &shown, None);
            }
            return;
        };
        let platform = self.platform.read().unwrap().clone();
        // (By Steam itself too, or any other way.)
        let installed = self.lead_is_here(&shown);
        let copies = self.copies_of(&id);
        self.job(
            move |app| {
                let needs = app.catalog().needs(&at_steam)?;
                let own = app.dirs.applications.clone();
                let found = app.folder_of_game(&copies);
                let disk = disk_of(
                    id.source,
                    found,
                    installed,
                    app.libraries_of_steam(),
                    own.clone(),
                    crate::room::disk_space,
                );
                compare(needs, &disk, |folder| Computer::here(&platform, folder), &own)
            },
            move |app, ui, answer| {
                // (By then the page may be on another of the game's sources, which asks for itself.)
                let here = ui.global::<Store>().get_app().id.eq_ignore_ascii_case(&shown);
                if here && app.details_generation.load(Ordering::SeqCst) == generation {
                    app.show_can_run(&ui.global::<Store>(), &shown, answer);
                }
            },
        );
    }

    /// A page opens on `id`: nothing is known of it yet. Where only the source of the game
    /// changed, what was said of this computer and of the game's files stays until the new
    /// answer: the lines went and came back.
    pub(crate) fn carry_game_facts(&self, id: &str, switching: bool) {
        let mut can_run = self.can_run.lock().unwrap();
        *can_run = can_run.take().filter(|_| switching).map(|(_, answer)| (id.to_string(), answer));
        let mut made = self.made.lock().unwrap();
        *made = made.take().filter(|_| switching).map(|(_, made)| (id.to_string(), made));
    }

    /// Say it on the page of `id`.
    pub fn show_can_run(&self, store: &Store, id: &str, answer: Option<Answer>) {
        *self.can_run.lock().unwrap() = answer.map(|answer| (id.to_string(), answer));
        self.show_glance(store);
    }

    /// Its line beside the button: the mark, its place among the others, the title, the
    /// line under it and the whole comparison.
    pub(crate) fn can_run_glance(&self, shown: &str, will_not: bool) -> Option<(i32, i32, String, String, String)> {
        let kept = self.can_run.lock().unwrap();
        let (_, answer) = kept.as_ref().filter(|(id, _)| id.eq_ignore_ascii_case(shown))?;
        // (Beside "Will not run here" it is no comfort that the computer would be strong enough,
        // nor of any use to make room.)
        if will_not && !matches!(answer.overall, Overall::TooWeak(_)) {
            return None;
        }
        let parts = |parts: &[crumpet_fetch::needs::Part]| {
            parts.iter().map(|part| tr(part.label())).collect::<Vec<_>>().join(", ")
        };
        // (What cannot be told is said last: it is no reason to leave a game be.)
        let (mark, place, note) = match &answer.overall {
            Overall::RunsWell => (0, 2, tr("Meets what its makers recommend")),
            Overall::ShouldRun => (0, 2, tr("Meets the least its makers ask for")),
            Overall::TooWeak(weak) => (2, 2, parts(weak)),
            Overall::NoRoom => (2, 2, tr("Make room first")),
            Overall::CannotTell(unknown) => (1, 30, parts(unknown)),
        };
        // Compared with the list that the title goes by: one, not two of nearly the same.
        // (Under "Strong enough to run it", what is recommended read as too little of it.)
        let lines = match answer.overall {
            Overall::RunsWell => &answer.recommended,
            _ => &answer.minimum,
        };
        let mut whole: Vec<String> = Vec::new();
        // (What its page leaves out is nothing to compare: the title names it.)
        for line in lines.iter().filter(|line| !line.asked.is_empty()) {
            let said = match (line.here.is_empty(), line.verdict) {
                (true, _) => tr("{}: asks for {}"),
                (false, Verdict::Enough) => tr("{}: asks for {}. Here: {}, enough"),
                (false, Verdict::NotEnough) => tr("{}: asks for {}. Here: {}, not enough"),
                (false, Verdict::CannotTell) => tr("{}: asks for {}. Here: {}"),
            };
            let words = [tr(line.part.label()), line.asked.clone(), tr(&line.here)];
            whole.push(words.iter().fold(said, |said, word| said.replacen("{}", word, 1)));
        }
        whole.push(tr("By what its page at Steam asks for. How fast it runs also depends on its settings."));
        Some((mark, place, tr(answer.overall.label()), note, whole.join("\n")))
    }

    /// Steam's folders here (a test's own, in a test).
    pub(crate) fn libraries_of_steam(&self) -> Vec<PathBuf> {
        let os = self.platform.read().unwrap().os;
        self.steam_libraries.clone().unwrap_or_else(|| crumpet_fetch::source::steam::default_libraries(os))
    }

    /// Is a copy of it here, put there by the store, by Steam or any other way?
    fn lead_is_here(&self, id: &str) -> bool {
        let mut copies: Vec<String> = self.sources_of(id).into_iter().map(|(member, _)| member).collect();
        copies.push(id.to_string());
        let state = self.state();
        let elsewhere = self.elsewhere.read().unwrap();
        copies.iter().any(|copy| state.installed(copy).is_some() || elsewhere.ids.contains(&copy.to_lowercase()))
    }

    /// Every copy of the game `id` there may be here, each with what starts it.
    pub(crate) fn copies_of(&self, id: &AppId) -> Vec<(Option<String>, AppId)> {
        let mut copies = vec![id.clone()];
        copies.extend(self.sources_of(&id.to_string()).iter().filter_map(|(member, _)| AppId::parse(member)));
        let state = self.state();
        let program = |id: &AppId| state.installed(&id.to_string()).and_then(|app| app.path.clone());
        copies.into_iter().map(|id| (program(&id), id)).collect()
    }

    /// The folder of the first of them that is installed, where it is known.
    pub(crate) fn folder_of_game(&self, copies: &[(Option<String>, AppId)]) -> Option<PathBuf> {
        let libraries = self.libraries_of_steam();
        copies.iter().find_map(|(program, id)| {
            let program = program.as_ref().map(Path::new);
            crumpet_fetch_install::install::game_folder(&self.dirs, &libraries, id, program)
        })
    }
}

#[cfg(test)]
mod tests;
