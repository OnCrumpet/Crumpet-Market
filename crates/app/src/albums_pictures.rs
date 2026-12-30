//! The pictures of music: a cover from the person's own server, and an artist's photo from
//! Wikimedia Commons, each fetched as its card comes into view and kept as those of movies
//! are (`watch_pictures.rs`). Every other album has a drawn cover (`albums_show::look`): the
//! real ones belong to the record companies.

use crate::watch_pictures::{first_time, keep, kept, not_asked, times_signed_out, Found};
use crate::{AlbumCard, Albums, App, AppWindow};
use crumpet_fetch::music::about;
use slint::{ComponentHandle, Global, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// How many artists are asked about at once, which is as many as Wikidata and Commons take.
const AT_ONCE: usize = 50;
/// How long to wait for more of them: a row that comes into view says so card by card.
const GATHERING: std::time::Duration = std::time::Duration::from_millis(150);
/// About how wide a card with a round picture is on a screen of one pixel to the point.
const DRAWN: f32 = 150.0;
/// How large the photo on an artist's page is, along its shorter side.
const PHOTO: u32 = 440;

thread_local! {
    /// The artists whose cards came into view and that nobody was asked about yet: their
    /// card's key and Wikidata item.
    static WANTED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static ASKING: Cell<bool> = const { Cell::new(false) };
}

/// What a card's picture is kept under, beside those of movies.
fn picture_key(card: &str) -> String {
    format!("music {card}") // (not shown)
}

/// What the photo of an artist's page is kept under: another cut than their card's.
fn photo_key(address: &str) -> String {
    format!("music photo {address}") // (not shown)
}

/// A card's picture, if it is here.
pub(crate) fn kept_cover(card: &str) -> Option<Image> {
    kept(&picture_key(card))
}

/// The photo of an artist's page, if it is here.
pub(crate) fn kept_photo(address: &str) -> Option<Image> {
    kept(&photo_key(address))
}

/// A round picture out of the middle of this one, and out of the upper part of one that is
/// higher than it is wide, where the face is. (Cut here and not as it is drawn: without a
/// graphics card Slint draws every picture with its corners.)
fn round(of: &SharedPixelBuffer<Rgba8Pixel>) -> SharedPixelBuffer<Rgba8Pixel> {
    let (width, height) = (of.width(), of.height());
    let across = width.min(height);
    let (left, top) = ((width - across) / 2, (height - across) / 5);
    let mut cut = SharedPixelBuffer::<Rgba8Pixel>::new(across, across);
    let (from, middle) = (of.as_slice(), across as f32 / 2.0);
    // Its edge goes over a pixel or it would look like steps, and over more of them in one
    // that is drawn smaller than it is: without a graphics card pixels are then left out.
    let soft = (across as f32 / DRAWN).max(1.0);
    for (at, pixel) in cut.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (at as u32 % across, at as u32 / across);
        *pixel = from[((y + top) * width + x + left) as usize];
        let far = ((x as f32 + 0.5 - middle).powi(2) + (y as f32 + 0.5 - middle).powi(2)).sqrt();
        pixel.a = (pixel.a as f32 * ((middle - far) / soft + 0.5).clamp(0.0, 1.0)) as u8;
    }
    cut
}

impl App {
    /// A card has come into view.
    pub(crate) fn album_card_seen(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let (address, item) = {
            let listening = self.listening.lock().unwrap();
            let Some(card) = listening.card(key) else { return };
            (card.picture.clone(), card.item.clone())
        };
        if address.is_none() && item.is_none() || !first_time(&picture_key(key), address.as_deref().unwrap_or_default())
        {
            return;
        }
        if let Some(address) = address {
            self.fetch_cover(ui, key.to_string(), address, false);
        } else if let Some(item) = item {
            WANTED.with(|wanted| wanted.borrow_mut().push((key.to_string(), item)));
            self.ask_for_portraits(ui);
        }
    }

    fn fetch_cover(self: &Arc<Self>, ui: &AppWindow, key: String, address: String, person: bool) {
        let edge = self.poster_edge(ui);
        let home = self.home_of(&address).map(|server| (times_signed_out(&server), server));
        self.job(
            move |app| {
                let theirs = home.as_ref().map(|(_, server)| server.as_str());
                let picture = app.picture_of(&address, theirs, edge).map(|picture| {
                    picture.map(|found| match person {
                        true => Found { pixels: round(&found.pixels), ..found },
                        false => found,
                    })
                });
                (home, picture)
            },
            move |app, ui, (home, found)| {
                // Signed out there meanwhile: it is theirs no longer. (Signed in to again, it
                // is asked for again.)
                if let Some((_, server)) = home.filter(|(times, server)| times_signed_out(server) != *times) {
                    not_asked(&picture_key(&key));
                    return app.forget_pictures_of(&server);
                }
                match found {
                    Ok(Some(found)) => cover_came(ui, &key, found),
                    Ok(None) => {}
                    Err(_) => not_asked(&picture_key(&key)),
                }
            },
        );
    }

    /// Ask who of those seen has a photo at Commons, all at once, and then for the next lot.
    fn ask_for_portraits(self: &Arc<Self>, ui: &AppWindow) {
        if ASKING.get() || WANTED.with(|wanted| wanted.borrow().is_empty()) {
            return;
        }
        ASKING.set(true);
        // (The first of them is here, and the others of its row are about to be.)
        let ui = ui.as_weak();
        let app = self.clone();
        let ask = move || {
            if ui.upgrade().is_none() {
                return;
            }
            let lot: Vec<(String, String)> = WANTED.with(|wanted| {
                let mut wanted = wanted.borrow_mut();
                let many = wanted.len().min(AT_ONCE);
                wanted.drain(..many).collect()
            });
            app.portraits_of(lot);
        };
        if self.inline {
            ask();
        } else {
            slint::Timer::single_shot(GATHERING, ask);
        }
    }

    fn portraits_of(self: &Arc<Self>, lot: Vec<(String, String)>) {
        self.job(
            move |app| {
                let items: Vec<String> = lot.iter().map(|(_, item)| item.clone()).collect();
                let found = about::portraits(app.catalog().http().as_ref(), &app.albums_ask(), &items);
                (lot, found)
            },
            |app, ui, (lot, found)| {
                ASKING.set(false);
                match found {
                    Ok(found) => {
                        for (key, item) in lot {
                            // (One without a photo is not asked about again.)
                            if let Some(portrait) = found.get(&item) {
                                app.fetch_cover(ui, key, portrait.url.clone(), true);
                            }
                        }
                    }
                    Err(_) => lot.iter().for_each(|(key, _)| not_asked(&picture_key(key))),
                }
                app.ask_for_portraits(ui);
            },
        );
    }

    /// The pictures of the page that is open: an album's cover on the person's own server, or
    /// the artist's photo.
    pub(crate) fn album_page_pictures(self: &Arc<Self>, ui: &AppWindow) {
        use crate::albums::Page;
        let (cover, photo) = {
            let listening = self.listening.lock().unwrap();
            let Some(opened) = listening.page() else { return };
            let cover = match &opened.page {
                Some(Page::Album(page)) => page.picture.clone().map(|address| (page.album.id.to_string(), address)),
                _ => None,
            };
            (cover, opened.more.portrait.as_ref().map(|portrait| portrait.url.clone()))
        };
        if let Some((key, address)) = cover.filter(|(key, address)| first_time(&picture_key(key), address)) {
            self.fetch_cover(ui, key, address, false);
        }
        let Some(address) = photo.filter(|address| first_time(&photo_key(address), address)) else { return };
        self.job(
            {
                let address = address.clone();
                move |app| app.picture_at(&address, PHOTO)
            },
            move |app, ui, found| match found {
                Ok(Some(found)) => {
                    keep(&photo_key(&address), found);
                    app.paint_albums(ui);
                }
                Ok(None) => {}
                Err(_) => not_asked(&photo_key(&address)),
            },
        );
    }
}

/// Draw it on every card it is of.
fn cover_came(ui: &AppWindow, key: &str, found: Found) {
    let image = keep(&picture_key(key), found);
    let albums = Albums::get(ui);
    let on_cards = |cards: ModelRc<AlbumCard>| {
        for at in 0..cards.row_count() {
            if let Some(mut card) = cards.row_data(at).filter(|card| card.key == key) {
                card.picture = image.clone();
                cards.set_row_data(at, card);
            }
        }
    };
    albums.get_rows().iter().for_each(|row| on_cards(row.cards));
    on_cards(albums.get_whole());
    on_cards(albums.get_made());
    let mut page = albums.get_page();
    if page.key == key && !page.person {
        page.picture = image;
        albums.set_page(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_is_cut_round_out_of_the_upper_part() {
        let mut tall = SharedPixelBuffer::<Rgba8Pixel>::new(40, 90);
        for (at, pixel) in tall.make_mut_slice().iter_mut().enumerate() {
            *pixel = Rgba8Pixel { r: (at / 40) as u8, g: 0, b: 0, a: 255 };
        }
        let cut = round(&tall);
        assert_eq!((cut.width(), cut.height()), (40, 40));
        let at = |x: usize, y: usize| cut.as_slice()[y * 40 + x];
        assert_eq!([at(0, 0).a, at(39, 0).a, at(0, 39).a, at(20, 20).a], [0, 0, 0, 255]);
        // (Ten lines from the top, of the fifty there is room for.)
        assert_eq!(at(20, 0).r, 10);
        // One that lies down is cut from its middle.
        let wide = SharedPixelBuffer::<Rgba8Pixel>::new(90, 40);
        assert_eq!(round(&wide).width(), 40);
    }
}
