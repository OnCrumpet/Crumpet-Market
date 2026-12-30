//! The pictures of movies and shows: fetched as their cards come into view, a few at a time,
//! kept on the device, and drawn on every card of theirs that is on the screen.

use crate::pictures::{decode_pixels, Turns};
use crate::{App, AppWindow, Shell, Store, Theme, Watch, WatchCard};
use crumpet_fetch::watch::open;
use sha2::Digest;
use slint::{ComponentHandle, Global, Image, Model, ModelRc};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, LazyLock};

/// How many are fetched at once: a page of a list brings some dozens into view.
static FETCHING: LazyLock<Turns> = LazyLock::new(|| Turns::new(6));
/// Whether a show has a picture at all is asked one at a time (TVmaze and Wikidata).
static LOOKING: LazyLock<Turns> = LazyLock::new(|| Turns::new(1));

/// How many are kept decoded: what is on the screen is kept by the screen as well.
const KEPT: usize = 240;
/// No poster is larger, and a wide picture seldom.
const MOST_BYTES: u64 = 6 * 1024 * 1024;

/// How many files are kept on the device, and how many are left once there are more.
const FILES: usize = 4000;
const FILES_LEFT: usize = 3000;

/// A picture that came, and whether it is from the person's own server.
pub(crate) struct Found {
    pub(crate) pixels: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    pub(crate) of_theirs: bool,
}

#[derive(Default)]
struct Pictures {
    by_key: HashMap<String, Image>,
    /// The ones that came first go first.
    order: VecDeque<String>,
    /// What was asked for each, last: an address, or "" for whether there is one at all.
    asked: HashMap<String, String>,
    /// Cards that came into view and had nothing to ask for, or found nothing. A key, or a page
    /// that knows more of the title, may bring something, and no card comes into view for that.
    waiting: HashSet<String>,
    /// The keys of those that are from the person's own servers.
    of_theirs: HashSet<String>,
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::default();
}

impl Pictures {
    fn keep(&mut self, key: String, image: Image) {
        if self.by_key.insert(key.clone(), image).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > KEPT {
            if let Some(oldest) = self.order.pop_front() {
                self.by_key.remove(&oldest);
                // (Seen again, it is read from the device again.)
                self.asked.remove(&oldest);
                self.of_theirs.remove(&oldest);
            }
        }
    }

    /// Says whether this was not asked for already.
    fn ask(&mut self, key: &str, what: &str) -> bool {
        self.waiting.remove(key);
        if self.by_key.contains_key(key) || self.asked.get(key).is_some_and(|asked| asked == what) {
            return false;
        }
        self.asked.insert(key.to_string(), what.to_string());
        true
    }

    /// What was asked for and is not here may be asked for again.
    fn ask_again(&mut self) {
        let missing = self.asked.keys().filter(|key| !self.by_key.contains_key(*key)).cloned();
        let missing: Vec<String> = missing.collect();
        missing.iter().for_each(|key| {
            self.asked.remove(key);
        });
        self.waiting.extend(missing);
    }

    fn forget_theirs(&mut self) {
        for key in std::mem::take(&mut self.of_theirs) {
            self.by_key.remove(&key);
            self.asked.remove(&key);
            self.order.retain(|kept| *kept != key);
        }
    }
}

/// The person has a key now, or none any more: who is asked for a picture is another.
pub(crate) fn ask_again() {
    PICTURES.with(|pictures| pictures.borrow_mut().ask_again());
}

/// Signed out of a server: none of its pictures is shown any more.
pub(crate) fn forget_theirs() {
    PICTURES.with(|pictures| pictures.borrow_mut().forget_theirs());
}

/// A card's picture, if it is here.
pub(crate) fn kept(key: &str) -> Option<Image> {
    PICTURES.with(|pictures| pictures.borrow().by_key.get(key).cloned())
}

/// Keep it for every card that is drawn from now on, or until they sign out of the server it is
/// from.
pub(crate) fn keep(key: &str, found: Found) -> Image {
    let image = Image::from_rgba8(found.pixels);
    PICTURES.with(|pictures| {
        let mut pictures = pictures.borrow_mut();
        pictures.keep(key.to_string(), image.clone());
        if found.of_theirs {
            pictures.of_theirs.insert(key.to_string());
        }
    });
    image
}

/// What the wide picture at the top of a title's page is kept under.
pub(crate) fn wide_key(key: &str) -> String {
    format!("{key} wide") // (not shown)
}

fn logo_key(service: &str, dark: bool) -> String {
    format!("{service} {}", if dark { "logo-dark" } else { "logo-light" }) // (not shown)
}

/// A service's logo for the theme in use, if it is here.
pub(crate) fn kept_logo(service: &str, dark: bool) -> Option<Image> {
    kept(&logo_key(service, dark))
}

fn hashed(text: &str) -> String {
    sha2::Sha256::digest(text.as_bytes()).iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

/// What a picture's file is called: by its address without what follows the "?", where the
/// Streaming Availability API has a signature that is another each day. (Hashed: an address
/// is somebody else's to write, and no name for a file everywhere.)
fn file_key(address: &str) -> String {
    hashed(address.split('?').next().unwrap_or(address))
}

/// The folder of the pictures from one of the person's own servers, by the server's id: it
/// goes when they sign out there.
fn folder_of(server: &str) -> String {
    format!("own-{}", hashed(server)) // (not shown)
}

/// Ask for something once.
pub(crate) fn first_time(key: &str, what: &str) -> bool {
    PICTURES.with(|pictures| pictures.borrow_mut().ask(key, what))
}

/// It failed for want of a network: the next look asks again.
pub(crate) fn not_asked(key: &str) {
    PICTURES.with(|pictures| pictures.borrow_mut().asked.remove(key));
}

/// Whether a picture came from a server that was theirs and is not now.
pub(crate) fn theirs_no_more(address: Option<String>) -> impl Fn(&App) -> bool + Send + 'static {
    move |app| address.as_ref().is_some_and(|address| app.was_home(address))
}

fn waits(key: &str) {
    PICTURES.with(|pictures| pictures.borrow_mut().waiting.insert(key.to_string()));
}

/// The logos of the services as Fetch has them are drawn for a light ground and a dark one.
pub(crate) fn on_dark(ui: &AppWindow) -> bool {
    Theme::get(ui).get_dark()
}

impl App {
    /// How many pixels the shorter side of a poster is drawn at.
    pub(crate) fn poster_edge(&self, ui: &AppWindow) -> u32 {
        let across = match ui.global::<Store>().get_shell() {
            // (A TV's covers grow with its screen: see `cover-w` in `ui/tv-watch.slint`.)
            Shell::Tv => ui.window().size().height as f32 / 540.0 * 118.0,
            _ => 168.0 * ui.window().scale_factor(),
        };
        (across as u32).clamp(120, 480)
    }

    /// A card has come into view.
    pub(crate) fn watch_card_seen(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        if key.is_empty() || kept(key).is_some() {
            return;
        }
        let (address, title) = {
            let watching = self.watching.lock().unwrap();
            match watching.card(key) {
                Some(card) => (card.poster.clone(), card.without_picture.clone().map(|title| *title)),
                None => {
                    let title = watching.title_of(key);
                    let without = title.clone().filter(|title| title.poster.is_none());
                    (title.and_then(|title| title.poster), without)
                }
            }
        };
        if address.is_none() && title.is_none() {
            return waits(key);
        }
        if !first_time(key, address.as_deref().unwrap_or_default()) {
            return;
        }
        let key = key.to_string();
        let edge = self.poster_edge(ui);
        let theirs = address.as_deref().and_then(|address| self.home_of(address));
        let gone = theirs_no_more(address.clone());
        self.job(
            {
                let key = key.clone();
                move |app| {
                    let address = match (address, title) {
                        (Some(address), _) => Some(address),
                        (None, Some(title)) => {
                            let _turn = LOOKING.turn();
                            open::picture(app.catalog().http().as_ref(), &app.watch_ask(), &title)?
                        }
                        (None, None) => None,
                    };
                    let Some(address) = address else { return Ok(None) };
                    app.picture_of(&address, theirs, edge).map(|found| found.map(|found| (key, found)))
                }
            },
            move |app, ui, found: crumpet_fetch::Result<_>| match found {
                Ok(_) if gone(app) => not_asked(&key),
                Ok(Some((key, found))) => app.watch_picture_came(ui, key, found),
                Ok(None) => waits(&key),
                Err(_) => not_asked(&key),
            },
        );
    }

    /// The covers that had nothing to ask for when they were seen: something may be known now.
    pub(crate) fn watch_covers_again(self: &Arc<Self>, ui: &AppWindow) {
        let waiting = PICTURES.with(|pictures| std::mem::take(&mut pictures.borrow_mut().waiting));
        waiting.iter().for_each(|key| self.watch_card_seen(ui, key));
    }

    /// Which of the person's own servers an address is at: one for movies, for music or both.
    pub(crate) fn home_of(&self, address: &str) -> Option<String> {
        let server = self.watching.lock().unwrap().theirs.at_home(address).map(|shelf| shelf.server.clone());
        server.or_else(|| self.listening.lock().unwrap().theirs.at_home(address).map(|shelf| shelf.server.clone()))
    }

    /// Whether an address is at a server that was theirs and is not now.
    fn was_home(&self, address: &str) -> bool {
        self.home_of(address).is_none()
            && (self.watching.lock().unwrap().was_home(address) || self.listening.lock().unwrap().was_home(address))
    }

    /// Fetch a picture, or take the copy that is on the device, and decode it. `theirs` is the
    /// server it was at when it was asked for: it may have waited for its turn since, and what
    /// was theirs is nobody's once they signed out, not everybody's.
    pub(crate) fn picture_of(
        &self,
        address: &str,
        theirs: Option<String>,
        edge: u32,
    ) -> crumpet_fetch::Result<Option<Found>> {
        let _turn = FETCHING.turn();
        let server = self.home_of(address);
        if theirs.is_some() && theirs != server {
            return Ok(None);
        }
        // (Without encryption only from their own server: nobody else's is to be had so.)
        let was_home = || self.was_home(address);
        if server.is_none() && (was_home() || !address.starts_with("https://")) {
            return Ok(None);
        }
        let mut folder = self.watch_pictures_folder();
        if let Some(server) = &server {
            folder.push(folder_of(server));
        }
        let http = self.catalog().http();
        let file = crumpet_fetch::icons::fetch_picture(http.as_ref(), &folder, &file_key(address), address, MOST_BYTES);
        // (They signed out while it came. What was kept of that server may be gone already, and
        // this one goes after it.)
        if let Some(server) = server.as_ref().filter(|_| was_home()) {
            let there = crumpet_fetch_accounts::media_server::servers(&self.keeper);
            if !there.iter().any(|still| still.id == *server) {
                self.forget_pictures_of(server);
            }
            return Ok(None);
        }
        let file = file?;
        let pixels = file.and_then(|file| decode_pixels(&file, edge));
        Ok(pixels.map(|pixels| Found { pixels, of_theirs: server.is_some() }))
    }

    fn watch_pictures_folder(&self) -> std::path::PathBuf {
        self.dirs.cache.join("watch-pictures") // (not shown)
    }

    /// The pictures of a server the person signed out of go with the rest that was read there.
    pub(crate) fn forget_pictures_of(&self, server: &str) {
        let _ = std::fs::remove_dir_all(self.watch_pictures_folder().join(folder_of(server)));
    }

    /// Thousands are looked at in time, and few of them again: the oldest go. So does what is
    /// left of a server the person signed out of (one that came just then).
    pub(crate) fn trim_watch_pictures(&self) {
        let Ok(folder) = std::fs::read_dir(self.watch_pictures_folder()) else { return };
        let signed_in = crumpet_fetch_accounts::media_server::servers(&self.keeper);
        let signed_in: Vec<String> = signed_in.iter().map(|server| folder_of(&server.id)).collect();
        let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
        for entry in folder.flatten() {
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() {
                if !signed_in.iter().any(|name| entry.file_name() == name.as_str()) {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            } else if let Ok(modified) = about.modified() {
                files.push((modified, entry.path()));
            }
        }
        if files.len() <= FILES {
            return;
        }
        files.sort();
        for (_, file) in &files[..files.len() - FILES_LEFT] {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Draw it on every card of its title.
    fn watch_picture_came(&self, ui: &AppWindow, key: String, found: Found) {
        let image = keep(&key, found);
        let watch = Watch::get(ui);
        let on_cards = |cards: ModelRc<WatchCard>| {
            for at in 0..cards.row_count() {
                if let Some(mut card) = cards.row_data(at).filter(|card| card.key == key.as_str()) {
                    card.picture = image.clone();
                    cards.set_row_data(at, card);
                }
            }
        };
        watch.get_rows().iter().for_each(|row| on_cards(row.cards));
        on_cards(watch.get_list());
        on_cards(watch.get_alike());
        let mut title = watch.get_title();
        if title.key == key.as_str() {
            title.picture = image;
            watch.set_title(title);
        } else if wide_key(&title.key) == key {
            title.wide = image;
            watch.set_title(title);
        }
    }

    /// The pictures of the page that is open: the title's own, a wide one behind its name, and
    /// the logos of whoever has it.
    pub(crate) fn watch_logos(self: &Arc<Self>, ui: &AppWindow) {
        let dark = on_dark(ui);
        let (title, wide, logos) = {
            let watching = self.watching.lock().unwrap();
            let Some(page) = watching.page().and_then(|opened| opened.page.as_ref()) else { return };
            let title = &page.details.title;
            let logos = page.details.offers.iter().filter_map(|offer| {
                let logo = offer.logo.as_ref()?;
                let address = if dark { &logo.on_dark } else { &logo.on_light };
                Some((logo_key(&offer.service, dark), address.clone()))
            });
            let wide = title.backdrop.clone().map(|address| (wide_key(&title.id.to_string()), address));
            (title.id.to_string(), wide, logos.collect::<Vec<_>>())
        };
        self.watch_card_seen(ui, &title);
        if let Some((key, address)) = wide {
            // (Drawn as wide as the page is: about half as high.)
            self.watch_picture(key, address, 420, false);
        }
        for (key, address) in logos {
            self.watch_picture(key, address, 96, true);
        }
    }

    fn watch_picture(self: &Arc<Self>, key: String, address: String, edge: u32, logo: bool) {
        if !first_time(&key, &address) {
            return;
        }
        let theirs = self.home_of(&address);
        let gone = theirs_no_more(Some(address.clone()));
        self.job(
            move |app| app.picture_of(&address, theirs, edge),
            move |app, ui, found| match found {
                Ok(_) if gone(app) => not_asked(&key),
                Ok(Some(found)) => {
                    app.watch_picture_came(ui, key, found);
                    if logo {
                        app.paint_watch(ui);
                    }
                }
                Ok(None) => {}
                Err(_) => not_asked(&key),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signed_address_is_the_same_picture_tomorrow() {
        let at = |signed: &str| file_key(&format!("https://cdn.example.org/show/82/poster/w360.jpg?{signed}"));
        assert_eq!(at("Expires=1&Signature=a"), at("Expires=2&Signature=b"));
    }

    /// An address is anyone's to write: neither a way out of the folder nor a name that a
    /// system does not take ("https:" on Windows).
    #[test]
    fn a_pictures_file_has_a_plain_name() {
        for address in ["https://cdn.example.org/../../x.jpg", "https://static.example.org/1:2.jpg"] {
            let key = file_key(address);
            assert!(key.len() == 24 && key.bytes().all(|b| b.is_ascii_hexdigit()), "{key}");
        }
    }

    #[test]
    fn the_first_pictures_make_way_and_are_asked_for_again() {
        let mut pictures = Pictures::default();
        for number in 0..KEPT + 2 {
            assert!(pictures.ask(&number.to_string(), "at"));
            pictures.keep(number.to_string(), Image::default());
        }
        assert_eq!(pictures.by_key.len(), KEPT);
        assert!(pictures.ask("1", "at") && !pictures.ask("2", "at"));
        // The same one again is not another.
        pictures.keep("2".into(), Image::default());
        assert_eq!(pictures.order.len(), KEPT);
    }

    /// A movie seen before the person had a key had nothing to ask for, or nobody who knew.
    #[test]
    fn a_picture_nobody_had_is_asked_for_once_there_is_somebody_else_to_ask() {
        let mut pictures = Pictures::default();
        assert!(pictures.ask("movie:1", "") && !pictures.ask("movie:1", ""));
        assert!(pictures.ask("movie:1", "https://cdn.example.org/1.jpg"), "now it has an address");
        pictures.ask_again();
        assert!(pictures.waiting.contains("movie:1"));
        assert!(pictures.ask("movie:1", "https://cdn.example.org/1.jpg") && pictures.waiting.is_empty());
        pictures.keep("movie:1".into(), Image::default());
        pictures.ask_again();
        assert!(pictures.waiting.is_empty() && !pictures.ask("movie:1", ""));
    }

    #[test]
    fn a_servers_pictures_are_gone_after_signing_out() {
        let mut pictures = Pictures::default();
        for key in ["theirs", "everyones"] {
            pictures.ask(key, "at");
            pictures.keep(key.into(), Image::default());
        }
        pictures.of_theirs.insert("theirs".into());
        pictures.forget_theirs();
        assert_eq!((pictures.by_key.contains_key("theirs"), pictures.by_key.contains_key("everyones")), (false, true));
        assert_eq!(pictures.order, ["everyones"]);
    }
}
