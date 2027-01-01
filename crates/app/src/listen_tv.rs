//! Radio and podcasts from the sofa: the lines of the TV's page, and where the remote is
//! among them.
//!
//! The page is a list of lines, each of them things beside each other: the buttons of what
//! is on, a row of stations, one episode. What is in them is what the other layouts show
//! (`Air`); here it is only laid out for four arrows, OK and Back.

use crate::listen::view;
use crate::text::l;
use crate::{Air, App, AppWindow, EpisodeLine, SoundAct, SoundCard, TvAirLine};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::sync::Arc;

/// What a line is made of (`TvAirLine.kind`).
mod kind {
    pub const PLAYER: i32 = 0;
    pub const ACTS: i32 = 1;
    pub const TILES: i32 = 2;
    pub const EPISODE: i32 = 3;
    pub const WORDS: i32 = 4;
}

/// What pressing a button of the page does (`SoundAct.id`). A kind to narrow a list by is
/// [`act::KIND`] and its place among them.
mod act {
    pub const SEARCH: i32 = 0;
    pub const STATIONS: i32 = 1;
    pub const PODCASTS: i32 = 2;
    pub const NEAR: i32 = 3;
    pub const EVERYWHERE: i32 = 4;
    pub const FOLLOW: i32 = 5;
    pub const SITE: i32 = 6;
    pub const MORE: i32 = 7;
    pub const AGAIN: i32 = 8;
    pub const KIND: i32 = 100;
}

/// What the page asks of the layout it is in (what `Air.tv-key` answers).
pub(crate) mod then {
    pub const NOTHING: i32 = 0;
    /// Up from the first line: to the bar at the top.
    pub const UP: i32 = 1;
    /// Back from the front: the page is left.
    pub const LEAVE: i32 = 2;
    /// The keyboard, to type what to look for.
    pub const TYPE: i32 = 3;
}

/// The keys, as the layout tells them.
pub(crate) mod key {
    pub const UP: i32 = 0;
    pub const DOWN: i32 = 1;
    pub const LEFT: i32 = 2;
    pub const RIGHT: i32 = 3;
    pub const OK: i32 = 4;
    pub const BACK: i32 = 5;
}

/// Heights, in the TV's units: a 540th of the screen's.
const PLAYER_HIGH: f32 = 62.0;
const ACTS_HIGH: f32 = 44.0;
const EPISODE_HIGH: f32 = 76.0;
const WORDS_HIGH: f32 = 34.0;
const TITLE_HIGH: f32 = 28.0;
/// A tile is this much higher than it is wide: its name and a line.
const TILE_WORDS: f32 = 50.0;
const GAP: f32 = 8.0;
/// About as wide as a tile is: as many to a line as fit.
const TILE: f32 = 116.0;
/// A tile's picture stands in this far. The tiles go out as far over the lines' edges, so
/// that their pictures are in line with the words above them.
const PAD: f32 = 10.0;

#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Line {
    /// Tells it from the others while they come and go: the remote stays on it.
    key: String,
    kind: i32,
    title: SharedString,
    cards: Vec<SoundCard>,
    acts: Vec<SoundAct>,
    episode: EpisodeLine,
    height: f32,
}

impl Line {
    /// The columns the remote can be on. (The player's are its buttons' own numbers.)
    fn stops(&self, live: bool) -> Vec<i32> {
        match self.kind {
            // (As Crumpet Kit's `PlayerKeys` has them beside each other.)
            kind::PLAYER if live => vec![1, 3, 4, 5],
            kind::PLAYER => vec![0, 1, 2, 6, 4, 5],
            kind::ACTS => (0..self.acts.len() as i32).collect(),
            kind::TILES => (0..self.cards.len() as i32).collect(),
            kind::EPISODE => vec![0, 1],
            _ => Vec::new(),
        }
    }
}

/// Where the remote is: the line by its key, the place on it, and the tile that is there.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Spot {
    key: String,
    line: usize,
    column: i32,
    card: SharedString,
}

impl Spot {
    fn at(lines: &[Line], line: usize, column: i32) -> Spot {
        let there = &lines[line];
        let card = there.cards.get(column as usize).map(|card| card.id.clone()).unwrap_or_default();
        Spot { key: there.key.clone(), line, column, card }
    }

    /// Is something else there now than before, though no arrow was pressed?
    fn was_moved_from(&self, before: &Spot) -> bool {
        !before.key.is_empty() && (self.key != before.key || self.card != before.card)
    }
}

thread_local! {
    static LINES: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
    static SPOT: RefCell<Spot> = RefCell::default();
}

/// How many tiles are beside each other in this much room, and how wide each is.
fn tiles(room: f32) -> (usize, f32) {
    let room = room + 2.0 * PAD;
    let across = ((room + GAP) / (TILE + GAP)).floor().max(3.0);
    (across as usize, (room - GAP * (across - 1.0)) / across)
}

/// The spot on these lines that is nearest to this one: the same line wherever it is now,
/// else the one that took its place.
fn settled(spot: &Spot, lines: &[Line], live: bool) -> Spot {
    let can = |at: &usize| !lines[*at].stops(live).is_empty();
    let same = lines.iter().position(|line| line.key == spot.key).filter(can);
    let after = (spot.line.min(lines.len())..lines.len()).find(can);
    let line = same.or(after).or_else(|| (0..lines.len().min(spot.line)).rev().find(can));
    let Some(line) = line else { return Spot::default() };
    // (The tile it is on may be at another place in its row: what was just begun goes first.)
    let tile = lines[line].cards.iter().position(|card| !spot.card.is_empty() && card.id == spot.card);
    let to = tile.map_or(spot.column, |at| at as i32);
    let column = lines[line].stops(live).into_iter().min_by_key(|stop| (stop - to).abs()).unwrap_or(0);
    Spot::at(lines, line, column)
}

/// One line up or down. Nothing where there is none.
fn moved(spot: &Spot, lines: &[Line], live: bool, down: bool) -> Option<Spot> {
    let can = |at: &usize| !lines[*at].stops(live).is_empty();
    let line = match down {
        true => (spot.line + 1..lines.len()).find(can)?,
        false => (0..spot.line.min(lines.len())).rev().find(can)?,
    };
    let there = &lines[line];
    let stops = there.stops(live);
    // From tile to tile straight down; onto anything else, at its beginning. (The button
    // that plays is the player's.)
    let from = lines.get(spot.line).map(|line| line.kind);
    let column = match (from, there.kind) {
        (_, kind::PLAYER) => 1,
        (Some(kind::TILES), kind::TILES) | (Some(kind::EPISODE), kind::EPISODE) => spot.column,
        // On the one that is chosen.
        (_, kind::ACTS) => there.acts.iter().position(|act| act.on).unwrap_or(0) as i32,
        _ => 0,
    };
    let column = stops.iter().copied().min_by_key(|stop| (stop - column).abs()).unwrap_or(0);
    Some(Spot::at(lines, line, column))
}

/// How far the page is pushed up so that this line is whole on the screen, and some of the
/// next with it, moving no further than it must.
fn scrolled(lines: &[Line], at: usize, high: f32, before: f32) -> f32 {
    let top: f32 = lines.iter().take(at).map(|line| line.height).sum();
    let Some(line) = lines.get(at) else { return 0.0 };
    let whole: f32 = lines.iter().map(|line| line.height).sum();
    let below = lines.get(at + 1).map_or(0.0, |next| next.height.min(60.0));
    let least = top + line.height + below - high;
    before.clamp(least.min(top), top).clamp(0.0, (whole - high).max(0.0))
}

fn act(id: i32, text: SharedString, on: bool) -> SoundAct {
    SoundAct { id, text, on }
}

fn cards(of: &ModelRc<SoundCard>) -> Vec<SoundCard> {
    of.iter().collect()
}

/// The page as things are.
fn lines(air: &Air, room: f32) -> Vec<Line> {
    let (across, wide) = tiles(room);
    let mut lines = Vec::new();
    let acts = |key: &str, title: SharedString, acts: Vec<SoundAct>| Line {
        height: ACTS_HIGH + if title.is_empty() { 0.0 } else { TITLE_HIGH },
        key: key.to_string(),
        kind: kind::ACTS,
        title,
        acts,
        ..Default::default()
    };
    let words = |key: &str, title: SharedString| Line {
        key: key.to_string(),
        kind: kind::WORDS,
        title,
        height: WORDS_HIGH,
        ..Default::default()
    };
    if air.get_on().state != 0 {
        lines.push(Line { key: "player".into(), kind: kind::PLAYER, height: PLAYER_HIGH, ..Default::default() });
    }
    let typed = air.get_words();
    let search = act(act::SEARCH, if typed.is_empty() { l("Search") } else { typed.clone() }, !typed.is_empty());
    let of = air.get_view();
    let trouble = |key: &str, what: SharedString| {
        [
            words(&format!("{key}:words"), what),
            acts(key, SharedString::new(), vec![act(act::AGAIN, l("Try again"), false)]),
        ]
    };
    match of {
        view::FRONT => {
            let mut first = vec![search];
            if air.get_radio() {
                first.push(act(act::STATIONS, l("All stations"), false));
            }
            if air.get_podcasts() {
                first.push(act(act::PODCASTS, l("All podcasts"), false));
            }
            lines.push(acts("first", SharedString::new(), first));
            let mut row = |key: &str, title: &str, cards: Vec<SoundCard>| {
                if !cards.is_empty() {
                    let (key, title) = (key.to_string(), l(title));
                    let height = TITLE_HIGH + wide + TILE_WORDS;
                    lines.push(Line { key, kind: kind::TILES, title, cards, height, ..Default::default() });
                }
            };
            if typed.is_empty() {
                row("begun", "Go on listening", cards(&air.get_begun()));
                row("kept", "Your stations", cards(&air.get_kept_stations()));
                row("followed", "Podcasts you follow", cards(&air.get_followed()));
            }
            // (Switched off, what was there before is not there any more.)
            if air.get_radio() {
                row("stations", "Radio", cards(&air.get_stations()));
            }
            if air.get_podcasts() {
                row("shows", "Podcasts", cards(&air.get_shows()));
            }
            for (key, there, busy, said, none) in [
                ("radio", air.get_radio(), air.get_radio_busy(), air.get_radio_trouble(), "No station of that name"),
                (
                    "podcasts",
                    air.get_podcasts(),
                    air.get_podcasts_busy(),
                    air.get_podcasts_trouble(),
                    "No podcast of that name",
                ),
            ] {
                let empty = if key == "radio" { air.get_stations() } else { air.get_shows() }.row_count() == 0;
                if there && !said.is_empty() {
                    lines.extend(trouble(key, said));
                } else if there && !busy && empty && !typed.is_empty() {
                    lines.push(words(key, l(none)));
                }
            }
        }
        view::SHOW => {
            let show = air.get_show();
            let follow = l(if show.kept { "Following" } else { "Follow" });
            let mut first = vec![act(act::FOLLOW, follow, show.kept)];
            if !air.get_show_site().is_empty() {
                first.push(act(act::SITE, l("Website"), false));
            }
            lines.push(acts("first", SharedString::new(), first));
            if !air.get_trouble().is_empty() {
                lines.extend(trouble("again", air.get_trouble()));
            }
            lines.extend(air.get_episodes().iter().map(|episode| Line {
                key: format!("episode:{}", episode.id),
                kind: kind::EPISODE,
                episode,
                height: EPISODE_HIGH,
                ..Default::default()
            }));
            if air.get_more_episodes() {
                lines.push(acts("more", SharedString::new(), vec![act(act::MORE, l("Show more"), false)]));
            }
        }
        _ => {
            let mut first = vec![search];
            if !air.get_near_name().is_empty() && typed.is_empty() {
                let everywhere = if of == view::RADIO { "Every country" } else { "Every language" };
                first.push(act(act::NEAR, air.get_near_name(), air.get_near()));
                first.push(act(act::EVERYWHERE, l(everywhere), !air.get_near()));
            }
            lines.push(acts("first", SharedString::new(), first));
            let chosen = air.get_kind();
            let names = air.get_kinds();
            let kinds =
                names.iter().enumerate().map(|(at, name)| act(act::KIND + at as i32, name, at as i32 == chosen));
            lines.push(acts("kinds", SharedString::new(), kinds.collect()));
            for (at, some) in cards(&air.get_found()).chunks(across).enumerate() {
                lines.push(Line {
                    key: format!("found:{at}"),
                    kind: kind::TILES,
                    cards: some.to_vec(),
                    height: wide + TILE_WORDS,
                    ..Default::default()
                });
            }
            if !air.get_trouble().is_empty() {
                lines.extend(trouble("again", air.get_trouble()));
            } else if !air.get_busy() && air.get_found().row_count() == 0 {
                let none = if of == view::RADIO { "No station of that name" } else { "No podcast of that name" };
                lines.push(words("none", l(none)));
            } else if !air.get_busy() && air.get_more() {
                lines.push(acts("more", SharedString::new(), vec![act(act::MORE, l("Show more"), false)]));
            }
        }
    }
    lines
}

/// Show these cards or buttons: in the model that is there, where it has as many.
fn within<T: Clone + PartialEq + 'static>(there: Option<ModelRc<T>>, rows: Vec<T>) -> ModelRc<T> {
    match there.filter(|there| there.row_count() == rows.len()) {
        Some(there) => {
            for (at, row) in rows.into_iter().enumerate() {
                if there.row_data(at).as_ref() != Some(&row) {
                    there.set_row_data(at, row);
                }
            }
            there
        }
        None => ModelRc::new(VecModel::from(rows)),
    }
}

impl App {
    /// Lay the page out as things are now. What did not change is not drawn anew.
    pub(crate) fn show_tv_air(&self, ui: &AppWindow) {
        let air = ui.global::<Air>();
        if !air.get_tv() {
            return;
        }
        let new = lines(&air, air.get_tv_room());
        let there = air.get_tv_lines();
        let mut top = 0.0;
        let rows: Vec<TvAirLine> = new
            .iter()
            .enumerate()
            .map(|(at, line)| {
                let before = there.row_data(at).filter(|before| before.kind == line.kind);
                let row = TvAirLine {
                    kind: line.kind,
                    title: line.title.clone(),
                    cards: within(before.as_ref().map(|before| before.cards.clone()), line.cards.clone()),
                    acts: within(before.as_ref().map(|before| before.acts.clone()), line.acts.clone()),
                    episode: line.episode.clone(),
                    top,
                    height: line.height,
                };
                top += line.height;
                row
            })
            .collect();
        let made = within(Some(there.clone()), rows);
        if made != there {
            air.set_tv_lines(made);
        }
        air.set_tv_tile(tiles(air.get_tv_room()).1);
        let live = air.get_on().live;
        LINES.with(|lines| *lines.borrow_mut() = new);
        let before = SPOT.with(|spot| spot.borrow().clone());
        self.stand(&air, |spot, lines| Some(settled(spot, lines, live)));
        if SPOT.with(|spot| spot.borrow().was_moved_from(&before)) {
            air.set_tv_moved(air.get_tv_moved() + 1);
        }
    }

    /// Put the remote somewhere, and say what is there. False where there is nowhere to go.
    fn stand(&self, air: &Air, to: impl FnOnce(&Spot, &[Line]) -> Option<Spot>) -> bool {
        let there = LINES.with(|lines| {
            let lines = lines.borrow();
            let spot = SPOT.with(|spot| to(&spot.borrow(), &lines))?;
            let scroll = scrolled(&lines, spot.line, air.get_tv_high(), air.get_tv_scroll());
            let card = lines.get(spot.line).and_then(|line| line.cards.get(spot.column as usize)).cloned();
            let episode = lines.get(spot.line).map(|line| line.episode.clone()).filter(|one| !one.id.is_empty());
            Some((spot, scroll, card, episode))
        });
        let Some((spot, scroll, card, episode)) = there else { return false };
        air.set_tv_line(spot.line as i32);
        air.set_tv_column(spot.column);
        air.set_tv_scroll(scroll);
        // What the side of the page says: of the tile or the episode, else of the show.
        let of_show = air.get_view() == view::SHOW;
        let (seen, about) = match (card, episode) {
            (Some(card), _) => {
                let about = self.about_card(&card);
                (card, about)
            }
            (None, Some(one)) => (SoundCard { name: one.name, line: one.line, kind: 2, ..air.get_show() }, one.about),
            (None, None) if of_show => (air.get_show(), air.get_show_about()),
            _ => Default::default(),
        };
        air.set_tv_seen(seen);
        air.set_tv_about(about);
        SPOT.with(|there| *there.borrow_mut() = spot);
        true
    }

    /// The page is opened: from the top, or on the buttons of what is on.
    pub(crate) fn open_tv_air(self: &Arc<Self>, ui: &AppWindow, on_player: bool) {
        let air = ui.global::<Air>();
        air.set_tv(true);
        SPOT.with(|spot| *spot.borrow_mut() = Spot::default());
        if on_player {
            // (The front is laid out anew: Family mode, the country or the language may be
            // another than when it was last open.)
            self.show_listening(ui, view::FRONT);
            self.show_sound(ui);
            SPOT.with(|spot| *spot.borrow_mut() = Spot { key: "player".into(), column: 1, ..Spot::default() });
            self.show_tv_air(ui);
            return;
        }
        air.set_words(SharedString::new());
        self.show_listening(ui, view::FRONT);
        // (Not on the buttons of what is on: whoever opens the page looks for something.)
        SPOT.with(|spot| *spot.borrow_mut() = Spot { key: "first".into(), ..Spot::default() });
        self.show_tv_air(ui);
    }

    /// A key of the remote on the page. Answers what is left to the layout ([`then`]).
    pub(crate) fn tv_air_key(self: &Arc<Self>, ui: &AppWindow, pressed: i32) -> i32 {
        let air = ui.global::<Air>();
        let live = air.get_on().live;
        match pressed {
            key::UP | key::DOWN => {
                let went = self.stand(&air, |spot, lines| moved(spot, lines, live, pressed == key::DOWN));
                if !went && pressed == key::UP {
                    return then::UP;
                }
            }
            key::LEFT | key::RIGHT => {
                self.stand(&air, |spot, lines| {
                    let stops = lines.get(spot.line)?.stops(live);
                    let at = stops.iter().position(|stop| *stop == spot.column)?;
                    let to = if pressed == key::RIGHT { at + 1 } else { at.checked_sub(1)? };
                    Some(Spot::at(lines, spot.line, *stops.get(to)?))
                });
            }
            key::OK => return self.tv_air_press(ui),
            key::BACK => {
                let of = air.get_view();
                if of != view::SHOW && !air.get_words().is_empty() {
                    air.set_words(SharedString::new());
                    self.look_for_sound(ui, false);
                } else if of == view::FRONT {
                    air.set_tv(false);
                    return then::LEAVE;
                } else {
                    // On what it was opened from, where that is still there.
                    let show = air.get_show().id;
                    self.listening_back(ui);
                    self.show_tv_air(ui);
                    self.stand(&air, |_, lines| {
                        let place =
                            |line: &Line| line.cards.iter().position(|card| card.id == show && of == view::SHOW);
                        let found = lines.iter().enumerate().find_map(|(at, line)| Some((at, place(line)?)));
                        let (line, column) = match found {
                            Some(found) => found,
                            None => (lines.iter().position(|line| line.key == "first")?, 0),
                        };
                        Some(Spot::at(lines, line, column as i32))
                    });
                }
            }
            _ => {}
        }
        then::NOTHING
    }

    /// A tile, a button or an episode was touched, or pressed by a screen reader.
    pub(crate) fn tv_air_touch(self: &Arc<Self>, ui: &AppWindow, line: i32, column: i32) -> i32 {
        let air = ui.global::<Air>();
        self.stand(&air, |_, lines| {
            let line = usize::try_from(line).ok().filter(|line| *line < lines.len())?;
            Some(Spot::at(lines, line, column))
        });
        self.tv_air_press(ui)
    }

    fn tv_air_press(self: &Arc<Self>, ui: &AppWindow) -> i32 {
        let air = ui.global::<Air>();
        let spot = SPOT.with(|spot| spot.borrow().clone());
        let Some(line) = LINES.with(|lines| lines.borrow().get(spot.line).cloned()) else { return then::NOTHING };
        match line.kind {
            kind::PLAYER => match spot.column {
                0 => self.skip_sound(ui, -15),
                1 => self.toggle_sound(ui),
                2 => self.skip_sound(ui, 30),
                3 => self.keep_sound(ui),
                4 => self.sound_elsewhere(ui),
                6 => self.show_sound(ui),
                _ => self.stop_sound(ui),
            },
            kind::TILES => {
                if let Some(card) = line.cards.get(spot.column as usize) {
                    self.pick_sound(ui, card);
                    if air.get_view() == view::SHOW {
                        self.stand_first(&air);
                    }
                }
            }
            kind::EPISODE if spot.column == 0 => self.play_episode(ui, &line.episode.id),
            kind::EPISODE => self.mark_episode(ui, &line.episode.id, !line.episode.heard),
            kind::ACTS => {
                let Some(pressed) = line.acts.get(spot.column as usize) else { return then::NOTHING };
                match pressed.id {
                    act::SEARCH => return then::TYPE,
                    act::STATIONS | act::PODCASTS => {
                        let to = if pressed.id == act::STATIONS { view::RADIO } else { view::PODCASTS };
                        self.show_listening(ui, to);
                        self.stand_first(&air);
                    }
                    act::NEAR | act::EVERYWHERE => {
                        air.set_near(pressed.id == act::NEAR);
                        self.look_for_sound(ui, false);
                    }
                    act::FOLLOW => self.follow_show(ui),
                    act::SITE => ui.global::<crate::Store>().invoke_open_url(air.get_show_site()),
                    act::MORE => self.more_sound(ui),
                    act::AGAIN => self.look_for_sound(ui, false),
                    kind => {
                        air.set_kind(kind - act::KIND);
                        self.look_for_sound(ui, false);
                    }
                }
            }
            _ => {}
        }
        self.show_tv_air(ui);
        then::NOTHING
    }

    /// Another page of it was opened: on its first buttons, not on what is on.
    fn stand_first(&self, air: &Air) {
        self.stand(air, |_, lines| {
            let line = lines.iter().position(|line| line.key == "first")?;
            Some(Spot::at(lines, line, 0))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles_of(key: &str, many: usize) -> Line {
        let cards = vec![SoundCard::default(); many];
        Line { key: key.into(), kind: kind::TILES, cards, height: 100.0, ..Default::default() }
    }

    fn page() -> Vec<Line> {
        let acts = vec![act(0, "a".into(), false), act(1, "b".into(), true)];
        vec![
            Line { key: "player".into(), kind: kind::PLAYER, height: 60.0, ..Default::default() },
            Line { key: "first".into(), kind: kind::ACTS, acts, height: 40.0, ..Default::default() },
            Line { key: "said".into(), kind: kind::WORDS, height: 30.0, ..Default::default() },
            tiles_of("found:0", 5),
            tiles_of("found:1", 2),
        ]
    }

    fn spot(key: &str, line: usize, column: i32) -> Spot {
        Spot { key: key.into(), line, column, ..Spot::default() }
    }

    #[test]
    fn the_remote_steps_over_what_is_only_said_and_onto_what_is_nearest() {
        let page = page();
        let down = |from: &Spot| moved(from, &page, true, true);
        let up = |from: &Spot| moved(from, &page, true, false);
        // Onto the button that is chosen; over the words; straight down, or to the last.
        assert_eq!(down(&spot("player", 0, 5)), Some(spot("first", 1, 1)));
        assert_eq!(down(&spot("first", 1, 1)), Some(spot("found:0", 3, 0)));
        assert_eq!(down(&spot("found:0", 3, 4)), Some(spot("found:1", 4, 1)));
        assert_eq!(down(&spot("found:1", 4, 0)), None);
        // A station's player has no button to go back; the one that plays comes first.
        assert_eq!(up(&spot("first", 1, 0)), Some(spot("player", 0, 1)));
        assert_eq!(up(&spot("player", 0, 1)), None);
    }

    #[test]
    fn the_remote_stays_on_its_line_as_others_come_and_go() {
        let page = page();
        assert_eq!(settled(&spot("found:0", 2, 3), &page, false), spot("found:0", 3, 3));
        // It is gone: what took its place, else the last there is.
        assert_eq!(settled(&spot("begun", 2, 9), &page, false), spot("found:0", 3, 4));
        assert_eq!(settled(&spot("begun", 9, 0), &page, false), spot("found:1", 4, 0));
        assert_eq!(settled(&spot("begun", 9, 0), &[], false), Spot::default());
    }

    #[test]
    fn the_remote_stays_on_its_tile_and_says_when_it_could_not() {
        let named = |ids: &[&str]| {
            let cards = ids.iter().map(|id| SoundCard { id: (*id).into(), ..SoundCard::default() }).collect();
            vec![Line { cards, ..tiles_of("begun", 0) }]
        };
        let on_second = Spot::at(&named(&["a", "b", "c"]), 0, 1);
        // It was played, and leads its row now.
        let after = settled(&on_second, &named(&["b", "a", "c"]), false);
        assert_eq!((after.column, after.was_moved_from(&on_second)), (0, false));
        // It is gone, and another one is there.
        let after = settled(&on_second, &named(&["a", "c"]), false);
        assert_eq!((after.column, after.was_moved_from(&on_second)), (1, true));
        assert!(!on_second.was_moved_from(&Spot::default()), "the page was only opened");
    }

    #[test]
    fn the_page_moves_no_further_than_it_must() {
        let lines: Vec<Line> = (0..6).map(|n| tiles_of(&n.to_string(), 1)).collect();
        assert_eq!(scrolled(&lines, 0, 250.0, 0.0), 0.0);
        // The third line, and the top of the one after it.
        assert_eq!(scrolled(&lines, 2, 250.0, 0.0), 110.0);
        // Up again: only once the line would be cut off.
        assert_eq!(scrolled(&lines, 1, 250.0, 110.0), 100.0);
        // Never past the end.
        assert_eq!(scrolled(&lines, 5, 250.0, 0.0), 350.0);
    }

    #[test]
    fn as_many_tiles_as_fit_fill_the_line() {
        let (across, wide) = tiles(612.0);
        assert_eq!(across, 5);
        assert!((wide * 5.0 + GAP * 4.0 - 2.0 * PAD - 612.0).abs() < 0.01);
        assert_eq!(tiles(100.0).0, 3);
    }
}
