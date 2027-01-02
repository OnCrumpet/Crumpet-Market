//! The preview at the top of a TV's home page: the app the remote is on, with a row
//! of chips (where it is from, how it suits a TV, whether it is here) and a few
//! figures chosen by why it is on screen. Worked out at each move of the remote from
//! what the card and the store already hold, and then, once the remote rests on it, from its
//! source's own page (see `App::ask_for_preview`).

use crate::text::counted;
use crate::{l, App, AppCard, AppWindow, PreviewChip, PreviewFigure, Store};
use crumpet_fetch::catalog::Catalog;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;

/// What a chip is drawn in: its words' colour and a ground of it.
mod tone {
    pub const PLAIN: i32 = 0;
    pub const GOOD: i32 = 1;
    pub const TV: i32 = 2;
    pub const NOTE: i32 = 3;
}

/// The words of a figure under it ("played"), and its value above.
fn figure(value: impl Into<SharedString>, label: impl Into<SharedString>) -> PreviewFigure {
    PreviewFigure { value: value.into(), label: label.into(), warn: false }
}

/// Days from then to now, said short: "today", "1 day", "47 days".
fn days_since(then: u64, now: u64) -> Option<(SharedString, &'static str)> {
    if then == 0 || then > now {
        return None;
    }
    let days = (now - then) / 86_400;
    Some(match days {
        0 => (l("Today"), "last played"),
        n => (l(counted(n, "{n} day", "{n} days")), "since last played"),
    })
}

/// A figure that is a number and its words ("1.6k downloads"): the number large, the
/// words under it. Where a language puts words before the number ("スター 23k 件",
/// "별 23k개"), what is left without it is no phrase: `label` says it, or, with none,
/// the whole of it again.
pub(crate) fn split_figure(said: &str, label: &str) -> PreviewFigure {
    let Some(start) = said.find(|c: char| c.is_ascii_digit()) else {
        return figure(said.to_string(), label.to_string());
    };
    let digits = said[start..].find(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(said.len(), |end| start + end);
    // (Thousands and millions are written short: "23k", "1.2M".)
    let end = digits + usize::from(said[digits..].starts_with(['k', 'M']));
    let words = match (label.is_empty(), start) {
        (false, _) => label.to_string(),
        (true, 0) => said[end..].trim().to_string(),
        (true, _) => said.to_string(),
    };
    figure(said[start..end].to_string(), words)
}

/// How long, said short: "100 h", "1 h 20 min", "25 min".
pub(crate) fn hours(seconds: u64) -> Option<SharedString> {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    match (h, m) {
        (0, 0) => None,
        (0, m) => Some(l(counted(m, "{n} min", "{n} min"))),
        (h, _) if h >= 10 => {
            let rounded = (seconds + 1800) / 3600;
            Some(l(counted(rounded, "{n} h", "{n} h")))
        }
        (h, m) => Some(l(format!("{h} h {m} min"))),
    }
}

/// Rows whose order is a ranking, where a card's place in it says something.
fn ranked(row: &str) -> bool {
    ["Top this week", "Top sellers on Steam", "Best sellers on GOG", "Popular on Flathub", "Trending on Flathub"]
        .iter()
        .any(|title| row.starts_with(&*crate::i18n::tr(title)))
}

/// What a preview asked about an app: what kind of thing it is (see `tags::shown`), and
/// its source's page of it with the day it came out, where that may be asked.
#[derive(Clone, Default)]
struct Asked {
    tags: Vec<String>,
    page: Option<(AppSummary, String)>,
    /// Until when that is all: a place that could not be asked is asked again after a while.
    until: Option<std::time::Instant>,
}

/// How long before a place that gave no answer is asked again, by the remote resting there.
pub(crate) const AGAIN: std::time::Duration = std::time::Duration::from_secs(120);
/// As many answers are kept, then they are begun anew.
const KEPT: usize = 500;

thread_local! {
    /// By language, country and the app's id: asked once each.
    static ASKED: std::cell::RefCell<std::collections::HashMap<String, Asked>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// What the remote is on, for when the answer comes: the card, its row and its place.
    static UNDER: std::cell::RefCell<(AppCard, String, i32)> = std::cell::RefCell::default();
}

/// What there is to say of an app whose own figures leave a box empty, the most telling
/// first: who makes it, when it came out, whether it is played with a controller, its size,
/// for what age it is, its version, its licence, what else a game brings, and in how many
/// places it is to be had. Only what is known.
fn fillers(card: &AppCard, page: Option<&(AppSummary, String)>) -> Vec<PreviewFigure> {
    let mut more = Vec::new();
    let mut add = |value: SharedString, label: &str| {
        if !value.is_empty() {
            more.push(figure(value, l(label)));
        }
    };
    let app = page.map(|(app, _)| app);
    // (Its source's own name in the maker's place says nothing: its chip says that.)
    let author: SharedString = match (card.author.is_empty(), app) {
        (true, Some(app)) if app.author != app.id.source.label() => app.author.as_str().into(),
        // (Nor a website's address where that is its chip.)
        _ if card.author == card.source => Default::default(),
        _ => card.author.clone(),
    };
    // A website is listed with its address in the maker's place: "youtube.com" made nothing.
    let id = AppId::parse(&card.id).or(app.map(|app| app.id.clone()));
    match id.is_some_and(|id| id.source == SourceKind::Web && id.key == author.as_str()) {
        true if author == card.source => {}
        true => add(author, "website"),
        false => add(author, "made by"),
    }
    let day = page.map(|(_, day)| day.as_str()).unwrap_or_default();
    add(came_out(day), if crate::text::is_ahead(day) { "comes out" } else { "released" });
    // (Only a game's: of an app, "Works on TVs" beside its source says what there is to say.)
    let plays = app.filter(|app| game(Some(app.id.source))).map(|app| app.controls).unwrap_or_default();
    match (plays.gamepad, plays.partly) {
        (true, _) => add(l("Controller"), "fully supported"),
        (_, true) => add(l("Controller"), "partly supported"),
        _ => {}
    }
    let size = app.and_then(|app| app.installed_size.or(app.space)).map(crumpet_fetch::model::human_size);
    add(size.map_or(card.size.clone(), SharedString::from), "installed size");
    add(app.and_then(|app| app.min_age).map(|age| format!("{age}+")).unwrap_or_default().into(), "age rating");
    let version = app.and_then(|app| Some(crate::cards::version_known(&app.id, app.version.as_deref()?)));
    let version = version.unwrap_or_default();
    add(if version.is_empty() { card.version.clone() } else { version.into() }, "newest version");
    let licence = app.and_then(|app| app.license.as_deref()).map(crate::text::plain_licence);
    add(licence.map(l).unwrap_or_default(), "licence");
    if let Some(app) = app.filter(|app| app.cloud_saves) {
        let kept = crate::i18n::tr("kept by {}").replacen("{}", app.id.source.label(), 1);
        more.push(figure(l("Cloud saves"), kept));
    }
    if card.more_sources > 0 {
        more.push(figure(format!("{}", card.more_sources + 1), l("places to get it")));
    }
    more
}

/// May a source be asked about an app that is only passed by?
pub(crate) fn may_ask(catalog: &Catalog, source: SourceKind) -> bool {
    // (GitHub allows sixty questions an hour to a network where nobody is
    // signed in: those are kept for what the person asks for.)
    let spared = source == SourceKind::GitHub && !catalog.http().github_signed_in();
    // (Nor is a store asked that the person switched off.)
    !spared && !catalog.disabled.contains(&source)
}

/// Its source's page of an app that is only passed by, with the day it came out. `None` where
/// that may not be asked, or says nothing. Not on the interface's thread.
pub(crate) fn page_of(catalog: &Catalog, id: &AppId) -> Option<(AppSummary, String)> {
    if !may_ask(catalog, id.source) {
        return None;
    }
    match id.source {
        SourceKind::Steam => catalog.glance(id).ok(),
        // (A game's day is in its release, which its page is asked for anyway.)
        SourceKind::Gog => catalog.details(id).ok().map(|details| {
            let day = details.release.as_ref().map(|release| release.published.clone());
            (details.summary, day.unwrap_or_default())
        }),
        _ => catalog.source_summary(id).ok().map(|summary| (summary, String::new())),
    }
}

/// What is said of an app in place of its description: what its page says of where it comes
/// from, in part. (That nothing is installed is news of a website; of a package, who looks at
/// it is.)
fn told_of(source: SourceKind, app: Option<&AppSummary>, system: &str) -> Vec<crumpet_fetch::safety::Fact> {
    use crumpet_fetch::safety::{of_app, of_source, About};
    // (The person's own files come from no source there is something to say of.)
    if source == SourceKind::Retro {
        return Vec::new();
    }
    let mut facts = match app {
        Some(app) => of_app(app, None, Vec::new(), system),
        // Which repository it is in is not known, and with it who reviews and signs it:
        // said to be the system's packagers, that could be untrue.
        None if source == SourceKind::Pacman => return Vec::new(),
        None => of_source(source, system),
    };
    let first = if source == SourceKind::Web { About::Build } else { About::Review };
    // A recipe's may be a whole system, to be put on a USB stick: it is not updated, nor does
    // it reach anything here.
    let whole_system = source == SourceKind::Recipe && app.is_none_or(|app| app.categories.contains(&"systems")); // (not shown)
    let then = match source {
        _ if whole_system => [About::Build, About::Download],
        // (Who updates it is told by its file: Chrome's brings a repository of its maker's,
        // and is updated with the system. The file is not known here.)
        SourceKind::Recipe => [About::Build, About::Access],
        _ => [About::Access, About::Updates],
    };
    facts.retain(|fact| fact.about == first || then.contains(&fact.about));
    facts
}

/// The day a game came out: lately as people say it ("3 days ago"), else the day itself.
fn came_out(day: &str) -> SharedString {
    let day = day.get(..10).unwrap_or(day);
    match crumpet_fetch::model::days_since(day, crate::state::now_unix()) {
        Some(0..60) => crate::text::said_date(day).into(),
        _ => day.into(),
    }
}

/// Is it from a store of games?
pub(crate) fn game(source: Option<SourceKind>) -> bool {
    matches!(
        source,
        Some(
            SourceKind::Steam
                | SourceKind::Gog
                | SourceKind::Epic
                | SourceKind::Amazon
                | SourceKind::Launchers
                | SourceKind::XboxCloud
        )
    )
}

/// A card with what its source's page says and it does not: a favourite's or an installed
/// app's own holds little more than its name.
fn fuller(card: &AppCard, page: &AppCard) -> AppCard {
    let mut card = card.clone();
    if card.rating.is_empty() {
        card.rating = page.rating.clone();
        card.rating_mark = page.rating_mark.clone();
        card.rating_count = page.rating_count.clone();
    }
    if card.fig1.is_empty() {
        card.fig1 = page.fig1.clone();
        card.fig1_note = page.fig1_note.clone();
        card.fig2 = page.fig2.clone();
        card.fig2_note = page.fig2_note.clone();
    }
    if card.popularity.is_empty() {
        card.popularity = page.popularity.clone();
    }
    if card.downloads.is_empty() {
        card.downloads = page.downloads.clone();
    }
    // (A price with its own cut and usual price, or none of them.)
    if card.price.is_empty() {
        card.price = page.price.clone();
        card.discount = page.discount.clone();
        card.was = page.was.clone();
    }
    if card.fit == 0 {
        card.fit = page.fit;
    }
    card
}

impl App {
    /// What is said of the app the preview shows beyond its card: known at once where it
    /// was asked before, else asked once the remote rests on it, and shown when it comes
    /// if the remote is still there.
    fn ask_for_preview(&self, store: &Store, id: &str, card: &AppCard, row: &str, place: i32) {
        let turn = self.preview_turn.fetch_add(1, Ordering::SeqCst) + 1;
        store.set_preview_asking(false);
        let key = self.asked_as(id);
        let now = std::time::Instant::now();
        let known =
            ASKED.with(|all| all.borrow().get(&key).is_some_and(|asked| asked.until.is_none_or(|until| now < until)));
        let Some(parsed) = AppId::parse(id).filter(|parsed| parsed.source != SourceKind::Torrent && !known) else {
            return;
        };
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        UNDER.with(|under| *under.borrow_mut() = (card.clone(), row.to_string(), place));
        let id = id.to_string();
        store.set_preview_asking(true);
        me.job(
            move |app| {
                // (Moving along a row passes many: those are not asked about.)
                if !app.inline {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                }
                (app.preview_turn.load(Ordering::SeqCst) == turn).then(|| {
                    let catalog = app.catalog();
                    let page = page_of(&catalog, &parsed);
                    let until = page.is_none().then(|| std::time::Instant::now() + AGAIN);
                    Asked { tags: catalog.tags_of(&parsed), page, until }
                })
            },
            move |app, ui, asked| {
                let Some(asked) = asked else { return };
                ASKED.with(|all| {
                    let mut all = all.borrow_mut();
                    if all.len() >= KEPT {
                        all.clear();
                    }
                    all.insert(key.clone(), asked);
                });
                if ui.global::<Store>().get_preview_for() == id.as_str() {
                    let (card, row, place) = UNDER.with(|under| under.borrow().clone());
                    app.preview(ui, &card, &row, place);
                }
            },
        );
    }

    /// What one of the day's picks says on a wide banner beyond what stands under its name
    /// (its maker, what people think of it, its size and its price): how many use it, and
    /// what else is known.
    pub(crate) fn pick_figures(&self, card: &AppCard, page: Option<&(AppSummary, String)>) -> Vec<PreviewFigure> {
        const MOST: usize = 6;
        let source = AppId::parse(&card.id).map(|id| id.source);
        let mut figures = Vec::new();
        // (With no rating, the first of these is what stands under its name: see `headline`.)
        if !card.rating.is_empty() && !card.fig2.is_empty() && source != Some(SourceKind::Steam) {
            figures.push(figure(card.fig2.clone(), card.fig2_note.clone()));
        }
        if !card.downloads.is_empty() && !card.rating.is_empty() {
            figures.push(split_figure(&card.downloads, &l("downloads")));
        }
        if !card.popularity.is_empty() && card.popularity != card.headline {
            let stars = (source == Some(SourceKind::GitHub))
                .then(|| crate::i18n::tr("stars on {}").replacen("{}", SourceKind::GitHub.label(), 1));
            figures.push(split_figure(&card.popularity, &stars.unwrap_or_default()));
        }
        figures.extend(fillers(card, page));
        if source == Some(SourceKind::Web) && self.opens_sites_in_browser() {
            figures.push(figure("Crumpet Browser", l("opens in")));
        }
        let mut said = std::collections::HashSet::from([card.byline.clone(), card.size.clone()]);
        figures.retain(|figure| said.insert(figure.value.clone()));
        figures.truncate(MOST);
        figures
    }

    /// What a wide banner says of a pick that no description is known of (see `told_of`).
    pub(crate) fn pick_told(
        &self,
        source: SourceKind,
        app: Option<&AppSummary>,
    ) -> slint::ModelRc<crumpet_kit::ui::SafetyFact> {
        let system = self.platform.read().unwrap().os_name.clone();
        crate::safety::rows(&told_of(source, app, &system))
    }

    /// What an answer is kept under: it is in the person's language, and of their country.
    pub(crate) fn asked_as(&self, id: &str) -> String {
        format!("{} {} {id}", crate::i18n::language(), self.state().settings.country)
    }

    /// Are things for adults shown as they are, and not covered?
    pub(crate) fn adult_uncovered(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.settings.adult_uncovered && !state.settings.family_mode
    }

    /// The remote has come to `card` in the row titled `row`, at `place` in it.
    pub(crate) fn preview(&self, ui: &AppWindow, card: &AppCard, row: &str, place: i32) {
        let store = ui.global::<Store>();
        store.set_preview_for(card.id.clone());
        store.set_preview_row(row.into());
        let id = card.id.to_string();
        let asked = ASKED.with(|all| all.borrow().get(&self.asked_as(&id)).cloned()).unwrap_or_default();
        let tags: Vec<SharedString> = asked.tags.iter().take(4).map(SharedString::from).collect();
        store.set_preview_tags(ModelRc::new(VecModel::from(tags)));
        self.ask_for_preview(&store, &id, card, row, place);
        // (What is for adults, and covered, says no more than its card does.)
        let uncovered = self.adult_uncovered();
        let page = asked.page.as_ref().filter(|(app, _)| uncovered || !(card.adult || app.adult));
        let card = &page.map_or_else(|| card.clone(), |(app, _)| fuller(card, &self.card_open(app)));
        let parsed = AppId::parse(&id);
        let source = parsed.as_ref().map(|id| id.source);
        let game = game(source);
        let mine = self.state.lock().unwrap().installed(&id).cloned();

        // The chips: where from, how it suits a TV, whether it is here.
        // (Its colour from what it is: some cards, the system's own list's, carry none.)
        let hue = source.map_or(card.source_hue, crate::cards::source_hue);
        let mut chips = Vec::new();
        if !card.source.is_empty() {
            // "Steam +2", as its card says (torrents counted among the others, as one).
            let text = match card.more_sources > 0 {
                true => format!("{} +{}", card.source, card.more_sources).into(),
                false => card.source.clone(),
            };
            chips.push(PreviewChip { text, tone: tone::PLAIN, hue, ..Default::default() });
        }
        // What it costs, on a line with what kind of thing it is: not a figure among those
        // of how good or how popular it is.
        let mut prices = Vec::new();
        if !card.price.is_empty() && !card.installed {
            prices.push(PreviewChip {
                text: card.price.clone(),
                was: card.was.clone(),
                off: card.discount.clone(),
                tone: tone::PLAIN,
                hue: -1,
            });
        }
        // Where another of its sources costs less ("$17.99 on GOG"), as its card says.
        if !card.cheaper.is_empty() {
            prices.push(PreviewChip {
                text: card.cheaper.clone(),
                was: card.cheaper_was.clone(),
                off: card.cheaper_off.clone(),
                tone: tone::GOOD,
                hue: -1,
            });
        }
        store.set_preview_prices(ModelRc::new(VecModel::from(prices)));
        // A suggestion for Crumpet Market itself: what it brings, and nothing more.
        if card.id.starts_with(crate::cards::TIP_CARD) {
            store.set_preview_chips(ModelRc::default());
            store.set_preview_figures(ModelRc::default());
            store.set_preview_line(card.summary.clone());
            return;
        }
        // The system itself: which one, whether it is up to date, and the device's own
        // figures. (Its state was said three times over, and "Installed" beside it.)
        if card.id == crate::cards::SYSTEM_CARD {
            use slint::Model;
            let tone = match store.get_system_state() {
                2 if !store.get_system_restart() => tone::GOOD,
                3 | 5 => tone::NOTE,
                _ if store.get_system_restart() => tone::NOTE,
                _ => tone::PLAIN,
            };
            // (Its state first: a plate that has no room is left out whole.)
            let state = PreviewChip { text: store.get_system_headline(), tone, hue: -1, ..Default::default() };
            let chips: Vec<PreviewChip> = std::iter::once(state).chain(store.get_system_chips().iter()).collect();
            let figures: Vec<PreviewFigure> =
                crate::system_face::figures(&store).into_iter().map(|(value, label)| figure(value, label)).collect();
            store.set_preview_chips(ModelRc::new(VecModel::from(chips)));
            store.set_preview_figures(ModelRc::new(VecModel::from(figures)));
            store.set_preview_line(store.get_system_tagline());
            return;
        }
        // A tile that opens a whole list ("See all 10"): what it opens, and nothing more.
        if card.id.starts_with(crate::cards::CATEGORY_CARD) {
            store.set_preview_chips(ModelRc::new(VecModel::from(Vec::<PreviewChip>::new())));
            store.set_preview_figures(ModelRc::new(VecModel::from(Vec::<PreviewFigure>::new())));
            // (Of a category or a kind of game, what is in it.)
            store.set_preview_line(match card.summary.is_empty() {
                true => l("Everything in this list, one press away"),
                false => card.summary.clone(),
            });
            return;
        }
        let fit = match card.fit {
            1 => Some(("Made for TVs", tone::GOOD)),
            2 => Some(("Works on TVs", tone::TV)),
            3 => Some(("Desktop app", tone::NOTE)),
            4 => Some(("Phone app", tone::NOTE)),
            5 => Some(("Not checked on TVs", tone::PLAIN)),
            6 => Some(("Works on phones", tone::GOOD)),
            7 => Some(("Works on handhelds", tone::GOOD)),
            8 => Some(("Unsupported on Steam Deck", tone::NOTE)),
            9 => Some(("Phone app", tone::GOOD)),
            _ => None,
        };
        if let Some((words, tone)) = fit {
            chips.push(PreviewChip { text: l(words), tone, hue: -1, ..Default::default() });
        }
        // An update the store found, or one the system's own list has (the card
        // says "1.0 → 2.0").
        let update = match self.updates.lock().unwrap().get(&id) {
            Some(crumpet_fetch::catalog::UpdateStatus::Available { version, .. }) => Some(version.clone()),
            // (The system's own list says what changes in the card's line: "131 → 132".)
            _ if card.has_update => {
                let said =
                    [card.version.as_str(), card.summary.as_str()].into_iter().find_map(crate::outside::versions_of);
                Some(said.map_or(String::new(), |(_, to)| to))
            }
            _ => None,
        };
        if let Some(version) = &update {
            let words = match version.is_empty() {
                true => crate::i18n::tr("Update available"),
                false => crate::i18n::tr("Update to {}").replacen("{}", version, 1),
            };
            chips.push(PreviewChip { text: words.into(), tone: tone::NOTE, hue: -1, ..Default::default() });
        } else if card.installed {
            chips.push(PreviewChip { text: l("Installed"), tone: tone::GOOD, hue: -1, ..Default::default() });
        }
        // The line about it: what it is (a game's card says how long it was played,
        // which the figures say here).
        let line: SharedString = match (&mine, card.whole.is_empty()) {
            (Some(mine), false) if !mine.summary.is_empty() => crate::i18n::exact(&mine.summary).into(),
            _ if card.whole.is_empty() => card.summary.clone(),
            _ => SharedString::new(),
        };
        // (A store's lists have no description of a game, or a line on its systems and its
        // score in place of one: its page tells what it is.)
        let line = match (game && mine.is_none() && card.whole.is_empty(), page) {
            (true, Some((app, _))) if !app.summary.is_empty() => crate::i18n::exact(&app.summary).into(),
            _ => line,
        };

        // The figures, by why it is on screen; only those really known.
        let mut figures: Vec<PreviewFigure> = Vec::new();
        let (played, last) = self.played_and_last(&id);
        let now = crate::state::now_unix();
        if let Some(version) = update.as_ref().filter(|version| !version.is_empty()) {
            figures.push(PreviewFigure { warn: true, ..figure(version.as_str(), l("new version")) });
            let now = [card.version.as_str(), card.summary.as_str()]
                .into_iter()
                .find_map(crate::outside::versions_of)
                .map(|(from, _)| from)
                .filter(|from| !from.is_empty());
            if let Some(now) = now {
                figures.push(figure(now, l("installed")));
            }
            if !card.rating.is_empty() {
                figures.push(figure(card.rating_mark.clone(), card.rating_count.clone()));
            }
            if !card.downloads.is_empty() {
                figures.push(split_figure(&card.downloads, &l("downloads")));
            }
        } else if game && (mine.is_some() || played > 0 || last > 0) {
            if let Some(long) = hours(played) {
                figures.push(figure(long, l("played")));
            }
            if let Some((value, label)) = days_since(last, now) {
                figures.push(figure(value, l(label)));
            }
            if !card.rating.is_empty() {
                figures.push(figure(card.rating_mark.clone(), card.rating_count.clone()));
            }
        } else {
            let github = source == Some(SourceKind::GitHub);
            if !card.rating.is_empty() {
                figures.push(figure(card.rating_mark.clone(), card.rating_count.clone()));
            }
            if !card.fig1.is_empty() && !github {
                figures.push(figure(card.fig1.clone(), card.fig1_note.clone()));
            } else if !card.popularity.is_empty() && !github {
                // "12k installs a month": the number large, its words under it.
                figures.push(split_figure(&card.popularity, ""));
            }
            // (Flathub's installs a month beside its stars. Steam's second is how many said
            // so, which stands under the first.)
            if !card.rating.is_empty() && !card.fig2.is_empty() && !github && source != Some(SourceKind::Steam) {
                figures.push(figure(card.fig2.clone(), card.fig2_note.clone()));
            }
            if !card.downloads.is_empty() {
                figures.push(split_figure(&card.downloads, &l("downloads")));
            }
            if github && !card.popularity.is_empty() {
                let label = crate::i18n::tr("stars on {}").replacen("{}", SourceKind::GitHub.label(), 1);
                figures.push(split_figure(&card.popularity, &label));
            }
            if github && !card.version.is_empty() {
                figures.push(figure(card.version.clone(), l("newest version")));
            }
            if ranked(row) && place >= 0 {
                figures.push(figure(format!("#{}", place + 1), row.to_string()));
            }
        }
        // With nothing else known, what is here: the version installed, or the room
        // it takes. (Not where it is from: its chip says that beside it.)
        if figures.is_empty() {
            let version = mine.as_ref().map(|mine| mine.version_to_show().to_string()).filter(|v| !v.is_empty());
            if let Some(version) = version {
                figures.push(figure(version, l("installed")));
            } else if !card.installed_size.is_empty() {
                figures.push(figure(card.installed_size.clone(), l("installed size")));
            }
        }
        // Every box says something: what is left empty by those is filled with what else
        // is known.
        figures.extend(fillers(card, page));
        // (Of a website there is little to know: at least what it will open in.)
        if source == Some(SourceKind::Web) && self.opens_sites_in_browser() {
            figures.push(figure("Crumpet Browser", l("opens in")));
        }
        // (Two figures can say the same: a rating's count beside a page's own.)
        let mut said = std::collections::HashSet::new();
        figures.retain(|figure| said.insert(figure.value.clone()));
        figures.truncate(4);
        store.set_preview_chips(ModelRc::new(VecModel::from(chips)));
        store.set_preview_figures(ModelRc::new(VecModel::from(figures)));
        store.set_preview_line(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(figures: &[PreviewFigure]) -> Vec<(&str, &str)> {
        figures.iter().map(|figure| (figure.value.as_str(), figure.label.as_str())).collect()
    }

    /// What a store's page says of a game fills its boxes: how it is played, for what age it
    /// is, and that its saves are kept, not only who made it.
    #[test]
    fn a_games_page_fills_its_boxes() {
        let mut app = AppSummary::new(AppId::new(SourceKind::Steam, "440"), "Hat Game");
        app.author = "Hatters".into();
        app.space = Some(8 << 30);
        app.min_age = Some(12);
        app.cloud_saves = true;
        app.controls.partly = true;
        app.price = Some("$9.99".into());
        let page = (app, "2015-10-27".to_string());
        let known = [
            ("Hatters", "made by"),
            ("2015-10-27", "released"),
            ("Controller", "partly supported"),
            ("8.0 GB", "installed size"),
            ("12+", "age rating"),
            ("Cloud saves", "kept by Steam"),
        ];
        assert_eq!(said(&fillers(&AppCard::default(), Some(&page))), known, "and not what it costs");
        // An app is not a game: that a gamepad works with it is said beside its source.
        let mut app = AppSummary::new(AppId::new(SourceKind::Flathub, "org.example.Player"), "Player");
        app.controls.gamepad = true;
        app.license = Some("LicenseRef-proprietary=https://example.org/terms".into());
        assert_eq!(said(&fillers(&AppCard::default(), Some(&(app, String::new())))), [("Proprietary", "licence")]);
        assert!(fillers(&AppCard::default(), None).is_empty());
    }

    /// A website's address stands where an app's maker does, and is not called its maker.
    #[test]
    fn a_websites_address_is_not_its_maker() {
        let mut card = AppCard {
            id: "web:youtube.com".into(),
            author: "youtube.com".into(),
            source: "Web apps".into(),
            ..Default::default()
        };
        assert_eq!(said(&fillers(&card, None)), [("youtube.com", "website")]);
        // Known only from its page, it is no other.
        let page = (crumpet_fetch::source::web::summary_of("youtube.com"), String::new());
        card.author = Default::default();
        assert_eq!(said(&fillers(&card, Some(&page))), [("youtube.com", "website")]);
        // Its chip says it already.
        card.source = "youtube.com".into();
        assert!(fillers(&card, Some(&page)).is_empty());
    }

    /// A favourite's card has a name and little more: the rest is its page's. What the card
    /// does say stays, and a price comes with its own cut.
    #[test]
    fn a_thin_card_is_filled_from_its_page_and_a_full_one_is_left() {
        let page = AppCard {
            rating: "4.6".into(),
            rating_mark: "92%".into(),
            rating_count: "3k reviews".into(),
            fig1: "92%".into(),
            price: "$5.00".into(),
            was: "$10.00".into(),
            discount: "−50%".into(),
            ..Default::default()
        };
        let thin = AppCard { name: "Hat Game".into(), ..Default::default() };
        let filled = fuller(&thin, &page);
        assert_eq!((filled.name.as_str(), filled.rating_mark.as_str()), ("Hat Game", "92%"));
        assert_eq!((filled.price.as_str(), filled.was.as_str()), ("$5.00", "$10.00"));
        let full = AppCard { rating: "4.0".into(), rating_mark: "80%".into(), price: "Owned".into(), ..thin };
        let left = fuller(&full, &page);
        assert_eq!((left.rating_mark.as_str(), left.rating_count.as_str()), ("80%", ""));
        assert_eq!((left.price.as_str(), left.was.as_str(), left.discount.as_str()), ("Owned", "", ""));
    }

    /// What stands in place of a description holds for that very app, not only for its source.
    #[test]
    fn what_is_said_in_place_of_a_description_is_true_of_that_app() {
        let app = |source, key: &str| AppSummary::new(AppId::new(source, key), "Quiet Forge");
        let texts = |app: &AppSummary| {
            told_of(app.id.source, Some(app), "CachyOS").into_iter().map(|fact| fact.text).collect::<Vec<_>>()
        };
        // An app from its maker's website can reach the person's files; a system's image, for a
        // USB stick, reaches nothing here.
        let recipe = app(SourceKind::Recipe, "forge");
        assert!(texts(&recipe).iter().any(|said| said.starts_with("Not sandboxed")), "{:?}", texts(&recipe));
        // (Not who updates it, which differs from file to file.)
        assert!(!texts(&recipe).iter().any(|said| said.contains("updates")), "{:?}", texts(&recipe));
        assert_eq!(texts(&recipe).len(), 3);
        let image = AppSummary { categories: vec!["systems"], ..recipe };
        assert!(!texts(&image).iter().any(|said| said.starts_with("Not sandboxed")), "{:?}", texts(&image));
        // A package's repository says who reviews it.
        let package = |repo: &str| AppSummary { origin: Some(repo.into()), ..app(SourceKind::Pacman, "forge") };
        assert_eq!(texts(&package("extra"))[0], "Arch Linux's packagers review every package.");
        assert!(texts(&package("chaotic-aur"))[0].starts_with("Nobody at CachyOS reviews"));
        assert!(told_of(SourceKind::Pacman, None, "CachyOS").is_empty());
        assert!(texts(&app(SourceKind::Retro, "forge")).is_empty());
        // The banner measures three.
        for app in [package("extra"), image, app(SourceKind::Web, "forge.example")] {
            assert_eq!(texts(&app).len(), 3, "{:?}", texts(&app));
        }
    }

    /// Steam has the day a game is planned for: nobody can have it yet.
    #[test]
    fn a_game_still_to_come_is_not_released() {
        let day = |ahead: i64| {
            let day = crumpet_fetch::model::date_from_unix(crate::state::now_unix() as i64 + ahead * 86_400);
            let page = (AppSummary::new(AppId::new(SourceKind::Steam, "440"), "Hat Game"), day);
            said(&fillers(&AppCard::default(), Some(&page))).last().map(|(_, label)| label.to_string())
        };
        assert_eq!(day(90).as_deref(), Some("comes out"));
        assert_eq!(day(0).as_deref(), Some("released"));
        assert_eq!(day(-400).as_deref(), Some("released"));
    }

    #[test]
    fn what_stands_in_for_a_version_is_not_among_the_facts() {
        let newest = |id: &str, version: &str| {
            let mut app = AppSummary::new(AppId::parse(id).unwrap(), "Tidewater");
            app.version = Some(version.into());
            let facts = fillers(&AppCard::default(), Some(&(app, String::new())));
            said(&facts).into_iter().find(|(_, label)| *label == "newest version").map(|(value, _)| value.to_string())
        };
        assert_eq!(newest("play:org.example.tide", "latest"), None);
        assert_eq!(newest("github:example/tide", "v1.2").as_deref(), Some("v1.2"));
    }

    #[test]
    fn a_day_is_said_as_people_say_it_while_it_is_near() {
        let day = |ago: u64| crumpet_fetch::model::date_from_unix((crate::state::now_unix() - ago * 86_400) as i64);
        assert_eq!(came_out(&format!("{}T10:00:00Z", day(3))), "3 days ago");
        assert_eq!(came_out(&day(400)), day(400).as_str());
        assert_eq!(came_out(""), "");
    }

    #[test]
    fn the_number_is_the_large_figure_wherever_a_language_puts_it() {
        let split = |said: &str, label: &str| {
            let figure = split_figure(said, label);
            (figure.value.to_string(), figure.label.to_string())
        };
        let made = |value: &str, label: &str| (value.to_string(), label.to_string());
        assert_eq!(split("1.6k downloads", ""), made("1.6k", "downloads"));
        assert_eq!(split("スター 23k 件", "GitHub のスター"), made("23k", "GitHub のスター"));
        // With no words of its own for the figure, the whole phrase stands under it.
        assert_eq!(split("月間インストール 12k 件", ""), made("12k", "月間インストール 12k 件"));
        assert_eq!(split("별 23k개", ""), made("23k", "별 23k개"));
        assert_eq!(split("900 marks", ""), made("900", "marks"));
        assert_eq!(split("New", ""), made("New", ""));
    }
}
