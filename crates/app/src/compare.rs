//! The app's sources set side by side: what each one asks for it, whether it runs here,
//! how new its version is, who published it and checked it, how it is kept up to date
//! and what it takes. For whoever wants to choose where to get it, on every layout.
//!
//! What a source is like is known without asking anyone, and is there at once. What it
//! has of this app is asked when the comparison is opened, not before: every source of
//! every page asked for would use up what GitHub allows in an hour.
//!
//! Which rows there are and what stands in them is the same in every Crumpet app, and in
//! Crumpet Fetch (`crumpet_fetch::compare`). Here the sources are asked, and it is shown.

use crate::text::l;
use crate::{App, AppWindow, CompareCell, CompareRow, CompareSource, SourceTab, Store};
use crumpet_fetch::compare::{self, Answer, Reads, Side};
use crumpet_fetch::model::{AppDetails, AppId, AppSummary, SourceKind};
use crumpet_fetch::safety::Fact;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// What is known of the app at one of its sources.
#[derive(Clone)]
pub(crate) enum Asked {
    /// It is being asked now.
    Waiting,
    /// What it has of the app, and what it says itself of how safe this one app is (what a
    /// Flatpak asks to reach, whether a snap is confined).
    Answered(Box<AppDetails>, Vec<Fact>),
    /// It could not be asked (offline, taken down, asked too often).
    Silent,
}

/// One cell, in the person's language.
fn shown(cell: compare::Cell) -> CompareCell {
    let mark = match cell.reads {
        Reads::Plain => 0,
        Reads::Better => 1,
        Reads::Mind => 2,
    };
    CompareCell {
        text: if cell.name { cell.text.as_str().into() } else { l(&cell.text) },
        note: l(&cell.note),
        was: cell.was.into(),
        off: cell.off.into(),
        mark,
        asking: cell.asking,
    }
}

/// What is the same at every source, in one line: each with what it is and what is said of it.
fn the_same(same: Vec<(&str, compare::Cell)>) -> String {
    let said = same.into_iter().map(|(name, cell)| {
        let cell = shown(cell);
        let note = if cell.note.is_empty() { String::new() } else { format!(" ({})", cell.note) }; // (not shown)
        format!("{}: {}{note}", l(name), cell.text) // (not shown)
    });
    said.collect::<Vec<_>>().join("  ·  ")
}

impl App {
    /// The comparison was opened: ask each of the app's other sources what it has.
    pub fn open_compare(self: &Arc<Self>, ui: &AppWindow) {
        self.comparing.store(true, Ordering::SeqCst);
        self.ask_silent_again();
        self.ask_to_compare(&ui.global::<Store>());
        self.show_compare(&ui.global::<Store>());
    }

    /// Nothing is left of what was asked for the last app's page.
    pub(crate) fn clear_compare(&self) {
        self.comparing.store(false, Ordering::SeqCst);
        self.compared.lock().unwrap().clear();
    }

    /// Those that did not answer are asked once more when they are next wanted.
    pub(crate) fn ask_silent_again(&self) {
        self.compared.lock().unwrap().retain(|_, asked| !matches!(asked, Asked::Silent));
    }

    /// Ask each source that has not been asked since the page was opened.
    pub(crate) fn ask_to_compare(&self, store: &Store) {
        if !self.comparing.load(Ordering::SeqCst) || store.get_source_list().row_count() < 2 {
            return;
        }
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let here = self.current.lock().unwrap().id.to_lowercase();
        let page = store.get_page_key();
        for tab in store.get_source_list().iter().filter(|tab| tab.torrents == 0) {
            let key = tab.id.to_lowercase();
            let Some(id) = AppId::parse(&tab.id).filter(|_| key != here) else { continue };
            {
                let mut compared = me.compared.lock().unwrap();
                if compared.contains_key(&key) {
                    continue;
                }
                compared.insert(key.clone(), Asked::Waiting);
            }
            let page = page.to_string();
            me.job(
                move |app| {
                    let catalog = app.catalog();
                    let details = catalog.details(&id).ok()?;
                    Some((details, catalog.safety(&id)))
                },
                move |app, ui, answer| {
                    let store = ui.global::<Store>();
                    if store.get_page_key() != page.as_str() {
                        return;
                    }
                    let nothing = answer.as_ref().is_some_and(|(details, _)| app.has_nothing_here(details, ""));
                    let mut changed = nothing && app.unusable.lock().unwrap().insert(key.clone());
                    // (Is what it has an Android app, to run here through Teacake?)
                    if let Some((details, _)) = &answer {
                        let was = app.made_elsewhere(&details.summary.id);
                        app.note_android_page(details);
                        changed |= was != app.made_elsewhere(&details.summary.id);
                    }
                    let answer = answer.map_or(Asked::Silent, |(details, own)| Asked::Answered(Box::new(details), own));
                    {
                        // (One that gave up late does not undo what was answered since.)
                        let mut compared = app.compared.lock().unwrap();
                        let answered = matches!(compared.get(&key), Some(Asked::Answered(..)));
                        if !(answered && matches!(answer, Asked::Silent)) {
                            compared.insert(key, answer);
                        }
                    }
                    match changed {
                        // (Which one is best here may be another now.)
                        true => app.show_source_tabs(&store),
                        false => app.show_compare(&store),
                    }
                },
            );
        }
    }

    /// Has this source nothing of the app that installs here? (Not one that a source set
    /// up with one button would give, Flathub without Flatpak: it still comes before a
    /// Windows build run through Proton.)
    pub(crate) fn has_nothing_here(&self, details: &AppDetails, installed: &str) -> bool {
        let fixable = details.unavailable_reason.as_deref().and_then(crumpet_fetch::compat::fix_for).is_some();
        details.release.as_ref().is_none_or(|release| release.options.is_empty())
            && !fixable
            && installed.is_empty()
            && self.state().installed(&details.summary.id.to_string()).is_none()
    }

    /// Set the sources side by side, by what is known of them so far.
    pub(crate) fn show_compare(&self, store: &Store) {
        let tabs: Vec<SourceTab> = store.get_source_list().iter().filter(|tab| tab.torrents == 0).collect();
        // (One store and torrents: what that store has is told all the same.)
        if tabs.is_empty() || store.get_source_list().row_count() < 2 {
            store.set_compare_sources(ModelRc::default());
            store.set_compare_rows(ModelRc::default());
            store.set_compare_same(SharedString::new());
            return;
        }
        let system = self.platform.read().unwrap().os_name.clone();
        let known: HashMap<String, Asked> = self.compared.lock().unwrap().clone();
        let own = self.safety_own.lock().unwrap().clone();
        let (here, current) = {
            let current = self.current.lock().unwrap();
            (current.id.to_lowercase(), current.details.clone())
        };
        // (The page's own source was asked for the page, and may not have answered.)
        let silent = current.is_none() && !store.get_details_loading() && !store.get_details_error().is_empty();
        let asked: Vec<Option<Asked>> = tabs
            .iter()
            .map(|tab| {
                let key = tab.id.to_lowercase();
                match &current {
                    Some(details) if here == key => Some(Asked::Answered(Box::new(details.clone()), own.clone())),
                    None if here == key && silent => Some(Asked::Silent),
                    _ => known.get(&key).cloned(),
                }
            })
            .collect();
        let asking = asked.iter().any(|asked| !matches!(asked, Some(Asked::Answered(..) | Asked::Silent)));
        let lows = store.get_price_rows();
        let device = self.platform.read().unwrap().clone();
        // What is known of each: what its source answered, else what kind of place it is.
        let sides: Vec<Side> = tabs
            .iter()
            .zip(&asked)
            .map(|(tab, asked)| {
                let id = AppId::parse(&tab.id).unwrap_or_else(|| AppId::new(SourceKind::Web, tab.id.to_string()));
                let mut listed = AppSummary::new(id, "");
                // (The repository a package is in is in its tab's name.)
                listed.origin = crate::safety::repo_of(&tab.label).map(str::to_string);
                let answer = match asked {
                    Some(Asked::Answered(details, own)) => Answer::Has(details, own),
                    Some(Asked::Silent) => Answer::Silent,
                    Some(Asked::Waiting) | None => Answer::Waiting,
                };
                let mut side = Side::new(listed, answer);
                side.version = tab.version.to_string();
                side.from_android = self.made_elsewhere(&side.listed.id) == Some(crate::safety::FOR_ANDROID);
                let low = lows.iter().find(|row| !row.link.is_empty() && row.id == tab.id);
                let note = low.map(|low| low.note.to_string()).unwrap_or_default();
                // What its tab says; and of one that is theirs, that it is.
                side.price = compare::Cell { note, ..Default::default() };
                match tab.state {
                    2 => side.price.text = "Yours".into(),
                    _ => {
                        side.price.text = tab.price.to_string();
                        (side.price.was, side.price.off) = (tab.was.to_string(), tab.off.to_string());
                    }
                }
                let Some(Asked::Answered(details, _)) = asked else { return side };
                let summary = &details.summary;
                // Else what the store's own page of it does (a store whose prices are not asked
                // for the tabs).
                if tab.price.is_empty() && tab.state != 2 {
                    let card = self.card_open(summary);
                    side.price.text = compare::price_said(Some(summary.id.source), &card.price, true);
                    (side.price.was, side.price.off) = (card.was.to_string(), card.discount.to_string());
                }
                side.nothing_here = tab.state != 1 && self.has_nothing_here(details, "");
                side.blocked = self.kept_away(&summary.id, &summary.name, &device);
                let weighed = self.weighed(summary, &system);
                side.rating = weighed.rating.to_string();
                side.used = weighed.used.to_string();
                side.licence = weighed.licence.to_string();
                side
            })
            .collect();
        let rows = compare::rows(&sides, "By Crumpet Market", &system, crate::state::now_unix());
        let (rows, same) = compare::worth_showing(rows, asking);
        let rows: Vec<CompareRow> = rows
            .into_iter()
            .map(|row| {
                let cells: Vec<CompareCell> = row.cells.into_iter().map(shown).collect();
                CompareRow { name: l(row.name), price: row.price, cells: ModelRc::new(VecModel::from(cells)) }
            })
            .collect();
        let same = the_same(same);
        let sources: Vec<CompareSource> = tabs
            .iter()
            .zip(&asked)
            .map(|(tab, asked)| CompareSource {
                id: tab.id.clone(),
                label: tab.label.clone(),
                hue: tab.hue,
                on: tab.on,
                state: tab.state,
                why: tab.why.clone(),
                why_mark: tab.why_mark,
                silent: matches!(asked, Some(Asked::Silent)),
            })
            .collect();
        // Written into the lists that are there: answers come in while somebody is reading,
        // and made anew, the columns lost the keyboard that was on one of them.
        if let Some(sources) = crate::models::put(store.get_compare_sources(), sources) {
            store.set_compare_sources(sources);
        }
        let alike = |was: &CompareRow, is: &CompareRow| {
            (&was.name, was.price) == (&is.name, is.price) && was.cells.iter().eq(is.cells.iter())
        };
        if let Some(rows) = crate::models::put_by(store.get_compare_rows(), rows, alike) {
            store.set_compare_rows(rows);
        }
        store.set_compare_same(same.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_the_same_is_said_with_what_it_is() {
        let cell =
            |text: &str, note: &str| compare::Cell { text: text.into(), note: note.into(), ..Default::default() };
        let same = vec![("Licence", cell("GPL-3.0", "")), ("Sandbox", cell("Not sandboxed", "Through Proton"))];
        assert_eq!(the_same(same), "Licence: GPL-3.0  ·  Sandbox: Not sandboxed (Through Proton)");
    }
}
