//! How the categories look: a picture and a colour for each, and for each kind of game.
//!
//! The pictures are Crumpet's own, drawn by the scripts in `scripts/art` (the colours
//! are chosen here, dark enough for white words). They are carried in the program, so
//! they are there without the internet, and decoded only once a page shows them.

use crate::cards::CATEGORY_CARD;
use crate::text::l;
use crate::{App, AppCard, AppWindow, Shell, Store};
use crumpet_fetch::categories::{self, GAME_KINDS};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The page that lists them, outside the TV layout (`Store.page`).
pub(crate) const PAGE: i32 = 7;

/// How many pixels across a tile's picture is. The files are [`WHOLE`] across: that is for
/// the one drawn large, at the top of a category's page or beside the TV's list.
const SMALL: u32 = 240;
const WHOLE: u32 = 480;
/// How many are kept at the larger size: the one on screen and those just passed.
const WHOLE_KEPT: usize = 6;

/// The TV's way in to radio and podcasts, among the categories: not one of apps.
pub(crate) const LISTENING: &str = "Radio and podcasts";
const ABOUT_LISTENING: &str = "Stations and shows, played right here.";

struct Look {
    /// The category's key, "listen" for radio and podcasts, or `game/` and the key of a kind of game.
    key: &'static str,
    colour: u32,
    art: &'static [u8],
}

macro_rules! look {
    ($key:literal, $file:literal, $colour:literal) => {
        Look { key: $key, colour: $colour, art: include_bytes!(concat!("../art/", $file, ".webp")) }
    };
}

#[rustfmt::skip]
static LOOKS: [Look; 48] = [
    look!("listen", "listen", 0x1d6f8f),
    look!("video", "video", 0xb3263a),
    look!("music", "music", 0x7a3fd0),
    look!("games", "games", 0x4a4fd8),
    look!("chat", "chat", 0x0f7c86),
    look!("ai", "ai", 0x3d55c9),
    look!("news", "news", 0x2a6db0),
    look!("reading", "reading", 0x93561a),
    look!("shopping", "shopping", 0xc02e74),
    look!("travel", "travel", 0x1b73a8),
    look!("food", "food", 0x3e7a2e),
    look!("finance", "finance", 0x1c7a5a),
    look!("health", "health", 0x3a5a92),
    look!("scores", "sports", 0xa8322a),
    look!("browsers", "browsers", 0x2f62c8),
    look!("office", "office", 0xa8520f),
    look!("planning", "planning", 0x5b57c4),
    look!("photos", "photos", 0x0e7e78),
    look!("graphics", "graphics", 0xa03a86),
    look!("studio", "studio", 0x7b2fa0),
    look!("learning", "learning", 0x7d6408),
    look!("science", "science", 0x23704f),
    look!("files", "files", 0x2d5fa6),
    look!("privacy", "privacy", 0x47566b),
    look!("themes", "themes", 0xb0356a),
    look!("access", "access", 0xa6462a),
    look!("develop", "develop", 0x167868),
    look!("utilities", "utilities", 0x34679b),
    look!("systems", "systems", 0x5c4fb0),
    look!("game/action", "game-action", 0x4b4a9e),
    look!("game/adventure", "game-adventure", 0x2b7a4b),
    look!("game/arcade", "game-arcade", 0x8a2fb8),
    look!("game/puzzle", "game-puzzle", 0x0f7c86),
    look!("game/board", "game-board", 0x7a4a22),
    look!("game/rpg", "game-rpg", 0x3e3a8c),
    look!("game/shooter", "game-shooter", 0xa8322a),
    look!("game/strategy", "game-strategy", 0x47566b),
    look!("game/simulation", "game-simulation", 0x2a6db0),
    look!("game/racing", "game-racing", 0x9a5a08),
    look!("game/sports", "game-sports", 0x1c7a5a),
    look!("game/fighting", "game-fighting", 0x3f3f63),
    look!("game/horror", "game-horror", 0x50306e),
    look!("game/survival", "game-survival", 0x4c6b1e),
    look!("game/novel", "game-novel", 0xc02e74),
    look!("game/casual", "game-casual", 0x5b57c4),
    look!("game/kids", "game-kids", 0x1b73a8),
    look!("game/emulators", "game-emulators", 0xa03a86),
    look!("game/launchers", "game-launchers", 0xa8520f),
];

/// The look of the category or kind of game with this title. Nothing for a list that is
/// neither ("On sale").
fn look_of(title: &str) -> Option<&'static Look> {
    let is = |key: &str, of: &str| match key.strip_prefix("game/") {
        Some(kind) => GAME_KINDS.iter().any(|known| known.key == kind && known.title == of),
        None if key == "listen" => of == LISTENING,
        None => categories::by_key(key).is_some_and(|known| known.title == of),
    };
    LOOKS.iter().find(|look| is(look.key, title))
}

/// The card of a category or a kind of game, as the lists of them show it: its name, what
/// is in it, its colour, and the id that opens it. For any other list, a card with its
/// name alone.
pub(crate) fn card_of(title: &str) -> AppCard {
    let about = categories::ALL
        .iter()
        .map(|known| (known.title, known.about))
        .chain(GAME_KINDS.iter().map(|known| (known.title, known.about)))
        .chain([(LISTENING, ABOUT_LISTENING)])
        .find(|(known, _)| *known == title)
        .map(|(_, about)| about);
    let id = format!("{CATEGORY_CARD}{title}");
    let tint = look_of(title).map(|look| slint::Color::from_argb_encoded(0xff00_0000 | look.colour));
    AppCard {
        name: l(title),
        summary: about.map(l).unwrap_or_default(),
        tint: tint.unwrap_or_else(|| crate::cards::tint_for(&id)),
        id: id.into(),
        ..Default::default()
    }
}

/// The id of the category a row of apps is (`Section.kind`), "" where it is not one.
pub(crate) fn row_kind(title: &str) -> SharedString {
    look_of(title).map(|_| format!("{CATEGORY_CARD}{title}").into()).unwrap_or_default()
}

thread_local! {
    static SMALLS: RefCell<HashMap<&'static str, slint::Image>> = RefCell::new(HashMap::new());
    /// Last asked for last.
    static WHOLES: RefCell<Vec<(&'static str, slint::Image)>> = const { RefCell::new(Vec::new()) };
    /// What the page asked for and is not decoded yet, and what is being decoded.
    static WANTED: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) };
    static UNDER_WAY: RefCell<HashSet<(&'static str, bool)>> = RefCell::new(HashSet::new());
    static TOLD: Cell<bool> = const { Cell::new(false) };
    /// Which have been decoded ahead: each once, however often the list of categories grows.
    static BEGUN: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// The small ones decoded before a page asked for them, until it does ([`App::decode_ahead`]).
static AHEAD: Mutex<Vec<(&'static str, slint::SharedPixelBuffer<slint::Rgba8Pixel>)>> = Mutex::new(Vec::new());

/// The files are the program's own, so one that cannot be read is a mistake a test finds.
fn decode(look: &Look, large: bool) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let picture = image::load_from_memory_with_format(look.art, image::ImageFormat::WebP).ok()?.to_rgba8();
    let edge = if large { WHOLE } else { SMALL };
    let picture = match picture.width() == edge {
        true => picture,
        false => image::imageops::resize(&picture, edge, edge, image::imageops::FilterType::Triangle),
    };
    Some(slint::SharedPixelBuffer::clone_from_slice(picture.as_raw(), picture.width(), picture.height()))
}

fn keep(key: &'static str, large: bool, pixels: slint::SharedPixelBuffer<slint::Rgba8Pixel>) {
    let image = slint::Image::from_rgba8(pixels);
    if !large {
        SMALLS.with(|kept| kept.borrow_mut().insert(key, image));
        return;
    }
    WHOLES.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(other, _)| *other != key);
        kept.push((key, image));
        let spare = kept.len().saturating_sub(WHOLE_KEPT);
        kept.drain(..spare);
    });
}

fn kept(key: &'static str, large: bool) -> Option<slint::Image> {
    if !large {
        let ahead = {
            let mut ahead = AHEAD.lock().unwrap();
            ahead.iter().position(|(other, _)| *other == key).map(|at| ahead.swap_remove(at))
        };
        if let Some((key, pixels)) = ahead {
            keep(key, false, pixels);
        }
        return SMALLS.with(|kept| kept.borrow().get(key).cloned());
    }
    WHOLES.with(|kept| {
        let mut kept = kept.borrow_mut();
        let at = kept.iter().position(|(other, _)| *other == key)?;
        // Asked for again: the last to go.
        let found = kept.remove(at);
        kept.push(found.clone());
        Some(found.1)
    })
}

impl App {
    /// The picture of the category this card opens, for `Store.category-art`. Until it is
    /// decoded, the smaller one or nothing: `Store.pictures-tick` then has the page ask again.
    pub(crate) fn category_art(self: &Arc<Self>, id: &str, large: bool) -> slint::Image {
        let Some(look) = id.strip_prefix(CATEGORY_CARD).and_then(look_of) else { return slint::Image::default() };
        if let Some(image) = kept(look.key, large) {
            return image;
        }
        if self.inline {
            // (Under test there is no second thread to decode it on.)
            if let Some(pixels) = decode(look, large) {
                keep(look.key, large, pixels);
            }
            return kept(look.key, large).unwrap_or_default();
        }
        if !UNDER_WAY.with(|under_way| under_way.borrow().contains(&(look.key, large))) {
            WANTED.with(|wanted| {
                let mut wanted = wanted.borrow_mut();
                if !wanted.contains(&(look.key, large)) {
                    wanted.push((look.key, large));
                }
            });
            // Once whatever is asking has finished: a page asks for all of its own at once.
            if !TOLD.replace(true) {
                let app = self.clone();
                slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                    TOLD.set(false);
                    app.decode_category_art();
                });
            }
        }
        if large {
            return kept(look.key, false).unwrap_or_default();
        }
        slint::Image::default()
    }

    /// The pictures of the categories there are, before their page is opened: while the store
    /// starts, the window has every list and icon that arrives to see to first, and a page of
    /// categories opened then stood for many seconds without them on a slow machine.
    pub(crate) fn decode_ahead(&self, kinds: &[AppCard]) {
        if self.inline {
            return;
        }
        let mut looks: Vec<&'static Look> =
            kinds.iter().filter_map(|kind| kind.id.strip_prefix(CATEGORY_CARD).and_then(look_of)).collect();
        BEGUN.with(|begun| looks.retain(|look| begun.borrow_mut().insert(look.key)));
        if looks.is_empty() {
            return;
        }
        let ui = self.ui.clone();
        std::thread::spawn(move || {
            for look in looks {
                // (Left from a window before this one, as Android makes them anew: used.)
                if AHEAD.lock().unwrap().iter().any(|(key, _)| *key == look.key) {
                    continue;
                }
                if let Some(pixels) = decode(look, false) {
                    AHEAD.lock().unwrap().push((look.key, pixels));
                }
            }
            // For a page that is open already.
            let _ = ui.upgrade_in_event_loop(|ui| {
                let store = ui.global::<Store>();
                store.set_pictures_tick(store.get_pictures_tick().wrapping_add(1));
            });
        });
    }

    /// A few to a job, each on a thread of its own: a page of them comes in within a moment,
    /// and the first are there before the last.
    fn decode_category_art(self: &Arc<Self>) {
        const AT_ONCE: usize = 4;
        let wanted = WANTED.with(|wanted| std::mem::take(&mut *wanted.borrow_mut()));
        UNDER_WAY.with(|under_way| under_way.borrow_mut().extend(wanted.iter().copied()));
        for some in wanted.chunks(wanted.len().div_ceil(AT_ONCE).max(1)).map(<[_]>::to_vec) {
            self.job(
                move |_| {
                    let look = |key: &str| LOOKS.iter().find(|look| look.key == key);
                    some.into_iter()
                        .map(|(key, large)| (key, large, look(key).and_then(|look| decode(look, large))))
                        .collect::<Vec<_>>()
                },
                |_, ui, decoded| {
                    for (key, large, pixels) in decoded {
                        // (One that could not be read stays "under way", and is not asked for again.)
                        if let Some(pixels) = pixels {
                            keep(key, large, pixels);
                            UNDER_WAY.with(|under_way| under_way.borrow_mut().remove(&(key, large)));
                        }
                    }
                    let store = ui.global::<Store>();
                    store.set_pictures_tick(store.get_pictures_tick().wrapping_add(1));
                },
            );
        }
    }

    /// What the TV says of the category it points at, beside its list: a few of the apps
    /// known to be in it, and the sources that have a list of it. Asked of nobody.
    pub(crate) fn category_facts(&self, id: &str) -> ModelRc<SharedString> {
        let Some(title) = id.strip_prefix(CATEGORY_CARD) else { return ModelRc::default() };
        if title == LISTENING {
            let from = crate::listen::PLUGINS.iter().filter_map(|id| crumpet_fetch::listen::credits(id));
            let from: Vec<&str> = from.map(|(words, _)| words).collect();
            return ModelRc::new(VecModel::from(vec![SharedString::new(), from.join(", ").into()]));
        }
        let catalog = self.catalog();
        let known: Vec<String> = catalog.known_in(title, 5).into_iter().map(|app| app.name).collect();
        let from: Vec<String> =
            catalog.sources_filing(title).into_iter().map(|kind| crate::i18n::tr(kind.label())).collect();
        ModelRc::new(VecModel::from(vec![known.join(", ").into(), from.join(", ").into()]))
    }

    /// To the page of all the categories, from wherever it is asked for: from its entry in
    /// the bar, or back from one of them. (The phone's layout has them on its search page,
    /// also where a computer's window is narrow enough to get it.)
    pub fn show_categories(self: &Arc<Self>, ui: &AppWindow) {
        self.leave_search(ui);
        let phone = ui.get_effective() == Shell::Mobile;
        ui.global::<Store>().set_page(if phone { 1 } else { PAGE });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One decoded before a page asked for it is what the page then gets, once and for all.
    #[test]
    fn a_picture_decoded_ahead_is_there_at_once() {
        let look = look_of("Horror").unwrap();
        assert!(kept(look.key, false).is_none());
        AHEAD.lock().unwrap().push((look.key, decode(look, false).unwrap()));
        assert_eq!(kept(look.key, false).unwrap().size().width, SMALL);
        assert!(AHEAD.lock().unwrap().is_empty());
        assert!(kept(look.key, false).is_some());
    }

    /// Each has a picture that can be read and is drawn on, and no picture is left over.
    #[test]
    fn every_category_and_kind_of_game_has_a_picture() {
        let kinds = GAME_KINDS.iter().map(|k| k.title);
        let titles = || categories::ALL.iter().map(|c| c.title).chain(kinds.clone()).chain([LISTENING]);
        for title in titles() {
            let look = look_of(title).unwrap_or_else(|| panic!("{title} has no picture"));
            let pixels = decode(look, true).unwrap_or_else(|| panic!("{title}: its picture cannot be read"));
            assert_eq!((pixels.width(), pixels.height()), (WHOLE, WHOLE), "{title}");
            let drawn = pixels.as_slice().iter().filter(|pixel| pixel.a > 200).count();
            let share = drawn as f32 / (WHOLE * WHOLE) as f32;
            assert!((0.15..0.95).contains(&share), "{title}: {share} of it is drawn on");
            assert_eq!(decode(look, false).unwrap().width(), SMALL);
        }
        assert_eq!(titles().count(), LOOKS.len(), "a picture no category uses");
    }

    /// "Sports" the kind of game is not "Sports and scores", and a list that is no category
    /// has no picture.
    #[test]
    fn a_kind_of_game_has_its_own() {
        assert_eq!(look_of("Sports").map(|look| look.key), Some("game/sports"));
        assert_eq!(look_of("Sports and scores").map(|look| look.key), Some("scores"));
        assert!(look_of("On sale").is_none() && row_kind("On sale").is_empty());
        assert_eq!(row_kind("Games"), "category:Games");
    }

    /// White words lie on these colours, which only grow darker from there.
    #[test]
    fn white_reads_on_every_colour() {
        for look in &LOOKS {
            let part = |shift: u32| {
                let c = (look.colour >> shift & 0xff) as f64 / 255.0;
                if c <= 0.03928 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            let ratio = 1.05 / (0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05);
            assert!(ratio >= 4.5, "{}: {ratio:.2} to 1", look.key);
        }
    }
}
