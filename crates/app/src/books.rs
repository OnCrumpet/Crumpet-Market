//! Books, audiobooks and manga: the tab of the home page that has them. Which rows there
//! are, what a title's page leads to and what is switched off is Crumpet Fetch's to say
//! (`books::front`); here it is put into words, asked for off the interface's thread, and
//! handed to `ui/books.slint`.
//!
//! Nothing is asked of anybody until the tab is opened, and a row's covers only once it is in
//! view.

use crate::gate::Guarded;
use crate::settings::Change;
use crate::text::l;
use crate::{
    App, AppWindow, BookCard, BookFact, BookPage, BookRow, BookServer, BookServerFound, BookSource, BookWay, Books,
};
use crumpet_fetch::books::following::{self, Followed};
use crumpet_fetch::books::front::{self, Card, Choices, Files, Opens, Row, Shown, TitlePage};
use crumpet_fetch::books::shelf::{Server, Shelf, Software};
use crumpet_fetch::books::{credits, Ask, BookId, Form, Kind};
use crumpet_fetch::parental::{Gate, Policy};
use crumpet_fetch_accounts::book_server;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, MutexGuard};

/// How many cards a row slides through. The rest is behind "Show all".
const IN_A_ROW: usize = 20;
/// How many covers are kept ready to draw, about 60 MB of them.
const MANY_COVERS: usize = 400;

/// What is shown (`Books.view`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    Rows,
    Found,
    Whole,
    Title,
    Places,
}

/// A row, and what came of asking for it: nothing yet, or why it could not be read.
struct Asked {
    row: Row,
    shown: Option<Result<Shown, String>>,
}

/// What the tab knows. Forgotten when Market is closed: what lasts is in [`Files`].
#[derive(Default)]
pub(crate) struct Kept {
    /// Everything is made up: the demo's own books, and nobody is asked.
    made_up: bool,
    /// What it was all asked with: with another language or in Family mode, all of it is
    /// asked for anew.
    asked_with: Option<(String, Policy, Vec<String>)>,
    /// Counts up whenever the rows, a search or a title is asked for, so that an answer that
    /// comes late is known for one.
    turn: u64,
    search_turn: u64,
    page_turn: u64,
    /// Where Back leads, the last on top.
    behind: Vec<View>,
    view: View,
    kind: Option<Kind>,
    rows: Vec<Asked>,
    found: Vec<Asked>,
    words: String,
    /// The row shown in full, and how many pages of it have been asked for.
    whole: Option<(Asked, u32)>,
    asked_id: Option<BookId>,
    page: Option<TitlePage>,
    shelves: Vec<Shelf>,
    followed: Vec<Followed>,
    servers: Vec<Server>,
    /// Why a server could not be read, by its address.
    unread: HashMap<String, String>,
    answered: Vec<book_server::Found>,
    look_turn: u64,
}

impl Kept {
    pub(crate) fn new(made_up: bool) -> Kept {
        Kept { made_up, ..Kept::default() }
    }
}

thread_local! {
    /// Covers as they are drawn, by address and whether it is the large one. Pictures belong
    /// to the interface's thread. Nothing for one that could not be had.
    static COVERS: RefCell<HashMap<(String, bool), Option<slint::Image>>> = RefCell::new(HashMap::new());
    static WANTED: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
    static FETCHING: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn list<T: Clone + 'static>(of: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(of))
}

fn kind_of(form: Form) -> Kind {
    match form {
        Form::Book | Form::LightNovel => Kind::Book,
        Form::Audiobook => Kind::Audiobook,
        Form::Manga | Form::Manhwa | Form::Manhua | Form::Comic => Kind::Comic,
    }
}

/// A language's own name, for the code a place gives (`en`, `zh-hant`).
fn language_said(code: &str) -> String {
    let short = code.split('-').next().unwrap_or_default();
    let own = crate::i18n::languages().into_iter().find(|(known, _)| *known == short);
    own.map_or_else(|| code.to_uppercase(), |(_, name)| name.to_string())
}

impl App {
    fn books(&self) -> MutexGuard<'_, Kept> {
        self.books.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn book_files(&self) -> Files {
        Files::beside(&self.state_path.library, &self.dirs.cache)
    }

    /// What every question is asked with. Reads the file of what is switched off.
    fn book_ask(&self) -> Ask {
        let settings = self.state().settings;
        Ask {
            key: String::new(),
            language: crate::i18n::language().to_string(),
            policy: Policy {
                family_mode: settings.family_mode,
                adult_on_home: settings.adult_on_home,
                up_to_age: settings.family_age,
            },
            cache: self.dirs.cache.join("books"), // (not shown)
            made_up: self.books().made_up,
            // (One that cannot be read says nothing of what is off. It is not written over.)
            off: Choices::open(&self.book_files().choices).unwrap_or_default().off,
        }
    }

    /// The tab is on screen: its rows are asked for the first time, and again if what they
    /// were asked with has changed since.
    pub fn books_shown(self: &Arc<Self>, ui: &AppWindow) {
        let ask = self.book_ask();
        let with = (ask.language, ask.policy, ask.off);
        if self.books().asked_with.as_ref() != Some(&with) {
            self.ask_for_books(ui);
        }
    }

    /// Ask for all of it anew, from the front page.
    fn ask_for_books(self: &Arc<Self>, ui: &AppWindow) {
        let ask = self.book_ask();
        let turn = {
            let mut kept = self.books();
            kept.asked_with = Some((ask.language.clone(), ask.policy, ask.off.clone()));
            // (What came of an earlier question may be what is not to be shown any more.)
            kept.turn += 1;
            kept.search_turn += 1;
            kept.page_turn += 1;
            (kept.rows, kept.found, kept.whole, kept.page) = (Vec::new(), Vec::new(), None, None);
            if kept.view != View::Places {
                (kept.view, kept.behind) = (View::Rows, Vec::new());
            } else {
                kept.behind = vec![View::Rows];
            }
            kept.turn
        };
        self.show_books(ui);
        let files = self.book_files();
        self.job(
            move |app| {
                let servers = book_server::servers(&app.keeper);
                let shelves = book_server::shelves(&app.keeper, &files.shelves);
                (servers, shelves, following::all(&files.following))
            },
            move |app, ui, (servers, shelves, followed)| {
                let rows = {
                    let mut kept = app.books();
                    if kept.turn != turn {
                        return;
                    }
                    (kept.servers, kept.shelves) = (servers, shelves);
                    kept.followed = followed.unwrap_or_default();
                    let rows = front::rows(&ask, &kept.shelves, &kept.followed);
                    kept.rows = rows.iter().map(|row| Asked { row: row.clone(), shown: None }).collect();
                    rows
                };
                app.show_books(ui);
                rows.into_iter().for_each(|row| app.ask_for_row(turn, row));
                app.read_servers(turn);
            },
        );
    }

    /// Ask for one row, of the front page or of a search.
    fn ask_for_row(self: &Arc<Self>, turn: u64, row: Row) {
        let ask = self.book_ask();
        let (shelves, followed) = {
            let kept = self.books();
            (kept.shelves.clone(), kept.followed.clone())
        };
        let asked = row.clone();
        self.job(
            move |app| asked.read(app.catalog().http().as_ref(), &ask, &shelves, &followed, 1),
            move |app, ui, shown| {
                {
                    let mut kept = app.books();
                    let kept = &mut *kept;
                    let searched = matches!(row, Row::Found(..) | Row::OwnFound(_));
                    let now = if searched { kept.search_turn } else { kept.turn };
                    let rows = if searched { &mut kept.found } else { &mut kept.rows };
                    let Some(place) = rows.iter_mut().find(|asked| asked.row == row).filter(|_| now == turn) else {
                        return;
                    };
                    place.shown = Some(shown.map_err(|e| e.told("").summary));
                }
                app.show_books(ui);
            },
        );
    }

    /// Read the person's own servers again. What was known of them is shown meanwhile, and
    /// stays where one does not answer.
    fn read_servers(self: &Arc<Self>, turn: u64) {
        let servers = self.books().servers.clone();
        for server in servers {
            let folder = self.book_files().shelves;
            let address = server.address.clone();
            self.job(
                move |app| book_server::refresh(app.catalog().http().as_ref(), &app.keeper, &folder, &server),
                move |app, ui, read| {
                    let changed = {
                        let mut kept = app.books();
                        // (Signed out meanwhile: nothing of it comes back.)
                        if kept.turn != turn || !kept.servers.iter().any(|one| one.address == address) {
                            return;
                        }
                        match read {
                            Ok(shelf) => {
                                kept.unread.remove(&address);
                                let before = kept.shelves.iter().position(|one| one.address == address);
                                let changed = before.is_none_or(|at| kept.shelves[at] != shelf);
                                match before {
                                    Some(at) => kept.shelves[at] = shelf,
                                    None => kept.shelves.push(shelf),
                                }
                                changed
                            }
                            Err(e) => {
                                kept.unread.insert(address, e.told("").summary);
                                false
                            }
                        }
                    };
                    if changed {
                        app.shelves_changed();
                    }
                    app.show_books(ui);
                },
            );
        }
    }

    /// Another book is on a server, or what is followed has changed: the rows that say so are
    /// asked for again, and a row that was not there before comes in its place.
    fn shelves_changed(self: &Arc<Self>) {
        let ask = self.book_ask();
        let (turn, anew) = {
            let mut kept = self.books();
            let rows = front::rows(&ask, &kept.shelves, &kept.followed);
            let mut before = std::mem::take(&mut kept.rows);
            kept.rows = rows
                .iter()
                .map(|row| match before.iter().position(|asked| asked.row == *row) {
                    Some(at) => before.swap_remove(at),
                    None => Asked { row: row.clone(), shown: None },
                })
                .collect();
            (kept.turn, rows)
        };
        // (The others are kept, and come from there: only the marks on their cards are new.)
        anew.into_iter().for_each(|row| self.ask_for_row(turn, row));
    }

    pub fn search_books(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        let ask = self.book_ask();
        let (turn, rows) = {
            let mut kept = self.books();
            let rows = front::found(&ask, &kept.shelves, words);
            if rows.is_empty() && words.trim().is_empty() {
                return;
            }
            kept.search_turn += 1;
            kept.words = words.trim().to_string();
            kept.found = rows.iter().map(|row| Asked { row: row.clone(), shown: None }).collect();
            (kept.behind, kept.view) = (vec![View::Rows], View::Found);
            (kept.search_turn, rows)
        };
        ui.global::<Books>().set_query(words.trim().into());
        self.show_from_the_top(ui);
        rows.into_iter().for_each(|row| self.ask_for_row(turn, row));
    }

    pub fn pick_book_kind(&self, ui: &AppWindow, number: i32) {
        self.books().kind = match number {
            1 => Some(Kind::Book),
            2 => Some(Kind::Audiobook),
            3 => Some(Kind::Comic),
            _ => None,
        };
        self.show_books(ui);
    }

    /// One step back. `false` where the rows are shown already.
    pub fn books_back(&self, ui: &AppWindow) -> bool {
        {
            let mut kept = self.books();
            let Some(view) = kept.behind.pop() else { return false };
            if kept.view == View::Title {
                kept.page_turn += 1;
            }
            kept.view = view;
        }
        self.show_from_the_top(ui);
        true
    }

    fn step_to(&self, ui: &AppWindow, view: View) {
        {
            let mut kept = self.books();
            let before = kept.view;
            if before != view {
                kept.behind.push(before);
            }
            kept.view = view;
        }
        self.show_from_the_top(ui);
    }

    fn show_from_the_top(&self, ui: &AppWindow) {
        // (What is on screen holds its own: only what nobody sees goes, and is read again
        // from its file.)
        COVERS.with(|covers| {
            let mut covers = covers.borrow_mut();
            if covers.len() > MANY_COVERS {
                covers.retain(|_, cover| cover.is_none());
            }
        });
        self.show_books(ui);
        let store = ui.global::<Books>();
        store.set_top_tick(store.get_top_tick().wrapping_add(1));
    }

    /// Which card it is, by its row and its place there as they are shown.
    fn book_card(&self, row: &str, at: i32) -> Option<Card> {
        let kept = self.books();
        let asked = match kept.view {
            View::Rows => kept.rows.iter().find(|asked| asked.row.key() == row),
            View::Found => kept.found.iter().find(|asked| asked.row.key() == row),
            View::Whole => kept.whole.as_ref().map(|(asked, _)| asked),
            View::Title | View::Places => None,
        }?;
        let Some(Ok(shown)) = &asked.shown else { return None };
        let card = of_kind(asked, shown, kept.kind).nth(usize::try_from(at).ok()?).cloned();
        card
    }

    pub fn open_book(self: &Arc<Self>, ui: &AppWindow, row: &str, at: i32) {
        let Some(card) = self.book_card(row, at) else { return };
        if card.adult {
            let waiting = Guarded::OpenBook(card.clone());
            match self.gate_for_adult() {
                Gate::Open => {}
                Gate::Blocked => return self.toast(ui, "This is not available while Family mode is on.", true),
                Gate::ConfirmAdult => {
                    let text = "Its pictures and description stay hidden until you say so. Are you 18 or over?";
                    return self.ask(ui, 1, "This is marked for adults", text, waiting);
                }
                Gate::Pin => {
                    let text = "This is meant for adults, and a PIN guards it on this device.";
                    return self.ask(ui, 2, "Enter the PIN", text, waiting);
                }
            }
        }
        self.open_book_card(ui, card);
    }

    /// The same, with nothing left to ask.
    pub(crate) fn open_book_card(self: &Arc<Self>, ui: &AppWindow, card: Card) {
        if let Some(fresh) = &card.episode {
            self.episodes_seen(ui, &fresh.feed, fresh.published);
        }
        match card.opens {
            Opens::Page(id) => self.open_title(ui, id),
            Opens::Address(address) => self.open_address(ui, &address),
            Opens::Own(address) => self.open_on_own_server(ui, &address),
        }
    }

    /// Those episodes are not new to the person any more.
    fn episodes_seen(self: &Arc<Self>, ui: &AppWindow, feed: &str, until: i64) {
        let file = self.book_files().following;
        if let Err(e) = following::seen(&file, feed, until) {
            return self.toast(ui, &e.told("").summary, true);
        }
        self.books().followed = following::all(&file).unwrap_or_default();
        self.shelves_changed();
    }

    fn open_title(self: &Arc<Self>, ui: &AppWindow, id: BookId) {
        let ask = self.book_ask();
        let (turn, shelves, followed) = {
            let mut kept = self.books();
            kept.page_turn += 1;
            (kept.asked_id, kept.page) = (Some(id), None);
            (kept.page_turn, kept.shelves.clone(), kept.followed.clone())
        };
        let store = ui.global::<Books>();
        store.set_page_problem(SharedString::new());
        store.set_page_busy(true);
        self.step_to(ui, View::Title);
        self.job(
            move |app| front::page(app.catalog().http().as_ref(), &ask, &shelves, &followed, id),
            move |app, ui, read| {
                if app.books().page_turn != turn {
                    return;
                }
                let store = ui.global::<Books>();
                store.set_page_busy(false);
                match read {
                    Ok(Some(page)) => app.books().page = Some(page),
                    Ok(None) => store.set_page_problem(l("This is not available while Family mode is on.")),
                    Err(e) => store.set_page_problem(l(e.told("").summary)),
                }
                app.show_books(ui);
            },
        );
    }

    /// Open a page of one of the person's own servers. At home those have no `https`, which
    /// nothing else is opened without: so it has to be a page of a server they signed in to.
    fn open_on_own_server(&self, ui: &AppWindow, address: &str) {
        let known = self.books().shelves.iter().any(|shelf| shelf.has_page(address));
        if !known {
            return self.toast(ui, "That address is not one of your server's.", true);
        }
        if address.starts_with("https://") {
            return self.open_address(ui, address);
        }
        if let Err(e) = (self.opener)(std::path::Path::new(address)) {
            self.toast(ui, &e.told("").summary, true);
        }
    }

    pub fn open_own_way(&self, ui: &AppWindow, at: i32) {
        let address = {
            let kept = self.books();
            let way = kept.page.as_ref().and_then(|page| page.own.get(usize::try_from(at).ok()?));
            way.map(|way| way.address.clone())
        };
        if let Some(address) = address {
            self.open_on_own_server(ui, &address);
        }
    }

    pub fn open_book_way(&self, ui: &AppWindow, at: i32) {
        let address = {
            let kept = self.books();
            let way = kept.page.as_ref().and_then(|page| page.ways().get(usize::try_from(at).ok()?));
            way.map(|way| way.url.clone())
        };
        if let Some(address) = address {
            self.open_address(ui, &address);
        }
    }

    /// Follow the series whose page is open, or stop.
    pub fn follow_series(self: &Arc<Self>, on: bool) {
        let Some(page) = self.books().page.clone() else { return };
        let (ask, file) = (self.book_ask(), self.book_files().following);
        let id = page.details.title.id;
        self.job(
            move |app| {
                if on {
                    if let Some(series) = page.follow(app.catalog().http().as_ref(), &ask)? {
                        following::follow(&file, series)?;
                    }
                } else if let Some(feed) = &page.details.feed {
                    following::unfollow(&file, feed)?;
                }
                following::all(&file)
            },
            move |app, ui, now| {
                match now {
                    Ok(followed) => {
                        let mut kept = app.books();
                        if let Some(page) = kept.page.as_mut().filter(|page| page.details.title.id == id) {
                            let feed = page.details.feed.clone();
                            page.followed = followed.iter().any(|series| Some(&series.feed) == feed.as_ref());
                        }
                        kept.followed = followed;
                    }
                    Err(e) => return app.toast(ui, &e.told("").summary, true),
                }
                app.shelves_changed();
                app.show_books(ui);
            },
        );
    }

    pub fn show_book_row(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        {
            let mut kept = self.books();
            let rows = if kept.view == View::Found { &kept.found } else { &kept.rows };
            let Some(asked) = rows.iter().find(|asked| asked.row.key() == key) else { return };
            let shown = asked.shown.as_ref().and_then(|shown| shown.as_ref().ok()).cloned();
            kept.whole = Some((Asked { row: asked.row.clone(), shown: shown.map(Ok) }, 1));
        }
        self.step_to(ui, View::Whole);
    }

    /// The next page of the row shown in full.
    pub fn more_books(self: &Arc<Self>, ui: &AppWindow) {
        let (turn, row, page) = {
            let mut kept = self.books();
            let turn = kept.turn;
            let Some((asked, pages)) = &mut kept.whole else { return };
            *pages += 1;
            (turn, asked.row.clone(), *pages)
        };
        let ask = self.book_ask();
        let shelves = self.books().shelves.clone();
        let store = ui.global::<Books>();
        store.set_whole(BookRow { busy: true, problem: SharedString::new(), ..store.get_whole() });
        let asked = row.clone();
        self.job(
            move |app| asked.read(app.catalog().http().as_ref(), &ask, &shelves, &[], page),
            move |app, ui, read| {
                let problem = {
                    let mut kept = app.books();
                    if kept.turn != turn {
                        return;
                    }
                    let Some((asked, pages)) = kept.whole.as_mut().filter(|(asked, _)| asked.row == row) else {
                        return;
                    };
                    match (read, &mut asked.shown) {
                        (Ok(next), Some(Ok(shown))) => {
                            // (What moved from one page to the next while they were read is
                            // not shown twice.)
                            let known: HashSet<String> = shown.cards.iter().map(|card| card.key.clone()).collect();
                            shown.cards.extend(next.cards.into_iter().filter(|card| !known.contains(&card.key)));
                            shown.more = next.more;
                            None
                        }
                        (Err(e), _) => {
                            *pages -= 1;
                            Some(e.told("").summary)
                        }
                        (Ok(_), _) => None,
                    }
                };
                app.show_books(ui);
                if let Some(problem) = problem {
                    app.toast(ui, &problem, true);
                }
            },
        );
    }

    /// Try again what could not be read: a row, or the page of a title.
    pub fn books_again(self: &Arc<Self>, ui: &AppWindow, what: &str) {
        let (view, id) = {
            let kept = self.books();
            (kept.view, kept.asked_id)
        };
        if view == View::Title {
            if let Some(id) = id {
                self.open_title(ui, id);
            }
            return;
        }
        let asked = {
            let mut kept = self.books();
            let turn = if view == View::Found { kept.search_turn } else { kept.turn };
            let rows = if view == View::Found { &mut kept.found } else { &mut kept.rows };
            rows.iter_mut().find(|asked| asked.row.key() == what).map(|asked| {
                asked.shown = None;
                (turn, asked.row.clone())
            })
        };
        if let Some((turn, row)) = asked {
            self.show_books(ui);
            self.ask_for_row(turn, row);
        }
    }

    // ---- Where they come from

    pub fn show_book_places(&self, ui: &AppWindow) {
        self.step_to(ui, View::Places);
    }

    /// Switch a place on or off, once the PIN is given where one is wanted.
    pub(crate) fn set_book_source(self: &Arc<Self>, ui: &AppWindow, plugin: &str, on: bool) {
        if let Err(e) = Choices::switch(&self.book_files().choices, plugin, on) {
            self.toast(ui, &e.told("").summary, true);
        }
        self.ask_for_books(ui);
    }

    pub fn switch_book_source(self: &Arc<Self>, ui: &AppWindow, plugin: &str, on: bool) {
        self.request_setting(ui, Change::BookSource(plugin.to_string(), on));
        // (A switch that waits for the PIN shows what is, not what was asked for.)
        self.show_books(ui);
    }

    /// Look for a server at the address the person gave.
    pub fn look_for_book_server(self: &Arc<Self>, ui: &AppWindow, address: &str) {
        let turn = {
            let mut kept = self.books();
            kept.look_turn += 1;
            kept.answered.clear();
            kept.look_turn
        };
        let store = ui.global::<Books>();
        store.set_answered(ModelRc::default());
        store.set_server_problem(SharedString::new());
        store.set_looking(true);
        let address = address.to_string();
        self.job(
            move |app| book_server::look(app.catalog().http().as_ref(), &address),
            move |app, ui, found| {
                if app.books().look_turn != turn {
                    return;
                }
                let store = ui.global::<Books>();
                store.set_looking(false);
                match found {
                    Ok(found) => {
                        app.books().answered = found;
                        app.show_books(ui);
                    }
                    Err(e) => store.set_server_problem(said_whole(&e)),
                }
            },
        );
    }

    pub fn sign_in_to_book_server(self: &Arc<Self>, ui: &AppWindow, at: i32, name: &str, password: &str) {
        let (turn, found) = {
            let mut kept = self.books();
            let Some(found) = usize::try_from(at).ok().and_then(|at| kept.answered.get(at)).cloned() else { return };
            kept.look_turn += 1;
            (kept.look_turn, found)
        };
        let store = ui.global::<Books>();
        store.set_server_problem(SharedString::new());
        store.set_looking(true);
        let (name, password, folder) = (name.to_string(), password.to_string(), self.book_files().shelves);
        self.job(
            move |app| {
                let http = app.catalog().http();
                let server = book_server::sign_in(http.as_ref(), &app.keeper, &found, &name, &password)?;
                // (Signed in is signed in, also where its list cannot be read just now.)
                let shelf = book_server::refresh(http.as_ref(), &app.keeper, &folder, &server);
                Ok::<_, crumpet_fetch::Error>((server, shelf))
            },
            move |app, ui, answer| {
                let store = ui.global::<Books>();
                let current = app.books().look_turn == turn;
                if current {
                    store.set_looking(false);
                }
                match answer {
                    Ok((server, shelf)) => {
                        let count = shelf.as_ref().map_or(0, |shelf| shelf.items.len());
                        {
                            let mut kept = app.books();
                            let address = server.address.clone();
                            kept.servers.retain(|one| one.address != address);
                            kept.shelves.retain(|one| one.address != address);
                            kept.unread.remove(&address);
                            match shelf {
                                Ok(shelf) => kept.shelves.push(shelf),
                                Err(e) => {
                                    kept.unread.insert(address, e.told("").summary);
                                }
                            }
                            if current {
                                kept.answered.clear();
                            }
                            kept.servers.push(server.clone());
                        }
                        let said = crate::i18n::trn(
                            "Signed in to {}. {n} title is there.",
                            "Signed in to {}. {n} titles are there.",
                            count,
                        );
                        app.shelves_changed();
                        app.show_books(ui);
                        app.toast(ui, &said.replacen("{}", &server.name, 1), false);
                    }
                    Err(e) if current => store.set_server_problem(said_whole(&e)),
                    Err(_) => {}
                }
            },
        );
    }

    pub fn sign_out_of_book_server(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let server = {
            let mut kept = self.books();
            let Some(at) = usize::try_from(at).ok().filter(|at| *at < kept.servers.len()) else { return };
            let server = kept.servers.remove(at);
            kept.shelves.retain(|shelf| shelf.address != server.address);
            kept.unread.remove(&server.address);
            server
        };
        self.shelves_changed();
        self.show_books(ui);
        let (folder, name, software) = (self.book_files().shelves, server.name.clone(), server.software);
        let again = server.clone();
        self.job(
            move |app| book_server::sign_out(app.catalog().http().as_ref(), &app.keeper, &folder, &server),
            move |app, ui, ended| match ended {
                Ok(true) => app.toast(ui, &format!("Signed out of {name}"), false),
                Ok(false) if software == Software::Komga => app.toast(
                    ui,
                    "Signed out on this device. In Komga's settings you can take back the key it gave.",
                    false,
                ),
                Ok(false) => app.toast(ui, "Signed out on this device.", false),
                Err(e) => {
                    // Still signed in: said, and shown as it is.
                    app.books().servers.push(again);
                    app.show_books(ui);
                    app.toast(ui, &e.told("").summary, true);
                }
            },
        );
    }

    // ---- Putting it on screen

    /// Everything as it is known now.
    fn show_books(&self, ui: &AppWindow) {
        let store = ui.global::<Books>();
        let ask = self.book_ask();
        let kept = self.books();
        store.set_view(kept.view as i32);
        store.set_kind(kept.kind.map_or(0, |kind| match kind {
            Kind::Book => 1,
            Kind::Audiobook => 2,
            Kind::Comic => 3,
        }));
        let rows = |all: &[Asked]| -> Vec<BookRow> {
            all.iter().filter_map(|asked| self.book_row(&ask, asked, kept.kind, IN_A_ROW)).collect()
        };
        let front = rows(&kept.rows);
        let found = rows(&kept.found);
        let waiting = |all: &[Asked]| all.iter().any(|asked| asked.shown.is_none());
        let note = match kept.view {
            View::Rows if front.is_empty() && !kept.rows.is_empty() => l("There is nothing of this kind."),
            View::Rows if front.is_empty() && kept.asked_with.is_some() => {
                l("Every place books come from is switched off.")
            }
            View::Found if found.is_empty() && !waiting(&kept.found) => {
                l(format!("Nothing was found for “{}”.", kept.words))
            }
            _ => SharedString::new(),
        };
        store.set_note(note);
        set_rows(&store.get_rows(), front, |rows| store.set_rows(rows));
        set_rows(&store.get_found(), found, |rows| store.set_found(rows));
        store.set_whole(match &kept.whole {
            Some((asked, _)) => {
                let more = matches!(&asked.shown, Some(Ok(shown)) if shown.more);
                let row = self.book_row(&ask, asked, kept.kind, usize::MAX).unwrap_or_default();
                BookRow { more, ..row }
            }
            None => BookRow::default(),
        });
        store.set_page(kept.page.as_ref().map(|page| book_page(&ask, page)).unwrap_or_default());
        store.set_servers(list(
            kept.servers
                .iter()
                .map(|server| {
                    let address = server.address.split_once("://").map_or("", |(_, rest)| rest);
                    let about = if server.who.is_empty() {
                        address.to_string()
                    } else {
                        crate::i18n::tr(&format!("{} at {address}", server.who))
                    };
                    let problem = kept.unread.get(&server.address).cloned().unwrap_or_default();
                    BookServer { name: server.name.as_str().into(), about: about.into(), problem: l(problem) }
                })
                .collect(),
        ));
        store.set_answered(list(
            kept.answered
                .iter()
                .map(|found| BookServerFound {
                    name: found.name.as_str().into(),
                    address: found.address.split_once("://").map_or("", |(_, rest)| rest).into(),
                    signed: found.signed,
                    keeps_password: found.keeps_password(),
                })
                .collect(),
        ));
        // (Hardcover needs a key of the person's own, which there is no place to give yet.)
        let sources = front::SOURCES.iter().filter(|source| source.plugin != "books:hardcover"); // (not shown)
        store.set_sources(list(
            sources
                .map(|source| BookSource {
                    id: source.plugin.into(),
                    name: source.name.into(),
                    about: l(source.about),
                    page: source.page.into(),
                    on: ask.has(source.plugin),
                })
                .collect(),
        ));
    }

    /// One row in words. `None` where there is nothing in it to show.
    fn book_row(&self, ask: &Ask, asked: &Asked, kind: Option<Kind>, most: usize) -> Option<BookRow> {
        if kind.is_some() && asked.row.kind().is_some() && asked.row.kind() != kind {
            return None;
        }
        let credit = asked.row.credit(ask);
        let row = BookRow {
            key: asked.row.key().into(),
            title: l(asked.row.title()),
            credit: credit.map(|(words, _)| l(words)).unwrap_or_default(),
            link: credit.map(|(_, link)| link.into()).unwrap_or_default(),
            ..BookRow::default()
        };
        Some(match &asked.shown {
            None => BookRow { busy: true, ..row },
            Some(Err(problem)) => BookRow { problem: l(problem), ..row },
            Some(Ok(shown)) => {
                let cards: Vec<&Card> = of_kind(asked, shown, kind).collect();
                if cards.is_empty() && shown.failed.is_empty() {
                    return None;
                }
                let problem = match shown.failed.is_empty() {
                    true => SharedString::new(),
                    false => l(format!("WEBTOON did not answer about: {}", shown.failed.join(", "))),
                };
                let more = cards.len() > most || shown.more;
                let uncovered = self.state.lock().unwrap().settings.adult_uncovered;
                let cards = cards.into_iter().take(most).map(|card| said_card(card, uncovered)).collect();
                BookRow { cards: list(cards), more, problem, ..row }
            }
        })
    }

    // ---- Covers

    /// The cover at this address, for `Books.cover`: nothing until it has come.
    pub(crate) fn book_cover(self: &Arc<Self>, address: &str, large: bool) -> slint::Image {
        let key = (address.to_string(), large);
        if let Some(cover) = COVERS.with(|covers| covers.borrow().get(&key).cloned()) {
            return cover.unwrap_or_default();
        }
        if self.inline {
            // (Under test there is no second thread to fetch it on.)
            let image = self.fetch_cover(address, large).map(slint::Image::from_rgba8);
            COVERS.with(|covers| covers.borrow_mut().insert(key, image.clone()));
            return image.unwrap_or_default();
        }
        COVERS.with(|covers| covers.borrow_mut().insert(key.clone(), None));
        WANTED.with(|wanted| wanted.borrow_mut().push(key));
        // Once whatever is asking has finished: a row asks for all of its own at once.
        if !TOLD.replace(true) {
            let app = self.clone();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                TOLD.set(false);
                app.fetch_covers();
            });
        }
        slint::Image::default()
    }

    fn fetch_cover(&self, address: &str, large: bool) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
        use sha2::{Digest, Sha256};
        let number: String = Sha256::digest(address.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
        let folder = self.dirs.cache.join("icons"); // (not shown)
        let http = self.catalog().http();
        let key = format!("cover-{number}"); // (not shown)
        let file = crumpet_fetch::icons::fetch_exactly(http.as_ref(), &folder, &key, address, 8 * 1024 * 1024);
        crate::pictures::decode_pixels(&file.ok().flatten()?, if large { 440 } else { 220 })
    }

    /// A few to a job and a few jobs at once: the first are there before the last is asked
    /// for, and no site is asked for sixty things together.
    fn fetch_covers(self: &Arc<Self>) {
        const JOBS: usize = 6;
        const EACH: usize = 3;
        while FETCHING.get() < JOBS {
            let some: Vec<(String, bool)> = WANTED.with(|wanted| {
                let mut wanted = wanted.borrow_mut();
                let count = wanted.len().min(EACH);
                wanted.drain(..count).collect()
            });
            if some.is_empty() {
                return;
            }
            FETCHING.set(FETCHING.get() + 1);
            self.job(
                move |app| {
                    some.into_iter()
                        .map(|(address, large)| {
                            let pixels = app.fetch_cover(&address, large);
                            ((address, large), pixels)
                        })
                        .collect::<Vec<_>>()
                },
                |app, ui, fetched| {
                    FETCHING.set(FETCHING.get().saturating_sub(1));
                    COVERS.with(|covers| {
                        let fetched =
                            fetched.into_iter().map(|(key, pixels)| (key, pixels.map(slint::Image::from_rgba8)));
                        covers.borrow_mut().extend(fetched);
                    });
                    let store = ui.global::<Books>();
                    store.set_covers_tick(store.get_covers_tick().wrapping_add(1));
                    app.fetch_covers();
                },
            );
        }
    }
}

/// The cards of a row that are of the kind picked. (A row of the person's own books has all
/// kinds in it.)
fn of_kind<'a>(asked: &Asked, shown: &'a Shown, kind: Option<Kind>) -> impl Iterator<Item = &'a Card> {
    let kind = kind.filter(|_| asked.row.kind().is_none());
    shown.cards.iter().filter(move |card| kind.is_none_or(|kind| kind_of(card.form) == kind))
}

fn book_page(ask: &Ask, page: &TitlePage) -> BookPage {
    let details = &page.details;
    let title = &details.title;
    let mut line = vec![l(title.form.label()).to_string()];
    line.extend(title.year.map(|year| year.to_string()));
    line.extend(details.complete.map(|ended| l(if ended { "Finished" } else { "Still going on" }).to_string()));
    let mut facts: Vec<BookFact> = Vec::new();
    let mut fact = |name: &str, value: String| {
        if !value.is_empty() {
            facts.push(BookFact { name: l(name), value: value.into() });
        }
    };
    fact("Length", details.minutes.map(length_said).unwrap_or_default());
    fact("Genres", details.genres.join(", "));
    fact("Out so far", details.status.clone());
    fact("Published by", details.publishers.join(", "));
    fact("Also called", details.also.join("  ·  "));
    fact("Text from", details.from.iter().map(|credit| credit.source.clone()).collect::<Vec<_>>().join(", "));
    let own = crate::i18n::language();
    let ways = page.ways().iter().map(|way| BookWay {
        name: way.name.as_str().into(),
        note: match way.language.as_str() {
            "" => SharedString::new(),
            language if language.split('-').next() == Some(own) => SharedString::new(),
            language => language_said(language).into(),
        },
    });
    let owned = page.own.iter().map(|way| BookWay { name: way.server.as_str().into(), note: l(way.form.label()) });
    let (credit, link) = credits(title.id.place);
    BookPage {
        id: title.id.to_string().into(),
        name: title.name.as_str().into(),
        by: title.by.join(", ").into(),
        line: line.join("  ·  ").into(),
        score: title
            .score
            .map(|score| l(format!("Rated {} out of 100 at {}", score.of_100, score.from.label())))
            .unwrap_or_default(),
        about: title.about.as_str().into(),
        cover: title.cover.as_deref().unwrap_or_default().into(),
        tint: crate::cards::tint_for(&title.name),
        own: list(owned.collect()),
        ways: list(ways.collect()),
        facts: list(facts),
        can_follow: page.can_follow(ask),
        followed: page.followed,
        credit: l(credit),
        link: link.into(),
    }
}

fn said_card(card: &Card, uncovered: bool) -> BookCard {
    let by = card.by.join(", ");
    let form = l(card.form.label());
    let note = match &card.episode {
        Some(fresh) => fresh.name.clone(),
        None if by.is_empty() => form.to_string(),
        None => by.clone(),
    };
    let badge = match &card.episode {
        Some(fresh) => crate::i18n::trn("{n} new", "{n} new", fresh.count),
        None if card.own => crate::i18n::tr("On your server"),
        None => String::new(),
    };
    let spoken: Vec<&str> = [form.as_str(), if card.episode.is_some() { &note } else { &by }, &badge]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    BookCard {
        name: card.name.as_str().into(),
        note: note.as_str().into(),
        spoken: spoken.join(". ").into(),
        badge: badge.as_str().into(),
        cover: card.cover.as_deref().unwrap_or_default().into(),
        tint: crate::cards::tint_for(&card.name),
        adult: card.adult && !uncovered,
    }
}

/// "7 h 12 min".
fn length_said(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => crate::i18n::tr(&format!("{minutes} min")),
        (hours, 0) => crate::i18n::tr(&format!("{hours} h")),
        (hours, minutes) => crate::i18n::tr(&format!("{hours} h {minutes} min")),
    }
}

/// What went wrong and what to do about it.
fn said_whole(e: &crumpet_fetch::Error) -> SharedString {
    let told = e.told("");
    match told.detail.is_empty() {
        true => l(told.summary),
        false => format!("{} {}", l(told.summary), l(told.detail)).into(),
    }
}

/// Put the rows in place one by one: a row that has not changed keeps its cards, how far it
/// was slid, and the keyboard.
fn set_rows(now: &ModelRc<BookRow>, rows: Vec<BookRow>, set: impl FnOnce(ModelRc<BookRow>)) {
    use slint::Model;
    let same_keys = now.row_count() == rows.len() && now.iter().zip(&rows).all(|(one, other)| one.key == other.key);
    if !same_keys || rows.is_empty() {
        return set(list(rows));
    }
    for (at, row) in rows.into_iter().enumerate() {
        let Some(before) = now.row_data(at) else { continue };
        let same_cards = before.cards.iter().eq(row.cards.iter());
        let row = if same_cards { BookRow { cards: before.cards.clone(), ..row } } else { row };
        if before != row {
            now.set_row_data(at, row);
        }
    }
}
