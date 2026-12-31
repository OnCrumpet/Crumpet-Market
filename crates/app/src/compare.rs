//! The app's sources set side by side: what each one asks for it, whether it runs here,
//! how new its version is, who published it and checked it, how it is kept up to date
//! and what it takes. For whoever wants to choose where to get it, on every layout.
//!
//! What a source is like is known without asking anyone, and is there at once. What it
//! has of this app is asked when the comparison is opened, not before: every source of
//! every page asked for would use up what GitHub allows in an hour.

use crate::text::l;
use crate::{App, AppWindow, CompareCell, CompareRow, CompareSource, SourceTab, Store};
use crumpet_fetch::compat::Level;
use crumpet_fetch::model::{age_label, human_size, AppDetails, AppId, AppSummary, InstallOption, SourceKind};
use crumpet_fetch::plan::Action;
use crumpet_fetch::safety::{self, About, Fact, Mark};
use crumpet_fetch::{advice, refine};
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

// How a cell reads: nothing in particular, the better of them, or something to mind.
const PLAIN: i32 = 0;
const BETTER: i32 = 1;
const MIND: i32 = 2;

fn cell(mark: i32, text: &str) -> CompareCell {
    CompareCell { text: l(text), mark, ..Default::default() }
}

fn cell_with(mark: i32, text: &str, note: &str) -> CompareCell {
    CompareCell { note: l(note), ..cell(mark, text) }
}

/// Is what this source gives away often a program that somebody else sells: a script or
/// a listing that fetches a file its buyers have, or a trial? Such a source is not said
/// to have it "Free" beside a store that asks money for it.
fn may_need_a_purchase(kind: SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Aur
            | SourceKind::Own
            | SourceKind::Repo
            | SourceKind::FlatpakStore
            | SourceKind::Recipe
            | SourceKind::Homebrew
            | SourceKind::Winget
            | SourceKind::Snap
    )
}

/// Does this source ask money for the app, by the price it gave, if it gave one? A place
/// that sells things and has not said is taken to: what it asks may come later.
pub(crate) fn asks_money(kind: Option<SourceKind>, price: Option<&str>) -> bool {
    match price.and_then(cents) {
        Some(cents) => cents > 0,
        None => {
            kind.is_some_and(|kind| !matches!(kind, SourceKind::Torrent | SourceKind::Web))
                && price_said(kind, "", false).is_empty()
        }
    }
}

/// What a source asks for the app, in words: what it said itself (`said`), else "Free"
/// where it sells nothing. Empty for a torrent and a website, which have no price; for a
/// store that has not said; and for a source whose copy may need one bought elsewhere,
/// where another does ask money (`sold`).
pub(crate) fn price_said(kind: Option<SourceKind>, said: &str, sold: bool) -> String {
    let Some(kind) = kind.filter(|kind| !matches!(kind, SourceKind::Torrent | SourceKind::Web)) else {
        return String::new();
    };
    // (Nothing said of it: does this place sell anything at all?)
    let free = refine::cost(&AppSummary::new(AppId::new(kind, "any"), "")) == Some(0);
    if sold && free && may_need_a_purchase(kind) {
        return String::new();
    }
    match said.is_empty() && free {
        true => crate::i18n::tr("Free"),
        false => said.to_string(),
    }
}

/// Who checks what is published there, in a few words.
fn reviewed(summary: &AppSummary, option: Option<&InstallOption>, own: &[Fact], system: &str) -> CompareCell {
    let kind = summary.id.source;
    let facts = safety::of_app(summary, option, own.to_vec(), system);
    let said = advice::verdict(&facts, kind, &safety::reviewer(summary, system));
    let review = facts.iter().find(|fact| fact.about == About::Review).map(|fact| fact.mark);
    // (Its first words are about the review, where it has any to say of one.)
    let brief = said.first().filter(|brief| brief.text.contains("eviewed") || brief.text.starts_with("Made by"));
    match (review, brief) {
        (Some(Mark::Good), Some(brief)) => cell(BETTER, &brief.text),
        (Some(Mark::Risk), Some(brief)) => cell(MIND, &brief.text),
        (_, Some(brief)) => cell(PLAIN, &brief.text),
        _ => match kind {
            SourceKind::Snap | SourceKind::Winget | SourceKind::OpenStore => cell(PLAIN, "Automatic checks"),
            SourceKind::Epic | SourceKind::Launchers | SourceKind::Recipe => cell(PLAIN, "Its maker publishes it"),
            SourceKind::Repo | SourceKind::FlatpakStore => cell(PLAIN, "Up to whoever runs it"),
            _ => CompareCell::default(),
        },
    }
}

/// Whether it is kept apart from the person's files and other programs. Where each app
/// asks for what it may reach, it is the better one only once that is known (`own`) and
/// is nothing much: a Flatpak that reads all the person's files is held by very little.
fn sandbox(summary: &AppSummary, option: Option<&InstallOption>, own: &[Fact], system: &str) -> CompareCell {
    // (By an engine of its own, which is no sandbox of the system's: what it does is said
    // among the page's security details.)
    if option.is_some_and(|option| option.plan.action == Action::AndroidApp) {
        return cell(PLAIN, "Through Teacake");
    }
    let facts = safety::of_app(summary, option, own.to_vec(), system);
    let Some(fact) = facts.iter().find(|fact| fact.about == About::Access) else { return CompareCell::default() };
    // (A Flatpak file on its maker's page asks for as much, and nobody there says what.)
    let says_itself = matches!(
        summary.id.source,
        SourceKind::Flathub | SourceKind::FlatpakStore | SourceKind::Snap | SourceKind::OpenStore
    ) || option.is_some_and(|option| option.plan.action == Action::FlatpakBundle);
    match advice::sandboxed(fact) {
        Some(true) if fact.mark == Mark::Good && !(says_itself && own.is_empty()) => cell(BETTER, "Sandboxed"),
        Some(true) => {
            let wide = fact.permissions.iter().find(|permission| permission.mark == Mark::Risk);
            cell_with(PLAIN, "Sandboxed", wide.map(|permission| permission.text.as_str()).unwrap_or_default())
        }
        Some(false) if fact.mark == Mark::Risk => cell(MIND, "Not sandboxed"),
        Some(false) => cell(PLAIN, "Not sandboxed"),
        None => match summary.id.source {
            SourceKind::Snap | SourceKind::OpenStore => cell(PLAIN, "Usually sandboxed"),
            SourceKind::Web | SourceKind::XboxCloud => cell(BETTER, "Kept in the browser"),
            _ => CompareCell::default(),
        },
    }
}

/// Who brings its new versions: of the file it would install, where that is known.
fn updates(kind: SourceKind, option: Option<&InstallOption>) -> CompareCell {
    use SourceKind as S;
    match option.map(|option| (&option.plan.action, option.asset.adds_source.is_some())) {
        // (Only fetched: the next one is fetched and unpacked the same way.)
        Some((Action::Reveal, _)) => return cell(MIND, "You do it yourself"),
        Some((Action::SystemPackage, true)) => return cell(PLAIN, "With your system"),
        _ => {}
    }
    match kind {
        S::Pacman | S::Apt | S::Dnf | S::Zypper | S::Apk | S::OpenStore => cell(PLAIN, "With your system"),
        S::Steam | S::MacAppStore | S::MicrosoftStore | S::GooglePlay | S::Snap => cell(PLAIN, "By its store"),
        S::Launchers | S::Elsewhere => cell(PLAIN, "By its launcher"),
        S::Web | S::XboxCloud => cell(PLAIN, "Always current"),
        S::Gog => cell(MIND, "You do it yourself"),
        // (A game from Amazon gets none any more, which its page says.)
        // (And one from FreeToGame is had from its maker, whose own way that is.)
        S::Torrent | S::Retro | S::Amazon | S::FreeToGame => CompareCell::default(),
        _ => cell(PLAIN, "By Crumpet Market"),
    }
}

/// Whether a bought copy is tied to its store.
fn copy_protection(kind: SourceKind) -> CompareCell {
    match kind {
        SourceKind::Gog => cell(BETTER, "None"),
        SourceKind::Steam | SourceKind::Epic => cell(PLAIN, "Up to its maker"),
        _ => CompareCell::default(),
    }
}

/// Who put it there: its maker, a volunteer, the system's packagers; and whether its
/// source has made sure of it, where it does that.
fn publisher(summary: &AppSummary, system: &str) -> CompareCell {
    use SourceKind as S;
    let author = summary.author.trim();
    let said =
        |text: &str, note: SharedString, mark: i32| CompareCell { text: text.into(), note, mark, ..Default::default() };
    match summary.id.source {
        S::Pacman | S::Apt | S::Dnf | S::Zypper | S::Apk => {
            said(&safety::reviewer(summary, system), SharedString::new(), PLAIN)
        }
        _ if author.is_empty() => CompareCell::default(),
        S::Aur => said(author, l("By a volunteer"), PLAIN),
        _ if summary.verified => said(author, l("Confirmed"), BETTER),
        S::Flathub | S::Snap => said(author, l("Not confirmed"), PLAIN),
        _ => said(author, SharedString::new(), PLAIN),
    }
}

/// Does it run on this device, and as what?
fn runs_here(details: &AppDetails, nothing: bool, blocked: Option<&crumpet_fetch::anticheat::Blocked>) -> CompareCell {
    let summary = &details.summary;
    if nothing {
        return cell(MIND, "Not for this device");
    }
    let option = details.release.as_ref().and_then(|release| release.options.first());
    let action = option.map(|option| &option.plan.action);
    // (A shop says so of its game in words, whatever fetches it.)
    let warning = summary.warning.as_deref().unwrap_or_default();
    let for_windows = warning.starts_with("Made for Windows"); // (not shown)
    let for_android = warning.starts_with("Made for Android"); // (not shown)
    let through = match summary.id.source {
        SourceKind::Web | SourceKind::XboxCloud => "In a browser",
        _ if summary.through_proton || action == Some(&Action::WindowsApp) || for_windows => "Through Proton",
        _ if action == Some(&Action::AndroidApp) || for_android => "Through Teacake",
        _ => "",
    };
    let runs = advice::runs_line(warning, blocked).map(|(runs, _, _)| runs);
    let (mark, note) = match runs {
        Some(advice::Runs::Badly) => (MIND, "Something stops it here"),
        Some(advice::Runs::Partly) => (PLAIN, "It may need some care"),
        Some(advice::Runs::Well) if !through.is_empty() => (PLAIN, "Runs well here"),
        _ => (PLAIN, ""),
    };
    if !through.is_empty() {
        return cell_with(mark, through, note);
    }
    // Made for exactly this device, or it runs with something to know about it: another
    // processor's, run through the system's emulation.
    let caveat = option.filter(|option| option.verdict.level != Level::Native).map(|option| &option.verdict.note);
    match caveat {
        Some(Some(caveat)) => cell_with(mark, caveat, note),
        Some(None) => cell_with(mark, "Made for this system", note),
        None => cell_with(if mark == PLAIN { BETTER } else { mark }, "Made for this system", note),
    }
}

/// Which of these versions are the newest, and which are older than another of them:
/// marked so, where they differ. (A system's packaging of a version is that version.)
fn mark_versions(ids: &[Option<AppId>], cells: &mut [CompareCell]) {
    let apps: Vec<Option<AppSummary>> = ids
        .iter()
        .zip(cells.iter())
        .map(|(id, cell)| {
            let mut app = AppSummary::new(id.clone()?, "");
            app.version = Some(cell.text.to_string()).filter(|version| !version.is_empty());
            app.version.is_some().then_some(app)
        })
        .collect();
    // (Said by the same words that say how one source differs from another.)
    let newer = |than: &AppSummary, other: &AppSummary| {
        advice::differs(&[], than, &[], other).iter().any(|said| said.starts_with("newer"))
        // (not shown)
    };
    let marks: Vec<i32> = apps
        .iter()
        .map(|app| {
            let Some(app) = app else { return PLAIN };
            let others = || apps.iter().flatten().filter(|other| other.id != app.id);
            if others().any(|other| newer(app, other)) {
                MIND
            } else if others().any(|other| newer(other, app)) {
                BETTER
            } else {
                PLAIN
            }
        })
        .collect();
    for (cell, mark) in cells.iter_mut().zip(marks) {
        cell.mark = mark;
        if mark == MIND {
            cell.note = l("Older");
        }
    }
}

/// The lowest of these prices, where they differ and are in the same money. None is where
/// one of them has it for nothing, or the person has it already: a tick on what is sold
/// would send them past that.
fn mark_prices(cells: &mut [CompareCell]) {
    let said: Vec<&CompareCell> = cells.iter().filter(|cell| !cell.text.is_empty()).collect();
    let money = |cell: &CompareCell| money_of(&cell.text);
    let Some(first) = said.first().map(|cell| money(cell)) else { return };
    if said.iter().any(|cell| cents(&cell.text).is_none_or(|sum| sum == 0) || money(cell) != first) {
        return;
    }
    let sums: Vec<Option<u64>> = cells.iter().map(|cell| cents(&cell.text)).collect();
    let Some(least) = sums.iter().flatten().min().copied() else { return };
    if sums.iter().flatten().all(|sum| *sum == least) {
        return;
    }
    for (cell, sum) in cells.iter_mut().zip(sums) {
        if sum == Some(least) {
            cell.mark = BETTER;
        }
    }
}

/// Which money a price is in: all of it that is no number ("$", "CDN$", "PLN").
fn money_of(price: &str) -> String {
    price.chars().filter(|c| !c.is_ascii_digit() && !c.is_whitespace() && !matches!(c, '.' | ',')).collect()
}

/// A price as a sum, in whatever language "Free" is said.
fn cents(price: &str) -> Option<u64> {
    if !price.is_empty() && price == crate::i18n::tr("Free") {
        return Some(0);
    }
    safety::price_cents(price)
}

/// The rows worth showing: a row nobody has an answer for is left out, and one where all
/// say the same is told in a line of its own (the second of what is returned), so that
/// what is left is what they differ in. While some are still being asked, every row
/// stays where it is.
fn worth_showing(rows: Vec<CompareRow>, asking: bool) -> (Vec<CompareRow>, String) {
    if asking {
        return (rows, String::new());
    }
    let mut same = Vec::new();
    let mut shown = Vec::new();
    for row in rows {
        let cells: Vec<CompareCell> = row.cells.iter().collect();
        let Some(first) = cells.first() else { continue };
        if cells.iter().all(|cell| cell.text.is_empty()) {
            continue;
        }
        let alike = |cell: &CompareCell| {
            (&cell.text, &cell.note, &cell.was) == (&first.text, &first.note, &first.was) && !cell.text.is_empty()
        };
        // (What it costs is always beside each: it is what people look for first.)
        if cells.len() > 1 && !row.price && cells.iter().all(alike) {
            let note = if first.note.is_empty() { String::new() } else { format!(" ({})", first.note) };
            same.push(format!("{}: {}{note}", row.name, first.text));
        } else {
            shown.push(row);
        }
    }
    (shown, same.join("  ·  "))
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
        let ids: Vec<Option<AppId>> = tabs.iter().map(|tab| AppId::parse(&tab.id)).collect();
        // What is known of each: what its source answered, else what kind of place it is.
        let details: Vec<Option<&AppDetails>> = asked
            .iter()
            .map(|asked| match asked {
                Some(Asked::Answered(details, _)) => Some(details.as_ref()),
                _ => None,
            })
            .collect();
        let summaries: Vec<AppSummary> = ids
            .iter()
            .zip(&details)
            .zip(&tabs)
            .map(|((id, details), tab)| match details {
                Some(details) => details.summary.clone(),
                None => {
                    let mut app = AppSummary::new(
                        id.clone().unwrap_or_else(|| AppId::new(SourceKind::Web, tab.id.to_string())),
                        "",
                    );
                    // (The repository a package is in is in its tab's name.)
                    app.origin = crate::safety::repo_of(&tab.label).map(str::to_string);
                    app
                }
            })
            .collect();
        let own = |at: usize| match &asked[at] {
            Some(Asked::Answered(_, own)) => own.as_slice(),
            _ => &[],
        };
        let option = |at: usize| details[at].and_then(|d| d.release.as_ref()).and_then(|r| r.options.first());
        let weighed: Vec<Option<crate::Weighed>> =
            details.iter().map(|details| details.map(|details| self.weighed(&details.summary, &system))).collect();

        let mut rows: Vec<CompareRow> = Vec::new();
        let mut row = |name: &str, cells: Vec<CompareCell>| {
            rows.push(CompareRow {
                name: l(name),
                price: name == "Price", // (not shown)
                cells: ModelRc::new(VecModel::from(cells)),
            });
        };
        // A cell that only its source can fill: until it has answered, it says so.
        let each = |fill: &dyn Fn(usize, &AppDetails) -> CompareCell| -> Vec<CompareCell> {
            (0..tabs.len())
                .map(|at| match (&details[at], &asked[at]) {
                    (Some(details), _) => fill(at, details),
                    (None, Some(Asked::Silent)) => CompareCell::default(),
                    _ => CompareCell { asking: true, ..Default::default() },
                })
                .collect()
        };
        let source_says = |fill: &dyn Fn(usize) -> CompareCell| (0..tabs.len()).map(fill).collect::<Vec<_>>();

        let lows = store.get_price_rows();
        let mut prices = source_says(&|at| {
            let tab = &tabs[at];
            let low = lows.iter().find(|row| !row.link.is_empty() && row.id == tab.id);
            let note = low.map(|low| low.note).unwrap_or_default();
            // What its tab says; else what the store's own page of it does (a store whose
            // prices are not asked for the tabs); and of one that is theirs, that it is.
            let (text, was, off) = match details[at].filter(|_| tab.price.is_empty() && tab.state != 2) {
                Some(details) => {
                    let card = self.card_open(&details.summary);
                    let kind = Some(details.summary.id.source);
                    (crate::compare::price_said(kind, &card.price, true).into(), card.was, card.discount)
                }
                None if tab.state == 2 => (l("Yours"), SharedString::new(), SharedString::new()),
                None => (tab.price.clone(), tab.was.clone(), tab.off.clone()),
            };
            CompareCell { text, was, off, note, ..Default::default() }
        });
        mark_prices(&mut prices);
        row("Price", prices);
        row(
            "Runs here",
            each(&|at, details| {
                let device = self.platform.read().unwrap().clone();
                let blocked = self.kept_away(&details.summary.id, &details.summary.name, &device);
                let installed = matches!(tabs[at].state, 1);
                runs_here(details, !installed && self.has_nothing_here(details, ""), blocked.as_ref())
            }),
        );
        let mut versions = each(&|at, details| {
            let known = details.release.as_ref().map(|release| release.version.clone());
            let version = known.or_else(|| details.summary.version.clone()).unwrap_or_default();
            match summaries[at].id.source {
                // (A website's and a shop's stand-in for a version is no version.)
                SourceKind::Web
                | SourceKind::XboxCloud
                | SourceKind::Steam
                | SourceKind::Epic
                | SourceKind::FreeToGame => CompareCell::default(),
                // (Where the maker gave their files no version.)
                SourceKind::Itch if version == "latest" => CompareCell::default(), // (not shown)
                _ => CompareCell { text: version.into(), ..Default::default() },
            }
        });
        // (What a search said of one that has not answered, or could not.)
        for (at, cell) in versions.iter_mut().enumerate() {
            if details[at].is_none() && !tabs[at].version.is_empty() {
                *cell = CompareCell { text: tabs[at].version.clone(), ..Default::default() };
            }
        }
        mark_versions(&ids, &mut versions);
        row("Version", versions);
        row(
            "Last update",
            each(&|at, details| {
                // (A shop says when a game came out, not when it last changed.)
                if is_shop(summaries[at].id.source) {
                    return CompareCell::default();
                }
                let date = details.release.as_ref().map(|release| release.published.clone()).unwrap_or_default();
                cell(PLAIN, &age_label(&date, crate::state::now_unix()))
            }),
        );
        row("Checked", source_says(&|at| reviewed(&summaries[at], option(at), own(at), &system)));
        // (What F-Droid and those like it have is kept apart by Android, which a Linux is not:
        // what stands in for it here is known once there is a file.)
        let for_android = |at: usize| {
            matches!(summaries[at].id.source, SourceKind::FDroid | SourceKind::Repo)
                && self.made_elsewhere(&summaries[at].id).is_some()
        };
        row(
            "Sandbox",
            source_says(&|at| match option(at).is_none() && for_android(at) {
                true => CompareCell {
                    asking: !matches!(asked[at], Some(Asked::Answered(..) | Asked::Silent)),
                    ..Default::default()
                },
                false => sandbox(&summaries[at], option(at), own(at), &system),
            }),
        );
        row("Published by", each(&|at, _| publisher(&summaries[at], &system)));
        row("Updates", source_says(&|at| updates(summaries[at].id.source, option(at))));
        row("Copy protection", source_says(&|at| copy_protection(summaries[at].id.source)));
        row(
            "Also needs",
            each(&|_, details| match &details.summary.also_needs {
                Some(needs) => CompareCell {
                    text: needs.launcher.clone().unwrap_or_else(|| needs.account.clone()).into(),
                    mark: MIND,
                    ..Default::default()
                },
                None => CompareCell::default(),
            }),
        );
        row(
            "Cloud saves",
            each(&|_, details| match details.summary.cloud_saves {
                true => cell(BETTER, "Yes"),
                false => CompareCell::default(),
            }),
        );
        let size =
            |bytes: Option<u64>| CompareCell { text: human_size(bytes.unwrap_or(0)).into(), ..Default::default() };
        row("Download size", each(&|at, _| size(option(at).map(|option| option.asset.size))));
        row("Takes up", each(&|_, details| size(details.summary.installed_size.or(details.summary.space))));
        let of_weighed = |pick: &dyn Fn(&crate::Weighed) -> SharedString| {
            each(&|at, _| CompareCell {
                text: weighed[at].as_ref().map(pick).unwrap_or_default(),
                ..Default::default()
            })
        };
        row("Rating", of_weighed(&|weighed| weighed.rating.clone()));
        row("Used by", of_weighed(&|weighed| weighed.used.clone()));
        row("Licence", of_weighed(&|weighed| weighed.licence.clone()));

        let (rows, same) = worth_showing(rows, asking);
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

/// Does this place sell games, and give the day one came out, not when it last changed?
pub(crate) fn is_shop(kind: SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Gog
            | SourceKind::Steam
            | SourceKind::Epic
            | SourceKind::Amazon
            | SourceKind::Launchers
            | SourceKind::XboxCloud
            | SourceKind::FreeToGame
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, cells: &[&str]) -> CompareRow {
        let cells: Vec<CompareCell> =
            cells.iter().map(|text| CompareCell { text: (*text).into(), ..Default::default() }).collect();
        CompareRow { name: name.into(), price: name == "Price", cells: ModelRc::new(VecModel::from(cells)) }
    }

    /// What nobody answers is left out, and what is the same everywhere is one line;
    /// the price is always beside each.
    #[test]
    fn only_what_differs_is_a_row() {
        let rows = || {
            vec![
                row("Price", &["Free", "Free"]),
                row("Version", &["1.0", "2.0"]),
                row("Licence", &["GPL", "GPL"]),
                row("Rating", &["", ""]),
                row("Download", &["5 MB", ""]),
            ]
        };
        let names = |rows: &[CompareRow]| rows.iter().map(|row| row.name.to_string()).collect::<Vec<_>>();
        let (shown, same) = worth_showing(rows(), false);
        assert_eq!(names(&shown), ["Price", "Version", "Download"]);
        assert_eq!(same, "Licence: GPL");
        // While one is still being asked nothing moves.
        let (shown, same) = worth_showing(rows(), true);
        assert_eq!(shown.len(), 5);
        assert_eq!(same, "");
    }

    #[test]
    fn the_newest_version_and_the_lowest_price_are_marked() {
        let ids: Vec<Option<AppId>> =
            ["github:openfern/fern", "pacman:fern", "aur:fern", "flathub:org.fern.Fern"].map(AppId::parse).to_vec();
        let mut cells: Vec<CompareCell> = row("Version", &["2.1.0", "2.1.0-3", "1.9-1", ""]).cells.iter().collect();
        mark_versions(&ids, &mut cells);
        assert_eq!(cells.iter().map(|cell| cell.mark).collect::<Vec<_>>(), [BETTER, BETTER, MIND, PLAIN]);
        let mut cells: Vec<CompareCell> = row("Price", &["$59.99", "$17.99", ""]).cells.iter().collect();
        mark_prices(&mut cells);
        assert_eq!(cells.iter().map(|cell| cell.mark).collect::<Vec<_>>(), [PLAIN, BETTER, PLAIN]);
        // In two kinds of money, or beside one that has it for nothing or that they have it
        // at, none is said to be the lowest.
        for prices in [["$59.99", "17,99€", ""], ["$59.99", "$17.99", "Free"], ["$59.99", "$17.99", "Yours"]] {
            let mut cells: Vec<CompareCell> = row("Price", &prices).cells.iter().collect();
            mark_prices(&mut cells);
            assert!(cells.iter().all(|cell| cell.mark == PLAIN), "{prices:?}");
        }
        // The same everywhere: none is the lowest.
        let mut cells: Vec<CompareCell> = row("Price", &["$5", "$5"]).cells.iter().collect();
        mark_prices(&mut cells);
        assert!(cells.iter().all(|cell| cell.mark == PLAIN));
    }

    /// A sandbox is the better thing only where it is known to hold; and what is made for
    /// Windows is not said to be made for this system, whichever shop it is from.
    #[test]
    fn nothing_is_said_kinder_than_it_is() {
        let app = |id: &str| AppSummary::new(AppId::parse(id).unwrap(), "Fern");
        let flatpak = app("flathub:org.fern.Fern");
        let said = |own: &[Fact]| {
            let cell = sandbox(&flatpak, None, own, "Arch Linux");
            (cell.text.to_string(), cell.mark, !cell.note.is_empty())
        };
        let asks = |files: &[&str]| {
            let files: Vec<String> = files.iter().map(|one| one.to_string()).collect();
            safety::of_flatpak("org.fern.Fern", &files, &[], &[], &[], &[])
        };
        assert_eq!(said(&[]), ("Sandboxed".to_string(), PLAIN, false), "not known yet what it asks for");
        assert_eq!(said(&asks(&[])), ("Sandboxed".to_string(), BETTER, false));
        assert_eq!(said(&asks(&["host"])), ("Sandboxed".to_string(), PLAIN, true), "it holds very little");
        // A Flatpak file beside a project's other downloads: what it asks for is not known.
        let platform = crumpet_fetch::Platform::preset("linux-x64-arch").unwrap();
        let catalog = crumpet_fetch::Catalog::new(
            platform,
            Arc::new(crumpet_fetch::demo::DemoHttp),
            crumpet_fetch::demo::index(),
        );
        let mut project = catalog.details(&AppId::parse("github:relay-app/relay").unwrap()).unwrap();
        let mut file = project.release.take().unwrap().options.remove(0);
        file.plan.action = Action::FlatpakBundle;
        let cell = sandbox(&project.summary, Some(&file), &[], "Arch Linux");
        assert_eq!((cell.text.as_str(), cell.mark), ("Sandboxed", PLAIN));
        // An Android app on a Linux: Android is not there to keep it apart.
        file.plan.action = Action::AndroidApp;
        let cell = sandbox(&app("fdroid:org.fern"), Some(&file), &[], "Arch Linux");
        assert_eq!((cell.text.as_str(), cell.mark), ("Through Teacake", PLAIN));
        let snap = sandbox(&app("snap:fern"), None, &safety::of_snap("classic"), "Ubuntu");
        assert_eq!((snap.text.as_str(), snap.mark), ("Not sandboxed", MIND));
        for (id, warning) in [
            ("gog:1", crumpet_fetch::source::gog::ON_LINUX),
            ("epic:1", crumpet_fetch::source::epic::ON_LINUX),
            (
                "steam:1",
                "Made for Windows. On Linux, Steam runs it through Proton, which works for most games but not all.",
            ),
        ] {
            let Some(mut summary) = AppId::parse(id).map(|id| AppSummary::new(id, "Fern")) else { panic!("{id}") };
            summary.warning = Some(warning.to_string());
            let details = AppDetails {
                summary,
                release: None,
                unavailable_reason: None,
                versions: vec![],
                history: vec![],
                marks: vec![],
            };
            let cell = runs_here(&details, false, None);
            assert_eq!((cell.text.as_str(), cell.mark), ("Through Proton", PLAIN), "{id}");
        }
    }

    /// A torrent never has a price, and a script for something sold elsewhere is not a
    /// way to have it free.
    #[test]
    fn free_is_said_only_where_it_is_so() {
        assert_eq!(price_said(Some(SourceKind::Flathub), "", false), "Free");
        assert_eq!(price_said(Some(SourceKind::Aur), "", false), "Free");
        assert_eq!(price_said(Some(SourceKind::Aur), "", true), "");
        assert_eq!(price_said(Some(SourceKind::Aur), "Free", true), "");
        assert_eq!(price_said(Some(SourceKind::Torrent), "Free", false), "");
        assert_eq!(price_said(Some(SourceKind::Web), "", false), "");
        assert_eq!(price_said(Some(SourceKind::Steam), "", false), "");
        assert_eq!(price_said(Some(SourceKind::Steam), "$9.99", true), "$9.99");
        // A shop that has not said its price may well ask one.
        assert!(asks_money(Some(SourceKind::Steam), None));
        assert!(asks_money(Some(SourceKind::Steam), Some("$9.99")));
        assert!(!asks_money(Some(SourceKind::Steam), Some("Free")));
        assert!(!asks_money(Some(SourceKind::Aur), None));
        assert!(!asks_money(Some(SourceKind::Torrent), None) && !asks_money(Some(SourceKind::Web), None));
    }
}
