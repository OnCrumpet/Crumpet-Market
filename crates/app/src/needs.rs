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
        *self.can_run.lock().unwrap() = None;
        // (A test's machine is anyone's: what it holds is told to `show_can_run` there.)
        if self.inline || id.source == SourceKind::XboxCloud {
            return;
        }
        let at_steam = if id.source == SourceKind::Steam {
            Some(id.clone())
        } else if self.state().settings.no_look_ups {
            None
        } else {
            let sources = self.sources_of(&id.to_string());
            sources.iter().filter_map(|(member, _)| AppId::parse(member)).find(|one| one.source == SourceKind::Steam)
        };
        let Some(at_steam) = at_steam else { return };
        let platform = self.platform.read().unwrap().clone();
        let installed = self.state().installed(&id.to_string()).is_some();
        let shown = id.to_string();
        self.job(
            move |app| {
                let needs = app.catalog().needs(&at_steam)?;
                let here = Computer::here(&platform, &games_folder(app, platform.os))?;
                // (Its room is taken already.)
                let needs = if installed { needs.once_installed() } else { needs };
                Some(needs.on(&here))
            },
            move |app, ui, answer| {
                if app.details_generation.load(Ordering::SeqCst) == generation {
                    app.show_can_run(&ui.global::<Store>(), &shown, answer);
                }
            },
        );
    }

    /// Say it on the page of `id`.
    pub fn show_can_run(&self, store: &Store, id: &str, answer: Option<Answer>) {
        *self.can_run.lock().unwrap() = answer.map(|answer| (id.to_string(), answer));
        self.show_glance(store);
    }

    /// Its line beside the button: the mark, its place among the others, the title, the
    /// line under it and the whole comparison.
    pub(crate) fn can_run_glance(&self, shown: &str) -> Option<(i32, i32, String, String, String)> {
        let kept = self.can_run.lock().unwrap();
        let (_, answer) = kept.as_ref().filter(|(id, _)| id.eq_ignore_ascii_case(shown))?;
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
        for line in lines {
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
}

/// Where a game would go: Steam's library with the most room, else the person's own
/// folder.
fn games_folder(app: &App, os: crumpet_fetch::platform::Os) -> PathBuf {
    let libraries = crumpet_fetch::source::steam::default_libraries(os);
    let most = libraries.into_iter().max_by_key(|folder| crate::room::free_space(folder));
    most.filter(|folder| folder.is_dir()).unwrap_or_else(|| app.dirs.cache.clone())
}
