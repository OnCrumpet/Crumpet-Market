//! What other places say of the app on the page, each said with where it is from:
//! Wikipedia's few lines about it, Wikidata's publisher, series and age ratings, and
//! its store's word on cloud saves. Crumpet Fetch's `meta` gathers them; this shows
//! them, in About, with a credit beside each and a list of every place at its end.
//! Nothing here decides anything: not whether it is safe, not which source is best.

use crate::i18n::tr;
use crate::{App, AppWindow, Credit, FactRow, MatchChoice, Store};
use crumpet_fetch::meta::{self, Ask, Choice, Known, Meta};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl App {
    /// Ask other places about the app on the page, once it has opened: what was found
    /// before at once, then each part as it comes. `id` is the app the page is about
    /// (a store's, for one of its torrents).
    pub(crate) fn load_borrowed(self: &Arc<Self>, id: AppId, generation: u64) {
        let Some(ui) = self.ui.upgrade() else { return };
        let store = ui.global::<Store>();
        clear(&store);
        // (A torrent by itself is not asked about: nothing ties it to anything.)
        if id.source == SourceKind::Torrent {
            return;
        }
        let shown: Option<AppSummary> = {
            let current = self.current.lock().unwrap();
            current.details.as_ref().map(|details| details.summary.clone()).filter(|summary| summary.id == id)
        };
        let mut known =
            Known::of(&shown.clone().unwrap_or_else(|| AppSummary::new(id.clone(), store.get_app().name.to_string())));
        for (member, _) in self.sources_of(&id.to_string()) {
            if let Some(other) =
                AppId::parse(&member).filter(|other| *other != id && other.source != SourceKind::Torrent)
            {
                known.also(&AppSummary::new(other, known.name.clone()));
            }
        }
        let cloud = shown.filter(|summary| summary.cloud_saves).map(|summary| summary.id.source);
        let dir = self.dirs.cache.join("meta");
        let ask = Ask {
            language: crate::i18n::language().to_string(),
            country: self.country(),
            choices: meta::choices_file(&self.dirs.config),
            price_record: meta::price_record_file(&self.dirs.config),
            ..Ask::default()
        };
        // What was found before is shown straight away; nothing is asked for it.
        let kept = meta::kept(&dir, &known).unwrap_or_default();
        self.show_borrowed(&store, &known.app, &kept, cloud);
        let me = self.clone();
        let inline = self.inline;
        let app_key = known.app.clone();
        let shown_key = known.app.clone();
        self.job(
            move |app| {
                // Each part as it comes in, while the rest are asked.
                let weak = app.ui.clone();
                let partial = move |so_far: &Meta| {
                    if inline {
                        return;
                    }
                    let (me, weak, so_far, key) = (me.clone(), weak.clone(), so_far.clone(), app_key.clone());
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade() {
                            if me.details_generation.load(Ordering::SeqCst) == generation {
                                me.show_borrowed(&ui.global::<Store>(), &key, &so_far, cloud);
                            }
                        }
                    });
                };
                meta::gather(app.catalog().http().as_ref(), &dir, &known, &ask, &partial)
            },
            move |app, ui, found| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                app.show_borrowed(&ui.global::<Store>(), &shown_key, &found, cloud);
            },
        );
    }

    /// Put what was found of `app` on the page: Wikipedia's words, the facts, the
    /// credits, and what it might be where nothing was sure. `cloud` is the store that
    /// says its saves are kept in its cloud, where one does.
    pub fn show_borrowed(&self, store: &Store, app: &str, found: &Meta, cloud: Option<SourceKind>) {
        // (What "Which of these is it?" will keep a choice for, with what it offers.)
        *self.match_items.lock().unwrap() = (app.to_string(), items_of(found));
        let (text, credit) = match &found.about {
            Some(about) if !about.text.trim().is_empty() => (about.text.trim().to_string(), credit_of(&about.credit)),
            _ => (String::new(), Credit::default()),
        };
        store.set_borrowed_about(text.into());
        store.set_borrowed_about_credit(credit);
        let maker = store.get_app().author.to_string();
        let released = store.get_release_date().to_string();
        let page = store.get_source_page().to_string();
        let facts = facts_of(found, &maker, &released, cloud.map(|kind| (kind, page)));
        store.set_borrowed_facts(ModelRc::new(VecModel::from(facts)));
        store.set_credits(ModelRc::new(VecModel::from(credits_of(found))));
        let by_name = found.identity.as_ref().map(|identity| identity.credit.matched).filter(|how| how.by_name());
        store.set_matched_by(by_name.map(|how| tr(how.describe())).unwrap_or_default().into());
        store.set_match_choices(ModelRc::new(VecModel::from(choices_of(found))));
    }

    /// The person says which of the candidates the app is (`index`), or none of them
    /// (-1): kept, and the page asks again by it.
    pub(crate) fn choose_match(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let store = ui.global::<Store>();
        store.set_picker_open(false);
        let (app_key, items) = self.match_items.lock().unwrap().clone();
        let choice = match usize::try_from(index).ok().and_then(|at| items.get(at)) {
            Some(item) => Choice::Item(item.clone()),
            None => Choice::None,
        };
        if app_key.is_empty() {
            return;
        }
        if let Err(error) = meta::choose(&meta::choices_file(&self.dirs.config), &app_key, Some(choice)) {
            self.toast(ui, &error.to_string(), true);
            return;
        }
        if let Some(id) = AppId::parse(&app_key) {
            self.load_borrowed(id, self.details_generation.load(Ordering::SeqCst));
        }
    }

    /// The country whose prices matter, as Settings has it.
    fn country(&self) -> String {
        let chosen = self.state.lock().unwrap().settings.country.clone();
        crumpet_fetch::region::country(&chosen).unwrap_or_else(crate::settings::system_country)
    }
}

/// Nothing borrowed shown: a page opening, or one there is nothing to ask about.
fn clear(store: &Store) {
    store.set_borrowed_about(SharedString::new());
    store.set_borrowed_about_credit(Credit::default());
    store.set_borrowed_facts(ModelRc::default());
    store.set_credits(ModelRc::default());
    store.set_matched_by(SharedString::new());
    store.set_match_choices(ModelRc::default());
    store.set_picker_open(false);
}

/// A credit as the page shows it.
fn credit_of(credit: &meta::Credit) -> Credit {
    Credit {
        source: credit.source.clone().into(),
        link: credit.link.clone().into(),
        licence: credit.licence.clone().into(),
        licence_link: credit.licence_link.clone().into(),
        how: tr(credit.matched.describe()).into(),
    }
}

/// The facts About lists, in the order a person asks them: who made it (only where
/// that is not what its store says, which the page already shows), who sold it, its
/// series, when it first came out (where the store gives no date), what each rating
/// board says, how long it takes, and whether its saves follow the person.
pub(crate) fn facts_of(found: &Meta, maker: &str, released: &str, cloud: Option<(SourceKind, String)>) -> Vec<FactRow> {
    let mut facts = Vec::new();
    if let Some(identity) = &found.identity {
        let credit = credit_of(&identity.credit);
        let fact = |name: String, value: String, link: &str| FactRow {
            name: name.into(),
            value: value.into(),
            link: link.into(),
            credit: credit.clone(),
        };
        let said = meta::plain_name(maker);
        let others = !identity.developers.is_empty()
            && !identity.developers.iter().any(|developer| !said.is_empty() && meta::plain_name(developer) == said);
        if others {
            facts.push(fact(tr("Developer"), identity.developers.join(", "), ""));
        }
        if !identity.publishers.is_empty() {
            facts.push(fact(tr("Publisher"), identity.publishers.join(", "), ""));
        }
        if !identity.series.is_empty() {
            facts.push(fact(tr("Series"), identity.series.join(", "), ""));
        }
        if released.is_empty() && !identity.released.is_empty() {
            facts.push(fact(tr("First released"), identity.released.clone(), ""));
        }
        for rating in &identity.ratings {
            facts.push(fact(rating.board.clone(), rating.rating.clone(), ""));
        }
        if !identity.how_long_to_beat.is_empty() {
            // (Its own name, which is not translated.)
            facts.push(fact(tr("How long to beat"), "HowLongToBeat".to_string(), &identity.how_long_to_beat));
        }
    }
    if let Some((kind, page)) = cloud {
        // (Its store's own word, not borrowed: credited to the store, under no licence.)
        facts.push(FactRow {
            name: tr("Cloud saves").into(),
            value: tr("Kept on {}").replacen("{}", kind.label(), 1).into(),
            link: SharedString::new(),
            credit: Credit {
                source: kind.label().into(),
                link: page.into(),
                how: tr("From its own entry there").into(),
                ..Credit::default()
            },
        });
    }
    facts
}

/// Each place something was borrowed from, once, in the order the page shows them.
pub(crate) fn credits_of(found: &Meta) -> Vec<Credit> {
    let mut credits: Vec<Credit> = Vec::new();
    let mut add = |credit: &meta::Credit| {
        if !credits.iter().any(|known| known.source == credit.source.as_str()) {
            credits.push(credit_of(credit));
        }
    };
    if let Some(about) = &found.about {
        add(&about.credit);
    }
    if let Some(identity) = &found.identity {
        add(&identity.credit);
    }
    credits
}

/// What "Which of these is it?" offers: the candidates where nothing was sure, or
/// the one matched only by its name, to be told it is not that one.
pub(crate) fn choices_of(found: &Meta) -> Vec<MatchChoice> {
    if !found.candidates.is_empty() {
        return found
            .candidates
            .iter()
            .map(|candidate| MatchChoice {
                name: candidate.name.clone().into(),
                line: candidate.description.clone().into(),
                link: candidate.link.clone().into(),
                shown: false,
            })
            .collect();
    }
    match &found.identity {
        Some(identity) if identity.credit.matched.by_name() => vec![MatchChoice {
            name: identity.name.clone().into(),
            line: identity.description.clone().into(),
            link: identity.credit.link.clone().into(),
            shown: true,
        }],
        _ => Vec::new(),
    }
}

/// The Wikidata items behind `choices_of`, in its order.
fn items_of(found: &Meta) -> Vec<String> {
    if !found.candidates.is_empty() {
        return found.candidates.iter().map(|candidate| candidate.item.clone()).collect();
    }
    found
        .identity
        .iter()
        .filter(|identity| identity.credit.matched.by_name())
        .map(|identity| identity.item.clone())
        .collect()
}

#[cfg(test)]
mod tests;
