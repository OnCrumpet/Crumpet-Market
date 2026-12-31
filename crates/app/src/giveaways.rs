//! Games that usually cost money and are given away for a while (Epic's free games, one
//! that Steam gives away to keep, those whose whole price is taken off at itch.io): a banner near the top of Home. Which they are is
//! Crumpet Fetch's to know (`Catalog::giveaways`), and how the banner looks Crumpet Kit's.

use crate::state::now_unix;
use crate::{i18n, App, AppCard, AppWindow, Section, Store};
use crumpet_fetch::giveaways::{Giveaway as Given, Keeps, Left};
use crumpet_kit::ui::Giveaway;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// More than the stores ever give away at once.
const MOST: usize = 24;
/// How often it is asked again while Crumpet Market is open: Epic changes its free games at
/// an hour of its own, and a TV may show Home for days.
const AGAIN: u64 = 60 * 60;
/// And where nothing came: the device may have been offline. (What a store did answer is
/// kept for an hour, so this asks no store twice.)
const SOONER: u64 = 5 * 60;

/// How a row of Home shows them (`Section.look`).
pub(crate) const LOOK: i32 = 15;

impl App {
    /// Ask the stores what they give away right now, for this device and this person.
    pub(crate) fn load_giveaways(self: &Arc<Self>) {
        let turn = self.giveaways_turn.fetch_add(1, Ordering::SeqCst) + 1;
        self.job(
            |app| app.catalog().giveaways(MOST),
            move |app, ui, given| {
                // (An earlier question's late answer may hold what Family mode now leaves out.)
                if app.giveaways_turn.load(Ordering::SeqCst) != turn {
                    return;
                }
                *app.giveaways.lock().unwrap() = given;
                // Mostly nothing is different, and Home is left as it stands. (A picture that
                // comes, or comes larger, is put in by itself.)
                let words = |one: Giveaway| Giveaway { picture: Default::default(), ..one };
                let (_, now) = shown_as(app.giveaways_left());
                let shown = ui.global::<Store>().get_home_giveaways();
                if !shown.iter().map(words).eq(now.into_iter().map(words)) {
                    app.refresh(ui);
                }
                app.giveaways_again(ui, turn);
            },
        );
    }

    /// Ask again, so that the banner is drawn anew where it would say something else (see
    /// [`next_look`]).
    fn giveaways_again(self: &Arc<Self>, ui: &AppWindow, turn: u64) {
        let now = now_unix();
        let given = self.giveaways.lock().unwrap();
        let wait = match given.is_empty() {
            // (A test plays minutes in a moment, on made-up games whose end is counted from the
            // second it began: how soon this comes would be another each time.)
            _ if self.inline => AGAIN,
            true => SOONER,
            false => next_look(now, given.iter().filter_map(|one| one.until)),
        };
        drop(given);
        let (app, weak) = (self.clone(), ui.as_weak());
        slint::Timer::single_shot(Duration::from_secs(wait), move || {
            // (Asked meanwhile, by a page made anew: that has its own hour.)
            if weak.upgrade().is_some() && app.giveaways_turn.load(Ordering::SeqCst) == turn {
                app.load_giveaways();
            }
        });
    }

    /// What is given away still, and is not the person's already.
    pub(crate) fn giveaways_left(&self) -> Vec<(Given, AppCard)> {
        let now = now_unix();
        let given = self.giveaways.lock().unwrap().clone();
        given
            .into_iter()
            .filter(|one| one.lasts(now) && !self.owns(&one.app.id))
            .map(|one| {
                let card = self.card(&one.app);
                (one, card)
            })
            // (Where something for adults may be on Home, its card is covered until it is
            // chosen. A banner has no such cover.)
            .filter(|(_, card)| !card.installed && !card.adult)
            .collect()
    }

    /// The banner, and what it holds.
    pub(crate) fn giveaways_row(&self, ui: &AppWindow, given: Vec<(Given, AppCard)>) -> Option<Section> {
        let kept = all_stay(given.iter().map(|(one, _)| one));
        let (cards, banner) = shown_as(given);
        let store = ui.global::<Store>();
        store.set_giveaways_kept(kept);
        if let Some(made) = crate::models::put(store.get_home_giveaways(), banner) {
            store.set_home_giveaways(made);
        }
        (!cards.is_empty()).then(|| Section {
            title: i18n::tr("Free for a limited time").into(),
            look: LOOK,
            apps: ModelRc::new(VecModel::from(cards)),
            ..Default::default()
        })
    }
}

/// Is each of them the person's for good once they have it? It is said of all of them at once,
/// so one whose store does not say so is enough for a no.
fn all_stay<'a>(mut given: impl Iterator<Item = &'a Given>) -> bool {
    given.all(|one| one.keeps == Keeps::ForGood)
}

/// The cards of what is given away, and what the banner says of each right now.
fn shown_as(given: Vec<(Given, AppCard)>) -> (Vec<AppCard>, Vec<Giveaway>) {
    let now = now_unix();
    given
        .into_iter()
        .map(|(one, card)| {
            let (left_in, left) = match one.left(now) {
                Left::Unsaid => (0, 0),
                Left::Days(days) => (1, days),
                Left::Hours(hours) => (2, hours),
                Left::Soon => (3, 0),
            };
            let one = Giveaway {
                id: card.id.clone(),
                name: card.name.clone(),
                line: card.summary.clone(),
                store: card.source.clone(),
                hue: card.source_hue,
                picture: card.icon.clone(),
                initials: card.initials.clone(),
                tint: card.tint,
                was: card.was.clone(),
                left_in,
                left: left as i32,
            };
            (card, one)
        })
        .unzip()
}

/// In how many seconds what the banner says is no longer so: an hour at most, and sooner where
/// one of them ends or has a whole hour less. ("Ends in 1 hour" is not said of minutes.) Never
/// sooner than in a minute: with several of them, Home would be drawn again and again.
fn next_look(now: u64, ends: impl Iterator<Item = u64>) -> u64 {
    ends.filter(|until| *until > now).map(|until| (until - now) % 3600 + 2).min().unwrap_or(AGAIN).clamp(60, AGAIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_promised_to_keep_what_a_store_does_not_say_they_do() {
        use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
        let one = |kind, keeps| Given { app: AppSummary::new(AppId::new(kind, "a"), "A"), until: None, keeps };
        let epics = one(SourceKind::Epic, Keeps::ForGood);
        for (itchs, all) in [(Keeps::Unsaid, false), (Keeps::WhileItLasts, false), (Keeps::ForGood, true)] {
            assert_eq!(all_stay([&epics, &one(SourceKind::Itch, itchs)].into_iter()), all, "{itchs:?}");
        }
    }

    #[test]
    fn the_banner_is_drawn_anew_before_it_says_too_much() {
        let now = 1_800_000_000;
        // With an hour and a minute left it says one hour: true for a minute more.
        for (left, wait) in [(3_660, 62), (90, 92), (5 * 86_400 + 600, 602), (3_599, AGAIN), (3_600, 60)] {
            assert_eq!(next_look(now, [now + left].into_iter()), wait, "{left}");
        }
        // The first of them counts, one that is over does not, and some have no end.
        assert_eq!(next_look(now, [now + 7_300, now + 3_660, now - 5].into_iter()), 62);
        assert_eq!(next_look(now, std::iter::empty()), AGAIN);
    }
}
