//! Music: Home's tab for it, what a search found, an artist's page and an album's. What
//! there is and where it is opened is Crumpet Fetch's to say (`crumpet_fetch::music`); this
//! asks for it off the interface's thread and remembers which page the person is on. (How it
//! is written on the screen is in `albums_show.rs`, and its plugins are in
//! `albums_plugins.rs`. The soft music while someone looks about is another thing, and is in
//! `music.rs`.)
//!
//! Nothing is asked of anyone before the tab is opened. Then one list is fetched and
//! searched here, so nobody learns what was looked for.

use crate::i18n;
use crate::{Albums, App, AppWindow, Store};
use crumpet_fetch::music::about::{self, More};
use crumpet_fetch::music::front::{self, AlbumPage, ArtistPage, Card, Opens, Row, Shown, Theirs};
use crumpet_fetch::music::{self, Ask, Id, List, Pages, Track};
use crumpet_fetch::parental::Policy;
use crumpet_fetch_accounts::media_server;
use slint::{ComponentHandle, Global, Model};
use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

/// The tab's number (`Store.home-tab`).
pub(crate) const TAB: i32 = 4;

/// The list is asked for again after this long, in seconds. (Fetch looks for a newer one
/// once a week, whatever this says.)
const STALE: u64 = 24 * 60 * 60;
/// And after it could not be had: not each time somebody comes by.
const AGAIN: u64 = 60;
/// The person's own servers are read again after this long.
const OWN_STALE: u64 = 30 * 60;
/// How many cards a row's own page begins with, and how many are added at its end.
const HELPING: usize = 120;

/// Where the person is: the last step is what is shown, and Back goes to the one before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// All of a row.
    Whole(Row),
    Found(String),
    Artist(Id),
    Album(Id),
}

/// All of a row, as far as it has been gone through.
#[derive(Debug, Clone)]
pub(crate) struct Whole {
    pub(crate) row: Row,
    pub(crate) cards: Vec<Card>,
    pub(crate) more: bool,
    pub(crate) asking: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Page {
    Artist(ArtistPage),
    Album(AlbumPage),
}

/// An album's songs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Songs {
    Asked,
    Here(Vec<Track>),
    Failed,
}

/// An artist's page or an album's.
#[derive(Debug, Clone)]
pub(crate) struct Opened {
    pub(crate) step: Step,
    /// What its card said: there at once, while the list is gone through.
    pub(crate) card: Option<Card>,
    pub(crate) page: Option<Page>,
    pub(crate) more: More,
    pub(crate) songs: Songs,
    /// It is being looked for in the list.
    pub(crate) asking: bool,
}

#[derive(Default)]
pub(crate) struct Listening {
    /// Bumped when everything is to be laid out anew (another country, a sign-in): a late
    /// answer from before is dropped.
    turn: u64,
    /// The same for a search: only the newest question's answer counts.
    question: u64,
    /// When the list was last asked for, in seconds since 1970; 0 for never.
    since: u64,
    own_asked: u64,
    /// The list is on its way.
    pub(crate) asking: bool,
    /// It could not be had, now or from before.
    pub(crate) unread: bool,
    pub(crate) list: Option<Arc<List>>,
    /// What the person has was read: before that nothing can be said of it.
    pub(crate) laid: bool,
    /// They are signed in to a server of their own.
    pub(crate) has_server: bool,
    /// (Behind an `Arc`: it goes along with every question, and may be a large library.)
    pub(crate) theirs: Arc<Theirs>,
    /// Every address a server of theirs was at since the start (see `Watching::homes`).
    homes: HashSet<String>,
    /// The front page.
    pub(crate) rows: Rows,
    /// What the search found; `None` while it is looked for.
    pub(crate) found: Option<Rows>,
    pub(crate) whole: Option<Whole>,
    pub(crate) trail: Vec<Step>,
    /// The pages on the way here, so that Back has them at once.
    pub(crate) opened: Vec<Opened>,
    /// The country, the language and Family mode everything was laid out for.
    goes_by: String,
}

/// Rows with what is in each.
type Rows = Vec<(Row, Shown)>;

/// What stands in for the list where it could not be had: the person's own music is shown
/// all the same.
static NO_LIST: LazyLock<Arc<List>> = LazyLock::new(|| {
    let none = "crumpet-music\t1\t2026-01-01\nartists\t0\nalbums\t0\nsongs\t0\nnew\t0\nnow\t0\nend\n"; // (not shown)
    Arc::new(List::read(none).expect("a list of nothing"))
});

impl Listening {
    pub(crate) fn on(&self) -> Option<&Step> {
        self.trail.last()
    }

    pub(crate) fn page(&self) -> Option<&Opened> {
        let on = self.on()?;
        self.opened.iter().find(|opened| opened.step == *on)
    }

    fn page_of(&mut self, step: &Step) -> Option<&mut Opened> {
        self.opened.iter_mut().find(|opened| opened.step == *step)
    }

    fn list_or_none(&self) -> Arc<List> {
        self.list.clone().unwrap_or_else(|| NO_LIST.clone())
    }

    /// A search has its answer: kept, unless another was asked since. Says whether it was.
    fn answered(&mut self, question: u64, found: Rows) -> bool {
        let newest = self.question == question;
        if newest {
            self.found = Some(found);
        }
        newest
    }

    /// The list has come, or has not: then one from before goes on being used.
    fn list_came(&mut self, read: crumpet_fetch::Result<(Arc<List>, Rows)>) {
        self.asking = false;
        if let Ok((list, rows)) = read {
            self.list = Some(list);
            self.rows = rows;
        }
        self.unread = self.list.is_none();
    }

    /// Everything that was laid out goes: Family mode, or something else that decides what may
    /// be shown, is another. (Kept is the list: it is everybody's.) What is searched for from
    /// here on goes by the new one, though the rest of what they have is still being read.
    fn start_over(&mut self, policy: Policy) {
        Arc::make_mut(&mut self.theirs).policy = policy;
        self.laid = false;
        // (A search that is under way has gone by what was.)
        self.question += 1;
        self.trail.clear();
        self.opened.clear();
        self.rows.clear();
        self.found = None;
        self.whole = None;
    }

    /// What the person has or chose is another now.
    fn has_now(&mut self, theirs: Theirs) {
        self.homes.extend(theirs.shelves.iter().map(|shelf| shelf.address.clone()));
        self.theirs = Arc::new(theirs);
    }

    /// Whether an address is at a server that was theirs and is not now.
    pub(crate) fn was_home(&self, address: &str) -> bool {
        self.theirs.at_home(address).is_none() && self.homes.iter().any(|home| crate::watch::is_at(home, address))
    }

    /// The person signs out of this server: nothing asks it for a cover any more, not even
    /// before the pages are gone through again, and an answer that is on its way with what they
    /// had does not bring it back.
    pub(crate) fn without(&mut self, server: &str) {
        self.turn += 1;
        let theirs = Arc::make_mut(&mut self.theirs);
        let (left, gone): (Vec<_>, Vec<_>) =
            std::mem::take(&mut theirs.shelves).into_iter().partition(|shelf| shelf.server != server);
        theirs.shelves = left;
        let gone = Theirs { shelves: gone, ..Theirs::default() };
        let strip = |picture: &mut Option<String>| {
            if picture.as_deref().is_some_and(|address| gone.at_home(address).is_some()) {
                *picture = None;
            }
        };
        let rows = self.rows.iter_mut().chain(self.found.iter_mut().flatten());
        rows.flat_map(|(_, shown)| &mut shown.cards).for_each(|card| strip(&mut card.picture));
        self.whole.iter_mut().flat_map(|whole| &mut whole.cards).for_each(|card| strip(&mut card.picture));
        for opened in &mut self.opened {
            opened.card.iter_mut().for_each(|card| strip(&mut card.picture));
            match &mut opened.page {
                Some(Page::Artist(page)) => page.albums.iter_mut().for_each(|card| strip(&mut card.picture)),
                Some(Page::Album(page)) => strip(&mut page.picture),
                None => {}
            }
        }
    }

    /// A card by its key, wherever it stands.
    pub(crate) fn card(&self, key: &str) -> Option<&Card> {
        let rows = self.rows.iter().chain(self.found.iter().flatten()).flat_map(|(_, shown)| &shown.cards);
        let whole = self.whole.iter().flat_map(|whole| &whole.cards);
        let pages = self.opened.iter().flat_map(|opened| match &opened.page {
            Some(Page::Artist(page)) => page.albums.iter().chain(&page.songs),
            _ => [].iter().chain(&[]),
        });
        rows.chain(whole).chain(pages).find(|card| card.key == key)
    }
}

/// Whether a server's music is read now: where that was a while ago or never, by a clock that
/// may have been set back, and not where the server is switched off.
fn is_read_again(before: Option<u64>, on: bool, now: u64) -> bool {
    on && before.is_none_or(|read| read.abs_diff(now) >= OWN_STALE)
}

fn read_rows(rows: Vec<Row>, list: &List, theirs: &Theirs) -> Rows {
    rows.into_iter().map(|row| (row.clone(), row.read(list, theirs))).collect()
}

impl App {
    /// Everything a question needs.
    pub(crate) fn albums_ask(&self) -> Ask {
        Ask::new(i18n::language(), &self.country(), self.dirs.cache.join("music"))
        // (not shown)
    }

    /// What the person has and chose, as the files have it now. (Asks the keyring: not for
    /// the interface's thread.)
    fn albums_theirs(&self) -> Theirs {
        let files = self.watch_files();
        Theirs {
            shelves: media_server::music_shelves(&self.keeper, &files.shelves),
            choices: front::Choices::open(&files.choices).unwrap_or_default(),
            policy: self.watch_policy(),
        }
    }

    /// The tab is on, and no other page is.
    pub(crate) fn on_albums(&self, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        store.get_page() == 0 && store.get_home_tab() == TAB
    }

    /// The tab was opened: what is in it is read, unless that is not long ago.
    pub(crate) fn open_albums(self: &Arc<Self>, ui: &AppWindow) {
        let (goes_by, policy) = (self.watch_goes_by(), self.watch_policy());
        let now = crate::state::now_unix() as u64;
        let (other, begin) = {
            let mut listening = self.listening.lock().unwrap();
            let other = listening.goes_by != goes_by;
            listening.goes_by = goes_by;
            if other {
                listening.start_over(policy);
            }
            // (Either way round: a clock that was ahead may have been set back.)
            let stale = listening.since.abs_diff(now) > if listening.unread { AGAIN } else { STALE };
            (other, stale && !listening.asking)
        };
        if begin {
            return self.read_albums(ui, true);
        }
        if other {
            return self.read_albums(ui, false);
        }
        self.paint_albums(ui);
        self.read_own_music();
    }

    /// Back at its front page, from wherever in it the person was.
    pub(crate) fn albums_to_front(self: &Arc<Self>, ui: &AppWindow) {
        self.leave_albums();
        self.open_albums(ui);
    }

    /// Lay the tab out from what the person has now, and with `afresh` from the list as it is
    /// now. Their own music does not wait for the list, which is some megabytes the first time.
    fn read_albums(self: &Arc<Self>, ui: &AppWindow, afresh: bool) {
        let turn = {
            let mut listening = self.listening.lock().unwrap();
            listening.turn += 1;
            if afresh {
                listening.asking = true;
                listening.since = crate::state::now_unix() as u64;
            }
            listening.turn
        };
        self.paint_albums(ui);
        self.job(
            |app| {
                let theirs = app.albums_theirs();
                let has_server = !media_server::servers(&app.keeper).is_empty();
                let list = app.listening.lock().unwrap().list_or_none();
                let rows = read_rows(front::rows(&theirs), &list, &theirs);
                (theirs, has_server, rows)
            },
            move |app, ui, (theirs, has_server, rows)| {
                let still = {
                    let mut listening = app.listening.lock().unwrap();
                    let still = listening.turn == turn;
                    if still {
                        listening.laid = true;
                        listening.has_now(theirs);
                        listening.has_server = has_server;
                        listening.rows = rows;
                    }
                    still
                };
                if still {
                    app.paint_albums(ui);
                    app.read_steps(ui);
                }
                // (Whatever was changed meanwhile: whoever asked for it is the one to fetch it.)
                if afresh {
                    app.read_album_list(turn);
                }
                if still && app.on_albums(ui) {
                    app.read_own_music();
                }
            },
        );
    }

    fn read_album_list(self: &Arc<Self>, turn: u64) {
        self.job(
            |app| {
                let list = Arc::new(music::load(app.catalog().http().as_ref(), &app.albums_ask())?);
                let theirs = app.listening.lock().unwrap().theirs.clone();
                let rows = read_rows(front::rows(&theirs), &list, &theirs);
                Ok((list, rows))
            },
            move |app, ui, read: crumpet_fetch::Result<_>| {
                {
                    let mut listening = app.listening.lock().unwrap();
                    // (Something else was changed meanwhile: whoever changed it asks anew.)
                    if listening.turn != turn {
                        if let Ok((list, _)) = read {
                            listening.list = Some(list);
                        }
                        listening.asking = false;
                        listening.unread = listening.list.is_none();
                        drop(listening);
                        return app.read_albums(ui, false);
                    }
                    listening.list_came(read);
                }
                app.paint_albums(ui);
                app.read_steps(ui);
            },
        );
    }

    /// The person asks for the list again.
    fn albums_again(self: &Arc<Self>, ui: &AppWindow) {
        if !self.listening.lock().unwrap().asking {
            self.read_albums(ui, true);
        }
    }

    /// What the person has or chose changed here (a sign-in, a switch): everything is laid
    /// out again if the tab was ever looked at.
    pub(crate) fn albums_changed(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut listening = self.listening.lock().unwrap();
            if listening.since == 0 {
                return;
            }
            listening.own_asked = 0;
        }
        self.read_albums(ui, false);
    }

    /// The music on the servers is read again where that was a while ago, quietly: one that is
    /// off is no news. One that is switched off is left alone.
    fn read_own_music(self: &Arc<Self>) {
        let now = crate::state::now_unix() as u64;
        {
            let mut listening = self.listening.lock().unwrap();
            if !listening.has_server || listening.own_asked.abs_diff(now) < OWN_STALE {
                return;
            }
            listening.own_asked = now;
        }
        self.job(
            move |app| {
                let files = app.watch_files();
                let kept = media_server::music_shelves(&app.keeper, &files.shelves);
                let choices = front::Choices::open(&files.choices).unwrap_or_default();
                let mut changed = false;
                for server in media_server::servers(&app.keeper) {
                    let before = kept.iter().find(|shelf| shelf.server == server.id && shelf.user == server.user);
                    let on = choices.has(&server.software.plugin());
                    if !is_read_again(before.map(|shelf| shelf.read), on, now) {
                        continue;
                    }
                    let http = app.catalog().http();
                    let read = media_server::refresh_music(http.as_ref(), &app.keeper, &files.shelves, &server);
                    changed |= read.is_ok_and(|shelf| {
                        before.is_none_or(|before| before.albums != shelf.albums || before.artists != shelf.artists)
                    });
                }
                changed
            },
            |app, ui, changed| {
                if changed {
                    app.read_albums(ui, false);
                }
            },
        );
    }

    /// What the page the person is on shows is gone through again, and all that Back leads to:
    /// the list has come, or what they have is another.
    fn read_steps(self: &Arc<Self>, ui: &AppWindow) {
        let mut steps = self.listening.lock().unwrap().trail.clone();
        steps.reverse();
        let mut done: Vec<Step> = Vec::new();
        for step in steps {
            if done.contains(&step) {
                continue;
            }
            done.push(step.clone());
            match step {
                Step::Found(words) => self.look_for_music(words),
                Step::Whole(_) => self.read_whole(ui, 0),
                step => self.read_music_page(step),
            }
        }
    }

    fn albums_step(self: &Arc<Self>, ui: &AppWindow, step: Step) {
        {
            let mut listening = self.listening.lock().unwrap();
            if listening.on() != Some(&step) {
                listening.trail.push(step);
            }
        }
        self.paint_albums(ui);
        let albums = Albums::get(ui);
        albums.set_top_tick(albums.get_top_tick() + 1);
    }

    /// One page back. Does nothing on the front page.
    pub(crate) fn albums_back(self: &Arc<Self>, ui: &AppWindow) {
        let on = {
            let mut listening = self.listening.lock().unwrap();
            if let Some(left) = listening.trail.pop() {
                if !listening.trail.contains(&left) {
                    listening.opened.retain(|opened| opened.step != left);
                }
            }
            if !listening.trail.iter().any(|step| matches!(step, Step::Whole(_))) {
                listening.whole = None;
            }
            listening.on().cloned()
        };
        if on.is_none() {
            ui.global::<Store>().set_query(Default::default());
        }
        self.paint_albums(ui);
    }

    /// The tab was left, or pressed again: it begins at its front page. Says whether it was on
    /// another of its pages.
    pub(crate) fn leave_albums(&self) -> bool {
        let mut listening = self.listening.lock().unwrap();
        let deeper = !listening.trail.is_empty();
        listening.trail.clear();
        listening.opened.clear();
        listening.whole = None;
        deeper
    }

    /// Search among artists, albums and songs.
    pub(crate) fn find_music(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return;
        }
        {
            let mut listening = self.listening.lock().unwrap();
            // (A search begins anew from the front page: Back leads there.)
            listening.trail.clear();
            listening.opened.clear();
            listening.whole = None;
            listening.found = None;
        }
        self.albums_step(ui, Step::Found(words.clone()));
        self.look_for_music(words);
    }

    /// Go through the list, which is tens of megabytes: on another thread, and only for the
    /// question that was asked last.
    fn look_for_music(self: &Arc<Self>, words: String) {
        let question = {
            let mut listening = self.listening.lock().unwrap();
            listening.question += 1;
            // (It is on its way, and looked through as it comes.)
            if listening.asking && listening.list.is_none() {
                return;
            }
            listening.question
        };
        self.job(
            move |app| {
                let (list, theirs) = {
                    let listening = app.listening.lock().unwrap();
                    if listening.question != question {
                        return None;
                    }
                    (listening.list_or_none(), listening.theirs.clone())
                };
                Some(read_rows(front::found(&theirs, &words), &list, &theirs))
            },
            move |app, ui, found| {
                let taken = found.is_some_and(|found| app.listening.lock().unwrap().answered(question, found));
                if taken {
                    app.paint_albums(ui);
                }
            },
        );
    }

    /// A page of its own for a row that has more than a row holds.
    pub(crate) fn whole_row(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let row = {
            let listening = self.listening.lock().unwrap();
            let found = matches!(listening.on(), Some(Step::Found(_)));
            let rows = if found { listening.found.as_ref() } else { Some(&listening.rows) };
            rows.into_iter().flatten().map(|(row, _)| row).find(|row| row.key() == key).cloned()
        };
        let Some(row) = row else { return };
        self.listening.lock().unwrap().whole =
            Some(Whole { row: row.clone(), cards: Vec::new(), more: false, asking: true });
        self.albums_step(ui, Step::Whole(row));
        self.read_whole(ui, HELPING);
    }

    /// The end of it has come into view.
    fn whole_more(self: &Arc<Self>, ui: &AppWindow) {
        let ready = {
            let mut listening = self.listening.lock().unwrap();
            let ready = listening.whole.as_mut().filter(|whole| whole.more && !whole.asking);
            ready.map(|whole| whole.asking = true).is_some()
        };
        if ready {
            self.read_whole(ui, HELPING);
        }
    }

    /// Go through it for as many as are there and `further` ones.
    fn read_whole(self: &Arc<Self>, ui: &AppWindow, further: usize) {
        let (row, wanted, list, theirs) = {
            let mut listening = self.listening.lock().unwrap();
            let (list, theirs) = (listening.list_or_none(), listening.theirs.clone());
            let Some(whole) = listening.whole.as_mut() else { return };
            whole.asking = true;
            (whole.row.clone(), (whole.cards.len() + further).max(HELPING), list, theirs)
        };
        self.paint_albums(ui);
        let of = row.clone();
        self.job(
            move |_| row.cards(&list, &theirs, wanted + 1),
            move |app, ui, mut cards| {
                {
                    let mut listening = app.listening.lock().unwrap();
                    let Some(whole) = listening.whole.as_mut().filter(|whole| whole.row == of) else { return };
                    whole.asking = false;
                    whole.more = cards.len() > wanted;
                    cards.truncate(wanted);
                    whole.cards = cards;
                }
                app.paint_albums(ui);
            },
        );
    }

    /// A card or a song was pressed.
    pub(crate) fn open_music(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let card = self.listening.lock().unwrap().card(key).cloned();
        let Some(card) = card else { return };
        match card.opens.clone() {
            Opens::Artist(id) => self.open_music_page(ui, Step::Artist(id), Some(card)),
            // (A song's card has the song's name, not its album's.)
            Opens::Album(id) if card.kind.is_none() && !card.own => self.open_music_page(ui, Step::Album(id), None),
            Opens::Album(id) => self.open_music_page(ui, Step::Album(id), Some(card)),
            Opens::Own(address) => self.open_own_server(ui, &address),
        }
    }

    /// Who made the album whose page is open was pressed.
    fn open_maker(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if let Some(id) = Id::parse(id) {
            self.open_music_page(ui, Step::Artist(id), None);
        }
    }

    fn open_music_page(self: &Arc<Self>, ui: &AppWindow, step: Step, card: Option<Card>) {
        {
            let mut listening = self.listening.lock().unwrap();
            if listening.page_of(&step).is_none() {
                let (more, songs) = (More::default(), Songs::Asked);
                listening.opened.push(Opened { step: step.clone(), card, page: None, more, songs, asking: true });
            }
        }
        self.albums_step(ui, step.clone());
        self.read_music_page(step);
    }

    fn read_music_page(self: &Arc<Self>, step: Step) {
        let (list, theirs) = {
            let listening = self.listening.lock().unwrap();
            // (It is on its way: see `read_steps`.)
            if listening.asking && listening.list.is_none() {
                return;
            }
            (listening.list_or_none(), listening.theirs.clone())
        };
        let of = step.clone();
        self.job(
            move |app| {
                let ask = app.albums_ask();
                match step {
                    Step::Artist(id) => front::artist(&list, &theirs, &ask, id).map(Page::Artist),
                    Step::Album(id) => front::album(&list, &theirs, &ask, id).map(Page::Album),
                    _ => None,
                }
            },
            move |app, ui, page| {
                let pages = {
                    let mut listening = app.listening.lock().unwrap();
                    let Some(opened) = listening.page_of(&of) else { return };
                    opened.asking = false;
                    opened.page = page;
                    if opened.page.is_none() {
                        // (There is no such page any more: nor what was said on it.)
                        (opened.more, opened.songs, opened.card) = (More::default(), Songs::Asked, None);
                    }
                    match &opened.page {
                        Some(Page::Artist(page)) => Some(page.artist.pages.clone()),
                        Some(Page::Album(page)) => Some(page.album.pages.clone()),
                        None => None,
                    }
                };
                app.paint_albums(ui);
                if let Some(pages) = pages {
                    app.read_about(of.clone(), pages);
                    app.read_songs(of);
                }
            },
        );
    }

    /// The words and the photo, from Wikidata, Wikipedia and Wikimedia Commons.
    fn read_about(self: &Arc<Self>, of: Step, pages: Pages) {
        self.job(
            {
                let artist = matches!(of, Step::Artist(_));
                move |app| {
                    let (http, ask) = (app.catalog().http(), app.albums_ask());
                    if artist {
                        about::artist(http.as_ref(), &ask, &pages)
                    } else {
                        about::album(http.as_ref(), &ask, &pages)
                    }
                }
            },
            move |app, ui, more| {
                // (Without it the page has everything the list knows.)
                let Ok(more) = more else { return };
                if let Some(opened) = app.listening.lock().unwrap().page_of(&of).filter(|on| on.page.is_some()) {
                    opened.more = more;
                }
                app.paint_albums(ui);
            },
        );
    }

    /// An album's songs.
    fn read_songs(self: &Arc<Self>, of: Step) {
        let Step::Album(id) = of else { return };
        self.job(
            move |app| {
                let theirs = app.listening.lock().unwrap().theirs.clone();
                front::songs(app.catalog().http().as_ref(), &theirs, &app.albums_ask(), id)
            },
            move |app, ui, songs| {
                if let Some(opened) = app.listening.lock().unwrap().page_of(&of).filter(|on| on.page.is_some()) {
                    opened.songs = songs.map_or(Songs::Failed, Songs::Here);
                }
                app.paint_albums(ui);
            },
        );
    }

    /// The person asks for the songs again, which did not come.
    fn songs_again(self: &Arc<Self>, ui: &AppWindow) {
        let of = {
            let mut listening = self.listening.lock().unwrap();
            let Some(step) = listening.on().cloned() else { return };
            let Some(opened) = listening.page_of(&step) else { return };
            opened.songs = Songs::Asked;
            step
        };
        self.paint_albums(ui);
        self.read_songs(of);
    }

    /// One of the places the open artist or album is opened at, by its place in the list: the
    /// person's own servers first, then the services.
    pub(crate) fn go_listen(self: &Arc<Self>, ui: &AppWindow, at: usize) {
        let (own, url) = {
            let listening = self.listening.lock().unwrap();
            let (own, services) = match listening.page().and_then(|opened| opened.page.as_ref()) {
                Some(Page::Artist(page)) => (&page.own, &page.at),
                Some(Page::Album(page)) => (&page.own, &page.at),
                None => return,
            };
            match own.get(at) {
                Some(own) => (true, own.address.clone()),
                None => match services.get(at - own.len()) {
                    Some(service) => (false, service.way.url.clone()),
                    None => return,
                },
            }
        };
        if own {
            self.open_own_server(ui, &url);
        } else {
            self.open_address(ui, &url);
        }
    }
}

/// Connect what these pages can ask for.
pub(crate) fn connect(ui: &AppWindow, app: &Arc<App>) {
    let albums = Albums::get(ui);
    macro_rules! on {
        ($setter:ident, |$app:ident, $ui:ident $(, $arg:ident)*| $body:block) => {
            albums.$setter({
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
    on!(on_here, |app, ui| { app.open_albums(ui) });
    on!(on_to_front, |app, ui| { app.albums_to_front(ui) });
    albums.on_row_at({
        let weak = ui.as_weak();
        move |key| {
            let Some(ui) = weak.upgrade() else { return -1 };
            let at = Albums::get(&ui).get_rows().iter().position(|row| row.key == key);
            at.map_or(-1, |at| at as i32)
        }
    });
    on!(on_again, |app, ui| { app.albums_again(ui) });
    on!(on_card_seen, |app, ui, key| { app.album_card_seen(ui, &key) });
    on!(on_open, |app, ui, key| { app.open_music(ui, &key) });
    on!(on_open_maker, |app, ui, id| { app.open_maker(ui, &id) });
    on!(on_back, |app, ui| { app.albums_back(ui) });
    on!(on_show_all, |app, ui, key| { app.whole_row(ui, &key) });
    on!(on_more, |app, ui| { app.whole_more(ui) });
    on!(on_search, |app, ui, words| { app.find_music(ui, &words) });
    on!(on_songs_again, |app, ui| { app.songs_again(ui) });
    on!(on_go, |app, ui, at| { app.go_listen(ui, at as usize) });
    on!(on_hint, |app, ui, id| { app.follow_hint(ui, &id) });
    on!(on_go_credit, |app, ui, page| { app.open_address(ui, &page) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (It is made only where the real one could not be had, which no other test comes by.)
    #[test]
    fn a_list_of_nothing_is_a_list() {
        assert_eq!(NO_LIST.artists().count() + NO_LIST.albums().count(), 0);
        assert!(front::artist(&NO_LIST, &Theirs::default(), &Ask::new("en", "US", "x".into()), an_id()).is_none());
    }

    /// The answer to an older question can come after the newer one's.
    #[test]
    fn only_the_newest_question_is_answered() {
        let mut listening = Listening { question: 2, ..Listening::default() };
        let found = |name: &str| vec![(Row::AlbumsFound(name.into()), Shown::default())];
        assert!(!listening.answered(1, found("older")) && listening.found.is_none());
        assert!(listening.answered(2, found("newer")));
        assert!(!listening.answered(1, found("older")));
        assert_eq!(listening.found.unwrap()[0].0, Row::AlbumsFound("newer".into()));
    }

    /// One that did not come is said only where there is none from before.
    #[test]
    fn a_list_that_fails_does_not_replace_one_that_is_here() {
        let failed = || Err(crumpet_fetch::Error::Network("no answer".into()));
        let mut listening = Listening { asking: true, ..Listening::default() };
        listening.list_came(failed());
        assert!(listening.unread && !listening.asking && listening.list.is_none());
        let rows = vec![(Row::Own, Shown::default())];
        listening.list_came(Ok((NO_LIST.clone(), rows)));
        assert!(!listening.unread && listening.list.is_some());
        listening.list_came(failed());
        assert!(!listening.unread && listening.list.is_some() && listening.rows.len() == 1);
    }

    #[test]
    fn a_server_is_read_again_after_a_while_unless_it_is_off() {
        let now = 1_800_000_000;
        assert!(is_read_again(None, true, now) && is_read_again(Some(now - OWN_STALE), true, now));
        assert!(!is_read_again(Some(now), true, now) && !is_read_again(Some(now + 5), true, now));
        assert!(is_read_again(Some(now + OWN_STALE), true, now), "the clock was ahead");
        assert!(!is_read_again(None, false, now) && !is_read_again(Some(0), false, now));
    }

    /// A search right after Family mode was switched on goes by it already.
    #[test]
    fn starting_over_leaves_nothing_that_went_by_what_was() {
        let mut listening = Listening { laid: true, question: 1, ..Listening::default() };
        listening.trail = vec![Step::Found("paper".into())];
        listening.start_over(Policy { family_mode: true, ..Policy::default() });
        assert!(listening.theirs.policy.family_mode && !listening.laid);
        assert!(!listening.answered(1, Vec::new()) && listening.on().is_none());
    }

    /// Signed out, or the server moved: a card may still have a cover at the address.
    #[test]
    fn a_cover_that_was_at_home_is_not_anybodys() {
        let shelf = |server: &str, address: &str| crumpet_fetch::music::shelf::Shelf {
            software: crumpet_fetch::watch::shelf::Software::Jellyfin,
            server: server.into(),
            user: String::new(),
            name: String::new(),
            address: address.into(),
            artists: Vec::new(),
            albums: Vec::new(),
            read: 0,
        };
        let has = |shelves| Theirs { shelves, ..Theirs::default() };
        let (at_a, at_b) = ("https://a.example.org/Items/1", "https://b.example.org/Items/1");
        let mut listening = Listening::default();
        listening.has_now(has(vec![shelf("a", "https://a.example.org"), shelf("b", "https://b.example.org")]));
        assert!(!listening.was_home(at_a) && !listening.was_home(at_b));
        let turn = listening.turn;
        listening.without("a");
        assert!(listening.was_home(at_a) && !listening.was_home(at_b));
        assert!(listening.turn != turn, "an answer on its way does not bring it back");
        listening.start_over(Policy::default());
        listening.has_now(has(vec![shelf("b", "https://moved.example.org")]));
        assert!(listening.was_home(at_a) && listening.was_home(at_b));
        listening.has_now(has(vec![shelf("a", "https://a.example.org")]));
        assert!(!listening.was_home(at_a), "signed in there again");
    }

    fn an_id() -> Id {
        Id::parse("48117b90-a16e-34ca-a514-19c702df1158").unwrap()
    }
}
