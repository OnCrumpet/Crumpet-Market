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
use slint::{ComponentHandle, Global, Model};
use std::collections::{HashMap, HashSet};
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
const DAY: u64 = 24 * 60 * 60;

/// A row as it stands: what is known of it now.
#[derive(Debug, PartialEq)]
pub(crate) enum Reading<'a> {
    Asked,
    Here(&'a Shown),
    Failed,
}

/// What was asked for one row. What it had stays until there is something newer.
#[derive(Debug, Default)]
struct Asked {
    number: u64,
    asking: bool,
    /// What it goes by is another now, or nobody answered: it is asked for again when it is
    /// next looked at.
    stale: bool,
    /// It goes by what the person has, marked or switched on.
    of_theirs: bool,
    /// For what is true of one day only: which day it was asked for.
    day: Option<u64>,
    shown: Option<Shown>,
}

/// The rows' answers, by [`read_key`]. Each question has a number, and an answer counts only
/// while its question is the last one asked for that row: it may come after the person signed
/// out, chose otherwise or asked again.
#[derive(Debug, Default)]
pub(crate) struct Answers(HashMap<String, Asked>);

impl Answers {
    fn ask(&mut self, row: &Row, number: u64, unix: u64) {
        let asked = self.0.entry(read_key(row)).or_default();
        (asked.number, asked.asking, asked.stale) = (number, true, false);
        asked.of_theirs = of_theirs(row);
        // (Yesterday's episodes are not today's, whether anybody answers or not.)
        let day = matches!(row, Row::Today).then_some(unix / DAY);
        if asked.day != day {
            asked.shown = None;
        }
        asked.day = day;
    }

    /// Says whether it was still waited for. (Nobody answering leaves what was there.)
    fn came(&mut self, key: &str, number: u64, shown: Option<Shown>) -> bool {
        let Some(row) = self.0.get_mut(key).filter(|row| row.number == number) else { return false };
        row.asking = false;
        match shown {
            Some(shown) => row.shown = Some(shown),
            None => row.stale = true,
        }
        true
    }

    /// Nobody asked for it yet, or it is to be asked for again.
    fn wants(&self, key: &str) -> bool {
        self.0.get(key).is_none_or(|row| row.stale)
    }

    /// Everything is to be asked for again as it is looked at, or only what goes by what the
    /// person has. (Also what is not laid out just now, under "Movies" alone for instance.)
    fn outdated(&mut self, only_theirs: bool) {
        self.0.values_mut().filter(|row| row.of_theirs || !only_theirs).for_each(|row| row.stale = true);
    }

    /// What was true of another day only is to be asked for again.
    fn another_day(&mut self, unix: u64) {
        let gone = |row: &&mut Asked| row.day.is_some_and(|day| day != unix / DAY);
        self.0.values_mut().filter(gone).for_each(|row| row.stale = true);
    }

    /// `None` for a row nobody has looked at.
    pub(crate) fn reading(&self, key: &str) -> Option<Reading<'_>> {
        let row = self.0.get(key)?;
        Some(match &row.shown {
            Some(shown) => Reading::Here(shown),
            None if row.asking => Reading::Asked,
            None => Reading::Failed,
        })
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        self.0.values().filter_map(|row| row.shown.as_ref()).flat_map(|shown| &shown.cards)
    }

    fn renew(&mut self, theirs: &Theirs) {
        let shown = self.0.values_mut().filter_map(|row| row.shown.as_mut());
        shown.flat_map(|shown| &mut shown.cards).for_each(|card| card.renew(theirs));
    }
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
    /// The number of the last question, as with the rows ([`Answers`]).
    number: u64,
    /// It is being read again from its first page: what stands there goes once that is here.
    anew: bool,
    /// How many pages in a row brought next to nothing.
    thin: u32,
}

/// A page of a service's list that brings no more than this is a thin one (Family mode leaves
/// out what nobody rated, which is most of television).
const FEW: usize = 4;
/// After so many thin pages nobody goes on by themselves: each page may cost one of the
/// month's questions, and the end of such a list is far.
const THIN: u32 = 2;

impl Listed {
    /// There is more, and it is for the person to say whether to go on.
    pub(crate) fn rests(&self) -> bool {
        self.more && self.thin >= THIN
    }

    /// What came of the question with this number. Says whether it was still waited for: it
    /// may be another list by now, or another order of it.
    fn came(&mut self, number: u64, page: Option<watch::Page>) -> bool {
        if self.number != number {
            return false;
        }
        self.asking = false;
        match page {
            Some(page) => self.add(page),
            None => self.failed = true,
        }
        true
    }

    /// A page came: the titles not there yet are put after the others.
    fn add(&mut self, page: watch::Page) {
        if std::mem::take(&mut self.anew) {
            self.titles.clear();
            self.left_out = 0;
        }
        self.here = page.here;
        self.left_out += page.left_out;
        self.more = page.more;
        self.note = page.note;
        // (The page after goes on with whoever answered this one.)
        self.wanted.page = page.page + 1;
        self.wanted.guide = Some(page.guide);
        let before = self.titles.len();
        for title in page.titles {
            if !self.titles.iter().any(|known| known.id == title.id) {
                self.titles.push(title);
            }
        }
        self.thin = if self.titles.len() - before > FEW { 0 } else { self.thin + 1 };
    }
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
    /// Asking once more may help: nobody answered, rather than nobody knows it.
    pub(crate) may_ask_again: bool,
    /// The number of the last question, as with the rows ([`Answers`]).
    number: u64,
}

#[derive(Default)]
pub(crate) struct Watching {
    /// How many questions were asked. (Never begun again, or an old answer would be taken for
    /// a new one's.)
    asked: u64,
    /// The last question of which services there are and what the person has.
    starting: Option<u64>,
    /// The last question of what the person has and chose, and the last one answered.
    theirs_asked: u64,
    theirs_known: u64,
    /// The pages that are open are to be asked for again as well.
    again: bool,
    /// When the front page was last asked for, in seconds since 1970; 0 for never.
    pub(crate) since: u64,
    own_asked: u64,
    pub(crate) guide: Guide,
    /// The person is signed in to a server of their own.
    pub(crate) has_server: bool,
    pub(crate) services: Vec<Service>,
    pub(crate) theirs: Theirs,
    /// Every address a server of theirs was at since the start. (A card or a page may still have
    /// a picture there after they signed out or the server moved.)
    homes: HashSet<String>,
    /// The front page's rows, and what a search's page has.
    pub(crate) rows: Vec<Row>,
    pub(crate) found: Vec<Row>,
    pub(crate) read: Answers,
    /// It has nothing for the person at all: no service on, no server of their own and
    /// nothing they mean to watch.
    pub(crate) nothing_on: bool,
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

    /// The page of this title, if that was its last question: it may have been closed and opened
    /// again, or asked for again, since.
    fn waited_for(&mut self, id: TitleId, number: u64) -> Option<&mut Opened> {
        self.page_of(id).filter(|opened| opened.number == number)
    }

    fn page_of(&mut self, id: TitleId) -> Option<&mut Opened> {
        self.opened.iter_mut().find(|opened| opened.id == id)
    }

    fn number(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// Everything is known that the front page is made of.
    pub(crate) fn begun(&self) -> bool {
        self.starting.is_none() && self.since > 0 && self.theirs_known == self.theirs_asked
    }

    /// The tab was only just opened: not even which rows it has is known. (On a slow device
    /// that takes a moment.)
    pub(crate) fn only_just_opened(&self) -> bool {
        self.trail.is_empty() && self.rows.is_empty() && !self.begun()
    }

    /// What the person has or chose is another now: said again of everything that is there.
    fn has_now(&mut self, theirs: Theirs) {
        self.homes.extend(theirs.shelves.iter().map(|shelf| shelf.address.clone()));
        self.read.renew(&theirs);
        self.opened.iter_mut().filter_map(|opened| opened.page.as_mut()).for_each(|page| page.renew(&theirs));
        self.theirs = theirs;
    }

    /// They sign out of a server: it is theirs no more from here on, and an answer that is on its
    /// way with what they had does not bring it back.
    fn leave(&mut self, server: &str) {
        let known = self.theirs_known == self.theirs_asked;
        let mut theirs = self.theirs.clone();
        theirs.shelves.retain(|shelf| shelf.server != server);
        self.has_now(theirs);
        self.theirs_asked = self.number();
        if known {
            self.theirs_known = self.theirs_asked;
        }
    }

    /// Whether an address is at a server that was theirs and is not now.
    pub(crate) fn was_home(&self, address: &str) -> bool {
        self.theirs.at_home(address).is_none() && self.homes.iter().any(|home| is_at(home, address))
    }

    /// Everything goes: another country, another language, or Family mode, under which what
    /// was here may be nothing to show.
    fn begin_anew(&mut self) {
        let before = std::mem::take(self);
        *self = Watching {
            asked: before.asked,
            only: before.only,
            kept: before.kept,
            own_asked: before.own_asked,
            homes: before.homes,
            ..Watching::default()
        };
    }

    /// The services that are switched on.
    pub(crate) fn on_services(&self) -> Vec<Service> {
        front::switched_on(&self.services, &self.theirs.choices)
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        self.read.cards()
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

    fn list_wanted(&mut self) -> Option<(Service, Wanted, u64)> {
        let number = self.number();
        let listed = self.listed.as_mut()?;
        (listed.asking, listed.failed, listed.number) = (true, false, number);
        Some((listed.service.clone(), listed.wanted, number))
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
        let now = crate::state::now_unix() as u64;
        let begin = {
            let mut watching = self.watching.lock().unwrap();
            if !watching.goes_by.is_empty() && watching.goes_by != goes_by {
                watching.begin_anew();
            }
            watching.goes_by = goes_by;
            // (Either way: a clock that was wrong may have been set back.)
            let begin = watching.starting.is_none() && watching.since.abs_diff(now) > STALE;
            begin.then(|| {
                let number = watching.number();
                (watching.starting, watching.theirs_asked) = (Some(number), number);
                number
            })
        };
        self.paint_watch(ui);
        self.read_own_servers();
        // (What nobody answered the last time is tried again.)
        let Some(number) = begin else { return self.read_stale_rows() };
        self.job(
            |app| {
                app.trim_watch_pictures();
                let ask = app.watch_ask();
                let has_server = !media_server::servers(&app.keeper).is_empty();
                let services = watch::services(app.catalog().http().as_ref(), &ask);
                (ask.guide(), has_server, services, app.watch_theirs())
            },
            move |app, ui, (guide, has_server, services, theirs)| {
                let again = {
                    let mut watching = app.watching.lock().unwrap();
                    if watching.starting != Some(number) {
                        return;
                    }
                    watching.starting = None;
                    watching.since = now;
                    watching.guide = guide;
                    watching.has_server = has_server;
                    watching.services = services;
                    watching.read.outdated(false);
                    // (Unless it was asked for again meanwhile, which has the later word.)
                    if watching.theirs_asked == number {
                        watching.theirs_known = number;
                        watching.has_now(theirs);
                    }
                    std::mem::take(&mut watching.again)
                };
                app.lay_out_watch();
                app.paint_watch(ui);
                app.read_stale_rows();
                if again {
                    app.read_pages_again(ui);
                }
            },
        );
    }

    /// Which rows there are, from what is on and what the person has.
    fn lay_out_watch(&self) {
        let family = self.state.lock().unwrap().settings.family_mode;
        let mut watching = self.watching.lock().unwrap();
        // (Before it is known what is switched on, everything would count as on, and be asked
        // for. Whoever hears of it lays them out.)
        if watching.theirs_known != watching.theirs_asked {
            return;
        }
        // (Which rows there are depends on whether there is a key, not on which.)
        let ask = Ask {
            key: if watching.guide == Guide::Streaming { "-".into() } else { String::new() },
            country: self.country(),
            policy: crumpet_fetch::parental::Policy { family_mode: family, ..Default::default() },
            ..Ask::default()
        };
        watching.rows = front::rows(&ask, &watching.services, &watching.theirs, watching.only);
        watching.nothing_on = front::rows(&ask, &watching.services, &watching.theirs, None).is_empty();
        let words = watching.trail.iter().find_map(|step| match step {
            Step::Found(words) => Some(words.clone()),
            _ => None,
        });
        if let Some(words) = words {
            watching.found = front::found(&ask, &watching.theirs, &words);
        }
    }

    /// The person signed in or out, or their key is another: everything is asked for again
    /// when the tab is next looked at, or at once if it is. What is there stays until then, and
    /// the pages that are open stay where they are.
    pub(crate) fn watch_changed(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut watching = self.watching.lock().unwrap();
            (watching.starting, watching.since, watching.again) = (None, 0, true);
        }
        crate::watch_pictures::ask_again();
        if self.on_watch(ui) {
            self.open_watch(ui);
        }
    }

    /// The person signs out of a server: nothing of it is shown or asked for from now on,
    /// however long the server takes to hear of it.
    pub(crate) fn leave_server(self: &Arc<Self>, ui: &AppWindow, server: &str) {
        {
            let mut watching = self.watching.lock().unwrap();
            watching.leave(server);
            watching.read.outdated(true);
        }
        self.listening.lock().unwrap().without(server);
        crate::watch_pictures::forget_theirs();
        self.lay_out_watch();
        self.paint_watch(ui);
        // (Of another server of theirs, from what is kept of it here.)
        self.read_stale_rows();
        self.paint_albums(ui);
    }

    /// The person's choices or lists changed here: the rows that go by them are laid out and
    /// read again, and the others say it of the cards they have.
    pub(crate) fn watch_theirs_changed(self: &Arc<Self>) {
        let number = {
            let mut watching = self.watching.lock().unwrap();
            watching.theirs_asked = watching.number();
            watching.theirs_asked
        };
        self.job(
            |app| (!media_server::servers(&app.keeper).is_empty(), app.watch_theirs()),
            move |app, ui, (has_server, theirs)| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    if watching.theirs_asked != number {
                        return;
                    }
                    watching.has_server = has_server;
                    watching.theirs_known = number;
                    watching.has_now(theirs);
                    watching.read.outdated(true);
                }
                app.lay_out_watch();
                app.paint_watch(ui);
                app.read_stale_rows();
            },
        );
    }

    /// The servers whose lists are older than a while are read again, quietly: one that is
    /// off is no news. One whose plugin is switched off is left alone.
    pub(crate) fn read_own_servers(self: &Arc<Self>) {
        let now = crate::state::now_unix() as u64;
        {
            let mut watching = self.watching.lock().unwrap();
            if watching.own_asked.abs_diff(now) < OWN_STALE {
                return;
            }
            watching.own_asked = now;
        }
        self.job(
            move |app| {
                let files = app.watch_files();
                let kept = media_server::shelves(&app.keeper, &files.shelves);
                let choices = front::Choices::open(&files.choices).unwrap_or_default();
                let mut changed = false;
                for server in media_server::servers(&app.keeper) {
                    let before = kept.iter().find(|shelf| shelf.server == server.id && shelf.user == server.user);
                    let fresh = before.is_some_and(|shelf| shelf.read.abs_diff(now) < OWN_STALE);
                    if fresh || !choices.has(&server.software.plugin()) {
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

    /// A server was switched on: it is not to wait until its turn comes round.
    pub(crate) fn own_servers_are_due(&self) {
        self.watching.lock().unwrap().own_asked = 0;
    }

    /// A row has come into view: what is in it is asked for, once; and again where nobody
    /// answered.
    pub(crate) fn watch_row_seen(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let (row, failed) = {
            let watching = self.watching.lock().unwrap();
            let Some(row) = watching.shown_rows().iter().find(|row| row.key() == key).cloned() else { return };
            if !watching.read.wants(&read_key(&row)) {
                return;
            }
            let failed = watching.read.reading(&read_key(&row)) == Some(Reading::Failed);
            (row, failed)
        };
        self.read_row(row);
        if failed {
            self.paint_watch(ui);
        }
    }

    /// The rows somebody looked at and that are out of date are read again. (A row on the
    /// screen does not come into view once more by itself.)
    fn read_stale_rows(self: &Arc<Self>) {
        let rows: Vec<Row> = {
            let mut watching = self.watching.lock().unwrap();
            watching.read.another_day(crate::state::now_unix() as u64);
            let stale = |row: &&Row| watching.read.0.get(&read_key(row)).is_some_and(|asked| asked.stale);
            watching.rows.iter().chain(&watching.found).filter(stale).cloned().collect()
        };
        rows.into_iter().for_each(|row| self.read_row(row));
    }

    /// Looked at every quarter of an hour: on a TV the tab may be left open past midnight.
    pub(crate) fn watch_goes_on(self: &Arc<Self>, ui: &AppWindow) {
        // (Not while the window is closed to the tray: nobody is looking.)
        if self.on_watch(ui) && ui.window().is_visible() {
            self.read_stale_rows();
        }
    }

    fn read_row(self: &Arc<Self>, row: Row) {
        // (What a search found is kept by its words as well.)
        let kept = read_key(&row);
        let (theirs, number) = {
            let mut watching = self.watching.lock().unwrap();
            let number = watching.number();
            watching.read.ask(&row, number, crate::state::now_unix() as u64);
            (watching.theirs.clone(), number)
        };
        self.job(
            move |app| {
                let local = matches!(row, Row::Marked(_) | Row::Own(_) | Row::OwnFound(_));
                let _turn = (!local).then(|| ASKING.turn());
                let now = crate::state::now_unix() as u64;
                row.read(app.catalog().http().as_ref(), &app.watch_ask(), &theirs, now)
            },
            move |app, ui, shown| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    let mut shown = shown.ok();
                    // (They may have signed in, or marked one of them, while it was asked for.)
                    shown.iter_mut().flat_map(|shown| &mut shown.cards).for_each(|card| card.renew(&watching.theirs));
                    if !watching.read.came(&kept, number, shown) {
                        return;
                    }
                }
                app.paint_watch(ui);
                app.watch_covers_again(ui);
            },
        );
    }

    /// The titles and the list on the way here are asked for again, so that Back leads to what
    /// is true now.
    fn read_pages_again(self: &Arc<Self>, ui: &AppWindow) {
        let (trail, listed) = {
            let mut watching = self.watching.lock().unwrap();
            if let Some(listed) = watching.listed.as_mut() {
                // (With a key, or without, somebody else answers: from the first page.)
                (listed.anew, listed.wanted.page, listed.wanted.guide) = (true, Wanted::first(Kind::Movie).page, None);
            }
            (watching.trail.clone(), watching.listed.is_some())
        };
        for step in trail {
            if let Step::Title(id) = step {
                self.read_title(id);
            }
        }
        if listed {
            self.read_list(ui);
        }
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
        // (What changed while these were not among the rows.)
        self.read_stale_rows();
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
            // (What an earlier search found is let go of.)
            let old: Vec<String> = watching.found.iter().map(read_key).collect();
            watching.found = front::found(&Ask::default(), &watching.theirs, &words);
            let still: Vec<String> = watching.found.iter().map(read_key).collect();
            old.iter().filter(|key| !still.contains(key)).for_each(|key| {
                watching.read.0.remove(key);
            });
        }
        self.watch_step(ui, Step::Found(words));
        // (Its rows are what the person is waiting for, in view or not.)
        let keys: Vec<String> = self.watching.lock().unwrap().found.iter().map(Row::key).collect();
        keys.iter().for_each(|key| self.watch_row_seen(ui, key));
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
            // (From a plugin's page the services may not have been read yet: what is known of it
            // without asking will do.)
            let known = || open::services(&self.country()).into_iter().find(|service| service.id == id);
            let read = watching.services.iter().find(|service| service.id == id).cloned();
            let Some(service) = read.or_else(known) else { return };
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
                number: 0,
                anew: false,
                thin: 0,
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
            (listed.left_out, listed.thin) = (0, 0);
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
            // (Somebody wants more of it.)
            if listed.rests() {
                listed.thin = 0;
            }
        }
        self.read_list(ui);
    }

    fn read_list(self: &Arc<Self>, ui: &AppWindow) {
        let Some((service, wanted, number)) = self.watching.lock().unwrap().list_wanted() else { return };
        self.paint_watch(ui);
        self.job(
            move |app| {
                let _turn = ASKING.turn();
                watch::on(app.catalog().http().as_ref(), &app.watch_ask(), &service, wanted)
            },
            move |app, ui, page| {
                {
                    let mut watching = app.watching.lock().unwrap();
                    if !watching.listed.as_mut().is_some_and(|listed| listed.came(number, page.ok())) {
                        return;
                    }
                }
                app.watch_covers_again(ui);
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
            watching.opened.push(Opened {
                id,
                page,
                alike: Vec::new(),
                asking: true,
                failed: None,
                may_ask_again: false,
                number: 0,
            });
        }
        self.watch_step(ui, Step::Title(id));
        self.read_title(id);
    }

    /// Ask again for the page that is open, where nobody answered.
    pub(crate) fn try_title(self: &Arc<Self>, ui: &AppWindow) {
        let id = self.watching.lock().unwrap().page().filter(|opened| !opened.asking).map(|opened| opened.id);
        if let Some(id) = id {
            self.read_title(id);
            self.paint_watch(ui);
        }
    }

    fn read_title(self: &Arc<Self>, id: TitleId) {
        let family = self.state.lock().unwrap().settings.family_mode;
        let (theirs, number) = {
            let mut watching = self.watching.lock().unwrap();
            let number = watching.number();
            if watching.page_of(id).is_none() {
                let (page, alike, failed) = (None, Vec::new(), None);
                watching.opened.push(Opened { id, page, alike, asking: true, failed, may_ask_again: false, number });
            }
            if let Some(opened) = watching.page_of(id) {
                // (What says that it may be asked again stays until there is an answer: on a TV
                // the remote is on that button, and is not to find another in its place.)
                (opened.asking, opened.number, opened.failed) = (true, number, None);
            }
            (watching.theirs.clone(), number)
        };
        self.job(
            move |app| front::page(app.catalog().http().as_ref(), &app.watch_ask(), &theirs, id),
            move |app, ui, page| {
                let title = {
                    let mut watching = app.watching.lock().unwrap();
                    // (Marked, or signed out of somewhere, while it was asked for.)
                    let theirs = watching.theirs.clone();
                    let Some(opened) = watching.waited_for(id, number) else { return };
                    (opened.asking, opened.may_ask_again) = (false, false);
                    match page {
                        Ok(Some(mut page)) => {
                            page.renew(&theirs);
                            opened.page = Some(page);
                        }
                        // (What nobody else knows and the person has themselves is there to be
                        // opened all the same.)
                        Ok(None) if !family && opened.page.as_ref().is_some_and(|page| !page.own.is_empty()) => {}
                        // (Family mode leaves it out, or nobody knows it any more.)
                        Ok(None) => {
                            opened.page = None;
                            opened.failed = Some("This title could not be found.".into());
                        }
                        Err(e) => (opened.failed, opened.may_ask_again) = (Some(e.told("").summary), true),
                    }
                    opened.page.as_ref().map(|page| page.details.title.clone())
                };
                app.paint_watch(ui);
                app.watch_covers_again(ui);
                if let Some(title) = title {
                    app.read_alike(id, title, number);
                }
            },
        );
    }

    fn read_alike(self: &Arc<Self>, id: TitleId, title: Title, number: u64) {
        self.job(
            move |app| {
                let _turn = ASKING.turn();
                open::similar(app.catalog().http().as_ref(), &app.watch_ask(), &title).unwrap_or_default()
            },
            move |app, ui, alike| {
                if alike.is_empty() {
                    return;
                }
                {
                    let mut watching = app.watching.lock().unwrap();
                    let Some(opened) = watching.waited_for(id, number) else { return };
                    opened.alike = alike;
                }
                app.paint_watch(ui);
                app.watch_covers_again(ui);
            },
        );
    }

    /// Put the title whose page is open on the person's list of what to watch, or take it off.
    pub(crate) fn mark_title(self: &Arc<Self>, ui: &AppWindow) {
        let (title, marked) = {
            let watching = self.watching.lock().unwrap();
            let Some(page) = watching.page().and_then(|opened| opened.page.as_ref()) else { return };
            let mut title = page.details.title.clone();
            // (An address at the person's own server is not for a list that outlives the
            // sign-in there.)
            title.poster = title
                .poster
                .filter(|address| watching.theirs.at_home(address).is_none() && !watching.was_home(address));
            (title, page.marked)
        };
        match front::mark(&self.watch_files().watchlist, &title, !marked) {
            Err(e) => self.toast(ui, &format!("Your list could not be saved: {e}"), true),
            Ok(watchlist) => {
                {
                    let mut watching = self.watching.lock().unwrap();
                    let theirs = Theirs { watchlist, ..watching.theirs.clone() };
                    watching.has_now(theirs);
                }
                self.lay_out_watch();
                self.paint_watch(ui);
                // (Its row is read again, and an answer that was under way knows it as well.)
                self.watch_theirs_changed();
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
        if self.home_of(url).is_some() {
            self.open_at_home(ui, url);
        }
    }

    /// The page of the person's own server where its code is entered. (Its address is the one
    /// they typed, and has no `https` at home.)
    pub(crate) fn open_code_page(&self, ui: &AppWindow) {
        let page = ui.global::<Store>().get_store_signin_page();
        if page.starts_with("https://") {
            return self.open_address(ui, &page);
        }
        if ui.global::<Store>().get_store_signin_id().starts_with(crate::watch_plugins::SERVER) {
            return self.open_at_home(ui, &page);
        }
        // (An added store's: refused, and said.)
        self.open_address(ui, &page);
    }

    fn open_at_home(&self, ui: &AppWindow, url: &str) {
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if !url.starts_with("http://") || url.contains(odd) {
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
    on!(on_row_seen, |app, ui, key| { app.watch_row_seen(ui, &key) });
    on!(on_to_front, |app, ui| {
        app.leave_watch();
        app.open_watch(ui)
    });
    on!(on_try_title, |app, ui| { app.try_title(ui) });
    on!(on_open_code_page, |app, ui| { app.open_code_page(ui) });
    watch.on_row_at({
        let weak = ui.as_weak();
        move |key| {
            let Some(ui) = weak.upgrade() else { return -1 };
            let rows = Watch::get(&ui).get_rows();
            let at = rows.iter().position(|row| row.key == key);
            at.map_or(-1, |at| at as i32)
        }
    });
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

/// Whether an address is at this server.
pub(crate) fn is_at(home: &str, address: &str) -> bool {
    let after = address.strip_prefix(home);
    !home.is_empty() && after.is_some_and(|after| after.is_empty() || after.starts_with(['/', '?', '#']))
}

/// What a row's answer is kept under: a search's rows by its words too, which another search
/// has others of.
/// Does it go by what the person has, marked or switched on, and not only by who has what?
fn of_theirs(row: &Row) -> bool {
    !matches!(row, Row::On(..) | Row::Found(_))
}

pub(crate) fn read_key(row: &Row) -> String {
    match row {
        Row::OwnFound(words) | Row::Found(words) => format!("{} {words}", row.key()), // (not shown)
        _ => row.key(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(count: usize) -> Shown {
        Shown { left_out: count as u32, ..Shown::default() }
    }

    fn count(answers: &Answers, key: &str) -> Option<u32> {
        match answers.reading(key)? {
            Reading::Here(shown) => Some(shown.left_out),
            _ => None,
        }
    }

    fn on() -> Row {
        Row::On(Box::new(open::services("DE").remove(0)), Kind::Show)
    }

    /// They signed out, or the server moved: a card may still have a picture at the address.
    #[test]
    fn an_address_that_was_at_home_is_not_anybodys() {
        let shelf = |server: &str, address: &str| watch::shelf::Shelf {
            software: watch::shelf::Software::Jellyfin,
            server: server.into(),
            user: String::new(),
            name: String::new(),
            address: address.into(),
            items: Vec::new(),
            read: 0,
        };
        let has = |shelves| Theirs { shelves, ..Theirs::default() };
        let mut watching = Watching::default();
        watching.has_now(has(vec![shelf("a", "https://a.example.org"), shelf("b", "https://b.example.org")]));
        let (at_a, at_b) = ("https://a.example.org/Items/1", "https://b.example.org/Items/1");
        assert!(!watching.was_home(at_a) && !watching.was_home(at_b));
        let asked = watching.theirs_asked;
        watching.leave("a");
        assert!(watching.was_home(at_a) && !watching.was_home(at_b));
        assert!(watching.theirs_asked != asked, "an answer on its way does not bring it back");
        assert_eq!(watching.theirs_known, watching.theirs_asked, "and the tab does not wait for one");
        assert!(!watching.was_home("https://a.example.org.example.com/1.jpg"));
        watching.has_now(has(vec![shelf("b", "https://moved.example.org")]));
        assert!(watching.was_home(at_b) && watching.was_home(at_a));
        watching.begin_anew();
        assert!(watching.was_home(at_a) && watching.was_home("https://moved.example.org/1.jpg"));
        // Signed in there again.
        watching.has_now(has(vec![shelf("a", "https://a.example.org")]));
        assert!(!watching.was_home(at_a));
    }

    /// The person searched, switched something off or signed out meanwhile.
    #[test]
    fn only_the_answer_to_the_last_question_counts() {
        let (mut answers, row) = (Answers::default(), on());
        let key = read_key(&row);
        assert!(answers.reading(&key).is_none() && answers.wants(&key));
        answers.ask(&row, 1, 0);
        assert!(answers.reading(&key) == Some(Reading::Asked) && !answers.wants(&key));
        answers.ask(&row, 2, 0);
        assert!(!answers.came(&key, 1, Some(shown(1))) && !answers.came("b", 2, Some(shown(1))));
        assert_eq!(answers.reading(&key), Some(Reading::Asked));
        assert!(answers.came(&key, 2, Some(shown(2))));
        assert_eq!(count(&answers, &key), Some(2));
    }

    /// Asked for again, a row keeps what it had, also where nobody answers this time; and then
    /// it is tried once more at the next look.
    #[test]
    fn what_a_row_had_stays_until_there_is_something_newer() {
        let (mut answers, row) = (Answers::default(), on());
        let key = read_key(&row);
        answers.ask(&row, 1, 0);
        assert!(answers.came(&key, 1, None));
        assert!(answers.reading(&key) == Some(Reading::Failed) && answers.wants(&key));
        answers.ask(&row, 2, 0);
        answers.came(&key, 2, Some(shown(2)));
        assert!(!answers.wants(&key));
        answers.ask(&row, 3, 90_000);
        assert_eq!(count(&answers, &key), Some(2));
        answers.came(&key, 3, None);
        assert!(count(&answers, &key) == Some(2) && answers.wants(&key));
    }

    /// But yesterday's new episodes are not shown as today's.
    #[test]
    fn what_was_new_yesterday_goes_when_nobody_answers_today() {
        let mut answers = Answers::default();
        for (number, unix, stays) in [(1, 10, None), (2, 80_000, Some(1)), (3, 90_000, None)] {
            answers.ask(&Row::Today, number, unix);
            assert_eq!(count(&answers, "today"), stays, "{unix}");
            answers.came("today", number, (number == 1).then(|| shown(1)));
        }
        assert_eq!(answers.reading("today"), Some(Reading::Failed));
    }

    /// And they are asked for again once the day is over, by itself; nothing else is.
    #[test]
    fn what_was_new_yesterday_is_asked_for_again_today() {
        let (mut answers, rows) = (Answers::default(), [on(), Row::Today]);
        for (number, row) in rows.iter().enumerate() {
            answers.ask(row, number as u64, DAY - 60);
            answers.came(&read_key(row), number as u64, Some(shown(1)));
        }
        let wanted = |answers: &Answers| rows.iter().map(|row| answers.wants(&read_key(row))).collect::<Vec<_>>();
        answers.another_day(DAY - 1);
        assert_eq!(wanted(&answers), [false, false]);
        answers.another_day(DAY + 60);
        assert_eq!(wanted(&answers), [false, true]);
    }

    /// What the person marks, switches or signs in to outdates what goes by it, also what is
    /// under way, and nothing else.
    #[test]
    fn what_goes_by_what_the_person_has_is_asked_for_again() {
        let (mut answers, rows) = (Answers::default(), [on(), Row::Marked(None), Row::Today]);
        for (number, row) in rows.iter().enumerate() {
            answers.ask(row, number as u64, 0);
            if number < 2 {
                answers.came(&read_key(row), number as u64, Some(shown(1)));
            }
        }
        let wanted = |answers: &Answers| rows.iter().map(|row| answers.wants(&read_key(row))).collect::<Vec<_>>();
        assert_eq!(wanted(&answers), [false, false, false]);
        answers.outdated(true);
        assert_eq!(wanted(&answers), [false, true, true]);
        answers.outdated(false);
        assert_eq!(wanted(&answers), [true, true, true]);
    }

    /// Family mode leaves most of a list out: the list is not read to its end by itself.
    #[test]
    fn a_list_that_brings_next_to_nothing_waits_to_be_asked() {
        let service = open::services("DE").remove(0);
        let mut listed = Listed {
            wanted: Wanted::first(Kind::Show),
            service,
            titles: Vec::new(),
            more: false,
            here: true,
            left_out: 0,
            note: None,
            asking: true,
            failed: false,
            number: 1,
            anew: false,
            thin: 0,
        };
        let title = |number: u64| Title {
            id: TitleId::parse(&format!("show:{number}")).unwrap(),
            name: "One".into(),
            year: None,
            about: String::new(),
            poster: None,
            logo: None,
            backdrop: None,
            score: None,
            min_age: None,
            ids: watch::Ids::default(),
        };
        let page = |numbers: std::ops::Range<u64>| watch::Page {
            titles: numbers.map(title).collect(),
            more: true,
            ..watch::Page::default()
        };
        listed.add(page(1..30));
        listed.add(page(28..31));
        assert!(!listed.rests());
        listed.add(page(31..32));
        assert!(listed.rests() && listed.titles.len() == 31);
        listed.add(page(40..60));
        assert!(!listed.rests());
        // What was asked before the person chose otherwise is not put among it; and where
        // nobody answers, that is said.
        assert!(!listed.came(0, Some(page(100..120))) && listed.titles.len() == 51 && listed.asking);
        assert!(listed.came(1, None) && listed.failed && !listed.asking);
        // Read again from its first page, it begins anew.
        listed.anew = true;
        listed.add(page(1..7));
        assert_eq!(listed.titles.len(), 6);
    }
}
