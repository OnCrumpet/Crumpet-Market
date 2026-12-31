//! Whether this computer is strong enough for a game: what its page at Steam asks for,
//! beside what is in this computer (see Crumpet Fetch's `needs`). Said among the few
//! things beside the main button, with every part compared one press away.

use crate::i18n::tr;
use crate::{App, Store};
use crumpet_fetch::computer::Computer;
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::needs::{Answer, Overall, Verdict};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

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
        self.job(
            move |app| {
                let needs = app.catalog().needs(&at_steam)?;
                let here = Computer::here(&platform, &app.place_for(&id))?;
                // (Its room is taken already.)
                let needs = if installed { needs.once_installed() } else { needs };
                Some(needs.on(&here))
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
        // Compared with what is recommended where there is that much to say, else with the
        // least it asks for: one list, not two of nearly the same.
        let lines = match answer.overall {
            Overall::RunsWell | Overall::ShouldRun if !answer.recommended.is_empty() => &answer.recommended,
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

    /// The folder a game would go to, for the room and the kind of its disk: Steam's library
    /// with the most room for one of Steam's, the store's own for any other.
    pub(crate) fn place_for(&self, id: &AppId) -> PathBuf {
        let libraries = if id.source == SourceKind::Steam { self.libraries_of_steam() } else { Vec::new() };
        let most =
            libraries.into_iter().filter(|folder| folder.is_dir()).max_by_key(|folder| crate::room::disk_space(folder));
        let folder = most.unwrap_or_else(|| self.dirs.applications.clone());
        // (Not made before the first install: then the nearest folder that is there.)
        folder.ancestors().find(|folder| folder.is_dir()).map(PathBuf::from).unwrap_or(folder)
    }
}
