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
    App, AppWindow, BookCard, BookFact, BookPage, BookRow, BookSeries, BookServer, BookServerFound, BookSource,
    BookWay, Books,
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
use std::time::Instant;

/// How many cards a row slides through. The rest is behind "Show all".
const IN_A_ROW: usize = 20;
/// How many of the person's own books are shown at once in full. (A page of any other list
/// is as long as its place makes it.)
const AT_ONCE: usize = 60;
/// How long the rows stand before they are asked for again when the person comes back.
const STALE: std::time::Duration = std::time::Duration::from_secs(3 * 60 * 60);
/// Two presses this close together are one: what stood under the first is gone by the second.
const ONE_PRESS: std::time::Duration = std::time::Duration::from_millis(800);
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
    /// Which question it waits for: the answer to one before it comes too late.
    number: u64,
}

impl Asked {
    fn new(row: &Row) -> Asked {
        Asked { row: row.clone(), shown: None, number: 0 }
    }

    /// All of it is known already, and an app shows as much of it as it likes.
    fn is_own(&self) -> bool {
        matches!(self.row, Row::Own | Row::OwnFound(_))
    }
}

/// These rows, with what is known already of those that were there before.
fn kept_of(rows: &[Row], mut before: Vec<Asked>) -> Vec<Asked> {
    let known = |row: &Row| before.iter().position(|asked| asked.row == *row).map(|at| before.swap_remove(at));
    rows.iter()
        .map({
            let mut known = known;
            move |row| known(row).unwrap_or_else(|| Asked::new(row))
        })
        .collect()
}

/// What the tab knows. Forgotten when Market is closed: what lasts is in [`Files`].
#[derive(Default)]
pub(crate) struct Kept {
    /// Everything is made up: the demo's own books, and nobody is asked.
    made_up: bool,
    /// What it was all asked with: with another language or in Family mode, all of it is
    /// asked for anew.
    asked_with: Option<(String, Policy, Vec<String>)>,
    asked_at: Option<Instant>,
    /// Which servers and series there are is still being read.
    asking: bool,
    /// The keyring did not say which servers there are: it is asked again next time.
    unanswered: bool,
    /// The list of what is followed is there, and cannot be read.
    following_unread: bool,
    /// Counts up whenever all of it, a row or a title is asked for, so that an answer that
    /// comes late is known for one.
    turn: u64,
    row_number: u64,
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
    /// Its places in other languages are shown too.
    all_ways: bool,
    shelves: Vec<Shelf>,
    followed: Vec<Followed>,
    servers: Vec<Server>,
    /// Why a server could not be read, by its address.
    unread: HashMap<String, String>,
    answered: Vec<book_server::Found>,
    look_turn: u64,
    signed_out_at: Option<Instant>,
}

impl Kept {
    pub(crate) fn new(made_up: bool) -> Kept {
        Kept { made_up, ..Kept::default() }
    }

    /// Back to the first page, with nothing on it, and what is still on its way comes too late.
    fn forget_what_was_shown(&mut self) {
        self.turn += 1;
        self.page_turn += 1;
        (self.rows, self.found, self.whole, self.page) = (Vec::new(), Vec::new(), None, None);
        if self.view == View::Places {
            self.behind = vec![View::Rows];
        } else {
            (self.view, self.behind) = (View::Rows, Vec::new());
        }
    }

    /// This row, of the front page or of a search.
    fn row_mut(&mut self, row: &Row) -> Option<&mut Asked> {
        let searched = matches!(row, Row::Found(..) | Row::OwnFound(_));
        let rows = if searched { &mut self.found } else { &mut self.rows };
        rows.iter_mut().find(|asked| asked.row == *row)
    }

    /// Signed out of the server at this address. Says whether it was there.
    fn forget_server(&mut self, address: &str) -> bool {
        let before = (self.servers.len(), self.shelves.len());
        self.servers.retain(|server| server.address != address);
        self.shelves.retain(|shelf| shelf.address != address);
        self.unread.remove(address);
        before != (self.servers.len(), self.shelves.len())
    }
}

thread_local! {
    /// Covers as they are drawn, by address and whether it is the large one. Pictures belong
    /// to the interface's thread. Nothing for one that could not be had.
    static COVERS: RefCell<HashMap<(String, bool), Option<slint::Image>>> = RefCell::new(HashMap::new());
    /// Those of them that could not be asked for: no connection, or a site that was busy.
    static FAILED: RefCell<HashSet<(String, bool)>> = RefCell::new(HashSet::new());
    static WANTED: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
    static FETCHING: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn list<T: Clone + 'static>(of: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(of))
}

/// Covers that could not be asked for are asked for again by whatever is on screen.
fn forget_failed_covers(ui: &AppWindow) {
    let failed = FAILED.with(|failed| std::mem::take(&mut *failed.borrow_mut()));
    if !failed.is_empty() {
        COVERS.with(|covers| covers.borrow_mut().retain(|key, _| !failed.contains(key)));
        let store = ui.global::<Books>();
        store.set_covers_tick(store.get_covers_tick().wrapping_add(1));
    }
}

/// What a cover's file is called.
fn cover_key(address: &str) -> String {
    use sha2::{Digest, Sha256};
    let number: String = Sha256::digest(address.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("cover-{number}") // (not shown)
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
    // (Those no Crumpet app speaks. With the code where the font may lack the letters.)
    match code {
        "zh-hant" => return "繁體中文".to_string(),    // (not shown)
        "id" => return "Bahasa Indonesia".to_string(), // (not shown)
        "vi" => return "Tiếng Việt".to_string(),       // (not shown)
        "th" => return "ไทย (TH)".to_string(),         // (not shown)
        "pl" => return "Polski".to_string(),           // (not shown)
        "tr" => return "Türkçe".to_string(),           // (not shown)
        _ => {}
    }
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
            // (One that cannot be read does not say what is off: then nobody is asked, and the
            // person is told. It is not written over.)
            off: match Choices::open(&self.book_files().choices) {
                Ok(choices) => choices.off,
                Err(_) => front::SOURCES.iter().map(|source| source.plugin.to_string()).collect(),
            },
        }
    }

    /// The tab is on screen: its rows are asked for the first time, and again if what they
    /// were asked with has changed since, or some hours have passed.
    pub fn books_shown(self: &Arc<Self>, ui: &AppWindow) {
        forget_failed_covers(ui);
        let ask = self.book_ask();
        let with = (ask.language, ask.policy, ask.off);
        if self.books().asked_with.as_ref() != Some(&with) || self.books_are_old() {
            return self.ask_for_books(ui);
        }
        let (turn, unread) = {
            let kept = self.books();
            (kept.turn, !kept.asking && !kept.unread.is_empty())
        };
        if unread {
            // (A server that was off may be on by now.)
            self.read_servers(turn);
        }
    }

    /// Only the front page grows old: whoever is reading a title is not taken away from it.
    fn books_are_old(&self) -> bool {
        let kept = self.books();
        let old = kept.asked_at.is_some_and(|at| at.elapsed() > STALE);
        kept.view == View::Rows && !kept.asking && (old || kept.unanswered)
    }

    /// Another may be shown now than before: Family mode was switched, here or in another
    /// Crumpet app, or what is for adults was let onto the home page. Nothing that was shown
    /// before stays.
    pub(crate) fn books_may_differ(self: &Arc<Self>, ui: &AppWindow) {
        if self.books().asked_with.is_none() {
            return;
        }
        if ui.global::<crate::Store>().get_home_tab() == crate::home_tabs::BOOKS {
            return self.ask_for_books(ui);
        }
        {
            let mut kept = self.books();
            kept.asked_with = None;
            kept.forget_what_was_shown();
        }
        self.show_books(ui);
    }

    /// Ask for all of it anew, from the front page.
    fn ask_for_books(self: &Arc<Self>, ui: &AppWindow) {
        let ask = self.book_ask();
        let turn = {
            let mut kept = self.books();
            kept.asked_with = Some((ask.language.clone(), ask.policy, ask.off.clone()));
            (kept.asked_at, kept.asking) = (Some(Instant::now()), true);
            // (What came of an earlier question may be what is not to be shown any more.)
            kept.forget_what_was_shown();
            kept.turn
        };
        self.show_books(ui);
        let files = self.book_files();
        self.job(
            move |app| {
                let servers = book_server::known(&app.keeper);
                let shelves = book_server::shelves(&app.keeper, &files.shelves);
                (servers, shelves, following::all(&files.following))
            },
            move |app, ui, (servers, shelves, followed)| {
                let rows = {
                    let mut kept = app.books();
                    if kept.turn != turn {
                        return;
                    }
                    (kept.asking, kept.unanswered) = (false, servers.is_none());
                    (kept.servers, kept.shelves) = (servers.unwrap_or_default(), shelves);
                    kept.following_unread = followed.is_err();
                    kept.followed = followed.unwrap_or_default();
                    let rows = front::rows(&ask, &kept.shelves, &kept.followed);
                    kept.rows = rows.iter().map(Asked::new).collect();
                    rows
                };
                app.show_books(ui);
                rows.into_iter().for_each(|row| app.ask_for_row(row));
                app.read_servers(turn);
            },
        );
    }

    /// Ask for one row, of the front page or of a search.
    fn ask_for_row(self: &Arc<Self>, row: Row) {
        let ask = self.book_ask();
        let (number, shelves, followed) = {
            let mut kept = self.books();
            kept.row_number += 1;
            let number = kept.row_number;
            let Some(asked) = kept.row_mut(&row) else { return };
            asked.number = number;
            (number, kept.shelves.clone(), kept.followed.clone())
        };
        let asked = row.clone();
        self.job(
            move |app| asked.read(app.catalog().http().as_ref(), &ask, &shelves, &followed, 1),
            move |app, ui, shown| {
                {
                    let mut kept = app.books();
                    let Some(place) = kept.row_mut(&row).filter(|asked| asked.number == number) else { return };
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
        let anew = {
            let mut kept = self.books();
            let mut rows = front::rows(&ask, &kept.shelves, &kept.followed);
            let before = std::mem::take(&mut kept.rows);
            kept.rows = kept_of(&rows, before);
            // (And what a search found, which may be what Back leads to.)
            if kept.view == View::Found || kept.behind.contains(&View::Found) {
                let found = front::found(&ask, &kept.shelves, &kept.words);
                let before = std::mem::take(&mut kept.found);
                kept.found = kept_of(&found, before);
                rows.extend(found);
            }
            rows
        };
        // (The others are kept, and come from there: only the marks on their cards are new.)
        anew.into_iter().for_each(|row| self.ask_for_row(row));
    }

    pub fn search_books(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        let ask = self.book_ask();
        let rows = {
            let mut kept = self.books();
            let rows = front::found(&ask, &kept.shelves, words);
            if rows.is_empty() && words.trim().is_empty() {
                return;
            }
            kept.words = words.trim().to_string();
            kept.found = rows.iter().map(Asked::new).collect();
            // (A title that has not come yet does not come over what was found.)
            kept.page_turn += 1;
            (kept.behind, kept.view) = (vec![View::Rows], View::Found);
            rows
        };
        ui.global::<Books>().set_query(words.trim().into());
        self.show_from_the_top(ui);
        rows.into_iter().for_each(|row| self.ask_for_row(row));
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
    pub fn books_back(self: &Arc<Self>, ui: &AppWindow) -> bool {
        {
            let mut kept = self.books();
            let Some(view) = kept.behind.pop() else { return false };
            if kept.view == View::Title {
                kept.page_turn += 1;
            }
            kept.view = view;
        }
        if self.books_are_old() {
            self.ask_for_books(ui);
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
        if !card.adult || self.may_open_adult_book(ui, Guarded::OpenBook(card.clone())) {
            self.open_book_card(ui, card);
        }
    }

    /// Or it is asked first, and goes on with what is waiting once that is answered.
    fn may_open_adult_book(self: &Arc<Self>, ui: &AppWindow, waiting: Guarded) -> bool {
        match self.gate_for_adult() {
            Gate::Open => return true,
            Gate::Blocked => self.toast(ui, "This is not available while Family mode is on.", true),
            Gate::ConfirmAdult => {
                let text = "Its pictures and description stay hidden until you say so. Are you 18 or over?";
                self.ask(ui, 1, "This is marked for adults", text, waiting);
            }
            Gate::Pin => {
                let text = "This is meant for adults, and a PIN guards it on this device.";
                self.ask(ui, 2, "Enter the PIN", text, waiting);
            }
        }
        false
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
            (kept.asked_id, kept.page, kept.all_ways) = (Some(id), None, false);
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
    pub(crate) fn open_on_own_server(&self, ui: &AppWindow, address: &str) {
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

    pub fn open_own_way(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let way = {
            let kept = self.books();
            kept.page.as_ref().and_then(|page| page.own.get(usize::try_from(at).ok()?)).cloned()
        };
        let Some(way) = way else { return };
        // (The server may mark for adults what the title's own place says nothing of.)
        if !way.adult || self.may_open_adult_book(ui, Guarded::OpenOwnBook(way.address.clone())) {
            self.open_on_own_server(ui, &way.address);
        }
    }

    /// One of the places on the title's page, or what shows those in other languages.
    pub fn open_book_way(self: &Arc<Self>, ui: &AppWindow, at: i32) {
        let ask = self.book_ask();
        let address = {
            let mut kept = self.books();
            let (Some(page), Ok(at)) = (&kept.page, usize::try_from(at)) else { return };
            match (page.near(&ask), page.ways().len()) {
                (near, all) if at == near && near < all => {
                    kept.all_ways = !kept.all_ways;
                    None
                }
                (near, _) => page.ways().get(at - usize::from(at > near)).map(|way| way.url.clone()),
            }
        };
        match address {
            Some(address) => self.open_address(ui, &address),
            None => self.show_books(ui),
        }
    }

    /// Follow the series whose page is open, or stop.
    pub fn follow_series(self: &Arc<Self>, on: bool) {
        let Some(page) = self.books().page.clone() else { return };
        let (ask, file) = (self.book_ask(), self.book_files().following);
        self.change_following(move |app| {
            if on {
                if let Some(series) = page.follow(app.catalog().http().as_ref(), &ask)? {
                    following::follow(&file, series)?;
                }
            } else if let Some(feed) = &page.followed {
                following::unfollow(&file, feed)?;
            }
            Ok(())
        });
    }

    /// Stop following one of those in the list.
    pub fn stop_following(self: &Arc<Self>, feed: &str) {
        let (feed, file) = (feed.to_string(), self.book_files().following);
        self.change_following(move |_| following::unfollow(&file, &feed));
    }

    fn change_following(
        self: &Arc<Self>,
        change: impl FnOnce(&App) -> crumpet_fetch::error::Result<()> + Send + 'static,
    ) {
        let file = self.book_files().following;
        self.job(
            move |app| {
                change(app)?;
                following::all(&file)
            },
            move |app, ui, now| {
                match now {
                    Ok(followed) => {
                        let mut kept = app.books();
                        if let Some(page) = kept.page.as_mut() {
                            let (id, feed) = (page.details.title.id, page.details.feed.as_ref());
                            let same = |known: &&Followed| known.id == Some(id) || Some(&known.feed) == feed;
                            page.followed = followed.iter().find(same).map(|known| known.feed.clone());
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
            kept.whole = Some((Asked { shown: shown.map(Ok), ..Asked::new(&asked.row) }, 1));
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
            // (All of the person's own is here already.)
            (turn, Some(asked.row.clone()).filter(|_| !asked.is_own()), *pages)
        };
        let Some(row) = row else { return self.show_books(ui) };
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
        forget_failed_covers(ui);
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
            let rows = if view == View::Found { &mut kept.found } else { &mut kept.rows };
            rows.iter_mut().find(|asked| asked.row.key() == what).map(|asked| {
                asked.shown = None;
                asked.row.clone()
            })
        };
        if let Some(row) = asked {
            self.show_books(ui);
            self.ask_for_row(row);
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

    /// What cannot be read of the person's choices is put aside, once the PIN is given where
    /// one is wanted: all the places are on again then.
    pub(crate) fn start_books_again(self: &Arc<Self>, ui: &AppWindow) {
        let files = self.book_files();
        let choices = Choices::open(&files.choices).err().map(|_| &files.choices);
        let following = following::all(&files.following).err().map(|_| &files.following);
        for file in choices.into_iter().chain(following) {
            if let Err(e) = front::start_again(file) {
                self.toast(ui, &e.told("").summary, true);
            }
        }
        self.ask_for_books(ui);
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

    /// Sign in there, once the PIN is given where one is wanted: nobody says of most books
    /// whom they are for, so whoever adds a place answers for what is in it.
    pub(crate) fn sign_in_to_book_server(self: &Arc<Self>, ui: &AppWindow, at: i32, name: &str, password: &str) {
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
                        let count = shelf.as_ref().ok().map(|shelf| shelf.items.len());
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
                        app.shelves_changed();
                        app.show_books(ui);
                        match count {
                            Some(count) => {
                                let said = crate::i18n::trn(
                                    "Signed in to {}. {n} title is there.",
                                    "Signed in to {}. {n} titles are there.",
                                    count,
                                );
                                app.toast(ui, &said.replacen("{}", &server.name, 1), false);
                            }
                            None => {
                                let said = "Signed in to {}, but its list of books could not be read. It is tried again when you next open Books.";
                                app.toast(ui, &crate::i18n::tr(said).replacen("{}", &server.name, 1), true);
                            }
                        }
                    }
                    Err(e) if current => store.set_server_problem(said_whole(&e)),
                    Err(_) => {}
                }
            },
        );
    }

    /// By its address, not its place: the next one takes that at once.
    pub fn sign_out_of_book_server(self: &Arc<Self>, ui: &AppWindow, address: &str) {
        let (server, shelf) = {
            let mut kept = self.books();
            // (The second press of two was meant for the one that is gone.)
            if kept.signed_out_at.is_some_and(|at| at.elapsed() < ONE_PRESS) {
                return;
            }
            let Some(server) = kept.servers.iter().find(|one| one.address == address).cloned() else { return };
            kept.signed_out_at = Some(Instant::now());
            let shelf = kept.shelves.iter().find(|shelf| shelf.address == server.address).cloned();
            kept.forget_server(&server.address);
            (server, shelf)
        };
        self.shelves_changed();
        self.show_books(ui);
        let folder = self.book_files().shelves;
        let covers: Vec<String> =
            shelf.iter().flat_map(|shelf| shelf.items.iter().filter_map(|item| item.cover.clone())).collect();
        let gone = server.clone();
        self.job(
            move |app| {
                let ended = book_server::sign_out(app.catalog().http().as_ref(), &app.keeper, &folder, &gone)?;
                app.forget_cover_files(&covers);
                Ok::<_, crumpet_fetch::Error>(ended)
            },
            move |app, ui, ended| {
                let changed = {
                    let mut kept = app.books();
                    match (&ended, shelf) {
                        // (It may have been read from the keyring again before it was gone from
                        // there.)
                        (Ok(_), _) => kept.forget_server(&server.address),
                        // Still signed in: said, and shown as it is.
                        (Err(_), shelf) => {
                            kept.forget_server(&server.address);
                            kept.servers.push(server.clone());
                            kept.shelves.extend(shelf);
                            true
                        }
                    }
                };
                if changed {
                    app.shelves_changed();
                }
                app.show_books(ui);
                match ended {
                    Ok(true) => app.toast(ui, &format!("Signed out of {}", server.name), false),
                    Ok(false) if server.software == Software::Komga => app.toast(
                        ui,
                        "Signed out on this device. In Komga's settings you can take back the key it gave.",
                        false,
                    ),
                    Ok(false) => app.toast(ui, "Signed out on this device.", false),
                    Err(e) => app.toast(ui, &e.told("").summary, true),
                }
            },
        );
    }

    /// The covers of a server the person signed out of go with it.
    fn forget_cover_files(&self, addresses: &[String]) {
        let keys: HashSet<String> = addresses.iter().map(|address| cover_key(address)).collect();
        let files = std::fs::read_dir(self.dirs.cache.join("icons")).into_iter().flatten().flatten(); // (not shown)
        for file in files {
            let name = file.file_name().to_string_lossy().into_owned();
            if keys.contains(name.split('.').next().unwrap_or_default()) {
                let _ = std::fs::remove_file(file.path());
            }
        }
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
        let left_out = |asked: &Asked| matches!(&asked.shown, Some(Ok(shown)) if shown.left_out > 0);
        let all_off = || l("Every place books come from is switched off.");
        let broken = if Choices::open(&self.book_files().choices).is_err() {
            l("Which places you switched off for books could not be read. None of them is asked until you start again, with all of them on.")
        } else if kept.following_unread {
            l("The list of the series you follow could not be read. Start again to follow series anew.")
        } else {
            SharedString::new()
        };
        let note = match kept.view {
            View::Rows if !broken.is_empty() => broken.clone(),
            View::Rows if front.is_empty() && kept.asking => l("Looking…"),
            View::Rows if front.is_empty() && !kept.rows.is_empty() => l("There is nothing of this kind."),
            View::Rows if front.is_empty() && kept.asked_with.is_some() => all_off(),
            View::Found if kept.found.is_empty() => all_off(),
            View::Found if found.is_empty() && !waiting(&kept.found) => {
                if kept.found.iter().any(left_out) {
                    l(format!("What was found for “{}” is left out in Family mode.", kept.words))
                } else {
                    l(format!("Nothing was found for “{}”.", kept.words))
                }
            }
            _ => SharedString::new(),
        };
        store.set_note(note);
        store.set_broken(broken);
        store.set_family(ask.policy.family_mode);
        let mut changed = set_rows(&store.get_rows(), front, |rows| store.set_rows(rows));
        changed |= set_rows(&store.get_found(), found, |rows| store.set_found(rows));
        if changed {
            store.set_rows_tick(store.get_rows_tick().wrapping_add(1));
        }
        store.set_whole(match &kept.whole {
            Some((asked, pages)) => {
                let most = if asked.is_own() { *pages as usize * AT_ONCE } else { usize::MAX };
                self.book_row(&ask, asked, kept.kind, most).unwrap_or_default()
            }
            None => BookRow::default(),
        });
        store.set_page(kept.page.as_ref().map(|page| book_page(&ask, page, kept.all_ways)).unwrap_or_default());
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
                    BookServer {
                        name: server.name.as_str().into(),
                        about: about.into(),
                        problem: l(problem),
                        address: server.address.as_str().into(),
                    }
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
        store.set_followed(list(
            following::shown(&ask, &kept.followed)
                .map(|series| BookSeries { name: series.name.as_str().into(), feed: series.feed.as_str().into() })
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
            let image = self.fetch_cover(address, large).ok().flatten().map(slint::Image::from_rgba8);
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

    /// Nothing where there is none, or it is no picture. An error where it could not be asked
    /// for, which says nothing of whether there is one.
    fn fetch_cover(
        &self,
        address: &str,
        large: bool,
    ) -> crumpet_fetch::error::Result<Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>> {
        let folder = self.dirs.cache.join("icons"); // (not shown)
        let http = self.catalog().http();
        let key = cover_key(address);
        let file = crumpet_fetch::icons::fetch_exactly(http.as_ref(), &folder, &key, address, 8 * 1024 * 1024)?;
        Ok(file.and_then(|file| crate::pictures::decode_pixels(&file, if large { 440 } else { 220 })))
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
                    for (key, pixels) in fetched {
                        if pixels.is_err() {
                            FAILED.with(|failed| failed.borrow_mut().insert(key.clone()));
                        }
                        let picture = pixels.ok().flatten().map(slint::Image::from_rgba8);
                        COVERS.with(|covers| covers.borrow_mut().insert(key, picture));
                    }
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

fn book_page(ask: &Ask, page: &TitlePage, all_ways: bool) -> BookPage {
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
        more: false,
        name: way.name.as_str().into(),
        note: match way.language.as_str() {
            "" => SharedString::new(),
            language if language.split('-').next() == Some(own) => SharedString::new(),
            language => language_said(language).into(),
        },
    });
    let (near, all) = (page.near(ask), page.ways().len());
    let mut ways: Vec<BookWay> = ways.take(if all_ways { all } else { near }).collect();
    if near < all {
        // (It stays where it is when pressed, and they come after it: a second press does not
        // open one.)
        ways.insert(near, BookWay { more: true, name: l("In other languages"), note: (all - near).to_string().into() });
    }
    let own_way =
        |way: &front::OwnWay| BookWay { more: false, name: way.server.as_str().into(), note: l(way.form.label()) };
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
        own: list(page.own.iter().map(own_way).collect()),
        ways: list(ways),
        nowhere: page.nowhere,
        facts: list(facts),
        can_follow: page.can_follow(ask),
        followed: page.followed.is_some(),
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
        key: card.key.as_str().into(),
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
/// was slid, and the keyboard. Says whether any did.
fn set_rows(now: &ModelRc<BookRow>, rows: Vec<BookRow>, set: impl FnOnce(ModelRc<BookRow>)) -> bool {
    use slint::Model;
    let same_keys = now.row_count() == rows.len() && now.iter().zip(&rows).all(|(one, other)| one.key == other.key);
    if !same_keys || rows.is_empty() {
        set(list(rows));
        return !same_keys;
    }
    let mut changed = false;
    for (at, row) in rows.into_iter().enumerate() {
        let Some(before) = now.row_data(at) else { continue };
        let same_cards = before.cards.iter().eq(row.cards.iter());
        let row = if same_cards { BookRow { cards: before.cards.clone(), ..row } } else { row };
        if before != row {
            now.set_row_data(at, row);
            changed = true;
        }
    }
    changed
}
