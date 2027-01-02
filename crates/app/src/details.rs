//! An app's own page: opening it, its description, versions and files.

use crate::cards::{at_the_top, find_card, option_row, tint_for, CATEGORY_CARD, SYSTEM_CARD};
use crate::gate::Guarded;
use crate::home_tabs::HomeTab;
use crate::pictures::{decode_picture, decode_screenshot, picture_for, picture_sizes, PICTURES};
use crate::state::{now_unix, Favourite};
use crate::text::{initials, l, links_beside, plain_about, plain_licence, plain_notes};
use crate::{App, AppCard, AppWindow, Current, Detail, HiddenRow, NewsRow, PageLink, Store, VideoRow, Weighed};
use crumpet_fetch::advice;
use crumpet_fetch::model::{age_label, AppDetails, AppId, AppSummary, SourceKind};
use crumpet_fetch_install::install::{self, Action};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// What an app's page fetches after it opens: the description, screenshots, the
/// project's logo, what people wrote, and where a review can be left.
pub(crate) type PageExtras = (
    String,
    Vec<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
    Vec<(crumpet_fetch::model::Video, slint::SharedPixelBuffer<slint::Rgba8Pixel>)>,
    Option<PathBuf>,
    Vec<crumpet_fetch::ratings::Review>,
    Vec<crumpet_fetch::reviewing::Place>,
);

/// A page's artwork, decoded at the width of the window it fills (and never past the
/// size of the file, or a 4K screen's width).
fn decode_hero(path: &std::path::Path, width: u32) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let (w, h) = image::image_dimensions(path).ok()?;
    if w < 200 || h < 120 || w > 8000 || h > 8000 {
        return None;
    }
    let decoded = crate::pictures::read_picture(path)?.into_rgba8();
    let target = width.clamp(1280, 3840).min(w);
    let sized = if target < w {
        let height = ((h as f32 * target as f32 / w as f32).round() as u32).max(1);
        image::imageops::resize(&decoded, target, height, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let (w, h) = sized.dimensions();
    Some(slint::SharedPixelBuffer::clone_from_slice(sized.as_raw(), w, h))
}

/// How long another source of the open app may take to answer before its page says that
/// it is being asked: less, and the word came and went like a flicker.
const SLOW_SWITCH: std::time::Duration = std::time::Duration::from_millis(350);

/// Does this source say what adds to an app or a game (its add-ons)?
fn has_add_ons(source: SourceKind) -> bool {
    matches!(source, SourceKind::Steam | SourceKind::Gog | SourceKind::Flathub)
}

fn h_of(picture: &image::RgbaImage) -> u32 {
    picture.height()
}

/// A picture as a backdrop: made tiny and blurred, so that drawn across the top of a
/// page it is colour and light, with nothing of what it shows to read.
fn backdrop_of(
    picture: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let whole = image::RgbaImage::from_raw(picture.width(), picture.height(), picture.as_bytes().to_vec())?;
    let height = ((picture.height() as f32 * 48.0 / picture.width() as f32).round() as u32).max(1);
    let small = image::imageops::resize(&whole, 48, height, image::imageops::FilterType::Triangle);
    let soft = image::imageops::blur(&small, 2.5);
    // Made smooth at a size close to the one it is drawn at, here: drawn larger, its
    // few pixels showed as squares.
    let height = ((h_of(&soft) as f32 * 960.0 / 48.0).round() as u32).max(1);
    let soft = image::imageops::resize(&soft, 960, height, image::imageops::FilterType::Triangle);
    let (w, h) = soft.dimensions();
    Some(slint::SharedPixelBuffer::clone_from_slice(soft.as_raw(), w, h))
}

/// The posts as the page shows them: what sort each is, who said it and when, and
/// what it carries.
fn news_rows(news: crate::NewsFound) -> Vec<NewsRow> {
    news.into_iter()
        .map(|(from, one, picture)| {
            use crumpet_fetch::model::NewsKind;
            let youtube = one.video_is_youtube();
            // Steam's own clip plays here; only an address on Steam's
            // servers is taken for one.
            let here = !one.video_url.is_empty()
                && !youtube
                && crumpet_fetch::source::steam::clan_file(&one.video_url).is_some();
            let watch = if youtube || here { one.video_url.clone() } else { String::new() };
            let attached = match (watch.is_empty(), youtube, one.pictures) {
                (false, true, _) => crate::l("YouTube video").to_string(),
                (false, false, _) => crate::l("video").to_string(),
                (true, _, 0) => String::new(),
                (true, _, n) => crate::i18n::trn("{n} picture", "{n} pictures", n),
            };
            let title = match (one.title.is_empty(), one.version.is_empty()) {
                (true, false) => crate::l(format!("Version {}", one.version)).to_string(),
                _ => one.title,
            };
            NewsRow {
                title: title.into(),
                meta: [from, one.by, crate::text::said_date(&one.date)]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("  ·  ")
                    .into(),
                text: one.text.into(),
                link: one.link.into(),
                kind: match one.kind {
                    NewsKind::Update => 0,
                    NewsKind::Announcement => 1,
                    NewsKind::Event => 2,
                },
                pictured: picture.is_some(),
                video: !watch.is_empty() && picture.is_some(),
                picture: picture.map(slint::Image::from_rgba8).unwrap_or_default(),
                watch_here: here,
                watch: watch.into(),
                attached: attached.into(),
            }
        })
        .collect()
}

impl App {
    /// Open an app's page. A thing known at several sources opens on the one the
    /// person has (see `lead_of`); [`App::switch_source`] opens the one named.
    pub fn open(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if self.has_no_page_yet(ui, id) {
            return;
        }
        self.look_for_jan(id);
        // From results narrowed to one source, the person asked for that source's:
        // its page is on that source (see `open_named`).
        let store = ui.global::<Store>();
        let narrowed = *self.result_filter.lock().unwrap();
        let from_results = store.get_page() == 1 && !store.get_details_open();
        if from_results && narrowed.is_some() && AppId::parse(id).map(|id| id.source) == narrowed {
            return self.open_named(ui, id);
        }
        self.remember_page_left(ui, id);
        self.open_again(ui, id);
    }

    /// Which of a model's files can be opened goes by how old the Jan is that is here. It may
    /// have come, gone or been updated since Crumpet Market started.
    fn look_for_jan(&self, id: &str) {
        if AppId::parse(id).is_none_or(|id| id.source != SourceKind::HuggingFace) {
            return;
        }
        let jan = {
            let platform = self.platform.read().unwrap();
            let jan = crumpet_fetch::jan::Jan::on(&platform, &self.dirs);
            if jan == platform.jan {
                return;
            }
            jan
        };
        self.platform.write().unwrap().jan = jan;
        self.rebuild_catalog();
    }

    /// Open an app's page on the source that was named: an id given when Crumpet
    /// Market was started (`--open pacman:steam`), or a result under one source's
    /// filter. It opened on whichever source was installed, which is not what was
    /// asked for: the others are a tab away, marked.
    pub fn open_named(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if self.has_no_page_yet(ui, id) {
            return;
        }
        self.look_for_jan(id);
        self.remember_page_left(ui, id);
        ui.global::<Store>().set_opened_at_for(SharedString::new());
        self.choose_source(ui, id);
    }

    /// Open what Crumpet Market was started with, or told by a second start: a `.torrent`
    /// file, a link or an app's id.
    pub fn open_target(self: &Arc<Self>, ui: &AppWindow, target: &str) {
        if crate::torrents::names_a_file(target) {
            return self.open_torrent_file(ui, target);
        }
        match AppId::from_user_input(target) {
            Some(id) if crate::not_yet::is(id.source) => {
                ui.global::<Store>().set_query(target.into());
                self.search(ui, target);
            }
            Some(id) => self.open_named(ui, &id.to_string()),
            None => self.open_named(ui, target),
        }
    }

    /// Is this of a source whose pages are not built yet (see `not_yet`)? Said so, and the page
    /// that is open stays as it is.
    fn has_no_page_yet(&self, ui: &AppWindow, id: &str) -> bool {
        let none = AppId::parse(id).is_some_and(|id| crate::not_yet::is(id.source));
        if none {
            self.toast(ui, "Crumpet Market has no page for this yet.", true);
        }
        none
    }

    fn remember_page_left(&self, ui: &AppWindow, id: &str) {
        // Opened from another app's page: Back comes back to that one.
        let store = ui.global::<Store>();
        let here = store.get_app().id.to_string();
        if store.get_details_open() && AppId::parse(id).is_some() && !here.is_empty() && !here.eq_ignore_ascii_case(id)
        {
            let mut back = self.page_back.lock().unwrap();
            back.push(here);
            // (A long walk from page to page keeps its last steps.)
            let over = back.len().saturating_sub(20);
            back.drain(..over);
        }
    }

    /// Open a page without remembering the one left: Back, and a page shown again.
    pub(crate) fn open_again(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        store.set_opened_at_for(SharedString::new());
        // The page shown again (something of it was installed or taken off) while it is
        // on its way to another of its sources: that one is asked now anyway, and stays
        // the one the person chose.
        let on_its_way = !store.get_switching_to().is_empty() && store.get_app().id.eq_ignore_ascii_case(id);
        if on_its_way && self.install_when_loaded.lock().unwrap().is_none() {
            return;
        }
        let lead = self.lead_of(id);
        // The store chose this source, not the person: if it turns out to have
        // nothing for this device, the page moves on to one that has. (Said before
        // the page is asked for, which may be answered at once.)
        *self.store_led.lock().unwrap() = Some(lead.to_lowercase());
        self.switch_source(ui, &lead);
    }

    /// The source the page is on, chosen by the person (its switch): that stands,
    /// even one that has nothing for this device, which then says so.
    pub fn choose_source(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        self.store_led.lock().unwrap().take();
        self.switch_source(ui, id)
    }

    /// A page the store chose the source of, when that source turns out to have
    /// nothing for this device and another source of the same software may, or to
    /// be a Windows version of what is also made for this system: on to that one.
    /// Asked when the page's files are known, and again when more of its sources
    /// are.
    pub(crate) fn lead_elsewhere_if_better(self: &Arc<Self>, ui: &AppWindow) {
        let id = ui.global::<Store>().get_app().id.to_string();
        if self.store_led.lock().unwrap().as_deref() != Some(id.to_lowercase().as_str()) {
            return;
        }
        // Where the store would lead now, knowing what it knows (see `lead_of`): the
        // same unless this one has nothing here, or is a Windows version and one
        // made for this system has been found.
        let other = Some(self.lead_of(&id)).filter(|lead| !lead.eq_ignore_ascii_case(&id));
        if let Some(other) = other {
            *self.store_led.lock().unwrap() = Some(other.to_lowercase());
            self.switch_source(ui, &other);
        }
    }

    /// The same, at one of the page's tabs (8: News): what the person pressed on
    /// Home is under it. Shown once that tab has something under it.
    pub fn open_at(self: &Arc<Self>, ui: &AppWindow, id: &str, tab: i32) {
        self.open(ui, id);
        let store = ui.global::<Store>();
        store.set_opened_at(tab);
        store.set_opened_at_for(id.into());
    }

    /// The page of an app from this source of it, as the person chose with the
    /// page's switch (or of anything that has one source only).
    pub fn switch_source(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        // The end of a TV's home page: its two tiles are not apps.
        if id == crate::cards::HOME_TOP_CARD {
            store.set_home_top_tick(store.get_home_top_tick() + 1);
            return;
        }
        if id == crate::cards::HOME_REFRESH_CARD {
            return self.home_refresh(ui);
        }
        if id == crate::cards::LIMIT_SIGNIN_CARD {
            return self.github_signin_shown(ui);
        }
        if let Some(tip) = id.strip_prefix(crate::cards::TIP_CARD) {
            return if tip.is_empty() { self.open_tips(ui) } else { self.take_tip(ui, tip) };
        }
        if id == SYSTEM_CARD {
            self.close_details(ui);
            // The device page is listed in Settings.
            store.set_system_from(3);
            store.set_page(4);
            return;
        }
        // A torrent a search found by its file's address is read first; one just
        // brought to the store is written down before it is shown.
        if id.starts_with("torrent:") {
            if self.reads_torrent_first(ui, id) {
                return;
            }
            self.keep_torrents(ui);
        }
        if let Some(title) = id.strip_prefix(CATEGORY_CARD) {
            // (No apps are in this one: it is a tab of Home. A TV opens its own page for it.)
            if title == crate::categories::LISTENING {
                return self.show_radio_and_podcasts(ui);
            }
            return self.browse_category(ui, title, true);
        }
        // A TV's tiles for sorting and narrowing what a search found.
        if let Some(order) = id.strip_prefix(crate::cards::SORT_CARD) {
            return self.order_results(ui, order.parse().unwrap_or(0));
        }
        if id == crate::cards::FREE_CARD {
            let mut refine = self.result_refine.lock().unwrap();
            refine.1 = !refine.1;
            drop(refine);
            return self.refresh(ui);
        }
        if id == crate::cards::INSTALL_ALL_CARD {
            return self.install_favourites(ui);
        }
        if let Some(key) = id.strip_prefix(crate::cards::KIND_CARD) {
            *self.kind_filter.lock().unwrap() = crumpet_fetch::categories::by_key(key).map(|category| category.key);
            return self.refresh(ui);
        }
        if let Some(name) = id.strip_prefix(crate::cards::SOURCE_CARD) {
            *self.result_filter.lock().unwrap() = crate::settings::source_named(name);
            return self.refresh(ui);
        }
        if let Some(name) = id.strip_prefix(crate::cards::BROWSE_CARD) {
            return self.browse_source(ui, name);
        }
        if let Some(query) = id.strip_prefix(crate::cards::RECENT_CARD) {
            store.set_query(query.into());
            return self.search(ui, query);
        }
        // Every page is come to through here, also from what another Crumpet app wrote in the
        // library they share.
        if self.has_no_page_yet(ui, id) {
            return;
        }
        // Something for adults: ask first, once, or for the PIN; never in Family mode.
        let listed_adult = find_card(&store, id).is_some_and(|card| card.adult)
            || id.strip_prefix("web:").and_then(crumpet_fetch::source::web::listed).is_some_and(|site| site.adult)
            || self.known_adult.lock().unwrap().contains(id);
        if listed_adult {
            use crumpet_fetch::parental::Gate;
            self.known_adult.lock().unwrap().insert(id.to_string());
            match self.gate_for_adult() {
                Gate::Open => {}
                Gate::Blocked => {
                    self.toast(ui, "This is not available while Family mode is on.", true);
                    return;
                }
                Gate::ConfirmAdult => {
                    let waiting = Guarded::OpenAdult(id.to_string());
                    // (Nothing of it is shown until the answer: no picture, no description.)
                    let text = "Its pictures and description stay hidden until you say so. Are you 18 or over?";
                    self.ask(ui, 1, "This is marked for adults", text, waiting);
                    return;
                }
                Gate::Pin => {
                    let waiting = Guarded::OpenAdult(id.to_string());
                    self.ask(
                        ui,
                        2,
                        "Enter the PIN",
                        "This is meant for adults, and a PIN guards it on this device.",
                        waiting,
                    );
                    return;
                }
            }
        }
        let generation = self.details_generation.fetch_add(1, Ordering::SeqCst) + 1;
        // Another source of the app whose page is open: that page stays as it is, all of
        // it still the old source's, until the new one has answered, and is then changed
        // in one go. It was emptied first, and came back a piece at a time.
        let switching = self.stays_open_for(&store, id);
        if switching {
            self.switch_generation.store(generation, Ordering::SeqCst);
            store.set_switch_slow(false);
            store.set_switching_to(id.into());
            crate::safety::mark_switch(&store);
        } else {
            self.begin_page(ui, id, false);
        }
        let Some(app_id) = AppId::parse(id) else {
            store.set_details_loading(false);
            store.set_details_error(l(format!("“{id}” is not an app id.")));
            return;
        };
        store.set_details_loading(!switching);
        if switching && !self.inline {
            // Most answer at once, from what was kept: only a slow one is said.
            let (me, weak) = (self.clone(), ui.as_weak());
            slint::Timer::single_shot(SLOW_SWITCH, move || {
                let Some(ui) = weak.upgrade() else { return };
                if me.is_switch(generation) && !ui.global::<Store>().get_switching_to().is_empty() {
                    ui.global::<Store>().set_switch_slow(true);
                }
            });
        }
        let about_id = app_id.clone();
        // Of a project that publishes several apps, the one that is installed, though the
        // library may have it by another of the project's ids.
        let here = self.state().of_project(&app_id);
        // Taken now, so it applies to this opening only and never to a later visit.
        let auto_install = self.install_when_loaded.lock().unwrap().take();
        self.aur_update.lock().unwrap().take_if(|update| auto_install.as_ref() != Some(update));
        self.job(
            move |app| {
                let catalog = app.catalog();
                app.ask_whether_bought(&app_id);
                // (Asked of Windows here, once: its page is drawn by the answer.)
                crumpet_fetch::platform::windows_on_arm(&app.platform.read().unwrap().clone());
                let (details, known) = catalog.details_here(&app_id, &here).map_err(|e| e.to_string())?;
                // Who publishes it and what its build does, now: kept at an install,
                // and set against what was kept at the last one.
                let seen = catalog.seen_now(&details.summary);
                Ok::<_, String>((details, seen, known))
            },
            move |app, ui, result| {
                // (A PIN given for that is for this reading of the page, and no later one.)
                let cleared = auto_install
                    .as_ref()
                    .map(|id| format!("install:{id}"))
                    .filter(|it| app.take_answer(&app.install_cleared, it));
                // It was to be updated from the AUR as soon as its page was here.
                let for_aur = auto_install.as_deref().filter(|id| id.starts_with("aur:")).map(str::to_string);
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    // The person has gone elsewhere: they are not taken back.
                    if for_aur.is_some() {
                        app.stop_aur_updates(ui);
                        app.when_idle(ui);
                    } else if auto_install.is_some() {
                        app.update_next(ui);
                    }
                    return;
                }
                // The answer is here: the page changes to this source now, in one go.
                // (Where it could not be had, nothing of the last one is left either.)
                if switching {
                    app.begin_page(ui, &about_id.to_string(), result.is_ok());
                }
                match result {
                    Ok((details, seen, known)) => {
                        let id = details.summary.id.to_string();
                        // (One for all three: each looks for what the others found.)
                        let known_as = crate::borrowed::known_as(&about_id, &details.summary.id);
                        // Opened under a name its project no longer has: what the
                        // library knows of it is known of this page too.
                        let from = known.as_ref().unwrap_or(&about_id);
                        let renamed = app.follow_rename(ui, from, &details.summary.id);
                        let moved = renamed || !details.summary.id.same(&about_id);
                        let before = app.state().installed(&id).and_then(|installed| installed.seen.clone());
                        let changes = before
                            .map(|before| crumpet_fetch::guard::changes(details.summary.id.source, &before, &seen))
                            .unwrap_or_default();
                        *app.guard.lock().unwrap() = Some((id.clone(), seen, changes));
                        app.show_details(ui, details);
                        if moved {
                            // (Said for the id that was asked for when the page opened.)
                            let store = ui.global::<Store>();
                            store.set_installed_version(version_on_page(app.state().installed(&id)));
                            store.set_played(app.played_text(&id));
                            app.refresh(ui);
                        }
                        // Nothing here for this device, where another source may have it.
                        app.lead_elsewhere_if_better(ui);
                        // For a Windows program here: which run recipe it is set up with.
                        app.load_recipes(ui);
                        // For a game from one store: the other stores that have it.
                        app.load_elsewhere(ui);
                        // For an Arch package: what else it brings, and their size.
                        app.ask_what_pacman_brings(ui);
                        // For one from Flathub: the same, of the parts it shares.
                        app.ask_what_flatpak_brings(ui);
                        // For one from the AUR: which other package of the app it replaces.
                        app.say_what_makes_way(ui);
                        // And what is sold to add to it, or the game it adds to.
                        app.load_add_ons();
                        // A torrent the chosen client already has: how far it has got.
                        // (Its own page, or a project's that offers one Crumpet Market is fetching.)
                        let fetching = app.torrents.as_ref().is_some_and(|client| client.progress(&id).is_some());
                        if id.starts_with("torrent:") || fetching {
                            app.watch_torrent(ui, &id);
                        }
                        // Whether it is shared, with the switch for it.
                        app.show_sharing(ui);
                        app.load_safety(about_id.clone(), generation);
                        app.load_similar(generation);
                        app.load_goes_with(ui, generation);
                        app.look_at_open_server(ui);
                        app.load_news(generation);
                        app.load_art(about_id.clone(), generation, ui.window().size().width);
                        app.load_tags(about_id.clone(), generation);
                        app.load_borrowed(known_as.clone(), generation);
                        app.load_needs(known_as.clone(), generation);
                        app.load_made(known_as, generation);
                        app.load_about(about_id, generation);
                        // Asked for from a list: carry on to the install.
                        let direct = {
                            let current = app.current.lock().unwrap();
                            current
                                .release()
                                .and_then(|r| r.options.first())
                                .is_some_and(|o| o.plan.action != Action::ShowCommand)
                        };
                        if auto_install.as_deref() == Some(id.as_str()) && direct {
                            // (A question of its own waits for the one on screen.)
                            let page = app.current.lock().unwrap().id.clone();
                            app.when_answered(ui, move |app, ui| {
                                let still_open = app.current.lock().unwrap().id == page;
                                if still_open {
                                    if cleared.is_some() {
                                        *app.install_cleared.lock().unwrap() = cleared;
                                    }
                                    app.install(ui, 0);
                                }
                            });
                        } else if let Some(id) = for_aur {
                            // Nothing there to build: on to the next, if there is one.
                            if !app.aur_queue.lock().unwrap().is_empty() {
                                let store = ui.global::<Store>();
                                let (name, why) = (store.get_app().name, store.get_unavailable());
                                app.aur_update_failed(ui, &id, &name, crumpet_fetch::told::Told::new(why.as_str()));
                            }
                            app.update_next_aur(ui);
                            app.when_idle(ui);
                        } else if auto_install.is_some() {
                            app.update_next(ui);
                        }
                    }
                    Err(message) => {
                        let store = ui.global::<Store>();
                        store.set_details_loading(false);
                        store.set_details_error(l(message.as_str()));
                        app.show_glance(&store);
                        app.show_compare(&store);
                        // Short because a store said to stop asking: said so, with until when.
                        app.limit_row(ui, HomeTab::Everything);
                        // One of several updates from the AUR: said, and the next begun.
                        if let Some(id) = for_aur {
                            let name = store.get_app().name.to_string();
                            if !app.aur_queue.lock().unwrap().is_empty() {
                                app.aur_update_failed(ui, &id, &name, crumpet_fetch::told::Told::new(message));
                            }
                            app.update_next_aur(ui);
                            app.when_idle(ui);
                        } else if auto_install.is_some() {
                            app.update_next(ui);
                        }
                    }
                }
            },
        );
    }

    /// Put the links of what is being shown where a remote can pick them. `lent`: the donation
    /// address found for the app, if one was (see `App::lent_donate`).
    pub(crate) fn show_links(&self, store: &Store, lent: &str) {
        // The project's own page and the other pages its makers name come first: on a
        // TV this list is the way to them.
        let named: Vec<String> = std::iter::once(store.get_homepage().to_string())
            .chain(store.get_links().iter().map(|link| link.url.to_string()).filter(|url| url != lent))
            .collect();
        // (And a page its technical details name: the recipe it is fetched by.)
        let named: Vec<String> = named
            .into_iter()
            .chain(store.get_technical().iter().map(|detail| detail.url.to_string()).filter(|url| !url.is_empty()))
            .collect();
        // (Not those of a description that stands only until this source's own is here: gone
        // then, they would move the ones after them under a remote's highlight.)
        let about = match self.about_left.load(Ordering::SeqCst) {
            true => SharedString::new(),
            false => store.get_about(),
        };
        let text = format!("{}\n{about}\n{}", named.join("\n"), store.get_notes());
        let now: Vec<String> = store.get_about_links().iter().map(|link| link.to_string()).collect();
        let links = links_beside(&now, &text, lent);
        if links != now {
            let links: Vec<SharedString> = links.into_iter().map(SharedString::from).collect();
            store.set_about_links(ModelRc::new(VecModel::from(links)));
        }
    }

    /// Is this another source of the app whose page is open, so that the page need not
    /// be taken down for it? Not while a page is still being fetched, or could not be:
    /// there is nothing there worth keeping.
    fn stays_open_for(&self, store: &Store, id: &str) -> bool {
        let here = store.get_app().id.to_string();
        let under_way = !store.get_switching_to().is_empty();
        store.get_details_open()
            && !store.get_details_loading()
            && store.get_details_error().is_empty()
            && AppId::parse(id).is_some()
            && self.current.lock().unwrap().details.is_some()
            && (under_way || !here.eq_ignore_ascii_case(id))
            && self.sources_of(&here).iter().any(|(member, _)| member.eq_ignore_ascii_case(id))
    }

    /// Was the page's present source reached by a switch from another of its sources
    /// (see `stays_open_for`), and is it still the one asked for?
    pub(crate) fn is_switch(&self, generation: u64) -> bool {
        self.switch_generation.load(Ordering::SeqCst) == generation
            && self.details_generation.load(Ordering::SeqCst) == generation
    }

    /// Put the page of `id` up, with what is known of it before its source has answered:
    /// nothing is left of the last one. Where only the source changes (`switching`), what
    /// is the app's own (its pictures, what it is about, its news, what people wrote)
    /// stays until each part of the new source's has come.
    fn begin_page(self: &Arc<Self>, ui: &AppWindow, id: &str, switching: bool) {
        let store = ui.global::<Store>();
        store.set_switching_to(SharedString::new());
        store.set_switch_slow(false);
        // Show what the list already knew while the releases load.
        let known = find_card(&store, id).or_else(|| self.shelf_card(id));
        let before = store.get_app();
        self.carry_game_facts(id, switching);
        if !switching {
            // (By the source it was opened on: come back to, a page is on the tab it was
            // left on, as long as no other page's was chosen meanwhile.)
            let same = before.id.eq_ignore_ascii_case(id) && !store.get_page_key().is_empty();
            if !same {
                let key = self.page_keys.lock().unwrap().get(&id.to_lowercase()).cloned();
                store.set_page_key(key.unwrap_or_else(|| id.to_lowercase()).into());
            }
            if same && store.get_details_open() {
                // (Its sources may be on screen side by side: what they said still holds.)
                self.ask_silent_again();
            } else {
                self.clear_compare();
            }
            self.ask_prices_again();
            // (A page whose source cannot be read shows nothing of the last one either.)
            self.forget_borrowed(&store);
            store.set_about(SharedString::new());
            store.set_about_lead(SharedString::new());
            store.set_hero(slint::Image::default());
            store.set_hero_backdrop(slint::Image::default());
            store.set_poster(slint::Image::default());
            store.set_screenshots(ModelRc::default());
            store.set_app_tags(ModelRc::default());
            *self.tags_from.lock().unwrap() = None;
            store.set_videos(ModelRc::default());
            self.videos.lock().unwrap().clear();
            store.set_news(ModelRc::default());
            store.set_review_stores(ModelRc::default());
            store.set_review_word(SharedString::new());
            store.set_review_share(-1.0);
            store.set_review_spread(ModelRc::default());
            store.set_reviews_from(SharedString::new());
            store.set_reviews(ModelRc::default());
            store.set_similar(ModelRc::default());
            store.set_similar_pictures(ModelRc::default());
            store.set_similar_kind(SharedString::new());
            store.set_similar_guessed(false);
            self.similar_from.lock().unwrap().clear();
            store.set_weighed(ModelRc::default());
        } else {
            self.page_keys.lock().unwrap().insert(id.to_lowercase(), store.get_page_key().to_string());
        }
        // (Only these sources say what adds to an app: from any other, none.)
        let adds = AppId::parse(id).is_some_and(|id| has_add_ons(id.source));
        if !(switching && adds) {
            store.set_add_ons(ModelRc::default());
            store.set_add_ons_free(false);
            store.set_made_for_it(ModelRc::default());
            store.set_made_for_it_more(SharedString::new());
        }
        store.set_is_favourite(self.state().is_favourite(id));
        let name = known.as_ref().map(|card| card.name.to_string()).unwrap_or_default();
        store.set_can_open(self.to_start(id, &name).is_some());
        store.set_in_library(self.state.lock().unwrap().installed(id).is_some());
        self.show_uninstall_note(&store, self.state.lock().unwrap().installed(id));
        store.set_held(self.state.lock().unwrap().installed(id).is_some_and(|app| app.held));
        store.set_app_auto_update(crate::pages::auto_choice(self.state.lock().unwrap().installed(id)));
        store.set_can_uninstall(false);
        store.set_outside_update(false);
        store.set_details_open(true);
        store.set_details_error(SharedString::new());
        store.set_unavailable(SharedString::new());
        store.set_has_newest(false);
        *self.page_reason.lock().unwrap() = None;
        store.set_warning(SharedString::new());
        store.set_notes(SharedString::new());
        // (Its links are the next app's or source's from here on: see `show_links`.)
        store.set_about_links(ModelRc::default());
        self.about_left.store(switching, Ordering::SeqCst);
        store.set_is_steam(id.starts_with("steam:"));
        store.set_page_sign_in(0);
        // Taken off in Steam itself since it was last looked for: no longer marked
        // installed beside its other sources ("Steam · Installed" stood beside
        // "Install with Steam").
        if let Some(key) = id.strip_prefix("steam:") {
            let os = self.platform.read().unwrap().os;
            let libraries =
                self.steam_libraries.clone().unwrap_or_else(|| crumpet_fetch::source::steam::default_libraries(os));
            if !crumpet_fetch::source::steam::is_installed(&libraries, key) {
                let mut known = self.elsewhere.write().unwrap();
                known.apps.retain(|(known, _)| !known.eq_ignore_ascii_case(id));
                known.ids.remove(&id.to_ascii_lowercase());
            }
        }
        store.set_torrent_status(SharedString::new());
        store.set_torrent_progress(-1.0);
        store.set_torrent_place(SharedString::new());
        store.set_torrent_offer(SharedString::new());
        store.set_torrent_detail(SharedString::new());
        store.set_torrent_files(ModelRc::default());
        store.set_torrent_files_more(0);
        // A torrent says, inside its tab, where it came from and how whoever owns it
        // has it removed: there, since Crumpet Market hosts nothing (see
        // docs/COPYRIGHT.md).
        let origin = id.strip_prefix("torrent:").map(|key| origin_of(crumpet_fetch::torrent::remembered(key).as_ref()));
        let (found_on, found_page, removal, removal_label) = origin.unwrap_or_default();
        store.set_torrent_found_on(found_on.into());
        store.set_torrent_found_page(found_page.into());
        store.set_removal_link(removal.into());
        store.set_removal_label(removal_label.into());
        let official = id.strip_prefix("torrent:").and_then(crumpet_fetch::torrent::remembered).map(|t| t.official);
        store.set_torrent_official(official.unwrap_or_default().into());
        let (state, said) = id.strip_prefix("torrent:").map(crate::torrents::check_state).unwrap_or_default();
        store.set_torrent_check(state);
        store.set_torrent_check_said(said.into());
        store.set_safety(ModelRc::default());
        store.set_verdict(ModelRc::default());
        // Folded behind their short line, but where the facts are the point (a
        // torrent, a build script): there they start open.
        store.set_safety_open(AppId::parse(id).is_some_and(|id| advice::details_start_open(id.source)));
        store.set_source_notes(SharedString::new());
        store.set_health(SharedString::new());
        store.set_health_state(0);
        store.set_runs(SharedString::new());
        store.set_runs_brief(SharedString::new());
        store.set_runs_state(0);
        store.set_license_kind(SharedString::new());
        store.set_technical(ModelRc::default());
        store.set_reviews_more(false);
        store.set_add_on_to(AppCard::default());
        self.clear_same(ui);
        self.clear_recipes(ui);
        store.set_other_sources(ModelRc::default());
        self.safety_own.lock().unwrap().clear();
        store.set_picture(-1);
        self.show_review_places(ui, Vec::new());
        store.set_release_date(SharedString::new());
        store.set_release_age(SharedString::new());
        store.set_license(SharedString::new());
        store.set_homepage(SharedString::new());
        store.set_links(ModelRc::default());
        self.lent_donate.lock().unwrap().clear();
        store.set_source_page(SharedString::new());
        store.set_options(ModelRc::default());
        store.set_handoff_only(false);
        store.set_handoff_to_page(false);
        store.set_hidden(ModelRc::default());
        // Still being downloaded from an earlier visit to this page: it shows.
        // Under way, or paused partway (4: its page offers to resume).
        let state = if self.installing_is(id) {
            1
        } else if self.is_paused(id) {
            4
        } else {
            0
        };
        // Its last install failed while this page was not open (an "Update all", or
        // the person had gone elsewhere): the page says so now, as it would have,
        // with the button that would put it right. "Show" on the message leads here.
        let failed = self.failed_away.lock().unwrap().get(&id.to_lowercase()).cloned().filter(|_| state == 0);
        // (Seen here, so no longer kept in the corner of every page.)
        self.corner_seen(ui, id);
        let state = if failed.is_some() { 3 } else { state };
        store.set_install_state(state);
        match failed {
            Some(told) => {
                store.set_install_message(crate::text::l(told.summary.as_str()));
                self.show_problem(&store, Some(told));
            }
            None => self.show_problem(&store, None),
        }
        if state == 1 {
            // (The number may be another page's: with it, this page had no Cancel.)
            store.set_install_index(self.installing_index.load(Ordering::SeqCst));
        }
        store.set_install_locked(state == 1 && self.install_changes_system.load(Ordering::SeqCst));
        if state == 4 {
            store.set_install_index(0);
            store.set_install_message(crate::text::l("Paused. Resume carries on from where it stopped."));
        }
        store.set_queued(self.is_queued(id));
        store.set_installed_version(version_on_page(self.state.lock().unwrap().installed(id)));
        store.set_played(self.played_text(id));
        store.set_versions(ModelRc::default());
        store.set_selected_version(0);
        let another = !self.current.lock().unwrap().id.eq_ignore_ascii_case(id);
        *self.current.lock().unwrap() = Current { id: id.to_string(), details: None, selected: None };
        let mut card = known.unwrap_or_else(|| {
            let name = id.rsplit(['/', ':']).next().unwrap_or(id);
            AppCard {
                id: id.into(),
                name: name.into(),
                source: AppId::parse(id).map(|parsed| parsed.source.label()).unwrap_or_default().into(),
                source_hue: crate::cards::hue_of(id),
                initials: initials(name).into(),
                tint: tint_for(id),
                icon: picture_for(id),
                ..Default::default()
            }
        });
        // Library cards carry "old → new" as their version; the page shows the release's.
        card.version = SharedString::new();
        self.as_its_app(&mut card);
        if switching && card.icon.size().width == 0 {
            // (The app's own, until this source's is here.)
            card.icon = before.icon;
        }
        store.set_app(at_the_top(card));
        self.show_page_plugin(&store, id);
        // (Only now: a question that waited behind it looks at whose page is open.)
        if another {
            self.server_page_opens();
            self.close_the_page_s_question(ui);
        }
        // Once the page is this app's: what its store says of how long it was played,
        // and how its saves stand in GOG's cloud.
        self.ask_gog_playtime(id);
        self.saves_on_open(ui, id);
        // And, for a Steam game, which of its achievements the person has.
        self.ask_achievements(ui, id);
        // And what comes with it, for a GOG game.
        self.ask_extras(ui, id);
        // How it runs, for a server; for any other app, that it is none.
        self.show_server(ui);
        store.set_goes_with(AppCard::default());
        // What its last install did, folded away until asked for.
        store.set_log_open(false);
        self.show_install_log(ui);
        // Known before anything is fetched for a Flatpak or a Steam game; for a
        // system package, once its page has loaded.
        store.set_can_uninstall(self.can_uninstall(&self.state(), &store));
        self.show_outside_update(&store);
        self.show_app_sources(ui);
    }

    /// Fetch the project's own description once the page is usable. It is extra: if it
    /// cannot be had (no README, offline, out of requests) the page simply has no
    /// About section.
    pub(crate) fn load_about(self: &Arc<Self>, id: AppId, generation: u64) {
        let key = crumpet_fetch::icons::app_key(&id);
        let logo_known = PICTURES.with(|p| p.borrow().contains_key(&key));
        self.job(
            move |app| {
                let catalog = app.catalog();
                let http = catalog.http();
                let readme = catalog.about(&id).ok().flatten().unwrap_or_default();
                // A project's title, where it is its name written for people
                // ("Heroic Games Launcher" for "HeroicGamesLauncher").
                if id.source.is_forge() {
                    if let Some(title) = crate::text::readme_title(&readme) {
                        app.name_spoken(&id, 1, title);
                    }
                }
                // Pictures are fetched and decoded here, off the interface's thread. The
                // source's own screenshots first (Flathub has them), else the README's.
                let mut urls = crate::pictures::of_app(app, &catalog, &id);
                if urls.is_empty() {
                    urls = crumpet_fetch::screenshots::from_readme(&readme, &id);
                }
                let dir = app.dirs.cache.join("screenshots");
                // A GitHub project's own social preview first, where its makers set
                // one (never the card GitHub draws for one without): a picture of it
                // that its makers chose. Shown in its icon's place and over its page
                // it was squeezed or cut; its icon is its icon there.
                let preview = (id.source == SourceKind::GitHub)
                    .then(|| {
                        let icons = app.dirs.cache.join("icons");
                        crumpet_fetch::icons::fetch_wide_picture(
                            http.as_ref(),
                            &icons,
                            &crumpet_fetch::icons::app_key(&id),
                            &id,
                        )
                    })
                    .flatten();
                let pictures =
                    preview
                        .into_iter()
                        .chain(urls.iter().filter_map(|url| {
                            crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, url).ok().flatten()
                        }))
                        .filter_map(|path| decode_screenshot(&path))
                        .collect();
                // A video is shown as its still; one whose still cannot be had is left out.
                let videos = catalog
                    .videos(&id)
                    .into_iter()
                    .filter_map(|video| {
                        let still =
                            crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, &video.thumbnail).ok().flatten()?;
                        Some((video, decode_screenshot(&still)?))
                    })
                    .collect();
                // The project's own picture: what its README shows, else the usual places (see
                // `icons::fetch_project_logo`, which lists use too).
                let mut logo = None;
                if !logo_known && id.source == SourceKind::GitHub {
                    let icons = app.dirs.cache.join("icons");
                    let key = crumpet_fetch::icons::app_key(&id);
                    logo = crumpet_fetch::icons::fetch_project_logo(http.as_ref(), &icons, &key, &id).ok().flatten();
                }
                // What people wrote, for apps the ratings service knows; none otherwise.
                // Which apps it knows comes from the ratings file, so that is read first
                // (a page opened right at start-up would otherwise find none).
                if !app.state().settings.hide_ratings {
                    catalog.load_ratings(&app.dirs.cache);
                }
                // In the person's own language first, where the service can be asked.
                let reviews = catalog.reviews_in(&id, crate::i18n::language());
                let places = app.review_places_for(&catalog, &id);
                // (Crumpet's own words, where a source has none to give.)
                let about = match id.source {
                    SourceKind::GooglePlay | SourceKind::Amazon | SourceKind::XboxCloud => crate::i18n::tr(&readme),
                    _ => plain_about(&readme),
                };
                (about, pictures, videos, logo, reviews, places)
            },
            move |app, ui, (about, pictures, videos, logo, reviews, places): PageExtras| {
                if let Some(image) = logo.as_deref().and_then(|path| decode_picture(path, picture_sizes(ui))) {
                    crate::pictures::forget_large(&key);
                    PICTURES.with(|p| p.borrow_mut().insert(key.clone(), image));
                    app.repaint_pictures(ui);
                }
                if app.details_generation.load(Ordering::SeqCst) == generation {
                    let store = ui.global::<Store>();
                    app.rename_shown(&store);
                    let about = crate::text::without_summary(&about, &store.get_app().summary);
                    store.set_about_lead(crate::text::about_lead(&about).into());
                    store.set_about(about.into());
                    app.about_left.store(false, Ordering::SeqCst);
                    app.show_links(&store, &app.lent_donate.lock().unwrap().clone());
                    // A backdrop for the top of the page where its store has no artwork:
                    // the first wide picture, blurred and dimmed to colour and mood (its
                    // detail, a busy window, was a mess behind the name).
                    let wide = pictures.iter().find(|p| p.width() as f32 > p.height() as f32 * 1.3);
                    let backdrop = wide.and_then(backdrop_of).map(slint::Image::from_rgba8).unwrap_or_default();
                    let images: Vec<slint::Image> = pictures.into_iter().map(slint::Image::from_rgba8).collect();
                    // A source that has no pictures of an app shows those another of its
                    // sources gave, where the person came from there.
                    let none = images.is_empty() && videos.is_empty();
                    if !(none && app.is_switch(generation)) {
                        store.set_hero_backdrop(backdrop);
                        store.set_screenshots(ModelRc::new(VecModel::from(images)));
                        *app.videos.lock().unwrap() = videos.iter().map(|(video, _)| video.url.clone()).collect();
                        let rows: Vec<VideoRow> = videos
                            .into_iter()
                            .map(|(video, still)| VideoRow {
                                thumb: slint::Image::from_rgba8(still),
                                name: video.name.into(),
                            })
                            .collect();
                        store.set_videos(ModelRc::new(VecModel::from(rows)));
                    }
                    let rows = app.review_rows(&reviews);
                    store.set_reviews(ModelRc::new(VecModel::from(rows)));
                    // As they were written, for translating and for going back.
                    *app.reviews.lock().unwrap() = reviews.clone();
                    store.set_translating(-1);
                    // Whose they are: the store's own, or the shared service's.
                    let shown = AppId::parse(&store.get_app().id);
                    let own = shown.filter(|id| app.catalog().reviews_are_the_stores(id));
                    store.set_reviews_from(own.map(|id| id.source.label()).unwrap_or_default().into());
                    app.show_review_places(ui, places);
                    // The stores that have reviews of it, the one open first, and
                    // whether there are more to fetch after these.
                    *app.review_mark.lock().unwrap() = (store.get_app().id.to_string(), String::new());
                    store.set_reviews_more(app.reviews.lock().unwrap().len() >= 20);
                    store.set_reviews_fetching(false);
                    app.load_review_stores(generation);
                    let mut card = store.get_app();
                    let icon = picture_for(&card.id);
                    if icon.size().width > 0 || !app.is_switch(generation) {
                        card.icon = icon;
                        store.set_app(at_the_top(card));
                    }
                }
            },
        );
    }

    pub(crate) fn show_details(&self, ui: &AppWindow, details: AppDetails) {
        // A favourite that came by a list has now been looked at: it goes by the name
        // its store gives it, not the one the list gave, and is the person's own.
        let id = details.summary.id.to_string();
        if self.state().shared.favourites.iter().any(|f| f.brought && f.id.eq_ignore_ascii_case(&id)) {
            let name = details.summary.name.clone();
            self.update_state(ui, |state| {
                for favourite in state.favourites.iter_mut().filter(|f| f.id.eq_ignore_ascii_case(&id)) {
                    favourite.brought = false;
                    favourite.name = name.clone();
                }
            });
        }
        let store = ui.global::<Store>();
        // A Steam game that costs money and is not known to be the person's leads
        // with its page in Steam, where it is bought, not with an install that
        // Steam would refuse.
        let mut details = details;
        let owned = self.owns(&details.summary.id);
        crumpet_fetch::source::steam::lead_with_its_page(&mut details, owned);
        // Signed in to Steam, the game is known not to be the person's: its page in
        // Steam is then where it is bought, and the button says so. (Not signed in,
        // nobody knows, and the button only says where it leads.)
        if !owned && self.steam.read().unwrap().is_some() {
            for release in details.release.iter_mut().chain(details.versions.iter_mut()) {
                if let Some(first) = release.options.first_mut().filter(|o| o.asset.url.starts_with("steam://store/")) {
                    first.plan.verb = "Buy on Steam".to_string();
                }
            }
        }
        store.set_details_loading(false);
        // The list's display name ("Tidewave") reads better than the repository's ("tidewave").
        // Something for adults that was opened by its link, not chosen from a covered
        // tile: it is closed again, and the question is asked when it is next opened.
        if details.summary.adult && self.gate_for_adult() != crumpet_fetch::parental::Gate::Open {
            self.known_adult.lock().unwrap().insert(details.summary.id.to_string());
            store.set_details_open(false);
            store.invoke_open(details.summary.id.to_string().into());
            return;
        }
        let mut card = self.card_open(&details.summary);
        let shown = store.get_app();
        if card.icon.size().width == 0 && shown.id == card.id {
            card.icon = shown.icon.clone();
        }
        if shown.id == card.id && !shown.name.is_empty() && !shown.author.is_empty() && !shown.adult {
            card.name = shown.name;
            card.initials = shown.initials;
            // What the list already knew is kept when the app's own page does not repeat it.
            if card.popularity.is_empty() {
                card.popularity = shown.popularity;
            }
            if card.headline.is_empty() {
                card.headline = shown.headline;
            }
            card.verified |= shown.verified;
        }
        if let Some(name) = self.spoken_name(&details.summary) {
            card.name = name.into();
        }
        self.as_its_app(&mut card);
        store.set_app(at_the_top(card));
        store.set_license(plain_licence(details.summary.license.as_deref().unwrap_or_default()).into());
        store.set_license_kind(l(advice::licence_kind(details.summary.license.as_deref().unwrap_or_default())));
        store.set_homepage(details.summary.homepage.as_str().into());
        // A game whose anti-cheat keeps it from being played here (see
        // `anticheat`): said below, with a way to the report it rests on.
        let blocked = {
            let device = self.platform.read().unwrap();
            self.kept_away(&details.summary.id, &details.summary.name, &device)
        };
        let mut links: Vec<PageLink> = details
            .summary
            .links
            .iter()
            .filter_map(|(kind, url)| {
                let label = match *kind {
                    "bugs" => "Report a problem",
                    "donate" => "Donate",
                    "source" => "Source code",
                    "help" => "Help",
                    _ => return None,
                };
                Some(PageLink { label: l(label), url: url.as_str().into() })
            })
            .collect();
        if let Some(page) = blocked.as_ref().and_then(|blocked| blocked.page.as_ref()) {
            links.push(PageLink { label: l("Anti-cheat report"), url: page.as_str().into() });
        }
        // The launcher another company's game plays through, a press away (see
        // `show_glance`, which says that it is needed).
        let needs = details.summary.also_needs.clone();
        if let Some((launcher, page)) = needs.as_ref().and_then(|needs| needs.launcher.clone().zip(needs.page.clone()))
        {
            links.push(PageLink { label: launcher.into(), url: page.into() });
        }
        *self.also_needs.lock().unwrap() = needs.map(|needs| (details.summary.id.to_string(), needs));
        store.set_links(ModelRc::new(VecModel::from(links)));
        self.lent_donate.lock().unwrap().clear();
        // The app's own page where it is downloaded from, always a press away.
        let distro = self.platform.read().unwrap().linux.as_ref().map(|linux| linux.distro.clone()).unwrap_or_default();
        let source_page = crumpet_fetch::model::source_page(&details.summary.id, &distro).or_else(|| {
            // A store whose pages go by a name: the page its own entry gives.
            let page = details.summary.homepage.clone();
            (matches!(details.summary.id.source, SourceKind::Gog | SourceKind::Epic | SourceKind::XboxCloud)
                && install::store_link_ok(&page))
            .then_some(page)
        });
        let source_page = source_page.unwrap_or_default();
        store.set_homepage_is_source_page(same_page(&source_page, &details.summary.homepage));
        store.set_source_page_linked(
            details.summary.links.iter().any(|(kind, url)| *kind == "source" && same_page(&source_page, url)),
        );
        store.set_source_page(source_page.into());
        store.set_unavailable(l(details.unavailable_reason.clone().unwrap_or_default()));
        store.set_has_newest(details.unavailable_reason.as_deref() == Some(crumpet_fetch::catalog::NEWEST_HERE));
        *self.page_reason.lock().unwrap() = details.unavailable_reason.clone();
        store.set_versions(ModelRc::new(VecModel::from(
            details.versions.iter().map(|r| SharedString::from(&r.version)).collect::<Vec<_>>(),
        )));
        // Installed with a command the person runs: AUR and repository packages. Flathub
        // apps are installed for them, so they read like any other app.
        store.set_is_package(matches!(
            details.summary.id.source,
            SourceKind::Aur
                | SourceKind::Pacman
                | SourceKind::Apt
                | SourceKind::Dnf
                | SourceKind::Zypper
                | SourceKind::Apk
                | SourceKind::Web
                | SourceKind::XboxCloud
                | SourceKind::Snap
                | SourceKind::Winget
        ));
        store.set_is_website(matches!(details.summary.id.source, SourceKind::Web | SourceKind::XboxCloud));
        store.set_details_elsewhere(details_elsewhere(details.summary.id.source));
        store.set_is_steam(details.summary.id.source == SourceKind::Steam);
        // By its name too, now that it is known: opened by its id alone (from a link,
        // or a list whose card shows another source of it), the page had no name to
        // find a copy installed another way by.
        if !store.get_can_open() {
            store.set_can_open(self.to_start(&details.summary.id.to_string(), &details.summary.name).is_some());
        }
        // What the system's package manager has, when the store's own library has nothing.
        if store.get_installed_version().is_empty() {
            store.set_installed_version(details.summary.installed_version.clone().unwrap_or_default().into());
        }
        store.set_page_sign_in(self.sign_in_for(&store, &details));
        self.show_aur_installed(&store);
        store.set_can_uninstall(self.can_uninstall(&self.state(), &store));
        self.show_outside_update(&store);
        // Start on the release the catalog picked (the newest stable one that fits).
        let picked = details.release.as_ref().map(|r| r.version.clone());
        let selected = details.versions.iter().position(|r| Some(&r.version) == picked.as_ref());
        // Known to have nothing for this device (no file in its newest release that
        // installs here, nothing installed): put after the sources that have, and
        // never the one a page opens on when another has it.
        let shown_id = details.summary.id.to_string().to_lowercase();
        let nothing = self.has_nothing_here(&details, &store.get_installed_version());
        match nothing {
            true => self.unusable.lock().unwrap().insert(shown_id.clone()),
            false => self.unusable.lock().unwrap().remove(&shown_id),
        };
        // Is it an Android app, to run here through Teacake? (On a Linux.)
        self.note_android_page(&details);
        // (Known by the name its source gives it too, which may not be the one it was asked
        // for by: a project that has been renamed.)
        let key = store.get_page_key().to_string();
        if shown_id != key {
            self.page_keys.lock().unwrap().insert(shown_id, key);
        }
        {
            let mut current = self.current.lock().unwrap();
            current.details = Some(details);
            current.selected = selected;
        }
        self.show_release(ui);
        self.show_safety(ui);
        // What is said beside the button that rests on the page's details (where it
        // comes from), now that they are known.
        self.show_glance(&ui.global::<Store>());
        self.find_page_torrents(ui);
    }

    /// An app's torrents, where its page was opened by itself (a link, a list other
    /// than a search) and the person has a torrent indexer set up: its name is
    /// searched for as a search would, and what is joined by the same evidence (see
    /// `torrent_match`) becomes its Torrents tab, at the end of its tabs, a few seconds
    /// after the page, with nothing on it moving. Asked once for each app this run;
    /// nothing without an indexer, offline, in Family mode, or where a search already
    /// gave it its torrents. A torrent never leads: what is best here stays.
    /// [Tried with a search plugin made for the test; not with Prowlarr, Jackett or
    /// qBittorrent's own search.]
    fn find_page_torrents(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let Some(summary) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.clone()) else { return };
        let id = summary.id.to_string();
        if summary.id.source == SourceKind::Torrent || summary.name.trim().chars().count() < 3 {
            return;
        }
        // (A search gave it its torrents already.)
        if store.get_app_sources().iter().any(|source| source.id.starts_with("torrent:")) {
            return;
        }
        let settings = self.state().settings;
        let torrents_on = self.catalog().available_sources().contains(&SourceKind::Torrent)
            && !settings.disabled_sources.iter().any(|name| name == "torrent"); // (not shown)
        if settings.family_mode || !torrents_on {
            return;
        }
        let plugins = self.catalog().torrent_plugins();
        let indexers = self.indexers();
        let qbittorrent = self.qbittorrent();
        if plugins.is_empty() && indexers.is_none() && qbittorrent.is_none() {
            return;
        }
        let known = self.page_torrents.lock().unwrap().get(&id.to_lowercase()).cloned();
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let generation = self.details_generation.load(Ordering::SeqCst);
        me.job(
            move |app| {
                if let Some(known) = known {
                    return known;
                }
                let catalog = app.catalog();
                let http = catalog.http();
                let asked = summary.name.trim().to_string();
                let mut found: Vec<AppSummary> = Vec::new();
                for plugin in &plugins {
                    found.extend(catalog.search_torrents_with(plugin, &asked));
                }
                if let Some((connection, kind)) = &indexers {
                    let said =
                        crumpet_fetch::indexers::search(http.as_ref(), connection, *kind, &asked).unwrap_or_default();
                    found.extend(crumpet_fetch::source::torrent::found_by_site_as_apps(&said, 20));
                }
                if let Some(connection) = &qbittorrent {
                    let said = crumpet_fetch_install::qbittorrent::sign_in(http.as_ref(), connection)
                        .and_then(|session| session.search(&asked, std::time::Duration::from_secs(20)))
                        .unwrap_or_default();
                    found.extend(crumpet_fetch::source::torrent::found_by_site_as_apps(&said, 20));
                }
                let joined: Vec<AppSummary> =
                    found.into_iter().filter(|torrent| crumpet_fetch::merge::same_app(&summary, torrent)).collect();
                if !joined.is_empty() {
                    crumpet_fetch::merge::remember(std::iter::once(&summary).chain(joined.iter()));
                }
                app.page_torrents.lock().unwrap().insert(summary.id.to_string().to_lowercase(), joined.clone());
                joined
            },
            move |app, ui, joined| {
                if joined.is_empty() || app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                // (Its tabs again, the Torrents tab at their end: those there stay.)
                app.show_app_sources(ui);
            },
        );
    }

    /// A torrent of an app a store lists is shown as that app: its name, its maker and
    /// what it is, from the store's entry. The torrent's own (its release name, the
    /// site it was found on as its "maker", "A torrent, 4.1 GB in all.") are in its
    /// tab, its list and its button. A system's package is named as the store names
    /// it too ("SuperTuxKart" by "SuperTuxKart Team", not "supertuxkart" by nobody),
    /// but keeps its own line about it: the page is that package's.
    pub(crate) fn as_its_app(&self, card: &mut AppCard) {
        let Some(own) = AppId::parse(&card.id) else { return };
        let torrent = own.source == SourceKind::Torrent;
        if !torrent && described(own.source) < 2 {
            return;
        }
        let Some(member) = self
            .sources_of(&card.id)
            .into_iter()
            .filter_map(|(member, _)| AppId::parse(&member))
            .filter(|member| member.source != SourceKind::Torrent)
            .filter(|member| torrent || described(member.source) < described(own.source))
            .min_by_key(|member| described(member.source))
        else {
            // A torrent of nothing a store lists: no maker is known (the site it was
            // found on is said inside its tab), but for a maker's own, which is its
            // maker's. A package with nothing better described keeps its own.
            let official = crumpet_fetch::torrent::remembered(&own.key).is_some_and(|t| !t.official.is_empty());
            if torrent && !official {
                card.author = SharedString::new();
            }
            return;
        };
        // Where a search listed the store's entry, it is shown at once.
        let listed = self.results.lock().unwrap().1.clone();
        if let Some(app) = listed.iter().find(|app| app.id == member) {
            self.take_its_app(card, app, torrent);
        }
        {
            // A search's line has less than the store's page (Steam's search names
            // no maker), and a page opened by a link had no search: the page's own
            // is asked for, and shown when it comes.
            let page = card.id.to_string();
            if let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) {
                me.job(
                    move |app| app.catalog().source_summary(&member).ok(),
                    move |app, ui, found| {
                        let store = ui.global::<Store>();
                        let mut shown = store.get_app();
                        if let (Some(found), true) = (found, shown.id == page.as_str()) {
                            app.take_its_app(&mut shown, &found, torrent);
                            store.set_app(shown);
                        }
                    },
                );
            }
        }
    }

    /// The name and maker of the store's entry, on a torrent's or a package's card,
    /// and on a torrent's (`whole`) its line about it too.
    fn take_its_app(&self, card: &mut AppCard, app: &AppSummary, whole: bool) {
        let name = self.spoken_name(app).unwrap_or_else(|| app.name.clone());
        card.initials = initials(&name).into();
        card.name = name.into();
        // (Not a search's stand-in for a maker: "Steam".)
        if !app.author.is_empty() && app.author != app.id.source.label() {
            card.author = app.author.clone().into();
        } else if whole {
            card.author = SharedString::new();
        }
        if !whole {
            return;
        }
        if !app.summary.is_empty() {
            card.summary = crate::cards::summary_shown(&app.id, &app.summary);
        }
        card.verified = false;
    }

    /// Fill the page from the release that is currently selected.
    /// An Arch package's button says the size of all that comes down for it, and its
    /// steps how many other packages it brings: one app can bring dozens. Asked of
    /// pacman (`-Sp`, which changes nothing) once the page has loaded.
    pub(crate) fn ask_what_pacman_brings(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let options = store.get_options();
        let Some((at, name)) = options.iter().enumerate().find_map(|(at, row)| {
            let name = row.command.strip_prefix("sudo pacman -S --noconfirm --needed ")?.to_string(); // (not shown)
            Some((at, name))
        }) else {
            return;
        };
        let generation = self.details_generation.load(Ordering::SeqCst);
        self.job(
            move |app| crumpet_fetch_install::os::pacman_brings(app.host.as_ref(), &name),
            move |app, ui, brought| {
                let Some((others, bytes)) = brought else { return };
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let options = ui.global::<Store>().get_options();
                let Some(mut row) = options.row_data(at) else { return };
                if bytes > 0 {
                    row.size = crumpet_fetch::model::human_size(bytes).into();
                }
                if others > 0 {
                    let line = crate::i18n::trn(
                        "It brings {n} other package with it",
                        "It brings {n} other packages with it",
                        others,
                    );
                    let mut steps: Vec<SharedString> = row.steps.iter().collect();
                    steps.insert(1, line.into());
                    row.steps = ModelRc::new(VecModel::from(steps));
                }
                options.set_row_data(at, row);
            },
        );
    }

    /// An AUR package that takes the place of another of its app's says so by its button and
    /// among its steps, before anything is done; or that it cannot, before a long build that would end so.
    /// Asked of the AUR and pacman once the page has loaded, and again when more of the app's
    /// sources, or what is installed, are known: what was said before is said no more.
    pub(crate) fn say_what_makes_way(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let asked = {
            let mut said = self.makes_way_said.lock().unwrap();
            if said.id != id {
                // (Counted on from page to page: one that is come back to is not told an older answer.)
                *said = crate::MakesWay { id: id.clone(), asked: said.asked, ..Default::default() };
                store.set_makes_way(SharedString::new());
            }
            said.asked += 1;
            said.asked
        };
        let Some(name) = id.strip_prefix("aur:").map(str::to_string) else { return };
        self.job(
            move |app| {
                use crumpet_fetch_install::install::aur::in_the_way;
                let found = in_the_way(app.host.as_ref(), app.catalog().http().as_ref(), &name);
                // (Not known, where the AUR or pacman does not answer: then nothing is said, and
                // an install that would take something away stops and says what.)
                let found = found.unwrap_or_default();
                let others = found.names.join(", ");
                match found.may_go {
                    _ if others.is_empty() => (SharedString::new(), Vec::new()),
                    true => (l(format!("It replaces {others}, another package of this app")), found.names),
                    false => (
                        l(format!(
                            "Remove {others} first: something else needs it, or it is held back, so this cannot replace it"
                        )),
                        Vec::new(),
                    ),
                }
            },
            move |app, ui, (line, names)| {
                let store = ui.global::<Store>();
                let options = store.get_options();
                let Some(mut row) = options.row_data(0).filter(|_| store.get_app().id == id.as_str()) else { return };
                let mut said = app.makes_way_said.lock().unwrap();
                if said.id != id || said.asked != asked {
                    return;
                }
                said.names = names;
                let before = std::mem::replace(&mut said.line, line.clone());
                drop(said);
                store.set_makes_way(line.clone());
                let mut steps: Vec<SharedString> = row.steps.iter().filter(|step| *step != before).collect();
                if !line.is_empty() {
                    steps.push(line);
                }
                row.steps = ModelRc::new(VecModel::from(steps));
                options.set_row_data(0, row);
            },
        );
    }

    /// A Flathub app's button says the size of all that comes down for it, and its
    /// steps that some of it is shared: VLC says 55 MB, and a device without what it
    /// runs on fetched some 950 MB. Asked of Flatpak once the page has loaded.
    pub(crate) fn ask_what_flatpak_brings(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let id = store.get_app().id.to_string();
        let Some(key) = id.strip_prefix("flathub:").map(str::to_string) else { return };
        // (An app that is here has its parts here.)
        let has_size = store.get_options().row_data(0).is_some_and(|row| !row.size.is_empty());
        if store.get_app().installed || !has_size {
            return;
        }
        let generation = self.details_generation.load(Ordering::SeqCst);
        // Until Flatpak has answered, its own size is only the least there can be to fetch:
        // the button said 127 MB, and about 779 MB to whoever looked again.
        let options = store.get_options();
        let Some(mut row) = options.row_data(0) else { return };
        let own = row.size.clone();
        row.size = l(format!("{own} or more"));
        options.set_row_data(0, row);
        self.job(
            move |app| crumpet_fetch_install::install::flatpak_brings(&app.dirs, &key),
            move |app, ui, brought| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let options = ui.global::<Store>().get_options();
                let Some(mut row) = options.row_data(0) else { return };
                let Some((_, bytes)) = brought else {
                    // Nothing else is needed, or Flatpak could not say.
                    row.size = own;
                    return options.set_row_data(0, row);
                };
                row.size = l(format!("about {}", crumpet_fetch::model::human_size(bytes)));
                let mut steps: Vec<SharedString> = row.steps.iter().collect();
                let line = format!(
                    "The app itself is {own}. The rest is parts that other apps use too, and it comes down only once."
                );
                steps.insert(steps.len().min(1), l(line));
                row.steps = ModelRc::new(VecModel::from(steps));
                options.set_row_data(0, row);
            },
        );
    }

    pub(crate) fn show_release(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let current = self.current.lock().unwrap();
        let Some(details) = current.details.as_ref() else { return };
        let release = current.release();
        let (options, hidden, notes, date) = match release {
            Some(r) => (r.options.clone(), r.hidden.clone(), plain_notes(&r.notes), r.published.clone()),
            None => (vec![], vec![], String::new(), String::new()),
        };
        store.set_selected_version(current.selected.unwrap_or(0) as i32);
        let mut card = store.get_app();
        let version = release.map(|r| r.version.as_str()).unwrap_or_default();
        card.version = crate::cards::version_known(&details.summary.id, version).into();
        card.badge = options.first().map(|o| o.label()).unwrap_or_default().into();
        store.set_app(at_the_top(card));
        let shown = store.get_app().id.to_string();
        store.set_install_state(if self.installing_is(&shown) {
            1
        } else if self.is_paused(&shown) {
            4
        } else if self.failed_away.lock().unwrap().contains_key(&shown.to_lowercase()) {
            // (Its last install failed while the page was shut: still said.)
            3
        } else {
            0
        });
        // A file fetched from a website says from which (Discord's, from
        // dl.discordapp.net): what the person is trusting.
        let from_site = matches!(details.summary.id.source, SourceKind::Recipe | SourceKind::Own);
        let part_of_system = self.is_part_of_system(&details.summary.id.to_string());
        let rows: Vec<crate::OptionRow> = options
            .iter()
            .map(|option| {
                let mut row = option_row(option);
                // Pressing it says why (see `updated_elsewhere`): not "Reinstall", which
                // would put a second copy beside the system's.
                if part_of_system {
                    row.verb = l("Part of this system");
                }
                if from_site {
                    let host = crumpet_fetch::recipe::host_of(&option.asset.url).unwrap_or_default();
                    row.host = host.trim_start_matches("www.").into();
                }
                // A maker's torrent its site offers (debian.org's) names no size: the
                // same torrent among the maker's own ones does, once a search found it.
                let torrent = option.info.format == crumpet_fetch::asset::Format::Torrent;
                if torrent && option.asset.size == 0 {
                    let same = crumpet_fetch::torrent::all_remembered()
                        .into_iter()
                        .find(|known| known.file == option.asset.url && known.size > 0);
                    if let Some(known) = same {
                        row.size = crumpet_fetch::model::human_size(known.size).into();
                    }
                }
                // A torrent's button says who has it as well as its size: "Download
                // torrent · 24.9 MB · 12 seeders".
                if details.summary.id.source == SourceKind::Torrent {
                    if let Some(seeds) = details.summary.popularity {
                        let seeders = crate::i18n::trn("{n} seeder", "{n} seeders", seeds as usize);
                        row.size = match row.size.is_empty() {
                            true => seeders.into(),
                            false => format!("{}  ·  {seeders}", row.size).into(),
                        };
                    }
                }
                row
            })
            .collect();
        store.set_options(ModelRc::new(VecModel::from(rows)));
        *self.page_option.lock().unwrap() = options.first().map(|option| (shown.clone(), option.clone()));
        // Every choice hands over to another store (a Steam game: "Install with Steam",
        // its page there): none of them is a file or a version to choose between.
        let handoffs = |o: &crumpet_fetch::model::InstallOption| {
            matches!(o.plan.action, install::Action::OpenStore | install::Action::OpenLauncher)
        };
        store.set_handoff_only(!options.is_empty() && options.iter().all(handoffs));
        let page = store.get_source_page();
        store.set_handoff_to_page(options.first().is_some_and(|option| option.asset.url == page.as_str()));
        // A torrent is never "Free", a maker's own included: its button says its size.
        if options.first().is_some_and(|option| option.info.format == crumpet_fetch::asset::Format::Torrent) {
            let mut card = store.get_app();
            if !card.price.is_empty() {
                card.price = SharedString::new();
                store.set_app(card);
            }
        }
        store.set_hidden(ModelRc::new(VecModel::from(
            hidden
                .iter()
                .map(|h| HiddenRow {
                    file: h.name.clone().into(),
                    reason: l(h.reason.as_str()),
                    fetchable: crate::installing::can_be_fetched(&h.asset),
                })
                .collect::<Vec<_>>(),
        )));
        store.set_notes(notes.into());
        self.show_links(&store, &self.lent_donate.lock().unwrap().clone());
        // Things worth knowing before installing, most important first.
        let age = age_label(&date, now_unix());
        // "Will it run here?" has a line of its own, in the colour of its answer:
        // it is taken out of the source's other words, which stay a warning.
        let said = details.summary.warning.clone().unwrap_or_default();
        // A game whose anti-cheat keeps it from being played here (`anticheat`), unless
        // Valve has tested it and says otherwise (`advice::runs_line`).
        let blocked = {
            let device = self.platform.read().unwrap();
            self.kept_away(&details.summary.id, &details.summary.name, &device)
        };
        let runs = advice::runs_line(&said, blocked.as_ref());
        store.set_runs_state(match runs.as_ref().map(|(runs, _, _)| *runs) {
            None => 0,
            Some(advice::Runs::Well) => 1,
            Some(advice::Runs::Partly) => 2,
            Some(advice::Runs::Badly) => 3,
        });
        let line: Vec<String> =
            runs.iter().flat_map(|(_, line, _)| line.iter().map(|sentence| crate::i18n::tr(sentence))).collect();
        store.set_runs(line.join(" ").into());
        // The same in a few words, for beside the main button: who says so.
        const VALVE: &str = "Valve"; // (not shown)
        const PLAYERS: &str = "players"; // (not shown)
        let brief = match (&runs, &blocked) {
            (None, _) => "",
            (Some((advice::Runs::Badly, ..)), Some(_)) => "Its anti-cheat blocks it",
            (Some((_, line, _)), _) if line.iter().any(|said| said.contains(VALVE)) => "Tested by Valve",
            (Some((_, line, _)), _) if line.iter().any(|said| said.contains(PLAYERS)) => "Players say so",
            (Some((advice::Runs::Well, ..)), _) => "Made for this system",
            (Some((advice::Runs::Partly, ..)), _) => "It may need some care",
            (Some((advice::Runs::Badly, ..)), _) => "Something stops it here",
        };
        store.set_runs_brief(l(brief));
        let said = runs.map(|(_, _, rest)| rest).unwrap_or(said);
        let mut warnings: Vec<String> = Some(said).filter(|said| !said.is_empty()).into_iter().collect();
        if matches!(details.summary.id.source, SourceKind::Web | SourceKind::XboxCloud | SourceKind::Server)
            && self.opens_sites_in_browser()
            && install::find_tv_browser(&self.dirs).is_none()
        {
            warnings.push("Websites open in Crumpet Browser, a browser for TVs. It is not on this device yet, so Crumpet Market installs it along with this.".to_string());
        }
        // What is no longer as it was when the person installed it comes first.
        let shown_id = details.summary.id.to_string();
        if let Some((_, _, changes)) = self.guard.lock().unwrap().as_ref().filter(|(id, _, _)| *id == shown_id) {
            if !changes.is_empty() {
                // (Each sentence is put into the person's language by itself.)
                let said: Vec<String> = std::iter::once("Changed since you installed it.")
                    .chain(changes.iter().map(String::as_str))
                    .map(crate::i18n::tr)
                    .collect();
                warnings.insert(0, said.join(" "));
            }
        }
        let newest = details.versions.first().map(|r| r.version.as_str());
        let is_newest = release.map(|r| r.version.as_str()) == newest;
        if let (false, Some(newest)) = (is_newest, newest) {
            warnings.push(format!("This is an older version. The newest for this device is {newest}."));
        }
        if release.is_some_and(|r| r.prerelease && !r.options.is_empty()) {
            warnings.push("This is a pre-release. It may be unfinished or unstable.".to_string());
        }
        // Whether anyone still looks after it, in one line. Where its source says so
        // outright (archived, no maintainer), the line says it and the warning that
        // said the same is not repeated above it.
        let health =
            advice::health(details.summary.id.source, details.summary.warning.as_deref(), &details.history, now_unix())
                .filter(|_| is_newest || release.is_none());
        let dated = advice::health(details.summary.id.source, None, &details.history, now_unix());
        if health.is_some() && health != dated {
            warnings.retain(|warning| Some(warning) != details.summary.warning.as_ref());
        }
        store.set_health_state(match health.as_ref().map(|line| line.state) {
            None => 0,
            Some(advice::Health::Active) => 1,
            Some(advice::Health::Quiet) => 2,
            Some(advice::Health::Ended) => 3,
        });
        store.set_health(l(health.map(|line| line.text).unwrap_or_default()));
        let recipe = self.catalog().recipe_page(&details.summary.id);
        store.set_technical(ModelRc::new(VecModel::from(technical(&details.summary, release, &store, recipe))));
        // Each in the language in use by itself, and one made of a store's several
        // notices a sentence at a time.
        let warnings: Vec<String> = warnings.iter().map(|warning| crate::i18n::tr_sentences(warning)).collect();
        store.set_warning(warnings.join("\n").into());
        // A shop says when a game came out, which is not when it last changed:
        // the day is shown, and nothing is said of how long ago it was "updated".
        let a_shop = crumpet_fetch::compare::is_shop(details.summary.id.source);
        store.set_release_age(if a_shop { SharedString::new() } else { l(age) });
        // Elsewhere the date is the newest version's, not when the app came out: said
        // so. A torrent's own date is in its row in the list, not the app's.
        let torrent = details.summary.id.source == SourceKind::Torrent;
        store.set_release_date_ahead(a_shop && crate::text::is_ahead(&date));
        store.set_release_date(if torrent { SharedString::new() } else { date.into() });
        store.set_release_date_latest(!a_shop);
        // Now that the kind of file is known: does this system have what it needs? (Last,
        // with the lock let go: setting the sources side by side looks at the page's own.)
        drop(current);
        self.show_app_sources(ui);
    }

    /// Fetch what the app's makers have written lately for the people who use it,
    /// once the page is usable. Extra: without an answer the page has no such part.
    pub(crate) fn load_news(self: &Arc<Self>, generation: u64) {
        let Some(id) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.id.clone()) else { return };
        // Looked at a moment ago (Back to this page): what was found then is shown at
        // once, and what is found now takes its place when it arrives.
        let key = id.to_string().to_lowercase();
        let kept = self.news_kept.lock().unwrap().iter().find(|(known, _)| *known == key).map(|(_, news)| news.clone());
        if let (Some(news), Some(ui)) = (kept, self.ui.upgrade()) {
            ui.global::<Store>().set_news(ModelRc::new(VecModel::from(news_rows(news))));
        }
        self.job(
            move |app| {
                // News is the software's, not a shop's: a game on Steam and on GOG has
                // its makers' posts on Steam and its changelog on GOG on whichever tab
                // is open. (Looked up as it runs: the other shops may have become
                // known since it was asked for.)
                let mut members: Vec<(AppId, String)> = vec![(id.clone(), String::new())];
                for (other, label) in app.sources_of(&id.to_string()) {
                    if let Some(other) = AppId::parse(&other).filter(|other| *other != id) {
                        members.push((other, label));
                    }
                }
                let catalog = app.catalog();
                let many = members.len() > 1;
                let mut news: Vec<(String, crumpet_fetch::model::News)> = Vec::new();
                for (member, label) in &members {
                    let label = match label.is_empty() {
                        true => crate::cards::source_name(&member.to_string(), &app.state().settings),
                        false => label.clone(),
                    };
                    let mut said = catalog.news(member);
                    // A project on a code host says what it has to say in its release
                    // notes: its newest release is its news.
                    if let Some((version, mut release)) = catalog.release_news(member) {
                        release.version = version
                            .strip_prefix(['v', 'V'])
                            .filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                            .unwrap_or(&version)
                            .to_string();
                        release.text = crate::text::brief_notes(&release.text);
                        if !release.text.is_empty() {
                            said.insert(0, release);
                        }
                    }
                    news.extend(said.into_iter().map(|one| (if many { label.clone() } else { String::new() }, one)));
                }
                // Newest first, whoever said it; a post with no day keeps its place
                // after those with one. The same post twice (the same title on the
                // same day) once.
                news.sort_by(|(_, a), (_, b)| {
                    a.date.is_empty().cmp(&b.date.is_empty()).then_with(|| b.date.cmp(&a.date))
                });
                let mut seen: Vec<(String, String)> = Vec::new();
                news.retain(|(_, one)| {
                    let key = (format!("{}{}", one.title.to_lowercase(), one.version), one.date.clone());
                    let fresh = !seen.contains(&key);
                    seen.push(key);
                    fresh
                });
                news.truncate(8);
                // Each post's picture is fetched and decoded here, off the
                // interface's thread; a post whose picture cannot be had is shown
                // without one.
                let http = catalog.http();
                let dir = app.dirs.cache.join("screenshots");
                news.into_iter()
                    .map(|(from, one)| {
                        let picture = (!one.picture.is_empty())
                            .then(|| {
                                crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, &one.picture).ok().flatten()
                            })
                            .flatten()
                            .and_then(|path| decode_screenshot(&path));
                        (from, one, picture)
                    })
                    .collect::<Vec<_>>()
            },
            move |app, ui, news| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                // Kept for a while, for when the page is opened again (the last 12).
                {
                    let mut kept = app.news_kept.lock().unwrap();
                    kept.retain(|(known, _)| *known != key);
                    kept.push_back((key.clone(), news.clone()));
                    while kept.len() > 12 {
                        kept.pop_front();
                    }
                }
                let rows = news_rows(news);
                ui.global::<Store>().set_news(ModelRc::new(VecModel::from(rows)));
            },
        );
    }

    /// Watch the video of a news post: a clip on Steam's own servers plays in the
    /// store's window; a YouTube video is opened on YouTube (on a TV, in Crumpet
    /// Browser), which alone may play it.
    pub fn watch_news(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let Some(post) = usize::try_from(index).ok().and_then(|at| ui.global::<Store>().get_news().row_data(at)) else {
            return;
        };
        let url = post.watch.to_string();
        if url.is_empty() {
            return;
        }
        if post.watch_here && crumpet_fetch::source::steam::clan_file(&url).is_some() {
            #[cfg(not(target_os = "android"))]
            if !self.state().settings.no_openh264 {
                return self.play_inside(ui, &url);
            }
            if let Err(e) = self.play_outside(&url) {
                self.toast(ui, &format!("Couldn't play the video: {e}"), true);
            }
            return;
        }
        self.open_address(ui, &url);
    }

    /// A game's or an app's add-ons, and for an add-on what it is for. Extra: without an
    /// answer the page has neither.
    pub(crate) fn load_add_ons(self: &Arc<Self>) {
        let Some(id) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.id.clone()) else { return };
        self.load_made_for_it(id.clone());
        let known = crumpet_fetch_install::community::is_one(&id);
        if !known && !has_add_ons(id.source) {
            return;
        }
        // Flathub's are not sold, and are for apps as much as for games: the page
        // words them so. (An extension is always an app's.)
        let of_apps = matches!(id.source, SourceKind::Flathub | SourceKind::Extensions);
        let shown = id.to_string();
        self.job(
            move |app| {
                let catalog = app.catalog();
                let game = catalog.add_on_to(&id);
                // (A game that no store here put on the device is in no list of installed
                // apps: World of Warcraft.)
                let platform = app.platform.read().unwrap().clone();
                let here = known
                    && game
                        .as_ref()
                        .is_some_and(|game| crumpet_fetch_install::addons::is_here(&app.dirs, &platform, &game.id));
                (catalog.add_ons(&id), game, here)
            },
            move |app, ui, (add_ons, game, here): (Vec<AppSummary>, Option<AppSummary>, bool)| {
                let store = ui.global::<Store>();
                if store.get_app().id != shown.as_str() {
                    return;
                }
                // One the account already has says so where its price would be.
                let mut cards: Vec<AppCard> = add_ons.iter().map(|a| app.card(a)).collect();
                for (card, add_on) in cards.iter_mut().zip(&add_ons) {
                    if !card.installed && app.owns(&add_on.id) {
                        card.price = crate::l("Yours");
                    }
                }
                store.set_add_ons(ModelRc::new(VecModel::from(cards)));
                store.set_add_ons_free(of_apps);
                if let Some(mut card) = game.and_then(|game| app.cards(&[game]).iter().next()) {
                    card.installed |= here;
                    store.set_add_on_to(card);
                }
                app.load_pictures(ui);
            },
        );
    }

    /// What other people made for it, which takes longer to ask for: several sites, one of
    /// them for each add-on.
    fn load_made_for_it(self: &Arc<Self>, id: AppId) {
        let shown = id.to_string();
        self.job(
            move |app| app.catalog().community_add_ons(&id),
            move |app, ui, found| {
                let store = ui.global::<Store>();
                if store.get_app().id != shown.as_str() {
                    return;
                }
                let more = match (found.whole, found.more) {
                    // (Nothing to have more of. What another source had is taken away.)
                    _ if found.apps.is_empty() => SharedString::new(),
                    (false, _) => l("Not every site answered, so there may be more."),
                    (true, true) => l("There are more. Search for one by its name to find it."),
                    (true, false) => SharedString::new(),
                };
                store.set_made_for_it_more(more);
                store.set_made_for_it(app.cards(&found.apps));
                app.load_pictures(ui);
            },
        );
    }

    /// The artwork for the top of the page, after the page itself (nothing waits on
    /// it): a wide picture to fill the top (Steam's library hero, GOG's background),
    /// and a game's tall cover to stand in place
    /// of its icon. From the source the page is on, else from another source of the
    /// same app that has it. Each kept like any picture, and fetched once.
    /// What kind of thing it is, in a few words, for the top of its page (see
    /// `Catalog::tags_of`): from the source the page is on, else (a torrent, a
    /// project that says nothing of it) from another of the app's sources, the one
    /// that describes it best first. A system's package goes by that one before its
    /// own, as its name and maker do (see `as_its_app`).
    pub(crate) fn load_tags(self: &Arc<Self>, id: AppId, generation: u64) {
        let mut others: Vec<AppId> =
            self.sources_of(&id.to_string()).iter().filter_map(|(member, _)| AppId::parse(member)).collect();
        others.retain(|other| *other != id && other.source != SourceKind::Torrent);
        others.sort_by_key(|other| described(other.source));
        match described(id.source) < 2 {
            true => others.insert(0, id.clone()),
            false => others.push(id.clone()),
        }
        self.job(
            move |app| {
                let catalog = app.catalog();
                others
                    .into_iter()
                    .filter(|source| source.source != SourceKind::Torrent)
                    .map(|source| (catalog.tags_of(&source), Some(source)))
                    .find(|(tags, _)| !tags.is_empty())
                    .unwrap_or_default()
            },
            move |app, ui, (tags, from)| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                // (A tag pressed is that source's word: see `open_tag`.)
                *app.tags_from.lock().unwrap() = from.map(|from| (id.to_string(), from));
                let tags: Vec<SharedString> = tags.into_iter().map(SharedString::from).collect();
                ui.global::<Store>().set_app_tags(ModelRc::new(VecModel::from(tags)));
            },
        );
    }

    pub(crate) fn load_art(self: &Arc<Self>, id: AppId, generation: u64, window_width: u32) {
        let others: Vec<AppId> =
            self.sources_of(&id.to_string()).iter().filter_map(|(member, _)| AppId::parse(member)).collect();
        self.job(
            move |app| {
                let catalog = app.catalog();
                let http = catalog.http();
                let icons = app.dirs.cache.join("icons");
                let mut art = crumpet_fetch::model::Art::default();
                // Whether the wide picture is a store's key art, to stand behind the
                // name. (Always, now: a picture with words of its own, a GitHub
                // project's social preview, stood above it, and is its first
                // screenshot instead.)
                let mut behind = false;
                for source in std::iter::once(&id).chain(others.iter().filter(|other| **other != id)) {
                    let found = catalog.page_art(source);
                    let fetched = |url: Option<String>, kind: &str| {
                        let key = format!("{}.{kind}", crumpet_fetch::icons::app_key(source));
                        // (As it is given: `fetch_picture` takes any of Steam's pictures
                        // for its capsule, and a hero came back as the 616-wide capsule.)
                        url.and_then(|url| {
                            crumpet_fetch::icons::fetch_exactly(http.as_ref(), &icons, &key, &url, 8 * 1024 * 1024)
                                .ok()
                                .flatten()
                        })
                    };
                    // The larger one where the window is wider than the plain one can fill
                    // sharply (Steam's twice-size hero), else the plain one.
                    let large = window_width > 1600 && found.hero_large.is_some();
                    let hero = match large {
                        true => fetched(found.hero_large, "hero2x").or_else(|| fetched(found.hero.clone(), "hero")),
                        false => fetched(found.hero, "hero"),
                    };
                    if art.hero.is_none() && hero.is_some() {
                        behind = true;
                    }
                    let poster = fetched(found.poster, "poster");
                    if art.hero.is_none() {
                        art.hero = hero.map(|path| path.display().to_string());
                    }
                    if art.poster.is_none() {
                        art.poster = poster.map(|path| path.display().to_string());
                    }
                    if art.hero.is_some() && art.poster.is_some() {
                        break;
                    }
                }
                // Decoded here, off the interface's thread: the hero at up to a screen's
                // size, the cover at a size its slot is drawn at.
                let hero = art.hero.as_deref().and_then(|path| decode_hero(std::path::Path::new(path), window_width));
                let poster = art
                    .poster
                    .as_deref()
                    .and_then(|path| crate::pictures::decode_pixels(std::path::Path::new(path), 360));
                (hero, poster, behind)
            },
            move |app, ui, (hero, poster, behind)| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let store = ui.global::<Store>();
                // (The same app from another source: its picture and its cover stay, and
                // only what was missing is put in.)
                let kept = |shown: slint::Image| app.is_switch(generation) && shown.size().width > 0;
                if !kept(store.get_hero()) {
                    store.set_hero(hero.map(slint::Image::from_rgba8).unwrap_or_default());
                    store.set_hero_behind(behind);
                }
                if !kept(store.get_poster()) {
                    store.set_poster(poster.map(slint::Image::from_rgba8).unwrap_or_default());
                }
            },
        );
    }

    /// A code host's project's name as a person would say it, where one is known (a
    /// catalog's name for it, else its README's title): on its page and on its cards
    /// alike. `None` where none is known: its own name is then left as it is, not
    /// guessed at ("OBS", "yt-dlp").
    pub(crate) fn spoken_name(&self, summary: &AppSummary) -> Option<String> {
        if !summary.id.source.is_forge() {
            return None;
        }
        let known = self.spoken_names.lock().unwrap().get(&summary.id.to_string().to_lowercase()).cloned();
        known.map(|(_, name)| name).filter(|name| !name.is_empty() && *name != summary.name)
    }

    /// Note a project's name as a person would say it: `sure` 2 from a catalog's
    /// listing, 1 from its README's title, which is taken only where it is the
    /// project's name written out ("Heroic Games Launcher", not "A web browser for
    /// your TV"). A surer one is not replaced by a less sure one.
    pub(crate) fn name_spoken(&self, id: &AppId, sure: u8, name: String) {
        let squash =
            |text: &str| text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let repo = id.key.rsplit('/').next().unwrap_or(&id.key);
        if name.trim().is_empty() || name.chars().count() > 60 || sure < 2 && squash(&name) != squash(repo) {
            return;
        }
        let mut names = self.spoken_names.lock().unwrap();
        let key = id.to_string().to_lowercase();
        if names.get(&key).is_none_or(|(was, _)| *was <= sure) {
            names.insert(key, (sure, name));
        }
    }

    /// The open page's name, as a person would say it, once that is known.
    fn rename_shown(&self, store: &Store) {
        let Some(summary) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.clone()) else { return };
        let mut card = store.get_app();
        if card.id != summary.id.to_string().as_str() {
            return;
        }
        if let Some(name) = self.spoken_name(&summary) {
            if card.name != name.as_str() {
                card.name = name.into();
                store.set_app(card);
            }
        }
    }

    /// A game's page that knows of one store only (it was not opened from a search,
    /// which puts a game's stores together): ask the other stores for the game, and
    /// offer them beside the button like any other source of an app.
    pub(crate) fn load_elsewhere(self: &Arc<Self>, ui: &AppWindow) {
        let Some(summary) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.clone()) else { return };
        let id = summary.id.to_string();
        // Asked once for an app in a run, whatever was found (the catalog keeps count,
        // and what was found is kept: see `merge::remember`).
        let _ = ui;
        self.job(
            move |app| Ok((app.catalog().elsewhere(&summary), summary)),
            move |app, ui, found: crumpet_fetch::Result<(Vec<AppSummary>, AppSummary)>| {
                let Ok((others, summary)) = found else { return };
                let here = ui.global::<Store>().get_app().id == id.as_str();
                // A project's name as a catalog that lists it writes it, for people.
                if summary.id.source.is_forge() {
                    let human = |kind: SourceKind| {
                        !kind.is_forge()
                            && !matches!(
                                kind,
                                SourceKind::Aur
                                    | SourceKind::Pacman
                                    | SourceKind::Apt
                                    | SourceKind::Dnf
                                    | SourceKind::Zypper
                                    | SourceKind::Apk
                                    | SourceKind::Homebrew
                            )
                    };
                    let named = others
                        .iter()
                        .find(|other| other.id.source == SourceKind::Flathub)
                        .or_else(|| others.iter().find(|other| human(other.id.source)));
                    if let Some(other) = named {
                        app.name_spoken(&summary.id, 2, other.name.trim().to_string());
                        if here {
                            app.rename_shown(&ui.global::<Store>());
                        }
                    }
                }
                // How it is driven is the software's too: what another shop says
                // of it (a controller Steam declares, for the copy from GOG) is
                // known now, and the page's mark and checks say so.
                if here {
                    let store = ui.global::<Store>();
                    let code = crate::cards::fit_code(&summary, &app.platform.read().unwrap());
                    let mut card = store.get_app();
                    if card.fit != code {
                        card.fit = code;
                        store.set_app(card);
                        app.show_glance(&store);
                    }
                }
                if here {
                    app.show_page_plugin(&ui.global::<Store>(), &id);
                }
                // News is the software's: what the other shops say of it joins the
                // posts already shown, once all its shops are known. (Also when this
                // found none new: they may have been known another way meanwhile.)
                if here && app.sources_of(&id).len() > 1 {
                    app.load_news(app.details_generation.load(Ordering::SeqCst));
                }
                if others.is_empty() {
                    return;
                }
                if here {
                    // Another source found, where the one shown has nothing here.
                    app.lead_elsewhere_if_better(ui);
                    // One of them may be here already, and make way for this one.
                    app.say_what_makes_way(ui);
                    app.show_app_sources(ui);
                    // A game now known to be on Steam too: what its page there asks of a computer.
                    if others.iter().any(|other| other.id.source == SourceKind::Steam) {
                        app.load_needs(summary.id.clone(), app.details_generation.load(Ordering::SeqCst));
                    }
                    // Cards of it on the pages behind say so too.
                    app.refresh(ui);
                }
            },
        );
    }

    /// Look for other apps that do the same job, once the page is usable. Extra:
    /// without an answer the page has no such section.
    pub(crate) fn load_similar(self: &Arc<Self>, generation: u64) {
        let Some(summary) = self.current.lock().unwrap().details.as_ref().map(|d| d.summary.clone()) else { return };
        let id = summary.id.to_string();
        let also: Vec<AppId> = self.sources_of(&id).iter().filter_map(|(other, _)| AppId::parse(other)).collect();
        self.job(
            move |app| {
                let catalog = app.catalog();
                // Which apps have ratings comes from the ratings file: read first.
                if !app.state().settings.hide_ratings {
                    catalog.load_ratings(&app.dirs.cache);
                }
                let found = catalog.similar(&summary, &also, 6);
                (summary, found)
            },
            move |app, ui, (summary, found)| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let store = ui.global::<Store>();
                let system = app.platform.read().unwrap().os_name.clone();
                // This app first, then each of the others, by the same few facts.
                let mut this = app.weighed(&summary, &system);
                this.name = store.get_app().name;
                let weighed: Vec<Weighed> =
                    std::iter::once(this).chain(found.apps.iter().map(|other| app.weighed(other, &system))).collect();
                crate::pictures::show_similar(&store, app.cards(&found.apps));
                store.set_similar_kind(similar_kind(&found));
                store.set_similar_guessed(found.guessed);
                app.credit_similar(&store, &found.credits);
                store.set_weighed(ModelRc::new(VecModel::from(if found.apps.is_empty() {
                    Vec::new()
                } else {
                    weighed
                })));
                // The TV lists them among its other choices.
                app.show_app_sources(ui);
            },
        );
    }

    /// The few facts one app is weighed against another by, in words.
    pub(crate) fn weighed(&self, app: &AppSummary, system: &str) -> Weighed {
        let card = self.card_open(app);
        let facts = crumpet_fetch::safety::of_app(app, None, Vec::new(), system);
        let safety: Vec<String> = advice::verdict(&facts, app.id.source, &crumpet_fetch::safety::reviewer(app, system))
            .iter()
            .filter(|brief| brief.text != "Download checked") // (not shown)
            .map(|brief| crate::i18n::tr(&brief.text))
            .collect();
        let licence = app.license.as_deref().unwrap_or_default();
        let kind = advice::licence_kind(licence);
        let rating: SharedString = if card.rating.is_empty() { SharedString::new() } else { card.rating_said.clone() };
        let licence: SharedString = if kind.is_empty() { plain_licence(licence).into() } else { l(kind) };
        let safety = safety.join(", ");
        // Under its name in the list: what people think of it, what it costs, and
        // what sets its source apart.
        // (A price on sale is drawn beside it, with the usual one struck through.)
        let price = if card.was.is_empty() { card.price.as_str() } else { "" };
        let line = [rating.as_str(), price, licence.as_str(), safety.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("  ·  ");
        Weighed {
            line: line.into(),
            name: card.name.clone(),
            rating,
            price: price_to_weigh(app, &card.price),
            was: card.was.clone(),
            off: card.discount.clone(),
            licence,
            safety: safety.into(),
            source: card.source.clone(),
            used: card.headline.clone(),
        }
    }

    pub fn select_version(&self, ui: &AppWindow, index: i32) {
        {
            let mut current = self.current.lock().unwrap();
            let count = current.details.as_ref().map(|d| d.versions.len()).unwrap_or(0);
            if index < 0 || index as usize >= count || ui.global::<Store>().get_install_state() == 1 {
                return;
            }
            current.selected = Some(index as usize);
        }
        self.show_release(ui);
        self.show_safety(ui);
        self.show_safety_of_version(&ui.global::<Store>());
    }

    /// Back, from an app's page: to the page it was opened from, where it was opened
    /// from one; else out of the pages.
    pub fn details_back(self: &Arc<Self>, ui: &AppWindow) {
        let before = self.page_back.lock().unwrap().pop();
        match before {
            Some(id) => self.open_again(ui, &id),
            None => self.close_details(ui),
        }
    }

    pub fn close_details(&self, ui: &AppWindow) {
        // Out of the pages altogether (a tab, a search): the way back goes with them.
        self.page_back.lock().unwrap().clear();
        self.forget_told();
        // Invalidate any details request still in flight.
        self.details_generation.fetch_add(1, Ordering::SeqCst);
        ui.global::<Store>().set_switching_to(SharedString::new());
        ui.global::<Store>().set_switch_slow(false);
        ui.global::<Store>().set_details_open(false);
        self.stop_video(ui);
    }

    /// Add the open app to the favourites, or take it out.
    pub fn toggle_favourite(&self, ui: &AppWindow) {
        let card = ui.global::<Store>().get_app();
        if AppId::parse(card.id.as_str()).is_none() {
            return;
        }
        let favourite = Favourite {
            id: card.id.to_string(),
            name: card.name.to_string(),
            author: card.author.to_string(),
            summary: card.summary.to_string(),
            brought: false,
            adult: card.adult || self.known_adult.lock().unwrap().contains(card.id.as_str()),
        };
        let mut added = false;
        self.update_state(ui, |state| added = state.toggle_favourite(favourite));
        self.refresh(ui);
        let message = if added { "Added to favourites. Find them in your library." } else { "Removed from favourites" };
        self.toast(ui, message, false);
    }
}

impl App {
    /// Play one of the videos of the app on screen: in the store's own window where
    /// it can decode the stream, and in a player on the device where it cannot.
    pub fn play_video(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let Some(url) = usize::try_from(index).ok().and_then(|at| self.videos.lock().unwrap().get(at).cloned()) else {
            return;
        };
        // A stream in pieces is what the store's own player reads. [A plain file,
        // as Steam once gave, goes to a player outside.]
        // Switched off, Cisco's decoder is never fetched: another player has it.
        #[cfg(not(target_os = "android"))]
        if url.split('?').next().is_some_and(|path| path.ends_with(".m3u8")) && !self.state().settings.no_openh264 {
            return self.play_inside(ui, &url);
        }
        if let Err(e) = self.play_outside(&url) {
            self.toast(ui, &format!("Couldn't play the video: {e}"), true);
        }
    }

    /// Hand a video to a video player on the device, or to the browser where there
    /// is none.
    pub(crate) fn play_outside(&self, url: &str) -> crumpet_fetch::Result<()> {
        // (Under the names their packages give them, and the ones Flatpak does.)
        const PLAYERS: [&str; 8] = [
            "mpv",       // (not shown)
            "vlc",       // (not shown)
            "celluloid", // (not shown)
            "totem",     // (not shown)
            "io.mpv.Mpv",
            "org.videolan.VLC",
            "io.github.celluloid_player.Celluloid",
            "org.gnome.Totem",
        ];
        match PLAYERS.iter().find_map(|name| on_path(name)) {
            Some(player) => (self.runner)(&player, &[url.to_string()]),
            None => (self.browser)(url),
        }
    }

    /// Stop the video and put the player away. [Nothing to stop on Android, where
    /// videos are played outside the store.]
    #[cfg(target_os = "android")]
    pub fn stop_video(&self, _ui: &AppWindow) {}
}

/// How little a source describes an app: a store's or a catalog's own entry (0)
/// before a project page (1), and both before a system's package (2), whose
/// repository knows little of it (pacman's named "extra" as its maker, and gives it
/// no kind of thing).
fn described(kind: SourceKind) -> u8 {
    match kind {
        SourceKind::Pacman
        | SourceKind::Apt
        | SourceKind::Dnf
        | SourceKind::Zypper
        | SourceKind::Apk
        | SourceKind::Aur => 2,
        SourceKind::GitHub | SourceKind::GitLab | SourceKind::Codeberg | SourceKind::Winget | SourceKind::Homebrew | SourceKind::Scoop
        // (Lists that point at a project: what the project says of itself is more.)
        | SourceKind::AppImageHub | SourceKind::DebGet | SourceKind::Obtainium | SourceKind::Sparkle => 1,
        _ => 0,
    }
}

/// What only some people ask of an app, as rows for the page's technical details:
/// Where a torrent came from, and how whoever owns it has it removed: (the site it
/// was found on, its page there, the page for removal, its label). One from the
/// Internet Archive goes to the Archive's removal page; one a site listed, to its
/// page on that site; one the person brought, to Crumpet Market's page on copyright.
fn origin_of(torrent: Option<&crumpet_fetch::torrent::Torrent>) -> (String, String, String, String) {
    let archived = torrent.is_some_and(|torrent| !torrent.rights.is_empty());
    // A maker's own torrent is its download: its own page about its torrents, and
    // nobody else's to have removed.
    if let Some(torrent) = torrent.filter(|torrent| !torrent.official.is_empty()) {
        return (torrent.official.clone(), torrent.page.clone(), String::new(), String::new());
    }
    let site = torrent.map(|torrent| torrent.site.clone()).unwrap_or_default();
    let page = torrent.map(|torrent| torrent.page.clone()).unwrap_or_default();
    if archived {
        let site = if site.is_empty() { "Internet Archive".to_string() } else { site }; // (not shown)
        return (
            site,
            page,
            crumpet_fetch::archive::REMOVAL.to_string(),
            l("The Internet Archive's removal page").to_string(),
        );
    }
    if !site.is_empty() && !page.is_empty() {
        let label = l(format!("Ask {site}, on its page")).to_string();
        return (site, page.clone(), page, label);
    }
    (site, page, crate::device::COPYRIGHT.to_string(), l("Crumpet Market's page on copyright").to_string())
}

/// the exact version and licence, the file and its checksum, where it is filed.
fn technical(
    summary: &AppSummary,
    release: Option<&crumpet_fetch::model::ResolvedRelease>,
    store: &Store,
    recipe: Option<String>,
) -> Vec<Detail> {
    let mut rows = Vec::new();
    let card = store.get_app();
    let unrated = card.rating.is_empty();
    let handed_over = store.get_options().row_data(0).is_some_and(|option| option.handover);
    let mut row = |name: &str, value: String, copy: bool| {
        if !value.is_empty() {
            // (What the facts beside it on a TV say in the same words.)
            let said = match name {
                "Version" | "Downloads" => true,
                // (Where its rating is not said in its place.)
                "Popularity" => unrated,
                // (Not of what a store installs itself.)
                "Kind of file" => !handed_over,
                _ => false,
            };
            rows.push(Detail { name: l(name), value: value.into(), copy, url: SharedString::new(), said });
        }
    };
    let version = release.map(|r| r.version.clone()).filter(|_| !card.version.is_empty()).unwrap_or_default();
    row("Version", version, false);
    row("Exact licence", plain_licence(summary.license.as_deref().unwrap_or_default()), false);
    if let Some(option) = release.and_then(|r| r.options.first()) {
        row("Kind of file", option.label(), false);
        // A package is known by its name, said below; a file by what it is called.
        if option.asset.name != summary.id.key {
            row("File", option.asset.name.clone(), false);
        }
        let digest = option.asset.digest.clone().unwrap_or_default();
        match digest.strip_prefix("sha512:") {
            Some(sum) => row("Checksum (SHA-512)", sum.to_string(), true),
            None => row("Checksum (SHA-256)", digest.strip_prefix("sha256:").unwrap_or(&digest).to_string(), true),
        }
    }
    // (A website's, or an app's from its makers' site, is the address it comes from.)
    let origin = match summary.id.source {
        SourceKind::Web | SourceKind::Recipe => "Comes from",
        _ => "Repository",
    };
    row(origin, summary.origin.clone().unwrap_or_default(), false);
    row("Downloads", [card.downloads.as_str(), card.downloads_note.as_str()].join(" ").trim().to_string(), false);
    row("Popularity", card.popularity.to_string(), false);
    row("Known to Crumpet Market as", summary.id.to_string(), true);
    // The recipe it is fetched by, to read exactly what it does, on GitHub. (None where
    // the person's own recipe is followed: that is a file of theirs.)
    if summary.id.source == SourceKind::Recipe {
        if let Some(page) = recipe {
            let shown = format!("github.com/OnCrumpet/Crumpet-Fetch-Recipes/…/{}.json", summary.id.key); // (not shown)
            rows.push(Detail { name: l("Recipe"), value: shown.into(), copy: false, url: page.into(), said: false });
        }
    }
    rows
}

/// The line over the apps like this one: the kind of app they all are, or whose lists
/// they were picked with.
fn similar_kind(found: &crumpet_fetch::similar::Similar) -> SharedString {
    let names: Vec<&str> = found.credits.iter().map(|credit| credit.source.as_str()).collect();
    match names.is_empty() {
        true => l(found.group.as_str()),
        false => crate::i18n::tr("With picks from {}").replacen("{}", &names.join(", "), 1).into(),
    }
}

/// Do these two addresses lead to one page? (A last slash, "www." and ".git" aside.)
pub(crate) fn same_page(a: &str, b: &str) -> bool {
    let bare = |url: &str| {
        let url = url.trim().to_ascii_lowercase();
        let url = url.strip_prefix("https://").or(url.strip_prefix("http://")).unwrap_or(&url);
        let url = url.strip_prefix("www.").unwrap_or(url).trim_end_matches('/');
        url.strip_suffix(".git").unwrap_or(url).to_string()
    };
    !a.trim().is_empty() && bare(a) == bare(b)
}

/// A program by this name among the folders the system looks for programs in.
fn on_path(program: &str) -> Option<PathBuf> {
    let folders = std::env::var_os("PATH")?;
    std::env::split_paths(&folders).map(|folder| folder.join(program)).find(|path| path.is_file())
}

/// Are its ratings and the like on pages that are not read here (`Store.details-elsewhere`)?
pub(crate) fn details_elsewhere(source: SourceKind) -> bool {
    matches!(source, SourceKind::GooglePlay | SourceKind::Amazon | SourceKind::XboxCloud)
}

/// What an app costs, beside others: `shown` is what its card says. No price at a source that
/// sells nothing means that it costs nothing. (A shop that names none has not said so: a game
/// that comes only with a membership.)
fn price_to_weigh(app: &AppSummary, shown: &SharedString) -> SharedString {
    match shown.is_empty() && crumpet_fetch::refine::cost(app) == Some(0) {
        true => l("Free"),
        false => shown.clone(),
    }
}

/// The version of an app that is in the library, for its page: "installed" where what was
/// noted down is no version, and empty where it is not there.
pub(crate) fn version_on_page(entry: Option<&crate::state::InstalledApp>) -> SharedString {
    match entry {
        Some(entry) if entry.without_updates() => "installed".into(), // (not shown)
        Some(entry) => entry.version.as_str().into(),
        None => SharedString::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shop_that_names_no_price_is_not_said_to_give_the_app_away() {
        let price = |id: &str, shown: &str| {
            let mut app = AppSummary::new(AppId::parse(id).unwrap(), "Tidewater");
            app.price = Some(shown.to_string()).filter(|shown| !shown.is_empty());
            price_to_weigh(&app, &shown.into()).to_string()
        };
        // Microsoft's Store has some games for those with a membership only.
        for shop in ["msstore:9AAAAAAAAAA1", "play:org.example.tide", "amazon:tide-1", "steam:1"] {
            assert_eq!(price(shop, ""), "", "{shop}");
        }
        for given_away in ["flathub:org.example.Tide", "github:example/tide", "web:tide.example"] {
            assert_eq!(price(given_away, ""), "Free", "{given_away}");
        }
        assert_eq!(price("msstore:9AAAAAAAAAA1", "$4.99"), "$4.99");
    }

    #[test]
    fn what_stands_in_for_a_version_is_not_shown_as_one() {
        let version = |id: &str, said: &str| crate::cards::version_known(&AppId::parse(id).unwrap(), said).to_string();
        assert_eq!(version("play:org.example.tide", "latest"), "");
        assert_eq!(version("github:example/tide", "v1.2"), "v1.2");
        let torrent = "torrent:0123456789abcdef0123456789abcdef01234567";
        assert_eq!(version(torrent, "01234567"), "");
        assert_eq!(version(torrent, "1.2"), "1.2");
    }
}
