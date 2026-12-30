//! The preview at the top of a TV's home page: the app the remote is on, with a row
//! of chips (where it is from, how it suits a TV, whether it is here) and a few
//! figures chosen by why it is on screen. Worked out at each move of the remote from
//! what the card and the store already hold: no request is made for it.

use crate::text::counted;
use crate::{l, App, AppCard, AppWindow, PreviewChip, PreviewFigure, Store};
use crumpet_fetch::model::{AppId, SourceKind};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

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
fn hours(seconds: u64) -> Option<SharedString> {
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

thread_local! {
    /// What kind of thing each app a TV's preview has shown is (see `tags::shown`),
    /// by its id: asked once each.
    static PREVIEW_TAGS: std::cell::RefCell<std::collections::HashMap<String, Vec<String>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

impl App {
    /// What kind of thing the app the preview shows is, in a few words, under its
    /// name: known at once where it was asked before, else asked, and shown when it
    /// comes if the remote is still on it.
    fn preview_tags(&self, store: &Store, id: &str) {
        let shown = |store: &Store, tags: &[String]| {
            let tags: Vec<SharedString> = tags.iter().take(4).map(SharedString::from).collect();
            store.set_preview_tags(ModelRc::new(VecModel::from(tags)));
        };
        if let Some(known) = PREVIEW_TAGS.with(|all| all.borrow().get(id).cloned()) {
            shown(store, &known);
            return;
        }
        shown(store, &[]);
        let Some(parsed) = AppId::parse(id).filter(|parsed| parsed.source != SourceKind::Torrent) else { return };
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let id = id.to_string();
        me.job(
            move |app| app.catalog().tags_of(&parsed),
            move |_, ui, tags| {
                PREVIEW_TAGS.with(|all| all.borrow_mut().insert(id.clone(), tags.clone()));
                let store = ui.global::<Store>();
                if store.get_preview_for() == id.as_str() {
                    shown(&store, &tags);
                }
            },
        );
    }

    /// The remote has come to `card` in the row titled `row`, at `place` in it.
    pub(crate) fn preview(&self, ui: &AppWindow, card: &AppCard, row: &str, place: i32) {
        let store = ui.global::<Store>();
        store.set_preview_for(card.id.clone());
        store.set_preview_row(row.into());
        let id = card.id.to_string();
        self.preview_tags(&store, &id);
        let parsed = AppId::parse(&id);
        let source = parsed.as_ref().map(|id| id.source);
        let game = matches!(
            source,
            Some(
                SourceKind::Steam
                    | SourceKind::Gog
                    | SourceKind::Epic
                    | SourceKind::Amazon
                    | SourceKind::Launchers
                    | SourceKind::XboxCloud
            )
        );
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
            chips.push(PreviewChip { text, tone: tone::PLAIN, hue });
        }
        // A tile that opens a whole list ("See all 10"): what it opens, and nothing more.
        if card.id.starts_with(crate::cards::CATEGORY_CARD) {
            store.set_preview_chips(ModelRc::new(VecModel::from(Vec::<PreviewChip>::new())));
            store.set_preview_figures(ModelRc::new(VecModel::from(Vec::<PreviewFigure>::new())));
            store.set_preview_line(l("Everything in this list, one press away"));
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
            chips.push(PreviewChip { text: l(words), tone, hue: -1 });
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
            chips.push(PreviewChip { text: words.into(), tone: tone::NOTE, hue: -1 });
        } else if card.installed {
            chips.push(PreviewChip { text: l("Installed"), tone: tone::GOOD, hue: -1 });
        }
        // Where another of its sources costs less ("$17.99 on GOG"), as its card says.
        if !card.cheaper.is_empty() {
            chips.push(PreviewChip { text: card.cheaper.clone(), tone: tone::GOOD, hue: -1 });
        }

        // The line about it: what it is (a game's card says how long it was played,
        // which the figures say here).
        let line: SharedString = match (&mine, card.whole.is_empty()) {
            (Some(mine), false) if !mine.summary.is_empty() => crate::i18n::exact(&mine.summary).into(),
            _ if card.whole.is_empty() => card.summary.clone(),
            _ => SharedString::new(),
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
            if !card.price.is_empty() && card.price != l("Free") {
                let said = match (card.discount.is_empty(), card.was.is_empty()) {
                    (false, false) => format!("{}  ·  {}", card.discount, card.was).into(),
                    _ => l("price"),
                };
                figures.push(figure(card.price.clone(), said));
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
        // (Two figures can say the same: a rating's count beside a page's own.)
        figures.dedup_by(|a, b| a.value == b.value);
        figures.truncate(4);
        store.set_preview_chips(ModelRc::new(VecModel::from(chips)));
        store.set_preview_figures(ModelRc::new(VecModel::from(figures)));
        store.set_preview_line(line);
    }
}

#[cfg(test)]
mod tests {
    use super::split_figure;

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
