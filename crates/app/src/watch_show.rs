//! Movies and TV as the screen shows them: what `watch.rs` knows, in the words and the
//! shapes of the interface.

use crate::cards::tint_for;
use crate::i18n::{tr, trn};
use crate::text::{counted, initials, l};
use crate::watch::{read_key, Listed, Opened, Reading, Step, Watching};
use crate::{App, AppWindow, Watch, WatchCard, WatchCredit, WatchHint, WatchPlace, WatchRow, WatchTitle, WatchWay};
use crumpet_fetch::watch::front::{Card, OwnWay, Row};
use crumpet_fetch::watch::{self, links, Deal, Details, Guide, Kind, Offer, Paid, Score, Sort, Title};
use slint::{Global, Model, ModelRc, SharedString, VecModel};
use std::sync::Arc;

/// How many blank covers stand in a row that is being asked for.
const BLANKS: usize = 8;

/// What the buttons of a hint and of an empty page do, by name.
pub(crate) const ADD_KEY: &str = "key"; // (not shown)
pub(crate) const ADD_SERVER: &str = "server"; // (not shown)
pub(crate) const TO_PLUGINS: &str = "plugins"; // (not shown)

/// Things said beside each other, with a dot between them.
pub(crate) fn dotted(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// One of them.
fn one_of(kind: Kind) -> String {
    tr(match kind {
        Kind::Movie => "Movie",
        Kind::Show => "TV show",
    })
}

/// "84 of 100 at TVmaze": whose people said so stands beside it.
fn score_text(score: Score) -> String {
    tr("{0} of 100 at {1}").replace("{0}", &score.of_100.to_string()).replace("{1}", score.from.label())
}

/// How long a movie or an episode is.
pub(crate) fn length(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => tr(&counted(minutes.into(), "{n} min", "{n} min")),
        (hours, 0) => tr(&counted(hours.into(), "{n} h", "{n} h")),
        (hours, minutes) => tr("{0} h {1} min").replace("{0}", &hours.to_string()).replace("{1}", &minutes.to_string()),
    }
}

/// "€3.99", "19.99 PLN".
fn money(amount: &str, currency: &str) -> String {
    match currency {
        "USD" => format!("${amount}"),
        "EUR" => format!("€{amount}"),
        "GBP" => format!("£{amount}"),
        code => format!("{amount} {code}"),
    }
}

/// How a title can be had there: "With a subscription", "Rent for €3.99".
fn deal_text(deal: &Deal) -> String {
    let Some((amount, currency)) = &deal.price else { return tr(deal.how.label()) };
    let price = money(amount, currency);
    match deal.how {
        watch::How::Rent => tr("Rent for {}").replace("{}", &price),
        watch::How::Buy => tr("Buy for {}").replace("{}", &price),
        how => dotted([tr(how.label()), price]),
    }
}

/// Everything an offer says of how, and the last day it is there where that is near.
fn how_text(offer: &Offer, now: i64) -> String {
    const SOON: i64 = 60 * 24 * 60 * 60;
    let until =
        offer.deals.iter().filter_map(|deal| deal.until).min().filter(|until| (now..now + SOON).contains(until));
    let last = until.map(|until| {
        let day = crumpet_fetch::model::date_from_unix(until);
        tr("Until {}").replace("{}", &day)
    });
    let channel = offer.channel.iter().map(|channel| tr("With {}").replace("{}", channel));
    dotted(channel.chain(offer.deals.iter().map(deal_text)).chain(last))
}

fn own_way(way: &OwnWay) -> WatchWay {
    let software = way.software.name();
    let episodes = way.episodes.map(|n| trn("{n} episode", "{n} episodes", n as usize));
    WatchWay {
        name: way.server.as_str().into(),
        how: dotted([tr("In your own library"), software.to_string()].into_iter().chain(episodes)).into(),
        action: l("Open"),
        best: true,
        initials: initials(software).into(),
        tint: tint_for(&format!("x:{software}")), // (not shown)
        ..WatchWay::default()
    }
}

fn offer_way(offer: &Offer, details: &Details, now: i64) -> WatchWay {
    let way = links::way(offer, details);
    let action = way.map_or("", |way| match way.leads {
        links::Leads::Title => "Open",
        links::Leads::Search => "Search there",
        links::Leads::Front => "Open its website",
        links::Leads::List => "See who has it",
    });
    WatchWay {
        name: offer.name.as_str().into(),
        how: how_text(offer, now).into(),
        unsure: if offer.deals.is_empty() { l("It may not have it now, or not in your country.") } else { "".into() },
        action: if action.is_empty() { "".into() } else { l(action) },
        logo_key: offer.service.as_str().into(),
        initials: initials(&offer.name).into(),
        tint: tint_for(&format!("x:{}", offer.name)), // (not shown)
        ..WatchWay::default()
    }
}

/// A card. `row`: a badge that would say what the whole row says is left off.
pub(crate) fn card(card: &Card, row: &Row) -> WatchCard {
    let badge = match row {
        Row::Own(_) | Row::OwnFound(_) => "",
        Row::Marked(_) if card.own => "Yours",
        Row::Marked(_) => "",
        _ if card.own => "Yours",
        _ if card.marked => "To watch",
        _ => "",
    };
    // (A cover is narrow: "S1 E3" there, and the whole of it for who has it read out.)
    let (note, spoken) = match &card.episode {
        Some(new) => {
            let numbered = |words: &str, number: u32| {
                tr(words).replace("{0}", &new.season.to_string()).replace("{1}", &number.to_string())
            };
            let said = |words: &str| new.number.map_or_else(|| new.name.clone(), |number| numbered(words, number));
            let on = |which: String| dotted([which, new.on.clone()]);
            let short = "S{0} E{1}"; // (Among PUT_TOGETHER in scripts/i18n.py.)
            (on(said(short)), on(said("Season {0}, episode {1}")))
        }
        None => {
            let note = dotted([card.year.map(|year| year.to_string()).unwrap_or_default(), one_of(card.kind)]);
            (note.clone(), note)
        }
    };
    let badge = if badge.is_empty() { String::new() } else { tr(badge) };
    WatchCard {
        key: card.key.as_str().into(),
        name: card.name.as_str().into(),
        spoken: dotted([spoken, card.score.map(score_text).unwrap_or_default(), badge.clone()]).into(),
        note: note.into(),
        badge: badge.into(),
        picture: crate::watch_pictures::kept(&card.key).unwrap_or_default(),
        tint: tint_for(&format!("x:{}", card.name)), // (not shown)
    }
}

/// A title from a list or from "More like this".
fn title_card(title: &Title, theirs: &watch::front::Theirs) -> WatchCard {
    let own = !watch::front::own(theirs, title).is_empty();
    let marked = theirs.watchlist.iter().any(|marked| marked.title.is(title));
    let badge = if own {
        tr("Yours")
    } else if marked {
        tr("To watch")
    } else {
        String::new()
    };
    let key = title.id.to_string();
    let note = dotted([title.year.map(|year| year.to_string()).unwrap_or_default(), one_of(title.id.kind)]);
    WatchCard {
        name: title.name.as_str().into(),
        spoken: dotted([note.clone(), title.score.map(score_text).unwrap_or_default(), badge.clone()]).into(),
        note: note.into(),
        badge: badge.into(),
        picture: crate::watch_pictures::kept(&key).unwrap_or_default(),
        tint: tint_for(&format!("x:{}", title.name)), // (not shown)
        key: key.into(),
    }
}

fn blanks() -> Vec<WatchCard> {
    vec![WatchCard { tint: slint::Color::from_rgb_u8(0x6e, 0x72, 0x78), ..WatchCard::default() }; BLANKS]
}

/// A row, or `None` for one that turned out to have nothing.
fn row(row: &Row, watching: &Watching) -> Option<WatchRow> {
    let reading = watching.read.reading(&read_key(row));
    let title = match row.service() {
        Some(service) => {
            // "Netflix · TV shows"
            dotted([service.name.clone(), tr(row.title())])
        }
        None => tr(row.title()),
    };
    let made = WatchRow { key: row.key().into(), title: title.into(), ..WatchRow::default() };
    let shown = match reading {
        None | Some(Reading::Asked) => {
            return Some(WatchRow { state: 1, cards: ModelRc::new(VecModel::from(blanks())), ..made });
        }
        Some(Reading::Failed) => return Some(WatchRow { state: 2, ..made }),
        Some(Reading::Here(shown)) => shown,
    };
    let fits = |of: &&Card| watching.only.is_none_or(|only| only == of.kind);
    let found = matches!(row, Row::Found(_) | Row::OwnFound(_));
    let cards: Vec<WatchCard> = shown.cards.iter().filter(|card| found || fits(card)).map(|of| card(of, row)).collect();
    if cards.is_empty() && shown.left_out == 0 {
        return None;
    }
    // (Without a key a list is of what the service has or had somewhere: to be said of it.)
    let unsure = row.service().filter(|service| !service.is_free_for_everyone() && !shown.here);
    let note = [
        unsure.map(|_| tr("Made for it, or known to have been there. It may not all be there now.")),
        shown.note.as_ref().map(|note| tr(&note.summary)),
        left_out(shown.left_out),
    ];
    Some(WatchRow {
        note: note.into_iter().flatten().collect::<Vec<_>>().join(" ").into(),
        cards: ModelRc::new(VecModel::from(cards)),
        more: shown.more && row.service().is_some(),
        ..made
    })
}

fn left_out(count: u32) -> Option<String> {
    (count > 0).then(|| l(counted(count as u64, "Family mode left out {n}.", "Family mode left out {n}.")).to_string())
}

fn title(opened: &Opened) -> WatchTitle {
    let Some(page) = &opened.page else { return WatchTitle::default() };
    let details = &page.details;
    let of = &details.title;
    let key = of.id.to_string();
    let facts = [
        one_of(of.id.kind),
        of.year.map(|year| year.to_string()).unwrap_or_default(),
        details.minutes.map(length).unwrap_or_default(),
        details.seasons.map(|n| trn("{n} season", "{n} seasons", n as usize)).unwrap_or_default(),
        details.episodes.map(|n| trn("{n} episode", "{n} episodes", n as usize)).unwrap_or_default(),
        details.rating.clone().unwrap_or_default(),
        match (&details.rating, of.min_age) {
            (None, Some(age)) => tr("From age {}").replace("{}", &age.to_string()),
            _ => String::new(),
        },
    ];
    let mut notes: Vec<String> = Vec::new();
    if !page.switched_off.is_empty() {
        notes.push(tr("Also on services you switched off: {}.").replace("{}", &page.switched_off.join(", ")));
    }
    notes.extend(details.note.as_ref().map(|note| tr(&note.summary)));
    notes.extend(opened.failed.as_ref().map(|why| tr(why)));
    let people = |names: &[String], one: &str| match names {
        [] => String::new(),
        names => tr(one).replace("{}", &names.join(", ")),
    };
    WatchTitle {
        name: of.name.as_str().into(),
        original: details
            .original
            .as_ref()
            .map(|name| tr("Originally {}").replace("{}", name))
            .unwrap_or_default()
            .into(),
        facts: dotted(facts).into(),
        score: of.score.map(score_text).unwrap_or_default().into(),
        genres: details.genres.join(", ").into(),
        by: people(&details.by, if of.id.kind == Kind::Movie { "Directed by {}" } else { "Made by {}" }).into(),
        cast: people(&details.cast, "With {}").into(),
        about: of.about.as_str().into(),
        picture: crate::watch_pictures::kept(&key).unwrap_or_default(),
        wide: crate::watch_pictures::kept(&crate::watch_pictures::wide_key(&key)).unwrap_or_default(),
        tint: tint_for(&format!("x:{}", of.name)), // (not shown)
        marked: page.marked,
        notes: notes.join("\n").into(),
        everyone: details.offers_page.clone().unwrap_or_default().into(),
        key: key.into(),
    }
}

/// Put a list on the screen without taking apart what is there: a row keeps its place, and
/// a card the keyboard is on keeps it, as long as it is the same.
pub(crate) fn put<T: Clone + PartialEq + 'static>(
    shown: ModelRc<T>,
    made: Vec<T>,
    same: impl Fn(&T, &T) -> bool,
    set: impl FnOnce(ModelRc<T>),
) {
    let model = shown.as_any().downcast_ref::<VecModel<T>>();
    let Some(model) = model.filter(|model| {
        model.row_count() <= made.len() && model.iter().zip(&made).all(|(before, now)| same(&before, now))
    }) else {
        set(ModelRc::new(VecModel::from(made)));
        return;
    };
    let had = model.row_count();
    for (at, now) in made.into_iter().enumerate() {
        if at >= had {
            model.push(now);
        } else if model.row_data(at).as_ref() != Some(&now) {
            model.set_row_data(at, now);
        }
    }
}

fn put_cards(shown: ModelRc<WatchCard>, made: Vec<WatchCard>, set: impl FnOnce(ModelRc<WatchCard>)) {
    put(shown, made, |before, now| before.key == now.key, set);
}

impl App {
    /// Show whatever page the person is on, as it now stands.
    pub(crate) fn paint_watch(self: &Arc<Self>, ui: &AppWindow) {
        let watch = Watch::get(ui);
        let watching = self.watching.lock().unwrap();
        let now = crate::state::now_unix();

        let rows: Vec<WatchRow> = watching.shown_rows().iter().filter_map(|of| row(of, &watching)).collect();
        let none = rows.is_empty();
        let same_row = |before: &WatchRow, now: &WatchRow| before.key == now.key;
        // (The cards of a row that is there already are changed in place.)
        let rows = rows.into_iter().enumerate().map(|(at, mut row)| {
            if let Some(before) = watch.get_rows().row_data(at).filter(|before| before.key == row.key) {
                let made: Vec<WatchCard> = row.cards.iter().collect();
                let mut fresh = None;
                put_cards(before.cards.clone(), made, |cards| fresh = Some(cards));
                row.cards = fresh.unwrap_or(before.cards);
            }
            row
        });
        let rows: Vec<WatchRow> = rows.collect();
        let others = watch.get_rows().iter().map(|row| row.key).ne(rows.iter().map(|row| row.key.clone()));
        put(watch.get_rows(), rows, same_row, |rows| watch.set_rows(rows));
        if others {
            // (For a remote, which stays on the row it is on wherever that is now.)
            watch.set_rows_tick(watch.get_rows_tick().wrapping_add(1));
        }

        let places: Vec<WatchPlace> = watching
            .on_services()
            .iter()
            .map(|service| WatchPlace { id: service.id.as_str().into(), name: service.name.as_str().into() })
            .collect();
        put(watch.get_places(), places, |a, b| a.id == b.id, |places| watch.set_places(places));
        watch.set_only(match watching.only {
            None => 0,
            Some(Kind::Movie) => 1,
            Some(Kind::Show) => 2,
        });
        watch.set_searched(match watching.on() {
            Some(Step::Found(words)) => words.as_str().into(),
            _ => SharedString::new(),
        });
        self.paint_empty(&watch, &watching, none);
        put(watch.get_hints(), hints(&watching), |a, b| a.id == b.id, |hints| watch.set_hints(hints));
        let credits: Vec<WatchCredit> = watch::credits(watching.guide)
            .iter()
            .map(|(text, page)| WatchCredit { text: l(text), page: (*page).into() })
            .collect();
        put(watch.get_credits(), credits, |a, b| a == b, |credits| watch.set_credits(credits));

        if let Some(listed) = &watching.listed {
            paint_list(&watch, listed, &watching);
        }
        if let Some(opened) = watching.page() {
            paint_title(&watch, opened, &watching, now as i64, crate::watch_pictures::on_dark(ui));
        }
        watch.set_view(match watching.on() {
            None => 0,
            Some(Step::List(_)) => 1,
            Some(Step::Found(_)) => 2,
            Some(Step::Title(_)) => 3,
        });
        drop(watching);
        self.watch_logos(ui);
    }

    /// What stands where there is nothing: why, and what would change it.
    fn paint_empty(&self, watch: &Watch, watching: &Watching, none: bool) {
        let (title, body, act) = match watching.on() {
            Some(Step::Found(words)) if none => (
                tr("Nothing found for “{}”").replace("{}", words),
                tr("Try fewer words, or the name it first came out under."),
                "",
            ),
            None if watching.only_just_opened() => (tr("One moment…"), String::new(), ""),
            None if watching.begun() && watching.nothing_on => (
                tr("No services are switched on"),
                tr("Choose the ones you use, or connect your own server, under Plugins."),
                TO_PLUGINS,
            ),
            // (Of what is on, nothing is of this kind, or nobody knew of anything.)
            None if watching.begun() && none => (tr("Nothing is known to be there."), String::new(), ""),
            _ => Default::default(),
        };
        watch.set_empty_title(title.into());
        watch.set_empty_body(body.into());
        watch.set_empty_act(act.into());
    }
}

fn paint_list(watch: &Watch, listed: &Listed, watching: &Watching) {
    let service = &listed.service;
    watch.set_list_name(service.name.as_str().into());
    let unsure = !service.is_free_for_everyone() && !listed.here && !listed.titles.is_empty();
    let note = [
        unsure.then(|| tr("Made for it, or known to have been there. It may not all be there now.")),
        listed.note.as_ref().map(|note| tr(&note.summary)),
        left_out(listed.left_out),
        (listed.titles.is_empty() && !listed.asking && !listed.failed && !listed.more)
            .then(|| tr("Nothing is known to be there.")),
    ];
    watch.set_list_note(note.into_iter().flatten().collect::<Vec<_>>().join(" ").into());
    let mut cards: Vec<WatchCard> = listed.titles.iter().map(|title| title_card(title, &watching.theirs)).collect();
    if cards.is_empty() && listed.asking {
        cards = [blanks(), blanks()].concat();
    }
    put_cards(watch.get_list(), cards, |list| watch.set_list(list));
    watch.set_list_state(match (listed.asking, listed.failed) {
        (true, _) => 1,
        (_, true) => 2,
        _ => 0,
    });
    watch.set_list_more(listed.more && !listed.rests());
    watch.set_list_rests(listed.rests());
    watch.set_list_both(service.has(Kind::Movie) && service.has(Kind::Show));
    watch.set_list_sells(service.offers(Paid::Included) && service.offers(Paid::RentOrBuy));
    watch.set_list_shows(listed.wanted.kind == Kind::Show);
    watch.set_list_newest(listed.wanted.sort == Sort::Newest);
    watch.set_list_sold(listed.wanted.paid == Paid::RentOrBuy);
}

fn paint_title(watch: &Watch, opened: &Opened, watching: &Watching, now: i64, dark: bool) {
    let mut shown = title(opened);
    if opened.page.is_none() {
        shown.key = opened.id.to_string().into();
        shown.notes = opened.failed.as_ref().map(|why| tr(why)).unwrap_or_default().into();
    }
    watch.set_title(shown);
    watch.set_title_loading(opened.asking);
    watch.set_title_failed(opened.may_ask_again);
    let ways = opened.page.iter().flat_map(|page| {
        let offers = page.details.offers.iter().map(|offer| offer_way(offer, &page.details, now));
        page.own.iter().map(own_way).chain(offers).collect::<Vec<_>>()
    });
    let logo = |key: &str| crate::watch_pictures::kept_logo(key, dark).unwrap_or_default();
    let ways: Vec<WatchWay> = ways.map(|way| WatchWay { logo: logo(&way.logo_key), ..way }).collect();
    let same = |a: &WatchWay, b: &WatchWay| a.name == b.name && a.logo_key == b.logo_key;
    put(watch.get_ways(), ways, same, |ways| watch.set_ways(ways));
    let alike: Vec<WatchCard> = opened.alike.iter().map(|title| title_card(title, &watching.theirs)).collect();
    put_cards(watch.get_alike(), alike, |alike| watch.set_alike(alike));
}

/// What would show the person more, while they have not done it.
fn hints(watching: &Watching) -> Vec<WatchHint> {
    let mut hints = Vec::new();
    // (Not by themselves: on a TV the remote would go to them, and stay there once the rows
    // have come above.)
    if watching.only_just_opened() {
        return hints;
    }
    if !watching.has_server {
        hints.push(WatchHint {
            id: ADD_SERVER.into(),
            title: l("Your own movies and TV shows"),
            text: l(
                "Sign in to your Jellyfin, Emby or Plex server, and a title's page says first whether you have it.",
            ),
            action: l("Connect your server"),
        });
    }
    if watching.guide == Guide::Open {
        hints.push(WatchHint {
            id: ADD_KEY.into(),
            title: l("Who has it in your country, and for how much"),
            text: l("With a free key of your own from Movie of the Night, lists are of what is there now, and pages say what it costs."),
            action: l("Add your key"),
        });
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a TV the remote goes to whatever is there: until the rows are known, nothing is.
    #[test]
    fn what_would_show_more_waits_for_the_rows() {
        let mut watching = Watching::default();
        assert!(watching.only_just_opened() && hints(&watching).is_empty());
        // (A title opened from elsewhere has a page of its own to say it on.)
        watching.trail.push(Step::Found("lantern".into()));
        assert!(!watching.only_just_opened());
        watching.trail.clear();
        watching.since = 1;
        assert_eq!(hints(&watching).len(), 2, "a server and a key");
    }
}
