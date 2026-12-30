//! Physical copies for sale, on a game's page: discs and cartridges with their prices, from
//! the shops Crumpet Fetch's `listings` knows. Asked only once the person opens that part of
//! the page: a server is asked for it (see `server`), which learns the game's name. Nothing of
//! it is kept on the disk, and prices are taken off the screen after a few minutes.

use crate::i18n::tr;
use crate::{App, AppWindow, CopyRow, Store};
use crumpet_fetch::listings::{self, Asked, Condition, Found, Listing, Wanted};
use crumpet_fetch::model::AppSummary;
use crumpet_fetch::told::Action;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// How far the looking has got, as `Store.copies-state` has it.
const NOT_ASKED: i32 = 0;
const LOOKING: i32 = 1;
const FOUND: i32 = 2;
const TROUBLE: i32 = 3;
/// Trouble that asking again would not end: no "Try again".
const NO_USE: i32 = 4;

impl App {
    /// The server that is asked, if any may be: not in Family mode, since what a shop puts
    /// in its picture nobody has looked at.
    fn copies_server(&self) -> Option<String> {
        self.server().filter(|_| !self.state().settings.family_mode)
    }

    /// Offer the part of the page that lists copies, where the app is a game shops may have.
    /// Nothing is asked yet.
    pub(crate) fn offer_copies(&self, store: &Store, app: &AppSummary) {
        let wanted = Wanted::of(app, &self.country()).filter(|_| self.copies_server().is_some());
        // (Asked about again for the same page, once the person has said which of several
        // it is: what was found stays.)
        if *self.copies_of.lock().unwrap() == wanted {
            return;
        }
        *self.copies_asked.lock().unwrap() = None;
        clear(store);
        store.set_copies_there(wanted.is_some());
        *self.copies_of.lock().unwrap() = wanted;
    }

    /// Another page is opened: nothing of the last one's.
    pub(crate) fn forget_copies(&self, store: &Store) {
        *self.copies_of.lock().unwrap() = None;
        *self.copies_asked.lock().unwrap() = None;
        clear(store);
    }

    /// Looked at every few seconds, and when a switch is pressed. Nothing of them stays, and
    /// nothing more of them is fetched, once no server may be asked: it was switched off, or
    /// Family mode on, in this app or in another. And after a device has slept, prices from
    /// before are taken down (the timer slept too).
    pub(crate) fn look_at_copies(&self, store: &Store) {
        if store.get_copies_there() && self.copies_server().is_none() {
            return self.forget_copies(store);
        }
        let asked = *self.copies_asked.lock().unwrap();
        if asked.is_some_and(|asked| asked.left().is_zero()) {
            self.take_down_copies(store);
        }
    }

    /// Look for copies of the game on the page: once, and again where that failed.
    pub(crate) fn look_for_copies(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if matches!(store.get_copies_state(), LOOKING | FOUND) {
            return;
        }
        let Some(wanted) = self.copies_of.lock().unwrap().clone() else { return };
        // (Switched off in Settings since the page was opened.)
        let Some(server) = self.copies_server() else { return self.forget_copies(&store) };
        store.set_copies_state(LOOKING);
        store.set_copies_said(tr("Looking in the shops…").into());
        let generation = self.page_open();
        let country = wanted.country.clone();
        self.job(
            move |app| listings::find(app.catalog().http().as_ref(), &server, &wanted),
            move |app, ui, found| app.show_copies(ui, found, &country, generation),
        );
    }

    /// What was found, on the page it was looked for on.
    pub fn show_copies(
        self: &Arc<Self>,
        ui: &AppWindow,
        found: crumpet_fetch::error::Result<Found>,
        country: &str,
        generation: u64,
    ) {
        if !self.copies_wanted(generation) {
            // (Left, or switched off meanwhile.)
            return self.look_at_copies(&ui.global::<Store>());
        }
        let store = ui.global::<Store>();
        // (Whatever was shown before is gone, and its time with it.)
        *self.copies_asked.lock().unwrap() = None;
        match found {
            Ok(Found { listings, asked }) => {
                let said = match listings.is_empty() {
                    true => tr("No copy that can be sent to {} was found.").replacen("{}", &name_of(country), 1),
                    false => String::new(),
                };
                store.set_copies_said(said.into());
                store.set_copies(ModelRc::new(VecModel::from(rows(&listings, country))));
                store.set_copies_state(FOUND);
                if !listings.is_empty() {
                    self.take_down_copies_later(ui, asked, generation);
                }
                self.load_copies_pictures(listings, generation);
            }
            Err(e) => {
                let told = e.told("");
                store.set_copies_said(tr(&told.summary).into());
                store.set_copies_state(if told.action == Action::TryAgain { TROUBLE } else { NO_USE });
            }
        }
    }

    /// Which page is open, for an answer that comes later to know whether it still is.
    pub fn page_open(&self) -> u64 {
        self.details_generation.load(Ordering::SeqCst)
    }

    /// Is this still the page they were looked for on, and may they be shown?
    pub fn copies_wanted(&self, generation: u64) -> bool {
        self.page_open() == generation && self.copies_server().is_some()
    }

    /// A price is no longer true for long, and Shopify lets it be kept ten minutes: whoever
    /// left the page open is offered to look again.
    fn take_down_copies_later(self: &Arc<Self>, ui: &AppWindow, asked: Asked, generation: u64) {
        *self.copies_asked.lock().unwrap() = Some(asked);
        let (app, ui) = (self.clone(), ui.as_weak());
        slint::Timer::single_shot(asked.left(), move || {
            let Some(ui) = ui.upgrade() else { return };
            // (Not another page's, nor those that were looked for again since.)
            if app.page_open() == generation && *app.copies_asked.lock().unwrap() == Some(asked) {
                app.take_down_copies(&ui.global::<Store>());
            }
        });
    }

    fn take_down_copies(&self, store: &Store) {
        *self.copies_asked.lock().unwrap() = None;
        store.set_copies(ModelRc::default());
        store.set_copies_said(
            tr("Prices are shown for a few minutes only. Try again to see them as they are now.").into(),
        );
        store.set_copies_state(TROUBLE);
    }

    /// The listings' pictures, one after the other, each onto its row as it comes. In memory
    /// only: they are the shops', to be shown with their listing and not kept.
    fn load_copies_pictures(self: &Arc<Self>, found: Vec<Listing>, generation: u64) {
        if self.inline {
            return;
        }
        let app = self.clone();
        std::thread::spawn(move || {
            let http = app.catalog().http();
            for (at, listing) in found.iter().enumerate().filter(|(_, listing)| !listing.picture.is_empty()) {
                if !app.copies_wanted(generation) {
                    return;
                }
                let Ok(picture) = listings::picture(http.as_ref(), listing) else { continue };
                let Some(pixels) = crate::pictures::decode_bytes(&picture, 200) else { continue };
                let (me, link) = (app.clone(), listing.link.clone());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = me.ui.upgrade() else { return };
                    let copies = ui.global::<Store>().get_copies();
                    if !me.copies_wanted(generation) {
                        return;
                    }
                    if let Some(row) = copies.row_data(at).filter(|row| row.link == link.as_str()) {
                        copies.set_row_data(at, CopyRow { picture: slint::Image::from_rgba8(pixels), ..row });
                    }
                });
            }
        });
    }

    /// The code that takes a phone to a listing's page, for a TV.
    pub(crate) fn show_copy_code(&self, ui: &AppWindow, index: i32) {
        let store = ui.global::<Store>();
        let row = usize::try_from(index).ok().and_then(|at| store.get_copies().row_data(at));
        store.set_copy_code(row.map(|row| crate::pictures::code_image(&row.link)).unwrap_or_default());
    }
}

fn clear(store: &Store) {
    store.set_copies_there(false);
    store.set_copies_state(NOT_ASKED);
    store.set_copies_said(SharedString::new());
    store.set_copies(ModelRc::default());
    store.set_copy_code(slint::Image::default());
}

fn name_of(country: &str) -> String {
    crumpet_fetch::region::name_of(country)
}

fn rows(found: &[Listing], country: &str) -> Vec<CopyRow> {
    let price = |money| listings::price(money, country);
    let mut last = None;
    found
        .iter()
        .map(|one| {
            // The first of each format says what it is, above it.
            let first = last.replace(one.format) != Some(one.format);
            let format = if one.format.is_empty() { tr("Format not stated") } else { tr(one.format) };
            CopyRow {
                heading: if first { format.as_str().into() } else { SharedString::new() },
                format: format.into(),
                title: one.title.as_str().into(),
                seller: one.seller.as_str().into(),
                price: price(&one.price).into(),
                was: one.usual.as_ref().map(|(usual, _)| price(usual)).unwrap_or_default().into(),
                off: one.usual.as_ref().map(|(_, off)| format!("−{off}%")).unwrap_or_default().into(),
                sent: one
                    .shipping
                    .as_ref()
                    .map(|cost| tr("+ {} shipping").replacen("{}", &price(cost), 1))
                    .unwrap_or_default()
                    .into(),
                condition: match one.condition {
                    Condition::New => tr("New"),
                    Condition::Used => tr("Used"),
                    Condition::Unsaid => String::new(),
                }
                .into(),
                through: one.from.as_str().into(),
                picture: slint::Image::default(),
                link: one.link.as_str().into(),
            }
        })
        .collect()
}
