//! Movies and TV: Home's tab for them, one service's list, what a search found and a
//! title's page. What there is and where it can be watched is Crumpet Fetch's to say
//! (`crumpet_fetch::watch`); this asks for it off the interface's thread and remembers
//! which page the person is on. (How it is written on the screen is in `watch_show.rs`, its
//! pictures in `watch_pictures.rs`, and its plugins in `watch_plugins.rs`.)

use crate::i18n;
use crate::pictures::Turns;
use crate::{App, AppWindow, Store, Watch};
use crumpet_fetch::watch::front::{self, Card, Files, Opens, Row, Shown, Theirs, TitlePage};
use crumpet_fetch::watch::services::Service;
use crumpet_fetch::watch::{self, links, open, Ask, Guide, Kind, Paid, Sort, Title, TitleId, Wanted};
use crumpet_fetch_accounts::{media_server, secrets};
use slint::{ComponentHandle, Global};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// The tab's number (`Store.home-tab`).
pub(crate) const TAB: i32 = 3;

/// How many of its questions are out at once: a front page asks a dozen, and those who
/// answer (Wikidata, TVmaze) ask to be asked gently.
static ASKING: LazyLock<Turns> = LazyLock::new(|| Turns::new(3));

/// The rows are asked for again after this long, in seconds: a day's new episodes, a list
/// that changed. (What Fetch has kept is not asked for twice whatever this says.)
const STALE: u64 = 3 * 60 * 60;
/// The person's own servers are read again after this long.
const OWN_STALE: u64 = 30 * 60;

/// What became of asking for a row.
#[derive(Debug, Clone)]
pub(crate) enum Reading {
    Asked,
    Here(Shown),
    Failed,
}

/// Where the person is: the last step is what is shown, and Back goes to the one before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// One service's list, by the service's id.
    List(String),
    Found(String),
    Title(TitleId),
}

/// One service's list, as far as it has been read.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    pub(crate) service: Service,
    pub(crate) wanted: Wanted,
    pub(crate) titles: Vec<Title>,
    pub(crate) more: bool,
    pub(crate) here: bool,
    pub(crate) left_out: u32,
    pub(crate) note: Option<crumpet_fetch::told::Told>,
    pub(crate) asking: bool,
    pub(crate) failed: bool,
}

/// A title's page.
#[derive(Debug, Clone)]
pub(crate) struct Opened {
    pub(crate) id: TitleId,
    pub(crate) page: Option<TitlePage>,
    pub(crate) alike: Vec<Title>,
    pub(crate) asking: bool,
    /// Why there is no more of it than this.
    pub(crate) failed: Option<String>,
}

#[derive(Default)]
pub(crate) struct Watching {
    /// Bumped when everything is to be asked for anew (another country, a key, a sign-in): a
    /// late answer from before is dropped.
    turn: u64,
    /// When the front page was last asked for, in seconds since 1970; 0 for never.
    since: u64,
    starting: bool,
    own_asked: u64,
    pub(crate) guide: Guide,
    /// The person is signed in to a server of their own.
    pub(crate) has_server: bool,
    pub(crate) services: Vec<Service>,
    pub(crate) theirs: Theirs,
    /// The front page's rows, and what a search's page has.
    pub(crate) rows: Vec<Row>,
    pub(crate) found: Vec<Row>,
    pub(crate) read: HashMap<String, Reading>,
    pub(crate) only: Option<Kind>,
    pub(crate) trail: Vec<Step>,
    pub(crate) listed: Option<Listed>,
    /// The pages on the way here, so that Back has them at once.
    pub(crate) opened: Vec<Opened>,
    /// What they go by beside the key: the country, the language and Family mode.
    goes_by: String,
    pub(crate) kept: crate::watch_plugins::Kept,
}

impl Watching {
    pub(crate) fn on(&self) -> Option<&Step> {
        self.trail.last()
    }

    /// The rows of the page that is shown.
    pub(crate) fn shown_rows(&self) -> &[Row] {
        match self.on() {
            Some(Step::Found(_)) => &self.found,
            _ => &self.rows,
        }
    }

    pub(crate) fn page(&self) -> Option<&Opened> {
        let Some(Step::Title(id)) = self.on() else { return None };
        self.opened.iter().find(|opened| opened.id == *id)
    }

    fn page_of(&mut self, id: TitleId) -> Option<&mut Opened> {
        self.opened.iter_mut().find(|opened| opened.id == id)
    }

    /// Whether it has nothing for the person at all: no service on, no server of their own
    /// and nothing they mean to watch.
    pub(crate) fn nothing_on(&self) -> bool {
        self.rows.is_empty() && !self.starting && self.since > 0
    }

    /// The services that are switched on.
    pub(crate) fn on_services(&self) -> Vec<Service> {
        front::switched_on(&self.services, &self.theirs.choices)
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        let rows = self.read.values().filter_map(|read| match read {
            Reading::Here(shown) => Some(&shown.cards),
            _ => None,
        });
        rows.flatten()
    }

    /// A card of one of the rows.
    pub(crate) fn card(&self, key: &str) -> Option<&Card> {
        self.cards().find(|card| card.key == key)
    }

    /// A title by its number, wherever beside the rows it stands: on a service's list, among
    /// those like another, or as a page of its own.
    pub(crate) fn title_of(&self, key: &str) -> Option<Title> {
        let listed = self.listed.iter().flat_map(|listed| &listed.titles);
        let alike = self.opened.iter().flat_map(|opened| &opened.alike);
        let pages = self.opened.iter().filter_map(|opened| Some(&opened.page.as_ref()?.details.title));
        pages.chain(listed).chain(alike).find(|title| title.id.to_string() == key).cloned()
    }

    fn list_wanted(&mut self) -> Option<(Service, Wanted)> {
        let listed = self.listed.as_mut()?;
        listed.asking = true;
        listed.failed = false;
        Some((listed.service.clone(), listed.wanted))
    }
}

impl App {
    /// The files Crumpet Fetch keeps of the person's choices and lists, which every Crumpet
    /// app reads.
    pub(crate) fn watch_files(&self) -> Files {
        Files::beside(&self.state_path.library, &self.dirs.cache)
    }

    /// Everything a question needs. (Reads the key from the keyring: not for the
    /// interface's thread.)
    pub(crate) fn watch_ask(&self) -> Ask {
        Ask {
            key: self.keeper.take(secrets::STREAMING_KEY).unwrap_or_default(),
            language: i18n::language().to_string(),
            country: self.country(),
            policy: self.watch_policy(),
            cache: self.dirs.cache.join("watch"), // (not shown)
        }
    }

    /// What Family mode leaves out.
    pub(crate) fn watch_policy(&self) -> crumpet_fetch::parental::Policy {
        let settings = &self.state.lock().unwrap().settings;
        crumpet_fetch::parental::Policy {
            family_mode: settings.family_mode,
            adult_on_home: settings.adult_on_home,
            up_to_age: settings.family_age,
        }
    }

    /// What the person has and chose, as the files have it now.
    fn watch_theirs(&self) -> Theirs {
        let files = self.watch_files();
        Theirs {
            shelves: media_server::shelves(&self.keeper, &files.shelves),
            // (A list that cannot be read is told of when something is put on it.)
            watchlist: front::watchlist(&files.watchlist).unwrap_or_default(),
            choices: front::Choices::open(&files.choices).unwrap_or_default(),
        }
    }

    /// The tab is on, and no app's page lies over it.
    pub(crate) fn on_watch(&self, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        store.get_page() == 0 && store.get_home_tab() == TAB
    }

    pub(crate) fn watch_goes_by(&self) -> String {
        let settings = &self.state.lock().unwrap().settings;
        let family = (settings.family_mode, settings.adult_on_home, settings.family_age);
        format!("{} {} {family:?}", settings.country, i18n::language()) // (not shown)
    }

    /// The tab was opened: its rows are asked for, unless they were a while ago.
    pub(crate) fn open_watch(self: &Arc<Self>, ui: &AppWindow) {
        let goes_by = self.watch_goes_by();
        let other = {
            let watching = self.watching.lock().unwrap();
            !watching.goes_by.is_empty() && watching.goes_by != goes_by
        };
        if other {
            return self.watch_changed(ui);
        }
        let now = crate::state::now_unix() as u64;
        let begin = {
            let mut watching = self.watching.lock().unwrap();
            watching.goes_by = goes_by;
            let begin = !watching.starting && watching.since + STALE < now;
            if begin {
                watching.starting = true;
                watching.turn += 1;
            }
            begin.then_some(watching.turn)
        };
        self.paint_watch(ui);
        let Some(turn) = begin else { return };
        self.job(
            |app| {
                let ask = app.watch_ask();
                let has_server = !media_server::servers(&app.keeper).is_empty();
                let services = watch::services(app.catalog().http().as_ref(), &ask);
                (ask.guide(), has_server, services, app.watch_theirs())
            },
            move |app, ui, (guide, has_server, services, theirs)| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    if watching.turn != turn {
                        return;
                    }
                    watching.starting = false;
                    watching.since = now;
                    watching.guide = guide;
                    watching.has_server = has_server;
                    watching.services = services;
                    watching.theirs = theirs;
                    watching.read.clear();
                }
                app.lay_out_watch();
                app.paint_watch(ui);
                app.read_own_servers();
            },
        );
    }

    /// Which rows there are, from what is on and what the person has.
    fn lay_out_watch(&self) {
        let family = self.state.lock().unwrap().settings.family_mode;
        let mut watching = self.watching.lock().unwrap();
        // (Which rows there are depends on whether there is a key, not on which.)
        let ask = Ask {
            key: if watching.guide == Guide::Streaming { "-".into() } else { String::new() },
            country: self.country(),
            policy: crumpet_fetch::parental::Policy { family_mode: family, ..Default::default() },
            ..Ask::default()
        };
        let rows = front::rows(&ask, &watching.services, &watching.theirs, watching.only);
        watching.rows = rows;
    }

    /// Everything is asked for anew when the tab is next looked at, or at once if it is.
    pub(crate) fn watch_changed(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut watching = self.watching.lock().unwrap();
            // (The pages opened stay where they are, and are asked for again.)
            let before = std::mem::take(&mut *watching);
            let (turn, trail) = (before.turn + 1, before.trail);
            *watching = Watching { trail, turn, only: before.only, kept: before.kept, ..Watching::default() };
        }
        if self.on_watch(ui) {
            self.open_watch(ui);
            let step = self.watching.lock().unwrap().on().cloned();
            match step {
                Some(Step::Title(id)) => self.read_title(id),
                Some(Step::Found(words)) => self.find_titles(ui, &words),
                Some(Step::List(service)) => self.browse_service(ui, &service, None),
                None => {}
            }
        } else {
            self.watching.lock().unwrap().trail.clear();
        }
    }

    /// The person's choices or lists changed here: the rows that go by them are laid out
    /// again, and the others stay as they were read.
    pub(crate) fn watch_theirs_changed(self: &Arc<Self>) {
        self.job(
            |app| app.watch_theirs(),
            |app, ui, theirs| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    watching.theirs = theirs;
                    let own = [Row::Marked.key(), Row::Own.key(), Row::Today.key()];
                    watching.read.retain(|key, _| !own.contains(key));
                }
                app.lay_out_watch();
                app.paint_watch(ui);
            },
        );
    }

    /// The servers whose lists are older than a while are read again, quietly: one that is
    /// off is no news.
    fn read_own_servers(self: &Arc<Self>) {
        let now = crate::state::now_unix() as u64;
        {
            let mut watching = self.watching.lock().unwrap();
            if watching.own_asked + OWN_STALE > now {
                return;
            }
            watching.own_asked = now;
        }
        self.job(
            move |app| {
                let files = app.watch_files();
                let kept = media_server::shelves(&app.keeper, &files.shelves);
                let mut changed = false;
                for server in media_server::servers(&app.keeper) {
                    let before = kept.iter().find(|shelf| shelf.server == server.id && shelf.user == server.user);
                    if before.is_some_and(|shelf| shelf.read + OWN_STALE > now) {
                        continue;
                    }
                    let http = app.catalog().http();
                    let read = media_server::refresh(http.as_ref(), &app.keeper, &files.shelves, &server);
                    changed |= read.is_ok_and(|shelf| before.is_none_or(|before| before.items != shelf.items));
                }
                changed
            },
            |app, _, changed| {
                if changed {
                    app.watch_theirs_changed();
                }
            },
        );
    }

    /// A row has come into view: what is in it is asked for, once.
    pub(crate) fn watch_row_seen(self: &Arc<Self>, key: &str) {
        let (row, theirs, turn) = {
            let mut watching = self.watching.lock().unwrap();
            let Some(row) = watching.shown_rows().iter().find(|row| row.key() == key).cloned() else { return };
            // (What a search found is kept by its words as well.)
            let kept = read_key(&row);
            if matches!(watching.read.get(&kept), Some(Reading::Asked | Reading::Here(_))) {
                return;
            }
            watching.read.insert(kept, Reading::Asked);
            (row, watching.theirs.clone(), watching.turn)
        };
        let kept = read_key(&row);
        self.job(
            move |app| {
                let local = matches!(row, Row::Marked | Row::Own | Row::OwnFound(_));
                let _turn = (!local).then(|| ASKING.turn());
                let now = crate::state::now_unix() as u64;
                row.read(app.catalog().http().as_ref(), &app.watch_ask(), &theirs, now)
            },
            move |app, ui, shown| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    if watching.turn != turn {
                        return;
                    }
                    let reading = shown.map_or(Reading::Failed, Reading::Here);
                    watching.read.insert(kept, reading);
                }
                app.paint_watch(ui);
            },
        );
    }

    /// Movies only, shows only, or both.
    pub(crate) fn watch_only(self: &Arc<Self>, ui: &AppWindow, only: i32) {
        self.watching.lock().unwrap().only = match only {
            1 => Some(Kind::Movie),
            2 => Some(Kind::Show),
            _ => None,
        };
        self.lay_out_watch();
        self.paint_watch(ui);
    }

    fn watch_step(self: &Arc<Self>, ui: &AppWindow, step: Step) {
        {
            let mut watching = self.watching.lock().unwrap();
            if watching.on() != Some(&step) {
                watching.trail.push(step);
            }
        }
        self.paint_watch(ui);
        let watch = Watch::get(ui);
        watch.set_top_tick(watch.get_top_tick() + 1);
    }

    /// One page back. Does nothing on the front page.
    pub(crate) fn watch_back(self: &Arc<Self>, ui: &AppWindow) {
        let on = {
            let mut watching = self.watching.lock().unwrap();
            if let Some(Step::Title(id)) = watching.trail.pop() {
                if !watching.trail.contains(&Step::Title(id)) {
                    watching.opened.retain(|opened| opened.id != id);
                }
            }
            if !watching.trail.iter().any(|step| matches!(step, Step::List(_))) {
                watching.listed = None;
            }
            watching.on().cloned()
        };
        if on.is_none() {
            ui.global::<Store>().set_query(Default::default());
        }
        self.paint_watch(ui);
    }

    /// The tab was left, or pressed again: it begins at its front page. Says whether it was
    /// on another of its pages.
    pub(crate) fn leave_watch(&self) -> bool {
        let mut watching = self.watching.lock().unwrap();
        let deeper = !watching.trail.is_empty();
        watching.trail.clear();
        watching.opened.clear();
        watching.listed = None;
        deeper
    }

    /// Search among movies and shows.
    pub(crate) fn find_titles(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        let words = words.trim().to_string();
        if words.is_empty() {
            return;
        }
        {
            let mut watching = self.watching.lock().unwrap();
            // (A search begins anew from the front page: Back leads there, not through the
            // pages looked at before it.)
            watching.trail.clear();
            watching.opened.clear();
            watching.listed = None;
            watching.found = front::found(&Ask::default(), &watching.theirs, &words);
        }
        self.watch_step(ui, Step::Found(words));
        // (Its rows are what the person is waiting for, in view or not.)
        let keys: Vec<String> = self.watching.lock().unwrap().found.iter().map(Row::key).collect();
        keys.iter().for_each(|key| self.watch_row_seen(key));
    }

    /// A row's own page: everything a service has.
    pub(crate) fn watch_all_of(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let row = self.watching.lock().unwrap().shown_rows().iter().find(|row| row.key() == key).cloned();
        if let Some(Row::On(service, kind)) = row {
            self.browse_service(ui, &service.id, Some(kind));
        }
    }

    /// Everything one service has, from its first page.
    pub(crate) fn browse_service(self: &Arc<Self>, ui: &AppWindow, id: &str, kind: Option<Kind>) {
        {
            let mut watching = self.watching.lock().unwrap();
            let Some(service) = watching.services.iter().find(|service| service.id == id).cloned() else { return };
            let only = kind.or(watching.only).filter(|kind| service.has(*kind));
            let kind = only.unwrap_or(if service.movies { Kind::Movie } else { Kind::Show });
            watching.listed = Some(Listed {
                wanted: front::first(&service, kind),
                service,
                titles: Vec::new(),
                more: false,
                here: true,
                left_out: 0,
                note: None,
                asking: true,
                failed: false,
            });
        }
        self.watch_step(ui, Step::List(id.to_string()));
        self.read_list(ui);
    }

    /// Another order or another part of the same service's list.
    pub(crate) fn watch_list(self: &Arc<Self>, ui: &AppWindow, shows: bool, newest: bool, sold: bool) {
        {
            let mut watching = self.watching.lock().unwrap();
            let Some(listed) = watching.listed.as_mut() else { return };
            let wanted = Wanted {
                kind: if shows { Kind::Show } else { Kind::Movie },
                sort: if newest { Sort::Newest } else { Sort::Popular },
                paid: if sold { Paid::RentOrBuy } else { Paid::Included },
                ..Wanted::first(Kind::Movie)
            };
            let as_now = Wanted { page: listed.wanted.page, guide: listed.wanted.guide, ..wanted };
            if as_now == listed.wanted {
                return;
            }
            listed.wanted = wanted;
            listed.titles.clear();
            listed.more = false;
            listed.note = None;
        }
        self.paint_watch(ui);
        let watch = Watch::get(ui);
        watch.set_top_tick(watch.get_top_tick() + 1);
        self.read_list(ui);
    }

    /// The end of the list has come into view, or the person asks again after a failure.
    pub(crate) fn watch_more(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut watching = self.watching.lock().unwrap();
            let Some(listed) = watching.listed.as_mut() else { return };
            if listed.asking || !(listed.more || listed.failed) {
                return;
            }
        }
        self.read_list(ui);
    }

    fn read_list(self: &Arc<Self>, ui: &AppWindow) {
        let Some((service, wanted)) = self.watching.lock().unwrap().list_wanted() else { return };
        self.paint_watch(ui);
        let id = service.id.clone();
        self.job(
            move |app| {
                let _turn = ASKING.turn();
                watch::on(app.catalog().http().as_ref(), &app.watch_ask(), &service, wanted)
            },
            move |app, ui, page| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    let Some(listed) = watching.listed.as_mut() else { return };
                    if listed.service.id != id || listed.wanted != wanted {
                        return;
                    }
                    listed.asking = false;
                    match page {
                        Err(_) => listed.failed = true,
                        Ok(page) => {
                            listed.here = page.here;
                            listed.left_out += page.left_out;
                            listed.more = page.more;
                            listed.note = page.note;
                            // (The page after goes on with whoever answered this one.)
                            listed.wanted.page = page.page + 1;
                            listed.wanted.guide = Some(page.guide);
                            for title in page.titles {
                                if !listed.titles.iter().any(|known| known.id == title.id) {
                                    listed.titles.push(title);
                                }
                            }
                        }
                    }
                }
                app.paint_watch(ui);
            },
        );
    }

    /// A card was pressed: its title's page, or the person's own server for what nobody else
    /// knows.
    pub(crate) fn open_card(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let opens = {
            let watching = self.watching.lock().unwrap();
            let opens = watching.card(key).map(|card| card.opens.clone());
            opens.or_else(|| TitleId::parse(key).map(Opens::Page))
        };
        match opens {
            Some(Opens::Page(id)) => self.open_title(ui, id),
            Some(Opens::Own(address)) => self.open_own_server(ui, &address),
            None => {}
        }
    }

    pub(crate) fn open_title(self: &Arc<Self>, ui: &AppWindow, id: TitleId) {
        {
            let mut watching = self.watching.lock().unwrap();
            watching.opened.retain(|opened| opened.id != id);
            // What is known already is there at once: its name and picture from the card, and
            // where the person has it.
            let key = id.to_string();
            let listed = watching.title_of(&key).or_else(|| {
                let mut cards = watching.cards();
                cards.find(|card| card.opens == Opens::Page(id)).and_then(Card::title)
            });
            let page = front::at_once(&watching.theirs, id, listed);
            watching.opened.push(Opened { id, page, alike: Vec::new(), asking: true, failed: None });
        }
        self.watch_step(ui, Step::Title(id));
        self.read_title(id);
    }

    fn read_title(self: &Arc<Self>, id: TitleId) {
        let theirs = {
            let mut watching = self.watching.lock().unwrap();
            if watching.page_of(id).is_none() {
                watching.opened.push(Opened { id, page: None, alike: Vec::new(), asking: true, failed: None });
            }
            watching.theirs.clone()
        };
        self.job(
            move |app| front::page(app.catalog().http().as_ref(), &app.watch_ask(), &theirs, id),
            move |app, ui, page| {
                let title = {
                    let mut watching = app.watching.lock().unwrap();
                    let Some(opened) = watching.page_of(id) else { return };
                    opened.asking = false;
                    match page {
                        Ok(Some(page)) => opened.page = Some(page),
                        // (Family mode leaves it out, or nobody knows it any more.)
                        Ok(None) => {
                            opened.page = None;
                            opened.failed = Some("This title could not be found.".into());
                        }
                        Err(e) => opened.failed = Some(e.told("").summary),
                    }
                    opened.page.as_ref().map(|page| page.details.title.clone())
                };
                app.paint_watch(ui);
                if let Some(title) = title {
                    app.read_alike(id, title);
                }
            },
        );
    }

    fn read_alike(self: &Arc<Self>, id: TitleId, title: Title) {
        self.job(
            move |app| {
                let _turn = ASKING.turn();
                open::similar(app.catalog().http().as_ref(), &app.watch_ask(), &title).unwrap_or_default()
            },
            move |app, ui, alike| {
                if alike.is_empty() {
                    return;
                }
                if let Some(opened) = app.watching.lock().unwrap().page_of(id) {
                    opened.alike = alike;
                }
                app.paint_watch(ui);
            },
        );
    }

    /// Put the title whose page is open on the person's list of what to watch, or take it off.
    pub(crate) fn mark_title(self: &Arc<Self>, ui: &AppWindow) {
        let (title, marked) = {
            let watching = self.watching.lock().unwrap();
            let Some(page) = watching.page().and_then(|opened| opened.page.as_ref()) else { return };
            (page.details.title.clone(), page.marked)
        };
        match front::mark(&self.watch_files().watchlist, &title, !marked) {
            Err(e) => self.toast(ui, &format!("Your list could not be saved: {e}"), true),
            Ok(watchlist) => {
                {
                    let mut watching = self.watching.lock().unwrap();
                    watching.theirs.watchlist = watchlist;
                    if let Some(page) = watching.page_of(title.id).and_then(|opened| opened.page.as_mut()) {
                        page.marked = !marked;
                    }
                    watching.read.remove(&Row::Marked.key());
                }
                self.lay_out_watch();
                self.paint_watch(ui);
            }
        }
    }

    /// One of the ways to watch the open title, by its place in the list: the person's own
    /// servers first, then the services.
    pub(crate) fn go_watch(self: &Arc<Self>, ui: &AppWindow, at: usize) {
        let (own, url) = {
            let watching = self.watching.lock().unwrap();
            let Some(page) = watching.page().and_then(|opened| opened.page.as_ref()) else { return };
            match page.own.get(at) {
                Some(own) => (true, Some(own.address.clone())),
                None => {
                    let offer = page.details.offers.get(at - page.own.len());
                    (false, offer.and_then(|offer| links::way(offer, &page.details)).map(|way| way.url))
                }
            }
        };
        match url {
            Some(url) if own => self.open_own_server(ui, &url),
            Some(url) => self.open_address(ui, &url),
            None => {}
        }
    }

    pub(crate) fn go_everyone(&self, ui: &AppWindow) {
        let page = {
            let watching = self.watching.lock().unwrap();
            let page = watching.page().and_then(|opened| opened.page.as_ref());
            page.and_then(|page| page.details.offers_page.clone())
        };
        if let Some(page) = page {
            self.open_address(ui, &page);
        }
    }

    /// Open a page of the person's own media server, which is usually at an address of their
    /// home without encryption: only there, and only where they are signed in to it.
    pub(crate) fn open_own_server(&self, ui: &AppWindow, url: &str) {
        if url.starts_with("https://") {
            return self.open_address(ui, url);
        }
        // (One for music alone may be opened at its front page.)
        let under = |address: &str| {
            let after = url.strip_prefix(address);
            after.is_some_and(|after| after.is_empty() || after.starts_with(['/', '?', '#']))
        };
        let theirs = self.watching.lock().unwrap().theirs.shelves.iter().any(|shelf| under(&shelf.address))
            || self.listening.lock().unwrap().theirs.shelves.iter().any(|shelf| under(&shelf.address));
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if !theirs || !url.starts_with("http://") || url.contains(odd) {
            return;
        }
        let browser = self
            .opens_sites_in_browser()
            .then(|| crumpet_fetch_install::install::find_tv_browser(&self.dirs))
            .flatten();
        let opened = match browser {
            // [Not tried with an address without encryption on a real TV.]
            Some(browser) => (self.runner)(&browser.program, &browser.args(&[format!("--url={url}")])),
            None => (self.opener)(std::path::Path::new(url)),
        };
        if let Err(e) = opened {
            self.toast(ui, &e.to_string(), true);
        }
    }
}

/// Connect what these pages can ask for.
pub(crate) fn connect(ui: &AppWindow, app: &Arc<App>) {
    let watch = Watch::get(ui);
    macro_rules! on {
        ($setter:ident, |$app:ident, $ui:ident $(, $arg:ident)*| $body:block) => {
            watch.$setter({
                let $app = app.clone();
                move |$($arg),*| {
                    if let Some($ui) = $app.ui.upgrade() {
                        let $ui = &$ui;
                        $body
                    }
                }
            });
        };
    }
    on!(on_here, |app, ui| { app.open_watch(ui) });
    on!(on_sign_in_server, |app, ui, software, address, name, password| {
        if let Some(software) = crumpet_fetch::watch::shelf::Software::of_plugin(&software) {
            let said = crumpet_fetch_accounts::phone::OwnServer {
                address: address.trim().to_string(),
                name: name.trim().to_string(),
                password: password.to_string(),
            };
            app.sign_in_to_server(ui, software, said);
        }
    });
    on!(on_sign_out_server, |app, ui, id| { app.watch_sign_out(ui, &id) });
    on!(on_sign_in_stop, |app, ui| { app.watch_sign_in_stop(ui) });
    on!(on_save_key, |app, ui, key| { app.save_watch_key(ui, &key) });
    on!(on_typed, |app, ui, what, words| { app.watch_typed(ui, what, &words) });
    on!(on_row_seen, |app, _ui, key| { app.watch_row_seen(&key) });
    on!(on_card_seen, |app, ui, key| { app.watch_card_seen(ui, &key) });
    on!(on_open, |app, ui, key| { app.open_card(ui, &key) });
    on!(on_back, |app, ui| { app.watch_back(ui) });
    on!(on_show_all, |app, ui, key| { app.watch_all_of(ui, &key) });
    on!(on_browse, |app, ui, service| { app.browse_service(ui, &service, None) });
    on!(on_show_only, |app, ui, only| { app.watch_only(ui, only) });
    on!(on_more, |app, ui| { app.watch_more(ui) });
    on!(on_show_list, |app, ui, shows, newest, sold| { app.watch_list(ui, shows, newest, sold) });
    on!(on_search, |app, ui, words| { app.find_titles(ui, &words) });
    on!(on_mark, |app, ui| { app.mark_title(ui) });
    on!(on_go, |app, ui, at| { app.go_watch(ui, at as usize) });
    on!(on_go_everyone, |app, ui| { app.go_everyone(ui) });
    on!(on_hint, |app, ui, id| { app.follow_hint(ui, &id) });
    on!(on_act_empty, |app, ui| { app.follow_hint(ui, crate::watch_show::TO_PLUGINS) });
    on!(on_go_credit, |app, ui, page| { app.open_address(ui, &page) });
}

/// What a row's answer is kept under: a search's rows by its words too, which another search
/// has others of.
pub(crate) fn read_key(row: &Row) -> String {
    match row {
        Row::OwnFound(words) | Row::Found(words) => format!("{} {words}", row.key()), // (not shown)
        _ => row.key(),
    }
}
