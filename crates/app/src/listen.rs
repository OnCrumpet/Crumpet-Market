//! Radio and podcasts: what the tab Music shows, and what is playing, in the bar along the
//! bottom of every page (on a TV, on a page of their own).
//!
//! Where stations and shows come from, what was kept of them and the player itself are
//! Crumpet Fetch's (`crumpet_fetch::listen`, `crumpet_fetch_listen`); this shows them.

use crate::cards::tint_for;
use crate::gate::{AfterPlainHttp, Guarded};
use crate::text::{initials, l};
use crate::{Air, App, AppWindow, EpisodeLine, PluginRow, Shell, SoundCard, Store};
use crumpet_fetch::library::now_unix;
use crumpet_fetch::listen::feed::{self, Episode, Feed};
use crumpet_fetch::listen::kept::Kept;
use crumpet_fetch::listen::podcasts::{self, List, Show};
use crumpet_fetch::listen::radio::{self, Station};
use crumpet_fetch::listen::{Ask, PODCASTS, RADIO};
use crumpet_fetch::model::{age_label, date_from_unix};
use crumpet_fetch::Error;
use crumpet_fetch_listen::{Do, Found, From, Is, Item, Now, Player};
use crumpet_kit::ui::SoundOn;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// The tab of the home page they are under (`Store.home-tab`).
pub(crate) const TAB: i32 = 4;

/// What is shown of them (`Air.view`).
pub(crate) mod view {
    pub const FRONT: i32 = 0;
    pub const RADIO: i32 = 1;
    pub const PODCASTS: i32 = 2;
    /// One show, with its episodes.
    pub const SHOW: i32 = 3;
}

/// What they are on the page of plugins.
pub(crate) const PLUGINS: [&str; 2] = [RADIO, PODCASTS];

/// How many of each the front has: two rows on a wide window.
const FRONT_HAS: usize = 16;
/// Shows added to a list, and episodes to a show's page, each time.
const AT_ONCE: usize = 48;
const EPISODES_AT_ONCE: usize = 30;

/// How far an episode has come is written down this often while it plays.
const WRITTEN_EVERY: Duration = Duration::from_secs(15);

/// The list of podcasts is made anew once a week: an app that is never closed reads it again
/// after this long.
const LIST_KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// Pictures come from as many places as there are stations: a few at a time. One that did
/// not come is asked for again after a while.
const PICTURE_AGAIN: Duration = Duration::from_secs(10 * 60);
const PICTURES_AT_ONCE: usize = 6;
/// As many pictures are kept decoded, 160 KB each.
const PICTURES_KEPT: usize = 300;

/// What a [`Player`] is told by, for a test's stand-in.
pub type Tells = Box<dyn FnMut(Now) + Send>;
pub type Plays = Arc<dyn Fn(Tells) -> Box<dyn Fn(Do) + Send> + Send + Sync>;

/// What is on.
#[derive(Clone, PartialEq, Debug)]
enum On {
    Station(Station),
    Episode(Show, Episode),
}

impl On {
    fn address(&self) -> &str {
        match self {
            On::Station(station) => &station.address,
            On::Episode(_, episode) => &episode.address,
        }
    }
}

/// How the player is told what to do.
type Told = Box<dyn Fn(Do) + Send>;

#[derive(Default)]
pub(crate) struct Listening {
    /// Another in place of the real player. For tests.
    plays: Option<Plays>,
    player: Mutex<Option<Told>>,
    on: Mutex<Option<On>>,
    /// Where it comes from: what another player is handed.
    from: Mutex<Option<From>>,
    /// The last the player said, and when how far it is was last written down.
    now: Mutex<Option<Now>>,
    written: Mutex<Option<Instant>>,
    /// Where the person went to in it, until it is heard there.
    sought: Mutex<Option<f64>>,
    /// They said themselves whether it was heard: how far it is does not change that.
    marked: AtomicBool,
    /// That this device is full was said, and is not said again every few seconds.
    full: AtomicBool,
    /// Another player is to have it, once it is known where the sound is.
    elsewhere: AtomicBool,
    /// Counts up with each thing put on, as the player does (`Now::of`).
    played: AtomicU64,
    /// It was heard since it was put on.
    heard: AtomicBool,
    kept: Mutex<Kept>,
    /// When its file was last written, as this last saw it, and how long it was.
    stamp: Mutex<Option<(SystemTime, u64)>>,
    /// The list of podcasts, once it was needed, and since when.
    list: Mutex<Option<(Instant, Arc<List>)>>,
    /// What is on screen, to be played or opened by its id.
    stations: Mutex<HashMap<String, Station>>,
    shows: Mutex<HashMap<String, Show>>,
    feed: Mutex<Option<Feed>>,
    /// Counts up with each question: an answer to an earlier one is late.
    front_turn: AtomicU64,
    look_turn: AtomicU64,
    /// Where the whole list goes on: the next page of stations, or so many shows on.
    look_next: AtomicUsize,
    /// The front was filled for this language, country and family mode.
    front_for: Mutex<Option<String>>,
    pictures: Mutex<Pictures>,
}

#[derive(Default)]
struct Pictures {
    wanted: VecDeque<String>,
    /// Being fetched, or not to be had, and since when.
    asked: HashMap<String, Instant>,
    under_way: usize,
}

thread_local! {
    /// The pictures that have come, by address.
    static PICTURES: RefCell<HashMap<String, slint::Image>> = RefCell::default();
}

impl Listening {
    pub(crate) fn told_to(plays: Option<Plays>) -> Listening {
        Listening { plays, ..Listening::default() }
    }

    fn is_on(&self, plugin: &str) -> bool {
        self.kept.lock().unwrap().is_on(plugin)
    }

    /// Is something heard just now, or about to be?
    pub(crate) fn sounds(&self) -> bool {
        self.now.lock().unwrap().as_ref().is_some_and(|now| matches!(now.is, Is::Coming | Is::Playing))
    }
}

/// "1:02:03" or "12:40".
fn clock(seconds: f64) -> String {
    let seconds = if seconds.is_finite() { seconds.max(0.0) as u64 } else { 0 };
    match (seconds / 3600, seconds % 3600 / 60, seconds % 60) {
        (0, minutes, seconds) => format!("{minutes}:{seconds:02}"),
        (hours, minutes, seconds) => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

fn list<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// An episode by its show and its own name for itself, which is only its own there.
fn id_of(show: &Show, episode: &Episode) -> String {
    format!("{}\u{1f}{}", show.feed, episode.id)
}

/// What to do about another player.
#[derive(Debug, PartialEq)]
enum Handing {
    /// It gets this.
    Over(String),
    /// Where the sound is, is not known yet, and is found out first.
    Later,
    /// It could come over a connection that is not encrypted: the person is asked.
    Asked,
}

/// Another player is handed the sound itself where it was found, not a list or a page that
/// only leads to it: it asks nobody, and follows whatever is in there. So what was not looked
/// into here (or what has such an address in it) is handed on once the person `agreed`.
fn handing(found: Option<Found>, is: Is, address: &str, agreed: bool) -> Handing {
    match found {
        Some(found) if agreed || !found.plain_within => Handing::Over(found.address),
        None if agreed => Handing::Over(address.to_string()),
        None if matches!(is, Is::Coming | Is::Paused) => Handing::Later,
        _ => Handing::Asked,
    }
}

/// The kinds to narrow a list by, "All" first.
fn kinds(of: i32) -> Vec<SharedString> {
    let names: Vec<&str> = match of {
        view::RADIO => radio::KINDS.iter().map(|(_, name)| *name).collect(),
        view::PODCASTS => podcasts::KINDS.iter().map(|(_, name)| *name).collect(),
        _ => return Vec::new(),
    };
    std::iter::once("All").chain(names).map(l).collect()
}

fn dressed(name: &str, seed: &str, picture: &Option<String>) -> SoundCard {
    SoundCard {
        name: name.into(),
        initials: initials(name).into(),
        tint: tint_for(&format!("x:{seed}")), // (not shown)
        art: picture.as_deref().unwrap_or_default().into(),
        picture: picture.as_deref().map(picture_of).unwrap_or_default(),
        ..Default::default()
    }
}

fn picture_of(address: &str) -> slint::Image {
    PICTURES.with(|pictures| pictures.borrow().get(address).cloned()).unwrap_or_default()
}

/// What a show says, as one paragraph: its page has room for a few lines, and none for gaps.
fn in_short(about: &str) -> SharedString {
    crumpet_fetch::listen::line(about, 1200).into()
}

/// What a station says of itself in a line: what it plays, and where it is.
fn about_station(station: &Station) -> String {
    let country = crumpet_fetch::region::countries().iter().find(|(code, _)| *code == station.country);
    let country = country.map(|(_, name)| crate::i18n::tr(name));
    let tag = station.tags.first().map(|tag| match radio::KINDS.iter().find(|(word, _)| word == tag) {
        Some((_, name)) => crate::i18n::tr(name),
        None => tag.clone(),
    });
    tag.into_iter().chain(country).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  ·  ")
}

impl App {
    /// Where what was kept is: beside the library every Crumpet app has.
    fn kept_file(&self) -> PathBuf {
        Kept::file(&self.state_path.library)
    }

    /// Read what was kept: as Crumpet Market starts, and as the tab is opened.
    pub(crate) fn read_listening(&self, ui: &AppWindow) {
        self.has_kept(ui, Kept::read(&self.kept_file()));
    }

    /// Take in what another Crumpet app switched on or off meanwhile. Costs one look at the
    /// file's date where nothing changed.
    pub(crate) fn look_at_listening(self: &Arc<Self>, ui: &AppWindow) {
        let stamp = std::fs::metadata(self.kept_file()).ok().and_then(|file| Some((file.modified().ok()?, file.len())));
        if std::mem::replace(&mut *self.listening.stamp.lock().unwrap(), stamp) == stamp {
            return;
        }
        let before = PLUGINS.map(|id| self.listening.is_on(id));
        self.read_listening(ui);
        if before != PLUGINS.map(|id| self.listening.is_on(id)) {
            self.listening_switched(ui);
        }
    }

    fn has_kept(&self, ui: &AppWindow, kept: Kept) {
        if let Some(aside) = &kept.set_aside {
            self.toast(ui, &format!("What you saved of radio and podcasts could not be read, so it starts afresh. The old file is kept as {}.", aside.display()), true);
        }
        *self.listening.kept.lock().unwrap() = kept;
    }

    /// Change what is kept, and write it down.
    fn keep_listening(&self, ui: &AppWindow, change: impl FnOnce(&mut Kept)) {
        match Kept::change(&self.kept_file(), change) {
            Ok(kept) => self.has_kept(ui, kept),
            Err(e) => self.cannot_save(ui, &e),
        }
    }

    fn cannot_save(&self, ui: &AppWindow, why: &Error) {
        self.toast(ui, &format!("Couldn't save your settings: {why}"), true);
    }

    /// Is there anything under the tab?
    pub(crate) fn listens(&self) -> bool {
        self.listening.is_on(RADIO) || self.listening.is_on(PODCASTS)
    }

    /// Where what is under the tab comes from, by name.
    pub(crate) fn listening_from(&self) -> String {
        let places = [(RADIO, "Radio Browser"), (PODCASTS, "Podcast Index")]; // (not shown)
        let on: Vec<&str> = places.iter().filter(|(id, _)| self.listening.is_on(id)).map(|(_, name)| *name).collect();
        on.join(", ")
    }

    fn listen_ask(&self) -> Ask {
        let settings = self.state.lock().unwrap().settings.clone();
        Ask {
            language: crate::i18n::language().to_string(),
            country: self.country(),
            policy: settings.family().policy(),
            cache: self.dirs.cache.join("listen"), // (not shown)
        }
    }

    // ---- what is on screen ----

    fn station_card(&self, station: &Station) -> SoundCard {
        self.listening.stations.lock().unwrap().insert(station.id.clone(), station.clone());
        SoundCard {
            id: station.id.as_str().into(),
            kind: 0,
            line: about_station(station).into(),
            kept: self.listening.kept.lock().unwrap().has_station(&station.id),
            on: self.is_what_is_on(&station.id),
            ..dressed(&station.name, &station.id, &station.picture)
        }
    }

    fn show_card(&self, show: &Show) -> SoundCard {
        self.listening.shows.lock().unwrap().insert(show.feed.clone(), show.clone());
        SoundCard {
            id: show.feed.as_str().into(),
            kind: 1,
            line: show.author.as_str().into(),
            kept: self.listening.kept.lock().unwrap().follows(&show.feed),
            on: self.is_what_is_on(&show.feed),
            ..dressed(&show.title, &show.feed, &show.picture)
        }
    }

    /// More of it than its tile has room for.
    pub(crate) fn about_card(&self, card: &SoundCard) -> SharedString {
        let about = match card.kind {
            1 => self.listening.shows.lock().unwrap().get(card.id.as_str()).map(|show| show.about.clone()),
            2 => {
                let kept = self.listening.kept.lock().unwrap();
                let one = kept.episodes.iter().find(|one| id_of(&one.show, &one.episode) == card.id.as_str());
                one.map(|one| one.episode.about.clone())
            }
            _ => None,
        };
        in_short(&about.unwrap_or_default())
    }

    /// Is this station on, or an episode of this show?
    fn is_what_is_on(&self, id: &str) -> bool {
        match &*self.listening.on.lock().unwrap() {
            Some(On::Station(station)) => station.id == id,
            Some(On::Episode(show, episode)) => show.feed == id || id_of(show, episode) == id,
            None => false,
        }
    }

    /// What the person has kept, and what is listened to most.
    fn show_front(self: &Arc<Self>, ui: &AppWindow) {
        let air = ui.global::<Air>();
        let ask = self.listen_ask();
        let (has_radio, has_podcasts) = (self.listening.is_on(RADIO), self.listening.is_on(PODCASTS));
        air.set_radio(has_radio);
        air.set_podcasts(has_podcasts);
        if !has_radio {
            air.set_stations(ModelRc::default());
        }
        if !has_podcasts {
            air.set_shows(ModelRc::default());
        }
        self.show_own(ui, &ask);
        let words = air.get_words().trim().to_string();
        let state = format!("{ask:?} {words} {has_radio} {has_podcasts}"); // (not shown)
        if self.listening.front_for.lock().unwrap().replace(state.clone()) == Some(state) {
            return self.mark_cards(ui);
        }
        let turn = self.listening.front_turn.fetch_add(1, Ordering::SeqCst) + 1;
        let late = move |app: &App| app.listening.front_turn.load(Ordering::SeqCst) != turn;
        air.set_radio_busy(has_radio);
        air.set_radio_trouble(SharedString::new());
        air.set_podcasts_busy(has_podcasts);
        air.set_podcasts_trouble(SharedString::new());
        if has_radio {
            let (ask, words) = (ask.clone(), words.clone());
            self.job(
                move |app| {
                    let http = app.catalog().http();
                    let everywhere = radio::Wanted { words: words.clone(), ..Default::default() };
                    if !words.is_empty() || ask.country.is_empty() {
                        return radio::stations(http.as_ref(), &ask, &everywhere);
                    }
                    let near = radio::Wanted { country: Some(ask.country.clone()), ..Default::default() };
                    let mut page = radio::stations(http.as_ref(), &ask, &near)?;
                    // (Few countries have so few that a row is not filled.)
                    if page.stations.len() < FRONT_HAS / 2 {
                        let more = radio::stations(http.as_ref(), &ask, &everywhere)?.stations;
                        let had: Vec<String> = page.stations.iter().map(|station| station.id.clone()).collect();
                        page.stations.extend(more.into_iter().filter(|station| !had.contains(&station.id)));
                    }
                    Ok(page)
                },
                move |app, ui, found| {
                    if late(app) {
                        return;
                    }
                    let air = ui.global::<Air>();
                    air.set_radio_busy(false);
                    match found {
                        Ok(page) => {
                            let cards = page.stations.iter().take(FRONT_HAS).map(|one| app.station_card(one));
                            air.set_stations(list(cards.collect()));
                        }
                        Err(e) => {
                            air.set_stations(ModelRc::default());
                            air.set_radio_trouble(l(e.to_string()));
                            app.listening.front_for.lock().unwrap().take();
                        }
                    }
                    app.fetch_sound_pictures(ui);
                },
            );
        }
        if has_podcasts {
            self.job(
                move |app| {
                    let list = app.podcast_list()?;
                    let near = look_among(&list, &ask, &words, None, true, 0, FRONT_HAS).0;
                    // (Few languages have none.)
                    Ok(match near.is_empty() {
                        true => look_among(&list, &ask, &words, None, false, 0, FRONT_HAS).0,
                        false => near,
                    })
                },
                move |app, ui, found: crumpet_fetch::Result<Vec<Show>>| {
                    if late(app) {
                        return;
                    }
                    let air = ui.global::<Air>();
                    air.set_podcasts_busy(false);
                    match found {
                        Ok(shows) => air.set_shows(list(shows.iter().map(|show| app.show_card(show)).collect())),
                        Err(e) => {
                            air.set_shows(ModelRc::default());
                            air.set_podcasts_trouble(l(e.to_string()));
                            app.listening.front_for.lock().unwrap().take();
                        }
                    }
                    app.fetch_sound_pictures(ui);
                },
            );
        }
    }

    /// The rows of what the person has kept and begun.
    fn show_own(self: &Arc<Self>, ui: &AppWindow, ask: &Ask) {
        let air = ui.global::<Air>();
        let kept = self.listening.kept.lock().unwrap().clone();
        let (mut begun, mut stations, mut shows) = (Vec::new(), Vec::new(), Vec::new());
        if air.get_podcasts() {
            begun.extend(kept.to_go_on_with(ask).take(FRONT_HAS).map(|one| {
                let left = crate::preview::hours((one.seconds - one.at).max(60.0) as u64);
                SoundCard {
                    id: id_of(&one.show, &one.episode).into(),
                    kind: 2,
                    line: match left {
                        Some(left) if one.seconds > one.at => l(format!("{left} left")),
                        _ => one.show.title.as_str().into(),
                    },
                    on: self.is_what_is_on(&id_of(&one.show, &one.episode)),
                    ..dressed(
                        &one.episode.title,
                        &one.show.feed,
                        &one.episode.picture.clone().or_else(|| one.show.picture.clone()),
                    )
                }
            }));
            shows
                .extend(kept.shows.iter().filter(|show| !podcasts::hidden(ask, show)).map(|show| self.show_card(show)));
        }
        if air.get_radio() {
            let seen = kept.stations.iter().filter(|station| !radio::hidden(ask, station));
            stations.extend(seen.map(|station| self.station_card(station)));
        }
        put(&air.get_begun(), begun, |rows| air.set_begun(rows));
        put(&air.get_kept_stations(), stations, |rows| air.set_kept_stations(rows));
        put(&air.get_followed(), shows, |rows| air.set_followed(rows));
        self.fetch_sound_pictures(ui);
    }

    /// Family mode was switched on or off, here or in another Crumpet app: what is shown and
    /// what plays go by it at once.
    pub(crate) fn listening_may_be_shown(self: &Arc<Self>, ui: &AppWindow) {
        let ask = self.listen_ask();
        let hidden = match &*self.listening.on.lock().unwrap() {
            Some(On::Station(station)) => radio::hidden(&ask, station),
            Some(On::Episode(show, episode)) => podcasts::hidden_episode(&ask, show, episode),
            None => false,
        };
        if hidden {
            self.stop_sound(ui);
        }
        // (At once, not when the new answers come: those can take long, and a tile that is
        // still there can be pressed.)
        self.near_changed(ui);
    }

    /// Is the page of them open, or the tab?
    fn listening_in_view(&self, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        match store.get_shell() == Shell::Tv {
            true => ui.global::<Air>().get_tv(),
            false => store.get_home_tab() == TAB,
        }
    }

    /// Lay the front out again where it was put away and is in view now: after the layout
    /// was changed, or as a TV's page comes back from under an app's.
    pub(crate) fn listening_if_due(self: &Arc<Self>, ui: &AppWindow) {
        let due = self.listening.front_for.lock().unwrap().is_none();
        if due && ui.global::<Air>().get_view() == view::FRONT && self.listening_in_view(ui) {
            self.show_front(ui);
        }
    }

    /// Forget what the page listed, and do not wait for what was asked for it.
    fn put_listening_away(&self, ui: &AppWindow) {
        let air = ui.global::<Air>();
        self.listening.front_turn.fetch_add(1, Ordering::SeqCst);
        self.listening.look_turn.fetch_add(1, Ordering::SeqCst);
        self.listening.front_for.lock().unwrap().take();
        air.set_view(view::FRONT);
        air.set_from(view::FRONT);
        for busy in [Air::set_radio_busy, Air::set_podcasts_busy, Air::set_busy] {
            busy(&air, false);
        }
        air.set_begun(ModelRc::default());
        air.set_kept_stations(ModelRc::default());
        air.set_followed(ModelRc::default());
        air.set_stations(ModelRc::default());
        air.set_shows(ModelRc::default());
        air.set_found(ModelRc::default());
        air.set_episodes(ModelRc::default());
        // (The show as well: its episodes are laid out again whenever the player has news.)
        self.listening.feed.lock().unwrap().take();
        air.set_show(SoundCard::default());
        air.set_show_about(SharedString::new());
        air.set_show_site(SharedString::new());
        air.set_more_episodes(false);
    }

    /// The country or the language was changed, or what may be shown: nothing of before is
    /// left. Where it is not in view it is made anew when it is opened: a remote steps through
    /// the whole list of countries, and nobody is asked at each of them.
    pub(crate) fn near_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.put_listening_away(ui);
        if self.listening_in_view(ui) {
            self.show_listening(ui, view::FRONT);
        }
    }

    /// The list of podcasts: from this device, or fetched where there is none or it is old.
    fn podcast_list(&self) -> crumpet_fetch::Result<Arc<List>> {
        if let Some((since, list)) = &*self.listening.list.lock().unwrap() {
            if since.elapsed() < LIST_KEPT {
                return Ok(list.clone());
            }
        }
        let file = self.dirs.cache.join("listen").join("podcasts.gz"); // (not shown)
        let http = self.catalog().http();
        let fetched = podcasts::fetch(http.as_ref(), podcasts::ADDRESS, &file, &mut |_, _| true);
        // (An old one does until there is a new one to be had.)
        let list = match List::open(&file) {
            Ok(list) => Arc::new(list),
            Err(e) => return Err(fetched.err().unwrap_or(e)),
        };
        *self.listening.list.lock().unwrap() = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// Go to the whole list of stations or of shows, or back to the front.
    pub(crate) fn show_listening(self: &Arc<Self>, ui: &AppWindow, to: i32) {
        let air = ui.global::<Air>();
        if to == view::SHOW {
            return;
        }
        air.set_view(to);
        air.set_from(view::FRONT);
        air.set_top_tick(air.get_top_tick() + 1);
        if to == view::FRONT {
            // (Another Crumpet app may have been listened with meanwhile.)
            self.read_listening(ui);
            return self.show_front(ui);
        }
        air.set_kind(0);
        air.set_near(true);
        air.set_kinds(list(kinds(to)));
        air.set_near_name(self.near_name(to));
        self.look_for_sound(ui, false);
    }

    /// The person's country, or their language's own name.
    fn near_name(&self, of: i32) -> SharedString {
        if of == view::RADIO {
            let country = self.country();
            let known = crumpet_fetch::region::countries().iter().find(|(code, _)| *code == country);
            return known.map(|(_, name)| l(name)).unwrap_or_default();
        }
        let language = crate::i18n::language();
        crumpet_kit::i18n::languages()
            .into_iter()
            .find(|(code, _)| *code == language)
            .map(|(_, name)| name.into())
            .unwrap_or_default()
    }

    /// One step back.
    pub(crate) fn listening_back(self: &Arc<Self>, ui: &AppWindow) {
        let air = ui.global::<Air>();
        let to = if air.get_view() == view::SHOW { air.get_from() } else { view::FRONT };
        self.listening.look_turn.fetch_add(1, Ordering::SeqCst);
        air.set_busy(false);
        // (What went wrong was on the page that is left.)
        air.set_trouble(SharedString::new());
        air.set_view(to);
        if to == view::FRONT {
            self.show_front(ui);
        } else if air.get_found().row_count() == 0 {
            // It was left before its answer came, which was then not waited for.
            self.look_for_sound(ui, false);
        } else {
            self.mark_cards(ui);
        }
    }

    /// Words were typed, a kind was chosen, or (`more`) what is shown is to go on.
    pub(crate) fn look_for_sound(self: &Arc<Self>, ui: &AppWindow, more: bool) {
        let air = ui.global::<Air>();
        let of = air.get_view();
        if of == view::FRONT {
            return self.show_front(ui);
        }
        if of == view::SHOW {
            // "Try again", where its episodes did not come.
            if !air.get_trouble().is_empty() {
                self.open_show(ui, &air.get_show().id);
            }
            return;
        }
        let from = if more { self.listening.look_next.load(Ordering::SeqCst) } else { 0 };
        let turn = self.listening.look_turn.fetch_add(1, Ordering::SeqCst) + 1;
        let words = air.get_words().trim().to_string();
        // (Whoever types a name means that one, wherever it is.)
        let near = air.get_near() && words.is_empty();
        let kind = usize::try_from(air.get_kind() - 1).ok();
        let ask = self.listen_ask();
        air.set_busy(true);
        air.set_trouble(SharedString::new());
        if !more {
            air.set_found(ModelRc::default());
            air.set_more(false);
        }
        self.show_tv_air(ui);
        self.job(
            move |app| -> crumpet_fetch::Result<(Vec<Station>, Vec<Show>, bool, usize)> {
                if of == view::RADIO {
                    let wanted = radio::Wanted {
                        words,
                        kind: kind.and_then(|kind| radio::KINDS.get(kind)).map(|(word, _)| word.to_string()),
                        country: near.then(|| ask.country.clone()).filter(|country| !country.is_empty()),
                        // (Not counted from what is shown: what cannot be played or is
                        // for adults was left out of that.)
                        page: from as u32,
                    };
                    let page = radio::stations(app.catalog().http().as_ref(), &ask, &wanted)?;
                    return Ok((page.stations, Vec::new(), page.more, from + 1));
                }
                let kind = kind.and_then(|kind| podcasts::KINDS.get(kind)).map(|(letter, _)| *letter);
                let (shows, more) = look_among(&*app.podcast_list()?, &ask, &words, kind, near, from, AT_ONCE);
                let next = from + shows.len();
                Ok((Vec::new(), shows, more, next))
            },
            move |app, ui, found| {
                if app.listening.look_turn.load(Ordering::SeqCst) != turn {
                    return;
                }
                let air = ui.global::<Air>();
                air.set_busy(false);
                match found {
                    Ok((stations, shows, goes_on, next)) => {
                        app.listening.look_next.store(next, Ordering::SeqCst);
                        let before = if more { air.get_found().iter().collect() } else { Vec::new() };
                        let had: std::collections::HashSet<SharedString> =
                            before.iter().map(|card: &SoundCard| card.id.clone()).collect();
                        let cards = stations.iter().map(|one| app.station_card(one));
                        let cards = cards.chain(shows.iter().map(|one| app.show_card(one)));
                        let new = cards.filter(|card| !had.contains(&card.id));
                        let all: Vec<SoundCard> = before.into_iter().chain(new.collect::<Vec<_>>()).collect();
                        air.set_found(list(all));
                        air.set_more(goes_on);
                    }
                    Err(e) => air.set_trouble(l(e.to_string())),
                }
                app.fetch_sound_pictures(ui);
            },
        );
    }

    /// More of the list that is open, or of a show's episodes.
    pub(crate) fn more_sound(self: &Arc<Self>, ui: &AppWindow) {
        let air = ui.global::<Air>();
        if air.get_view() == view::SHOW {
            let shown = air.get_episodes().row_count() + EPISODES_AT_ONCE;
            return self.show_episodes(ui, shown);
        }
        if !air.get_busy() {
            self.look_for_sound(ui, true);
        }
    }

    // ---- one show ----

    /// A tile was pressed.
    pub(crate) fn pick_sound(self: &Arc<Self>, ui: &AppWindow, card: &SoundCard) {
        match card.kind {
            0 => {
                let station = self.listening.stations.lock().unwrap().get(card.id.as_str()).cloned();
                if let Some(station) = station {
                    self.put_on(ui, On::Station(station), false);
                }
            }
            1 => self.open_show(ui, &card.id),
            _ => {
                let begun = self.listening.kept.lock().unwrap().episodes.clone();
                if let Some(one) = begun.into_iter().find(|one| id_of(&one.show, &one.episode) == card.id.as_str()) {
                    self.put_on(ui, On::Episode(one.show, one.episode), false);
                }
            }
        }
    }

    pub(crate) fn open_show(self: &Arc<Self>, ui: &AppWindow, feed: &str) {
        let known = self.listening.shows.lock().unwrap().get(feed).cloned();
        let known = known.unwrap_or_else(|| Show { feed: feed.to_string(), ..Show::default() });
        let air = ui.global::<Air>();
        if air.get_view() != view::SHOW {
            air.set_from(air.get_view());
        }
        air.set_view(view::SHOW);
        air.set_top_tick(air.get_top_tick() + 1);
        let page = Feed { about: known.about.clone(), show: known, ..Feed::default() };
        self.show_feed(ui, page);
        let turn = self.listening.look_turn.fetch_add(1, Ordering::SeqCst) + 1;
        air.set_busy(true);
        air.set_trouble(SharedString::new());
        let address = feed.to_string();
        self.job(
            move |app| feed::show(app.catalog().http().as_ref(), &address),
            move |app, ui, read| {
                if app.listening.look_turn.load(Ordering::SeqCst) != turn {
                    return;
                }
                let air = ui.global::<Air>();
                air.set_busy(false);
                match read {
                    Ok(feed) => app.show_feed(ui, feed),
                    Err(e) => air.set_trouble(l(e.to_string())),
                }
                app.fetch_sound_pictures(ui);
            },
        );
    }

    fn show_feed(&self, ui: &AppWindow, mut feed: Feed) {
        let ask = self.listen_ask();
        let Feed { show, episodes, .. } = &mut feed;
        episodes.retain(|episode| !podcasts::hidden_episode(&ask, show, episode));
        let air = ui.global::<Air>();
        air.set_show(self.show_card(&feed.show));
        air.set_show_about(in_short(&feed.about));
        air.set_show_site(feed.site.clone().unwrap_or_default().into());
        *self.listening.feed.lock().unwrap() = Some(feed);
        self.show_episodes(ui, EPISODES_AT_ONCE);
    }

    fn show_episodes(&self, ui: &AppWindow, most: usize) {
        self.put_episodes(&ui.global::<Air>(), most);
        // (Not in there: it asks what is kept and what is on as well, and would wait for ever
        // for what is held there.)
        self.show_tv_air(ui);
    }

    fn put_episodes(&self, air: &Air, most: usize) {
        let feed = self.listening.feed.lock().unwrap();
        let Some(feed) = &*feed else { return };
        let kept = self.listening.kept.lock().unwrap();
        let now = now_unix();
        let state = air.get_on().state;
        let line = |episode: &Episode| {
            let begun = kept.begun(&feed.show.feed, &episode.id);
            let seconds = begun.map(|one| one.seconds).filter(|long| *long > 0.0);
            let seconds = seconds.or(episode.seconds.map(f64::from)).unwrap_or(0.0);
            let at = begun.filter(|one| !one.heard && seconds > 0.0).map_or(0.0, |one| one.at / seconds);
            let day =
                episode.published.map(|then| l(age_label(&date_from_unix(then), now)).to_string()).unwrap_or_default();
            let long = match at > 0.0 {
                true => {
                    crate::preview::hours((seconds * (1.0 - at)).max(60.0) as u64).map(|left| l(format!("{left} left")))
                }
                false => crate::preview::hours(seconds as u64),
            };
            let parts = [day, long.unwrap_or_default().to_string()];
            let id = id_of(&feed.show, episode);
            EpisodeLine {
                state: if self.is_what_is_on(&id) { state } else { 0 },
                id: id.into(),
                name: episode.title.as_str().into(),
                line: parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  ·  ").into(),
                about: in_short(&episode.about),
                at: at as f32,
                heard: begun.is_some_and(|one| one.heard),
            }
        };
        let rows: Vec<EpisodeLine> = feed.episodes.iter().take(most).map(line).collect();
        air.set_more_episodes(feed.episodes.len() > rows.len());
        put(&air.get_episodes(), rows, |rows| air.set_episodes(rows));
    }

    fn episode_named(&self, id: &str) -> Option<(Show, Episode)> {
        let feed = self.listening.feed.lock().unwrap();
        let feed = feed.as_ref()?;
        let episode = feed.episodes.iter().find(|episode| id_of(&feed.show, episode) == id)?;
        Some((feed.show.clone(), episode.clone()))
    }

    pub(crate) fn play_episode(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if let Some((show, episode)) = self.episode_named(id) {
            self.put_on(ui, On::Episode(show, episode), false);
        }
    }

    pub(crate) fn mark_episode(self: &Arc<Self>, ui: &AppWindow, id: &str, heard: bool) {
        let Some((show, episode)) = self.episode_named(id) else { return };
        let now = self.is_what_is_on(id).then(|| self.listening.now.lock().unwrap().as_ref().map(|now| now.is));
        self.keep_listening(ui, |kept| kept.mark(&show, &episode, heard));
        if let Some(now) = now {
            // (While it plays, "not heard" is what goes on to be written down anyway.)
            self.listening.marked.store(heard || now == Some(Is::Ended), Ordering::SeqCst);
            if !heard && matches!(now, Some(Is::Paused | Is::Failed)) {
                // It stands still, so its place is written down again now. Where that is so near
                // the end that it counts as heard, what the person said goes before it.
                self.write_place(ui);
                let heard_there = {
                    let kept = self.listening.kept.lock().unwrap();
                    kept.begun(&show.feed, &episode.id).is_some_and(|begun| begun.heard)
                };
                if heard_there {
                    self.listening.marked.store(true, Ordering::SeqCst);
                    self.keep_listening(ui, |kept| kept.mark(&show, &episode, false));
                }
            }
        }
        self.show_what_changed(ui);
    }

    /// Follow the show that is open, or stop.
    pub(crate) fn follow_show(self: &Arc<Self>, ui: &AppWindow) {
        let show = self.listening.feed.lock().unwrap().as_ref().map(|feed| feed.show.clone());
        if let Some(show) = show {
            self.keep_listening(ui, |kept| {
                kept.turn_show(&show);
            });
            self.show_what_changed(ui);
        }
    }

    // ---- what is on ----

    /// Play this; where it is what is on already, pause it or go on.
    fn put_on(self: &Arc<Self>, ui: &AppWindow, what: On, anew: bool) {
        let same = match (&*self.listening.on.lock().unwrap(), &what) {
            (Some(On::Station(on)), On::Station(new)) => on.id == new.id,
            (Some(On::Episode(show, on)), On::Episode(new_show, new)) => id_of(show, on) == id_of(new_show, new),
            _ => false,
        };
        if same && !anew {
            return self.toggle_sound(ui);
        }
        self.write_place(ui);
        let (plain, at) = {
            let kept = self.listening.kept.lock().unwrap();
            let at = match &what {
                On::Station(_) => 0.0,
                On::Episode(show, episode) => kept.place(&show.feed, &episode.id),
            };
            (kept.may_be_plain(what.address()), at)
        };
        let of = self.listening.played.fetch_add(1, Ordering::SeqCst) + 1;
        for flag in [&self.listening.heard, &self.listening.marked, &self.listening.full, &self.listening.elsewhere] {
            flag.store(false, Ordering::SeqCst);
        }
        *self.listening.sought.lock().unwrap() = None;
        *self.listening.written.lock().unwrap() = Some(Instant::now());
        let from = From::address(self.catalog().http(), what.address(), plain);
        *self.listening.from.lock().unwrap() = Some(from.clone());
        let item = Item { from, live: matches!(what, On::Station(_)), at };
        *self.listening.on.lock().unwrap() = Some(what);
        self.heard_of(ui, Now { is: Is::Coming, at, of, ..Now::default() });
        self.tell_player(ui, Do::Play(item));
        self.fetch_sound_pictures(ui);
    }

    fn tell_player(self: &Arc<Self>, ui: &AppWindow, what: Do) {
        let mut player = self.listening.player.lock().unwrap();
        if player.is_none() {
            let (app, weak) = (Arc::downgrade(self), ui.as_weak());
            // (Not holding on to the store: the store holds on to the player.)
            let tells: Tells = Box::new(move |now: Now| {
                let Some(this) = app.upgrade() else { return };
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        this.heard_of(&ui, now);
                    }
                });
            });
            *player = Some(match (&self.listening.plays, self.silent) {
                (Some(plays), _) => plays(tells),
                // A picture is being taken, or a test runs: as though it played.
                (None, true) => pretend(tells),
                (None, false) => {
                    #[cfg(target_os = "android")]
                    if let Some(java) = crate::android::java() {
                        crumpet_fetch_listen::on_java(java);
                    }
                    let player = Player::start(tells);
                    Box::new(move |what| player.ask(what))
                }
            });
        }
        if let Some(player) = &*player {
            player(what);
        }
    }

    /// The player says how it goes.
    pub fn heard_of(self: &Arc<Self>, ui: &AppWindow, now: Now) {
        // (Of the one before, still on its way here when this one was asked for.)
        if self.listening.played.load(Ordering::SeqCst) != now.of {
            return;
        }
        let Some(on) = self.listening.on.lock().unwrap().clone() else { return };
        let before = self.listening.now.lock().unwrap().replace(now.clone());
        let changed = before.as_ref().is_none_or(|before| before.is != now.is);
        if changed {
            self.hush_music(ui);
        }
        // (Another player was to have it, and it is known now where it is, or that it cannot
        // be found out here. Whoever pauses it meanwhile does not want it to begin there.)
        let known = matches!(now.is, Is::Playing | Is::Ended | Is::Failed);
        let elsewhere = now.is != Is::Coming && self.listening.elsewhere.swap(false, Ordering::SeqCst) && known;
        if let (Is::Failed, Some(why)) = (now.is, &now.why) {
            if let Error::PlainHttp { host, .. } = &**why {
                // (Not at the address it was led to, which can be another each time.)
                self.ask_plain_sound(ui, on.address(), Some(host), elsewhere);
            }
        }
        if now.is == Is::Playing {
            *self.listening.sought.lock().unwrap() = None;
            let first = !self.listening.heard.swap(true, Ordering::SeqCst);
            // The directory is told once.
            if let (On::Station(station), true) = (&on, first) {
                let (station, ask) = (station.clone(), self.listen_ask());
                self.job(move |app| radio::played(app.catalog().http().as_ref(), &ask, &station), |_, _, ()| {});
            }
        }
        let due = |last: &Option<Instant>| last.is_none_or(|last| last.elapsed() >= WRITTEN_EVERY);
        if changed && now.is != Is::Coming || due(&self.listening.written.lock().unwrap()) {
            self.write_place(ui);
        }
        self.show_on(ui);
        if changed {
            self.mark_cards(ui);
            let shown = ui.global::<Air>().get_episodes().row_count();
            self.show_episodes(ui, shown.max(EPISODES_AT_ONCE));
        }
        let asks = matches!(now.why.as_deref(), Some(Error::PlainHttp { .. }));
        if elsewhere && !asks {
            self.sound_elsewhere(ui);
        }
    }

    /// Write down how far the episode that is on was heard.
    fn write_place(&self, ui: &AppWindow) {
        *self.listening.written.lock().unwrap() = Some(Instant::now());
        let on = self.listening.on.lock().unwrap().clone();
        let now = self.listening.now.lock().unwrap().clone();
        let (Some(On::Episode(show, episode)), Some(now)) = (on, now) else { return };
        let ended = now.is == Is::Ended;
        if now.is == Is::Nothing || self.listening.marked.load(Ordering::SeqCst) {
            return;
        }
        // Where the person went to counts before it is heard there. One that was neither
        // heard nor gone to a place in stays as it was.
        let sought = *self.listening.sought.lock().unwrap();
        let heard = self.listening.heard.load(Ordering::SeqCst).then_some(now.at);
        let Some(at) = sought.or(heard).or(ended.then_some(now.at)) else { return };
        let written = Kept::change(&self.kept_file(), |kept| {
            // (One that says nowhere how long it is was heard when it ended.)
            if ended {
                kept.mark(&show, &episode, true);
            } else {
                kept.listened(&show, &episode, at, now.seconds);
            }
        });
        match written {
            Ok(kept) => self.has_kept(ui, kept),
            Err(e) if !self.listening.full.swap(true, Ordering::SeqCst) => self.cannot_save(ui, &e),
            Err(_) => {}
        }
    }

    /// The bar, as things are.
    fn show_on(&self, ui: &AppWindow) {
        let air = ui.global::<Air>();
        let buttons = |on: SoundOn| (on.state == 0, on.live);
        let before = buttons(air.get_on());
        self.show_the_bar(&air);
        // (Each second that plays comes through here, and changes no button.)
        if buttons(air.get_on()) != before {
            self.show_tv_air(ui);
        }
        #[cfg(target_os = "android")]
        self.tell_android(&air.get_on());
    }

    /// Android is told what is on, for as long as it is, so that it plays on when the person
    /// leaves; and what they press there, or on a headset, is done here.
    #[cfg(target_os = "android")]
    fn tell_android(&self, on: &SoundOn) {
        thread_local! {
            static SAID: RefCell<Option<(SharedString, SharedString, bool)>> = const { RefCell::new(None) };
            static PRESSED: slint::Timer = slint::Timer::default();
        }
        let say = (on.state != 0).then(|| (on.name.clone(), on.line.clone(), on.state == 1 || on.state == 2));
        if SAID.with(|said| said.replace(say.clone()) == say) {
            return;
        }
        let Some((name, line, heard)) = say else {
            PRESSED.with(slint::Timer::stop);
            return crate::android::playing_done();
        };
        crate::android::playing(&name, &line, heard);
        PRESSED.with(|timer| {
            if timer.running() {
                return;
            }
            let ui = self.ui.clone();
            timer.start(slint::TimerMode::Repeated, Duration::from_millis(500), move || {
                let (pressed, Some(ui)) = (crate::android::playing_pressed(), ui.upgrade()) else { return };
                let air = ui.global::<Air>();
                match (pressed, air.get_on().state) {
                    (1, 3 | 4) | (2, 1 | 2) => air.invoke_toggle(),
                    (3, _) => air.invoke_stop(),
                    _ => {}
                }
            });
        });
    }

    fn show_the_bar(&self, air: &Air) {
        let on = self.listening.on.lock().unwrap().clone();
        let now = self.listening.now.lock().unwrap().clone();
        let (Some(on), Some(now)) = (on, now) else { return air.set_on(SoundOn::default()) };
        let (name, line, picture, seed) = match &on {
            On::Station(station) => (
                &station.name,
                if now.playing.is_empty() { about_station(station) } else { now.playing.clone() },
                station.picture.clone(),
                &station.id,
            ),
            On::Episode(show, episode) => (
                &episode.title,
                show.title.clone(),
                episode.picture.clone().or_else(|| show.picture.clone()),
                &show.feed,
            ),
        };
        let live = matches!(on, On::Station(_));
        let is_kept = live && self.listening.kept.lock().unwrap().has_station(seed);
        let seconds = now.seconds.or(match &on {
            On::Episode(_, episode) => episode.seconds.map(f64::from),
            On::Station(_) => None,
        });
        let card = dressed(name, seed, &picture);
        air.set_on_art(card.art);
        air.set_on(SoundOn {
            name: card.name,
            initials: card.initials,
            tint: card.tint,
            picture: card.picture,
            line: line.into(),
            state: match now.is {
                Is::Nothing => 0,
                Is::Coming => 1,
                Is::Playing => 2,
                Is::Paused | Is::Ended => 3,
                Is::Failed => 4,
            },
            trouble: now.why.as_ref().map(|why| l(why.to_string())).unwrap_or_default(),
            live,
            at: seconds.filter(|long| *long > 0.0).map_or(0.0, |long| (now.at / long).clamp(0.0, 1.0)) as f32,
            time: clock(now.at).into(),
            left: seconds.map(|long| format!("-{}", clock(long - now.at))).unwrap_or_default().into(),
            // (An episode's show is followed on its page, where it says so in words.)
            can_keep: live,
            kept: is_kept,
            from: if live { SharedString::new() } else { l("All episodes") },
        });
    }

    pub(crate) fn toggle_sound(self: &Arc<Self>, ui: &AppWindow) {
        let is = self.listening.now.lock().unwrap().as_ref().map(|now| now.is);
        match is {
            Some(Is::Playing | Is::Coming) => self.tell_player(ui, Do::Pause),
            // (A station that is paused is let go of and asked for anew: what was on the air
            // meanwhile is gone.)
            Some(Is::Paused) => {
                self.listening.marked.store(false, Ordering::SeqCst);
                self.tell_player(ui, Do::GoOn);
            }
            Some(Is::Ended | Is::Failed) => {
                let on = self.listening.on.lock().unwrap().clone();
                if let Some(on) = on {
                    self.put_on(ui, on, true);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn skip_sound(self: &Arc<Self>, ui: &AppWindow, by: i32) {
        let at = self.listening.now.lock().unwrap().as_ref().map(|now| now.at);
        if let Some(at) = at {
            self.go_to(ui, (at + f64::from(by)).max(0.0));
        }
    }

    pub(crate) fn seek_sound(self: &Arc<Self>, ui: &AppWindow, to: f32) {
        let seconds = self.sound_lasts();
        if let Some(seconds) = seconds {
            self.go_to(ui, seconds * f64::from(to.clamp(0.0, 1.0)));
        }
    }

    /// To another place in the episode. It is taken as there at once: a second press goes on
    /// from it, not from where the player still was. (The player says so where it cannot.)
    fn go_to(self: &Arc<Self>, ui: &AppWindow, at: f64) {
        let at = self.sound_lasts().map_or(at, |seconds| at.min(seconds));
        if let Some(now) = &mut *self.listening.now.lock().unwrap() {
            now.at = at;
        }
        *self.listening.sought.lock().unwrap() = Some(at);
        self.listening.marked.store(false, Ordering::SeqCst);
        self.tell_player(ui, Do::Seek(at));
        self.show_on(ui);
    }

    fn sound_lasts(&self) -> Option<f64> {
        let said = self.listening.now.lock().unwrap().as_ref().and_then(|now| now.seconds);
        said.or_else(|| match &*self.listening.on.lock().unwrap() {
            Some(On::Episode(_, episode)) => episode.seconds.map(f64::from),
            _ => None,
        })
    }

    pub(crate) fn stop_sound(self: &Arc<Self>, ui: &AppWindow) {
        if self.end_sound(ui) {
            self.hush_music(ui);
            self.show_what_changed(ui);
        }
    }

    /// Whatever is on ends here, and how far it was is written down. (All there is to do when
    /// the window is gone: on Android the program can go on without it, and what plays would
    /// have no button any more.)
    pub(crate) fn end_sound(self: &Arc<Self>, ui: &AppWindow) -> bool {
        if self.listening.on.lock().unwrap().is_none() {
            return false;
        }
        self.write_place(ui);
        *self.listening.on.lock().unwrap() = None;
        *self.listening.now.lock().unwrap() = None;
        *self.listening.from.lock().unwrap() = None;
        self.listening.elsewhere.store(false, Ordering::SeqCst);
        self.tell_player(ui, Do::Stop);
        self.show_on(ui);
        true
    }

    /// Something else is to be heard: a trailer.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn pause_sound(self: &Arc<Self>, ui: &AppWindow) {
        if self.listening.sounds() {
            self.toggle_sound(ui);
        }
    }

    /// Keep the station that is on, or let go of it.
    pub(crate) fn keep_sound(self: &Arc<Self>, ui: &AppWindow) {
        let on = self.listening.on.lock().unwrap().clone();
        let Some(On::Station(station)) = on else { return };
        self.keep_listening(ui, |kept| {
            kept.turn_station(&station);
        });
        self.show_what_changed(ui);
    }

    /// To Home, on the tab this is on, however it is being looked at there.
    fn to_the_tab(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_page() != 0 || store.get_details_open() {
            self.leave_search(ui);
        }
        if store.get_home_tab() != TAB {
            self.show_home_tab(ui, TAB);
        }
    }

    /// From its tile among the kinds of app, which stand beside the search.
    pub(crate) fn show_radio_and_podcasts(self: &Arc<Self>, ui: &AppWindow) {
        self.to_the_tab(ui);
        self.show_listening(ui, view::FRONT);
    }

    /// To where what is on is from.
    pub(crate) fn show_sound(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let on = self.listening.on.lock().unwrap().clone();
        let Some(on) = on else { return };
        if store.get_shell() != Shell::Tv {
            self.to_the_tab(ui);
        }
        if let On::Episode(show, _) = on {
            let air = ui.global::<Air>();
            if air.get_view() != view::SHOW || air.get_show().id != show.feed.as_str() {
                self.listening.shows.lock().unwrap().entry(show.feed.clone()).or_insert_with(|| show.clone());
                self.open_show(ui, &show.feed);
            }
        }
    }

    /// Hand it to another player: the one the system has for it, and not this one as well.
    pub(crate) fn sound_elsewhere(self: &Arc<Self>, ui: &AppWindow) {
        let on = self.listening.on.lock().unwrap().clone();
        let Some(on) = on else { return };
        let name = match &on {
            On::Station(station) => station.name.clone(),
            On::Episode(_, episode) => episode.title.clone(),
        };
        let agreed = self.listening.kept.lock().unwrap().may_be_plain(on.address());
        let (is, why) = match &*self.listening.now.lock().unwrap() {
            Some(now) => (now.is, now.why.clone()),
            None => return,
        };
        let found = self.listening.from.lock().unwrap().as_ref().and_then(From::found);
        let address = match handing(found, is, on.address(), agreed) {
            Handing::Over(address) => address,
            Handing::Later => {
                self.listening.elsewhere.store(true, Ordering::SeqCst);
                if is == Is::Paused {
                    self.tell_player(ui, Do::GoOn);
                }
                return self.toast(ui, &format!("Opening {name}…"), false);
            }
            Handing::Asked => {
                let host = match why.as_deref() {
                    Some(Error::PlainHttp { host, .. }) => Some(host.as_str()),
                    _ => None,
                };
                return self.ask_plain_sound(ui, on.address(), host, true);
            }
        };
        match self.open_elsewhere(&name, &address) {
            Ok(()) => self.stop_sound(ui),
            Err(e) => self.toast(ui, &e.to_string(), true),
        }
    }

    #[cfg(target_os = "android")]
    fn open_elsewhere(&self, _name: &str, address: &str) -> crumpet_fetch::Result<()> {
        crate::android::play(address)
    }

    /// As a playlist of one, which is what players of every kind open.
    #[cfg(not(target_os = "android"))]
    fn open_elsewhere(&self, name: &str, address: &str) -> crumpet_fetch::Result<()> {
        let line = |text: &str| text.replace(['\r', '\n'], " ");
        let file = self.dirs.cache.join("listen").join("play.m3u"); // (not shown)
        std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
        std::fs::write(&file, format!("#EXTM3U\n#EXTINF:-1,{}\n{}\n", line(name), line(address)))?;
        (self.opener)(&file)
    }

    /// The store's own music is not heard under a station, an episode or a trailer.
    pub(crate) fn hush_music(&self, ui: &AppWindow) {
        self.music_video(ui.global::<Store>().get_video_open() || self.listening.sounds());
    }

    // ---- stations that are not encrypted ----

    /// `host` sends it without encryption; `None` where nobody knows whether it is so.
    fn ask_plain_sound(self: &Arc<Self>, ui: &AppWindow, address: &str, host: Option<&str>, elsewhere: bool) {
        let store = ui.global::<Store>();
        // (Another question is on screen: pressed again, it is asked then.)
        if store.get_gate() != 0 {
            return;
        }
        let then = Guarded::PlainHttp(address.to_string(), AfterPlainHttp::Listen { elsewhere });
        let title = if host.is_some() { "This one is not encrypted" } else { "This one may not be encrypted" };
        self.ask(ui, 1, title, "", then);
        store.set_gate_text(l(match host {
            Some(host) => format!(
                "{host} sends its sound over plain http, without encryption. Others on the same Wi-Fi or your internet provider can see what you listen to, and could change what you hear."
            ),
            None => {
                let host = address.split("://").nth(1).unwrap_or(address).split(['/', '?', '#']).next().unwrap_or_default();
                format!(
                    "Where the sound of {host} comes from could not be checked. Another player may fetch it over plain http, without encryption: others on the same Wi-Fi or your internet provider could then see what you listen to, and could change what you hear."
                )
            }
        }));
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Listen anyway"));
    }

    /// They do want to hear it. It is not asked again of this one.
    pub(crate) fn listen_plainly(self: &Arc<Self>, ui: &AppWindow, address: &str, elsewhere: bool) {
        self.keep_listening(ui, |kept| kept.agree_to_plain(address));
        let on = self.listening.on.lock().unwrap().clone();
        if let Some(on) = on.filter(|on| on.address() == address) {
            if elsewhere {
                return self.sound_elsewhere(ui);
            }
            self.put_on(ui, on, true);
        }
    }

    // ---- what changed, on what is shown ----

    /// Something was kept, let go of, marked or stopped.
    fn show_what_changed(self: &Arc<Self>, ui: &AppWindow) {
        self.show_on(ui);
        self.show_own(ui, &self.listen_ask());
        self.mark_cards(ui);
        let shown = ui.global::<Air>().get_episodes().row_count();
        self.show_episodes(ui, shown.max(EPISODES_AT_ONCE));
    }

    /// Which tiles are kept, and which one plays. Only those that changed are drawn anew.
    fn mark_cards(&self, ui: &AppWindow) {
        let air = ui.global::<Air>();
        let kept = self.listening.kept.lock().unwrap().clone();
        let marked = |card: &SoundCard| {
            let is_kept = match card.kind {
                0 => kept.has_station(&card.id),
                1 => kept.follows(&card.id),
                _ => false,
            };
            SoundCard { kept: is_kept, on: self.is_what_is_on(&card.id), ..card.clone() }
        };
        change(&air, marked);
        air.set_show(marked(&air.get_show()));
        self.show_tv_air(ui);
    }

    // ---- pictures ----

    /// Fetch the pictures of what is on screen: each comes from its station or its show.
    fn fetch_sound_pictures(self: &Arc<Self>, ui: &AppWindow) {
        let air = ui.global::<Air>();
        let mut addresses: Vec<SharedString> = vec![air.get_on_art()];
        let view = air.get_view();
        if view == view::SHOW {
            addresses.push(air.get_show().art);
        }
        let lists = match view {
            view::FRONT => front(&air).to_vec(),
            view::SHOW => Vec::new(),
            _ => vec![air.get_found()],
        };
        addresses.extend(lists.iter().flat_map(|cards| cards.iter().map(|card| card.art).collect::<Vec<_>>()));
        let start = {
            let mut pictures = self.listening.pictures.lock().unwrap();
            // What was on screen before is not waited for any more.
            pictures.wanted.clear();
            for address in addresses {
                let have = PICTURES.with(|kept| kept.borrow().contains_key(address.as_str()));
                let address = address.to_string();
                if !address.is_empty()
                    && !have
                    && pictures.asked.get(&address).is_none_or(|since| since.elapsed() >= PICTURE_AGAIN)
                    && !pictures.wanted.contains(&address)
                {
                    pictures.wanted.push_back(address);
                }
            }
            let start = pictures.wanted.len().min(PICTURES_AT_ONCE.saturating_sub(pictures.under_way));
            pictures.under_way += start;
            start
        };
        for _ in 0..start {
            self.next_picture();
        }
        self.show_tv_air(ui);
    }

    fn next_picture(self: &Arc<Self>) {
        let address = {
            let mut pictures = self.listening.pictures.lock().unwrap();
            let Some(address) = pictures.wanted.pop_front() else {
                pictures.under_way -= 1;
                return;
            };
            pictures.asked.insert(address.clone(), Instant::now());
            address
        };
        let asked = address.clone();
        self.job(
            move |app| {
                let http = app.catalog().http();
                let file = crumpet_fetch::listen::fetch_picture(http.as_ref(), &app.listen_ask(), &asked);
                let edge = if app.shell_now() == Shell::Tv { 320 } else { 200 };
                file.and_then(|file| crate::pictures::decode_pixels(&file, edge))
            },
            move |app, ui, pixels| {
                if let Some(pixels) = pixels {
                    let picture = slint::Image::from_rgba8(pixels);
                    PICTURES.with(|kept| {
                        let mut kept = kept.borrow_mut();
                        if kept.len() >= PICTURES_KEPT {
                            kept.clear();
                            app.listening.pictures.lock().unwrap().asked.clear();
                        }
                        kept.insert(address.clone(), picture.clone());
                    });
                    let air = ui.global::<Air>();
                    let dress = |card: &SoundCard| match card.art == address.as_str() {
                        true => SoundCard { picture: picture.clone(), ..card.clone() },
                        false => card.clone(),
                    };
                    change(&air, dress);
                    air.set_show(dress(&air.get_show()));
                    if air.get_on_art() == address.as_str() {
                        air.set_on(SoundOn { picture: picture.clone(), ..air.get_on() });
                    }
                    app.show_tv_air(ui);
                }
                app.next_picture();
            },
        );
    }

    // ---- among the plugins ----

    /// Their rows on the page of plugins.
    pub(crate) fn listening_plugins(&self) -> Vec<PluginRow> {
        let row = |id: &str, name: &str, about: &str| {
            let mut row = PluginRow {
                id: id.into(),
                name: l(name),
                about: l(about),
                letters: initials(name).into(),
                tint: tint_for(&format!("x:{id}")), // (not shown)
                on: self.listening.is_on(id),
                kind: 6,
                ..Default::default()
            };
            self.dress(&mut row);
            row
        };
        vec![
            row(RADIO, "Radio", "Stations from around the world, from Radio Browser, a directory anyone can add to"),
            row(PODCASTS, "Podcasts", "Shows from the Podcast Index, each episode straight from its makers"),
        ]
    }

    pub(crate) fn switch_listening(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        self.keep_listening(ui, |kept| kept.switch(id, on));
        self.listening_switched(ui);
    }

    /// Radio or podcasts were switched on or off, here or in another Crumpet app.
    fn listening_switched(self: &Arc<Self>, ui: &AppWindow) {
        let plays = match &*self.listening.on.lock().unwrap() {
            Some(On::Station(_)) => Some(RADIO),
            Some(On::Episode(..)) => Some(PODCASTS),
            None => None,
        };
        if plays.is_some_and(|id| !self.listening.is_on(id)) {
            self.stop_sound(ui);
        }
        let air = ui.global::<Air>();
        air.set_view(view::FRONT);
        air.set_radio(self.listening.is_on(RADIO));
        air.set_podcasts(self.listening.is_on(PODCASTS));
        self.refresh(ui);
        // (After the tabs: with both of them off there is no tab to show any more.)
        match self.listening_in_view(ui) {
            true => self.show_front(ui),
            false => self.put_listening_away(ui),
        }
        self.show_plugins(&ui.global::<Store>());
        self.load_plugin_pictures(ui);
    }
}

fn look_among(
    list: &List,
    ask: &Ask,
    words: &str,
    kind: Option<char>,
    near: bool,
    from: usize,
    most: usize,
) -> (Vec<Show>, bool) {
    let near = near && words.is_empty();
    let language = near.then(|| ask.language.clone()).filter(|language| !language.is_empty());
    list.find(ask, &podcasts::Wanted { words: words.to_string(), kind, language }, from, most)
}

/// The rows of the front.
fn front(air: &Air) -> [ModelRc<SoundCard>; 5] {
    [air.get_begun(), air.get_kept_stations(), air.get_followed(), air.get_stations(), air.get_shows()]
}

/// Put cards that changed in place of those on screen, wherever they are.
fn change(air: &Air, to: impl Fn(&SoundCard) -> SoundCard) {
    for cards in front(air).into_iter().chain([air.get_found()]) {
        for at in 0..cards.row_count() {
            let Some(card) = cards.row_data(at) else { continue };
            let new = to(&card);
            if new != card {
                cards.set_row_data(at, new);
            }
        }
    }
}

/// Show these rows: in place of the ones there, where there are as many, so that the
/// keyboard stays on the one it is on.
fn put<T: Clone + PartialEq + 'static>(there: &ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if there.row_count() != rows.len() {
        return set(list(rows));
    }
    for (at, row) in rows.into_iter().enumerate() {
        if there.row_data(at).as_ref() != Some(&row) {
            there.set_row_data(at, row);
        }
    }
}

/// Connect what the pages and the bar can ask for.
pub(crate) fn wire(ui: &AppWindow, app: &Arc<App>) {
    let air = ui.global::<Air>();
    macro_rules! on {
        ($setter:ident, |$app:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {
            air.$setter({
                let ($app, weak) = (app.clone(), ui.as_weak());
                move |$($arg),*| {
                    if let Some(ui) = weak.upgrade() {
                        let $ui = &ui;
                        $body
                    }
                }
            })
        };
    }
    on!(on_go, |app, ui, to| app.show_listening(ui, to));
    on!(on_back, |app, ui| app.listening_back(ui));
    on!(on_look, |app, ui| app.look_for_sound(ui, false));
    on!(on_see_more, |app, ui| app.more_sound(ui));
    on!(on_pick, |app, ui, card| app.pick_sound(ui, &card));
    on!(on_play_episode, |app, ui, id| app.play_episode(ui, &id));
    on!(on_mark_episode, |app, ui, id, heard| app.mark_episode(ui, &id, heard));
    on!(on_follow, |app, ui| app.follow_show(ui));
    on!(on_toggle, |app, ui| app.toggle_sound(ui));
    on!(on_skip, |app, ui, by| app.skip_sound(ui, by));
    on!(on_sought, |app, ui, to| app.seek_sound(ui, to));
    on!(on_keep, |app, ui| app.keep_sound(ui));
    on!(on_show_it, |app, ui| app.show_sound(ui));
    on!(on_elsewhere, |app, ui| app.sound_elsewhere(ui));
    on!(on_stop, |app, ui| app.stop_sound(ui));
    on!(on_tv_open, |app, ui, on_player| app.open_tv_air(ui, on_player));
    on!(on_tv_measured, |app, ui| {
        app.listening_if_due(ui);
        app.show_tv_air(ui);
    });
    air.on_tv_key({
        let (app, weak) = (app.clone(), ui.as_weak());
        move |key| weak.upgrade().map_or(0, |ui| app.tv_air_key(&ui, key))
    });
    air.on_tv_press({
        let (app, weak) = (app.clone(), ui.as_weak());
        move |line, column| weak.upgrade().map_or(0, |ui| app.tv_air_touch(&ui, line, column))
    });
    air.set_tile(crate::categories::card_of(crate::categories::LISTENING).id);
    app.read_listening(ui);
}

/// A player without a sound, which says that it plays.
fn pretend(mut tells: Tells) -> Box<dyn Fn(Do) + Send> {
    let (send, hears) = std::sync::mpsc::channel::<Do>();
    std::thread::spawn(move || {
        let mut now = Now::default();
        while let Ok(what) = hears.recv() {
            match what {
                Do::Play(item) => {
                    let seconds = (!item.live).then_some(1800.0);
                    now = Now { is: Is::Playing, at: item.at, seconds, of: now.of + 1, ..Now::default() };
                }
                Do::Pause => now.is = Is::Paused,
                Do::GoOn => now.is = Is::Playing,
                Do::Seek(at) => now.at = at,
                Do::Stop => now.is = Is::Nothing,
            }
            tells(now.clone());
        }
    });
    Box::new(move |what| {
        let _ = send.send(what);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_is_said_as_on_a_clock() {
        assert_eq!((clock(0.4), clock(760.9), clock(3723.0)), ("0:00".into(), "12:40".into(), "1:02:03".into()));
        assert_eq!((clock(-5.0), clock(f64::NAN)), ("0:00".to_string(), "0:00".to_string()));
    }

    #[test]
    fn another_player_is_handed_the_sound_and_not_a_way_there() {
        let list = "https://one.example/listen.pls";
        let sound = |plain_within| Some(Found { address: "https://cdn.example/7.mp3".into(), plain_within });
        let over = |address: &str| Handing::Over(address.into());
        assert_eq!(handing(sound(false), Is::Playing, list, false), over("https://cdn.example/7.mp3"));
        assert_eq!(handing(sound(true), Is::Playing, list, false), Handing::Asked);
        assert_eq!(handing(sound(true), Is::Playing, list, true), over("https://cdn.example/7.mp3"));
        // Not looked into: what is in the list is anybody's guess.
        for (is, then) in [
            (Is::Coming, Handing::Later),
            (Is::Paused, Handing::Later),
            (Is::Failed, Handing::Asked),
            (Is::Ended, Handing::Asked),
        ] {
            assert_eq!(handing(None, is, list, false), then, "{is:?}");
            assert_eq!(handing(None, is, list, true), over(list), "{is:?}");
        }
    }

    #[test]
    fn the_first_kind_is_every_kind() {
        assert_eq!(kinds(view::RADIO).len(), radio::KINDS.len() + 1);
        assert_eq!(kinds(view::PODCASTS)[0], "All");
        assert!(kinds(view::FRONT).is_empty());
    }
}
