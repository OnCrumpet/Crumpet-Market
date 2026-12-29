//! The pictures of movies and shows: fetched as their cards come into view, a few at a time,
//! kept on the device, and drawn on every card of theirs that is on the screen.

use crate::pictures::{decode_pixels, Turns};
use crate::{App, AppWindow, Shell, Store, Theme, Watch, WatchCard};
use crumpet_fetch::watch::open;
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

#[derive(Default)]
struct Pictures {
    by_key: HashMap<String, Image>,
    /// The ones that came first go first.
    order: VecDeque<String>,
    asked: HashSet<String>,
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
            }
        }
    }
}

/// A card's picture, if it is here.
pub(crate) fn kept(key: &str) -> Option<Image> {
    PICTURES.with(|pictures| pictures.borrow().by_key.get(key).cloned())
}

/// Keep it for every card that is drawn from now on.
pub(crate) fn keep(key: String, image: Image) {
    PICTURES.with(|pictures| pictures.borrow_mut().keep(key, image));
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

/// What a picture is kept under on the device: its address without what follows the "?",
/// where the Streaming Availability API has a signature that is another each day.
fn file_key(address: &str) -> String {
    address.split('?').next().unwrap_or(address).to_string()
}

/// Ask for something once.
pub(crate) fn first_time(key: &str) -> bool {
    PICTURES.with(|pictures| pictures.borrow_mut().asked.insert(key.to_string()))
}

/// It failed for want of a network: the next look asks again.
pub(crate) fn not_asked(key: &str) {
    PICTURES.with(|pictures| pictures.borrow_mut().asked.remove(key));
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
        if key.is_empty() || !first_time(key) {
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
            return;
        }
        let key = key.to_string();
        let edge = self.poster_edge(ui);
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
                    app.picture_at(&address, edge).map(|pixels| pixels.map(|pixels| (key, pixels)))
                }
            },
            move |app, ui, found: crumpet_fetch::Result<_>| match found {
                Ok(Some((key, pixels))) => app.watch_picture_came(ui, key, Image::from_rgba8(pixels)),
                Ok(None) => {}
                Err(_) => not_asked(&key),
            },
        );
    }

    /// Fetch a picture, or take the copy that is on the device, and decode it.
    pub(crate) fn picture_at(
        &self,
        address: &str,
        edge: u32,
    ) -> crumpet_fetch::Result<Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>> {
        let _turn = FETCHING.turn();
        let folder = self.dirs.cache.join("watch-pictures"); // (not shown)
        let http = self.catalog().http();
        let file =
            crumpet_fetch::icons::fetch_picture(http.as_ref(), &folder, &file_key(address), address, MOST_BYTES)?;
        Ok(file.and_then(|file| decode_pixels(&file, edge)))
    }

    /// Draw it on every card of its title.
    fn watch_picture_came(&self, ui: &AppWindow, key: String, image: Image) {
        keep(key.clone(), image.clone());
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
        if !first_time(&key) {
            return;
        }
        self.job(
            move |app| app.picture_at(&address, edge),
            move |app, ui, found| match found {
                Ok(Some(pixels)) => {
                    app.watch_picture_came(ui, key, Image::from_rgba8(pixels));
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

    #[test]
    fn the_first_pictures_make_way_and_are_asked_for_again() {
        let mut pictures = Pictures::default();
        for number in 0..KEPT + 2 {
            pictures.asked.insert(number.to_string());
            pictures.keep(number.to_string(), Image::default());
        }
        assert_eq!(pictures.by_key.len(), KEPT);
        assert!(!pictures.asked.contains("1") && pictures.asked.contains("2"));
        // The same one again is not another.
        pictures.keep("2".into(), Image::default());
        assert_eq!(pictures.order.len(), KEPT);
    }
}
