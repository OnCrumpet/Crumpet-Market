//! Searching and browsing a category.

use crate::settings::Change;
use crate::text::{counted, l, plural};
use crate::{i18n, App, AppWindow, Shell, Store};
use crumpet_fetch::catalog::SearchOutcome;
use crumpet_fetch::model::{AppId, AppSummary};
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl App {
    /// Out of a search and back to Home: the box is emptied and the results put away,
    /// so Home shows the store again and not what was last looked for.
    /// Browse one category in full. `name` is its title as shown, or nothing to go
    /// back to every category; `as_page` gives it the page to itself, as on a TV.
    pub fn browse_category(self: &Arc<Self>, ui: &AppWindow, name: &str, as_page: bool) {
        let store = ui.global::<Store>();
        let mut titles: Vec<String> = self.catalog().categories();
        titles.extend(self.catalog().featured().into_iter().map(|row| row.title));
        titles.extend(self.collections.lock().unwrap().iter().map(|row| row.title.clone()));
        titles.extend(crumpet_fetch::categories::GAME_KINDS.iter().map(|kind| kind.title.to_string()));
        let Some(title) = titles.into_iter().find(|title| title == name || i18n::tr(title) == name) else {
            *self.browsing.lock().unwrap() = None;
            return self.refresh(ui);
        };
        let had_a_page = self.browsing_page.swap(as_page, Ordering::SeqCst);
        if self.browsing.lock().unwrap().as_ref().is_some_and(|(now, _)| *now == title) && !as_page && !had_a_page {
            return;
        }
        if as_page {
            self.close_details(ui);
            store.set_query(SharedString::new());
            store.set_page(1);
        }
        self.fetch_category(ui, title, as_page);
    }

    /// Ask for everything in a category, which leaves the person where they are.
    fn fetch_category(self: &Arc<Self>, ui: &AppWindow, title: String, as_page: bool) {
        let store = ui.global::<Store>();
        *self.browsing.lock().unwrap() = Some((title.clone(), Vec::new()));
        self.browsing_lists.lock().unwrap().clear();
        if as_page {
            // A search still under way has nowhere to show its answer any more.
            self.search_generation.fetch_add(1, Ordering::SeqCst);
            *self.results.lock().unwrap() = (String::new(), Vec::new());
            store.set_results(ModelRc::default());
            // (A search that found nothing before this is over.)
            store.set_searched(false);
            store.set_searching(true);
        }
        self.refresh(ui);
        let generation = self.search_generation.load(Ordering::SeqCst);
        // (Asked again since, with other settings, the earlier answer may be the later to come.)
        let asked = self.browsing_asked.fetch_add(1, Ordering::SeqCst) + 1;
        self.job(
            move |app| (app.catalog().category_lists(&title, 200), title),
            move |app, ui, (lists, title)| {
                let apps = crumpet_fetch::catalog::Catalog::in_turn(lists.clone(), 200);
                // Only if this is still the category that is wanted, and no search has
                // begun since: a search's results are not to be overwritten by it.
                let mut browsing = app.browsing.lock().unwrap();
                let searched = app.search_generation.load(Ordering::SeqCst) != generation;
                let last = app.browsing_asked.load(Ordering::SeqCst) == asked;
                let wanted = last && browsing.as_ref().is_some_and(|(now, _)| *now == title) && !searched;
                // On a computer or a phone the category fills the search page as a
                // search's results do; a TV lays it out in rows of its own.
                let store = ui.global::<Store>();
                let listed = wanted && as_page && store.get_shell() != crate::Shell::Tv;
                if listed {
                    store.set_searched(true);
                    store.set_search_note(l(format!(
                        "What Crumpet Market has under {}: {}.",
                        i18n::tr(&title),
                        plural(tiles("", &apps), "app")
                    )));
                    *app.results.lock().unwrap() = (String::new(), apps.clone());
                }
                if wanted {
                    *browsing = Some((title, apps));
                    *app.browsing_lists.lock().unwrap() = lists;
                }
                drop(browsing);
                if wanted {
                    if as_page {
                        ui.global::<Store>().set_searching(false);
                    }
                    app.refresh(ui);
                }
            },
        );
    }

    /// Browse one source by itself ("" to stop): what it puts forward fills the
    /// search page, and a search from then on shows what that source has. A source
    /// with nothing to put forward (it can only be searched) says so.
    pub fn browse_source(self: &Arc<Self>, ui: &AppWindow, name: &str) {
        let store = ui.global::<Store>();
        let kind = crate::settings::source_named(name).filter(|kind| self.catalog().active_sources().contains(kind));
        *self.pinned.lock().unwrap() = kind;
        *self.kind_filter.lock().unwrap() = None;
        *self.result_filter.lock().unwrap() = kind;
        *self.browsing.lock().unwrap() = None;
        let generation = self.search_generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.close_details(ui);
        *self.results.lock().unwrap() = (String::new(), Vec::new());
        store.set_query(SharedString::new());
        store.set_results(ModelRc::default());
        store.set_search_error(SharedString::new());
        store.set_search_note(SharedString::new());
        store.set_page(1);
        let Some(kind) = kind else {
            // (All of them again: what is searched for next is no longer Plugins' one source.)
            store.set_from_plugins(false);
            store.set_searched(false);
            store.set_searching(false);
            return self.refresh(ui);
        };
        store.set_searching(true);
        self.refresh(ui);
        self.job(
            move |app| app.catalog().browse_or_why(kind, 60),
            move |app, ui, apps| {
                // Only if this is still the source that is wanted, and nothing was searched meanwhile.
                let store = ui.global::<Store>();
                let since = app.search_generation.load(Ordering::SeqCst) != generation;
                if since || *app.pinned.lock().unwrap() != Some(kind) || !store.get_query().is_empty() {
                    return;
                }
                store.set_searching(false);
                let (apps, failed) = match apps {
                    Ok(apps) => (apps, None),
                    Err(why) => (Vec::new(), Some(why)),
                };
                store.set_searched(!apps.is_empty() || failed.is_some());
                if let Some(why) = failed {
                    store.set_search_error(l(why));
                    *app.results.lock().unwrap() = (String::new(), apps);
                    return app.refresh(ui);
                }
                store.set_search_note(l(match apps.len() {
                    0 => format!(
                        "{} has no list of its own to browse. Search, and only what it has is shown.",
                        kind.label()
                    ),
                    n => format!(
                        "What {} puts forward: {}. Search, and only what it has is shown.",
                        kind.label(),
                        plural(n, "app")
                    ),
                }));
                *app.results.lock().unwrap() = (String::new(), apps);
                app.refresh(ui);
            },
        );
    }

    /// Go to one of the store's own pages from wherever it is: a later start asked for it
    /// (`--page`, as from a TV's home screen). Not while a question is being asked or the
    /// system's password typed: that is answered first, and the window is shown with it.
    pub fn go_to_page(self: &Arc<Self>, ui: &AppWindow, page: i32) {
        let store = ui.global::<Store>();
        if store.get_gate() != 0 || store.get_password_ask() {
            return;
        }
        store.set_picker_open(false);
        store.set_system_log_open(false);
        if store.get_shell() == Shell::Tv {
            // The TV's page knows where its remote is and what lies open over it: it goes
            // there itself, as when the entry in its bar is pressed.
            store.set_sent_to(page);
            store.set_times_sent(store.get_times_sent() + 1);
            return;
        }
        if page == 0 {
            // Home is Home: a search that was open is put away.
            return self.leave_search(ui);
        }
        if page == crate::tips::PAGE {
            return self.open_tips(ui);
        }
        if page == crate::categories::PAGE {
            return self.show_categories(ui);
        }
        self.close_details(ui);
        // As pressed in the bar: Settings opens on General, and the way back from the
        // device's page is to Settings, which lists it.
        match page {
            3 => store.set_settings_section(0),
            crate::plugins::PAGE => self.show_plugins_view(ui, crate::plugins::view::YOURS),
            4 => store.set_system_from(3),
            _ => {}
        }
        store.set_page(page);
    }

    /// What was searched for, or the source that was looked through, is put away.
    pub(crate) fn forget_search(&self, store: &Store) {
        *self.browsing.lock().unwrap() = None;
        *self.pinned.lock().unwrap() = None;
        // A search still under way has nowhere to show its answer.
        self.search_generation.fetch_add(1, Ordering::SeqCst);
        *self.kind_filter.lock().unwrap() = None;
        *self.result_filter.lock().unwrap() = None;
        *self.results.lock().unwrap() = (String::new(), Vec::new());
        store.set_query(SharedString::new());
        store.set_searching(false);
        store.set_searched(false);
        store.set_search_note(SharedString::new());
        store.set_search_error(SharedString::new());
        store.set_results(ModelRc::default());
        store.set_from_plugins(false);
    }

    pub fn leave_search(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        // A row that was shown in full there is so again, with what was fetched of it: Home by
        // itself has only the first few. (A TV gives a category a page, and no row of Home.)
        let row = store.get_category();
        let in_full = !row.is_empty() && store.get_shell() != crate::Shell::Tv;
        let kept = self.browsing.lock().unwrap().clone().filter(|(title, apps)| {
            in_full && i18n::tr(title) == row.as_str() && !apps.is_empty() && !self.browsing_page.load(Ordering::SeqCst)
        });
        self.forget_search(&store);
        self.close_details(ui);
        store.set_page(0);
        if in_full && kept.is_none() {
            return self.browse_category(ui, &row, false);
        }
        *self.browsing.lock().unwrap() = kept;
        self.refresh(ui);
    }

    /// What may be shown has changed: what the search page holds may no longer be. Whoever is
    /// looking at it gets it fetched again; from anywhere else, it is put away. (So are a
    /// tag's games in any case: they are not asked for without the game it was pressed at.)
    pub(crate) fn found_again(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let browsing = self.browsing.lock().unwrap().clone();
        let category = browsing.clone().filter(|_| self.browsing_page.load(Ordering::SeqCst)).map(|(title, _)| title);
        let source = *self.pinned.lock().unwrap();
        let (looked_for, found) = {
            let results = self.results.lock().unwrap();
            (results.0.clone(), !results.1.is_empty())
        };
        let searched = store.get_searching() || store.get_searched() || found;
        if !searched && category.is_none() && source.is_none() {
            return;
        }
        if store.get_page() == 1 {
            if let Some(title) = category {
                return self.fetch_category(ui, title, true);
            }
            // (What was looked for, not what has been typed since.)
            let query = if looked_for.is_empty() { store.get_query().trim().to_string() } else { looked_for };
            if searched && !query.is_empty() {
                return self.look_for(ui, query);
            }
            if let Some(kind) = source {
                return self.browse_source(ui, kind.prefix());
            }
        }
        self.forget_search(&store);
        // (A row of Home shown in full is Home's.)
        *self.browsing.lock().unwrap() = browsing.filter(|_| category.is_none());
    }

    /// A tag was pressed on the page (or the banner) of the app `of`: the games the stores
    /// file under it, the best first (see `crumpet_fetch::tagged`). They fill the search
    /// page as a category does. Where it is no kind of game, or no store that is on
    /// knows it, the word is searched for, as if it had been typed.
    pub fn open_tag(self: &Arc<Self>, ui: &AppWindow, tag: &str, of: &str) {
        let tag = tag.trim().to_string();
        // A torrent's or a package's page can show the tags of another source of the app:
        // either may know that it is a game.
        let from = self.tags_from.lock().unwrap().clone();
        let from = from.filter(|(page, _)| page.eq_ignore_ascii_case(of)).map(|(_, from)| from);
        let of: Vec<AppId> = AppId::parse(of).into_iter().chain(from).collect();
        if tag.is_empty() || of.is_empty() {
            return self.search(ui, &tag);
        }
        let store = ui.global::<Store>();
        *self.kind_filter.lock().unwrap() = None;
        *self.result_filter.lock().unwrap() = None;
        *self.browsing.lock().unwrap() = None;
        let pinned = self.pinned.lock().unwrap().take();
        // Whatever was being searched for has nowhere to show its answer any more.
        let generation = self.search_generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.close_details(ui);
        *self.results.lock().unwrap() = (String::new(), Vec::new());
        store.set_query(SharedString::new());
        store.set_results(ModelRc::default());
        store.set_tv_rows(ModelRc::default());
        store.set_results_held(false);
        store.set_search_note(SharedString::new());
        store.set_search_error(SharedString::new());
        store.set_page(1);
        store.set_searching(true);
        self.job(
            move |app| (app.catalog().tagged(&tag, &of, 60), tag),
            move |app, ui, (found, tag)| {
                // Only if this is still what is wanted: no search, source or category since.
                if app.search_generation.load(Ordering::SeqCst) == generation && app.browsing.lock().unwrap().is_none()
                {
                    app.show_tagged(ui, &tag, found, pinned);
                }
            },
        );
    }

    /// What was found for a tag, or a search for the word where that is nothing: in the
    /// one source that was being browsed (`pinned`), if any.
    pub fn show_tagged(
        self: &Arc<Self>,
        ui: &AppWindow,
        tag: &str,
        found: Option<Vec<crumpet_fetch::model::AppSummary>>,
        pinned: Option<crumpet_fetch::model::SourceKind>,
    ) {
        let store = ui.global::<Store>();
        store.set_searching(false);
        // A TV shows results in the same rows as its home page: whoever has gone back
        // there keeps that.
        if store.get_shell() == Shell::Tv && store.get_page() == 0 {
            store.set_searched(false);
            return self.refresh(ui);
        }
        let Some(apps) = found else {
            // (Plugins, where they may be by now, has let go of the source.)
            let pinned = pinned.filter(|_| store.get_page() != crate::plugins::PAGE);
            *self.pinned.lock().unwrap() = pinned;
            // A search goes to its own page, and closes what is open. Somebody who has gone
            // on to something else meanwhile is left there, and finds the results later.
            if store.get_page() != 1 || store.get_details_open() {
                *self.result_filter.lock().unwrap() = pinned;
                return self.look_for(ui, tag.to_string());
            }
            return self.search(ui, tag);
        };
        store.set_searched(true);
        store.set_search_note(l(format!("Games tagged “{tag}”, the best first.")));
        *self.results.lock().unwrap() = (String::new(), apps);
        self.refresh(ui);
    }

    pub fn search(self: &Arc<Self>, ui: &AppWindow, query: &str) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }
        // A pasted link or owner/repo goes straight to that app.
        // A new search starts unfiltered, unless one source is being browsed.
        *self.kind_filter.lock().unwrap() = None;
        *self.result_filter.lock().unwrap() = *self.pinned.lock().unwrap();
        // A `.torrent` file, by where it is or by its address: read, then shown.
        if crate::torrents::names_a_file(&query) {
            return self.open_torrent_file(ui, &query);
        }
        // A Flathub app's `.flatpakref` (its website's Install button gives one): its page.
        let flatpakref =
            query.to_lowercase().ends_with(".flatpakref") && (!query.contains("://") || query.starts_with("file://"));
        if flatpakref {
            // (Such a file is a few lines: anything large by that name is not read.)
            let path = crumpet_fetch::torrent::local_path(&query);
            let small = std::fs::metadata(&path).is_ok_and(|file| file.is_file() && file.len() <= 64 * 1024);
            let app = small
                .then(|| std::fs::read_to_string(&path).ok())
                .flatten()
                .and_then(|text| crumpet_fetch::source::flathub::app_of_flatpakref(&text));
            return match app {
                Some(app) => self.open(ui, &format!("flathub:{app}")),
                None => self.toast(ui, "That file is not one of Flathub's apps.", true),
            };
        }
        // A Flatpak store's own file, here or at its address: what it would add, and
        // whether to.
        let lower = query.to_lowercase();
        if lower.ends_with(".flatpakrepo") {
            let here = !query.contains("://") || lower.starts_with("file://");
            let asked = if here { Change::OpenStore(query) } else { Change::AddStore(query) };
            return self.request_setting(ui, asked);
        }
        if let Some(id) = AppId::from_user_input(&query) {
            // A link opens even when its source is switched off: the person asked for it.
            // (Not where there is no page for what it has yet.)
            let not_yet = crate::not_yet::is(id.source, self.platform.read().unwrap().os);
            if !not_yet && self.catalog().available_sources().contains(&id.source) {
                self.open(ui, &id.to_string());
                return;
            }
        }
        let store = ui.global::<Store>();
        if query.chars().count() < 2 {
            store.set_page(1);
            *self.search_absent.lock().unwrap() = None;
            store.set_search_note(l("Type at least two characters."));
            // (A TV's rows are not the same there as on its home page.)
            self.refresh(ui);
            return;
        }
        self.close_details(ui);
        store.set_page(1);
        self.look_for(ui, query);
    }

    /// The search itself, which leaves the person where they are: its results wait on
    /// the search page.
    fn look_for(self: &Arc<Self>, ui: &AppWindow, query: String) {
        let store = ui.global::<Store>();
        // What is found is not the category's whose page this was: its picture goes at once.
        self.browsing_page.store(false, Ordering::SeqCst);
        store.set_browsed(crate::AppCard::default());
        store.set_game_kinds(ModelRc::default());
        store.set_searching(true);
        // What was on screen before (the home page's rows) goes now: the search page
        // waits, with its own animation, until the results come.
        // (Put away here too, or the next redraw, which a picture arriving asks for, would
        // bring the last search's results back.)
        *self.results.lock().unwrap() = (String::new(), Vec::new());
        store.set_results(ModelRc::default());
        store.set_tv_rows(ModelRc::default());
        store.set_results_held(false);
        store.set_search_note(SharedString::new());
        store.set_search_error(SharedString::new());
        self.update_state(ui, |state| state.add_search(&query));
        let generation = self.search_generation.fetch_add(1, Ordering::SeqCst) + 1;
        *self.late_results.lock().unwrap() = (generation, Vec::new());
        let work_query = query.clone();
        let shown_query = query.clone();
        // What the sources that answered first found is shown while the rest are
        // asked: the results grow, under "Searching…", until the last has answered.
        let me = self.clone();
        let (weak, inline) = (self.ui.clone(), self.inline);
        let partial_query = query.clone();
        self.job(
            move |app| {
                let so_far = move |outcome: SearchOutcome| {
                    let (me, query) = (me.clone(), partial_query.clone());
                    let show = move |ui: AppWindow| {
                        if me.search_generation.load(Ordering::SeqCst) == generation {
                            me.show_search(&ui, &query, &outcome, true);
                        }
                    };
                    if inline {
                        if let Some(ui) = weak.upgrade() {
                            show(ui);
                        }
                    } else {
                        let weak = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = weak.upgrade() {
                                show(ui);
                            }
                        });
                    }
                };
                app.catalog().search_with(&work_query, &so_far)
            },
            move |app, ui, outcome| {
                if app.search_generation.load(Ordering::SeqCst) == generation {
                    app.show_search(ui, &shown_query, &outcome, false);
                }
            },
        );
        // The person's torrent search plugins are asked apart, each by itself: a
        // plugin can be slow, and what the rest found does not wait for it. Its
        // results join the page when they come.
        // None of them in Family mode: no torrent site, nor the Internet Archive,
        // says what is for adults, and what they find is not filtered as the
        // sources' own results are.
        let settings = self.state().settings;
        let long_enough = query.chars().count() >= 3 && !settings.family_mode;
        let plugins = if long_enough { self.catalog().torrent_plugins() } else { Vec::new() };
        // The person's qBittorrent searches too, with the plugins installed in it.
        let qbittorrent = self.qbittorrent().filter(|_| long_enough);
        let torrents_on = self.catalog().available_sources().contains(&crumpet_fetch::model::SourceKind::Torrent)
            && !settings.disabled_sources.iter().any(|name| name == "torrent"); // (not shown)
        let qbittorrent = qbittorrent.filter(|_| torrents_on);
        // And so does the person's Prowlarr or Jackett, with the sites set up in it.
        let indexers = self.indexers().filter(|_| torrents_on && long_enough);
        // And the Internet Archive, unless the person switched that off.
        let archive = (!settings.archive_off && torrents_on && long_enough).then_some(settings.archive_unstated);
        // And the torrents a system's makers publish of their own downloads, where
        // the search names one ("debian"): also in Family mode, since each is its
        // maker's download by another road, not something a site lists.
        let official = torrents_on && !crumpet_fetch::official::named_in(&query, self.catalog().official).is_empty();
        let asked = plugins.len()
            + usize::from(official)
            + usize::from(qbittorrent.is_some())
            + usize::from(indexers.is_some())
            + usize::from(archive.is_some());
        self.plugins_asked.store(asked, Ordering::SeqCst);
        if let Some(unstated) = archive {
            let (asked, shown) = (query.clone(), query.clone());
            self.job(
                move |app| {
                    let http = app.catalog().http();
                    let found = crumpet_fetch::archive::search(http.as_ref(), &asked, unstated).unwrap_or_default();
                    crumpet_fetch::source::torrent::archive_as_apps(&found, 20)
                },
                move |app, ui, found| {
                    if app.search_generation.load(Ordering::SeqCst) == generation {
                        app.add_late_results(ui, &shown, found);
                    }
                },
            );
        }
        if official {
            let (asked, shown) = (query.clone(), query.clone());
            self.job(
                move |app| app.catalog().search_official(&asked, &app.dirs.cache.join("official-torrents")),
                move |app, ui, found| {
                    if app.search_generation.load(Ordering::SeqCst) == generation {
                        app.add_late_results(ui, &shown, found);
                    }
                },
            );
        }
        if let Some((connection, kind)) = indexers {
            let (asked, shown) = (query.clone(), query.clone());
            self.job(
                move |app| {
                    let http = app.catalog().http();
                    let found =
                        crumpet_fetch::indexers::search(http.as_ref(), &connection, kind, &asked).unwrap_or_default();
                    crumpet_fetch::source::torrent::found_by_site_as_apps(&found, 20)
                },
                move |app, ui, found| {
                    if app.search_generation.load(Ordering::SeqCst) == generation {
                        app.add_late_results(ui, &shown, found);
                    }
                },
            );
        }
        if let Some(connection) = qbittorrent {
            let (asked, shown) = (query.clone(), query.clone());
            self.job(
                move |app| {
                    let http = app.catalog().http();
                    let found = crumpet_fetch_install::qbittorrent::sign_in(http.as_ref(), &connection)
                        .and_then(|session| session.search(&asked, std::time::Duration::from_secs(20)))
                        .unwrap_or_default();
                    crumpet_fetch::source::torrent::found_by_site_as_apps(&found, 20)
                },
                move |app, ui, found| {
                    if app.search_generation.load(Ordering::SeqCst) == generation {
                        app.add_late_results(ui, &shown, found);
                    }
                },
            );
        }
        for plugin in plugins {
            let (asked, shown) = (query.clone(), query.clone());
            self.job(
                move |app| app.catalog().search_torrents_with(&plugin, &asked),
                move |app, ui, found| {
                    if app.search_generation.load(Ordering::SeqCst) == generation {
                        app.add_late_results(ui, &shown, found);
                    }
                },
            );
        }
    }

    /// What a torrent search plugin found, arriving after the rest: added to the
    /// results, at their end, if the page is still showing that search.
    pub fn add_late_results(&self, ui: &AppWindow, query: &str, found: Vec<crumpet_fetch::model::AppSummary>) {
        let store = ui.global::<Store>();
        // (Counted down on the interface's own thread, where every answer arrives.)
        let left = self.plugins_asked.load(Ordering::SeqCst);
        self.plugins_asked.store(left.saturating_sub(1), Ordering::SeqCst);
        self.late_results.lock().unwrap().1.extend(found.iter().cloned());
        // Before the rest has come in, they wait: `show_search` puts them in then.
        let was_out = self.out_of_order();
        let held = self.results_keep_their_places(ui);
        let before = shown_now(&store);
        let shown = {
            let mut results = self.results.lock().unwrap();
            if results.0 != query || store.get_searching() {
                return;
            }
            // (In the likeliest order where that is kept apart, so that it stays whole.)
            let best = self.best_order.lock().unwrap().take();
            let mut ranked = best.map_or_else(|| results.1.clone(), |(_, best)| best);
            for app in found {
                if !ranked.iter().any(|known| known.id == app.id) {
                    ranked.push(app);
                }
            }
            self.put_in_place(&mut results, query, ranked, was_out, held);
            tiles(&results.0, &results.1)
        };
        store.set_search_note(self.search_note(query, shown));
        self.refresh(ui);
        if moved(&before, &shown_now(&store)) {
            self.results_moved(ui);
        }
    }

    /// "3 apps for “harbor”.", and how many more matched that do not work here, in the
    /// language in use: each sentence by itself, as each is known by itself.
    pub(crate) fn search_note(&self, query: &str, shown: usize) -> SharedString {
        let (meant, about, meant_first) = self.search_said.lock().unwrap().clone();
        // (Nothing is said of what comes first where that was held back, or another order was
        // chosen: see `show_search`.)
        let held = self.out_of_order() || self.result_refine.lock().unwrap().0 != 0;
        let mut note = Vec::new();
        // Under the word that the app itself is not to be had: what these are instead.
        let absent = self.absent_said().filter(|_| meant.is_none() && about.is_none());
        let instead = absent.and_then(|absent| self.beside_said(&absent));
        match (&meant, shown) {
            (_, 0) => {}
            (None, _) if instead.is_some() => note.extend(instead.map(str::to_string)),
            // The words typed found things, but none named so: what was meant leads.
            (Some(_), _) if meant_first && held => note.push(format!("{} for “{query}”.", plural(shown, "app"))),
            (Some(meant), _) if meant_first => {
                note.push(format!("{} for “{query}”, those for “{meant}” first.", plural(shown, "app")))
            }
            // The words typed found nothing, and a known name was a slip away.
            (Some(meant), _) => {
                note.push(format!("Nothing was found for “{query}”. {} for “{meant}” instead.", plural(shown, "app")))
            }
            (None, _) => note.push(format!("{} for “{query}”.", plural(shown, "app"))),
        }
        // A search that described a job: the apps kept on record for it lead.
        if let Some(kind) = about.filter(|_| shown > 0 && !held) {
            note.push(format!("The first are what Crumpet Market knows for this: {kind}."));
        }
        let hidden = self.search_hidden.load(Ordering::SeqCst) as u64;
        if hidden > 0 {
            note.push(counted(
                hidden,
                "{n} more matched but does not work on this device.",
                "{n} more matched but do not work on this device.",
            ));
        }
        // Said in every layout the same way: the note is what they all show.
        if self.plugins_asked.load(Ordering::SeqCst) > 0 {
            note.push("Still looking for torrents…".to_string());
        }
        note.iter().map(|sentence| i18n::tr(sentence)).collect::<Vec<_>>().join(" ").into()
    }

    /// Are the results of the search on screen in another order than the likeliest first,
    /// because somebody was among them when the rest came?
    pub(crate) fn out_of_order(&self) -> bool {
        let shown = self.results.lock().unwrap().0.clone();
        !shown.is_empty() && self.best_order.lock().unwrap().as_ref().is_some_and(|(query, _)| *query == shown)
    }

    /// Must what is on screen stay where it is? While somebody is among the results, or on
    /// the page of one, and after that until they choose an order or search again.
    pub(crate) fn results_keep_their_places(&self, ui: &AppWindow) -> bool {
        let store = ui.global::<Store>();
        store.get_results_held() || store.get_details_open() || self.out_of_order()
    }

    /// The person chose an order for the results: what was held in its place while they were
    /// among them is let go, also for "Best match".
    pub(crate) fn order_results(&self, ui: &AppWindow, order: i32) {
        ui.global::<Store>().set_results_held(false);
        let best = self.best_order.lock().unwrap().take();
        if let Some((query, best)) = best {
            let mut results = self.results.lock().unwrap();
            if !query.is_empty() && results.0 == query {
                results.1 = best;
            }
        }
        self.result_refine.lock().unwrap().0 = order;
        // What is said above them speaks of their order. (Only of a search's: a list that was
        // browsed to has words of its own.)
        let (query, shown) = {
            let results = self.results.lock().unwrap();
            (results.0.clone(), tiles(&results.0, &results.1))
        };
        if !query.is_empty() {
            ui.global::<Store>().set_search_note(self.search_note(&query, shown));
        }
        self.refresh(ui);
    }

    /// Take in what a search has found, `ranked` with the likeliest first. Where somebody is
    /// among the results (`held`), what is on screen keeps its place, in whichever order they
    /// had chosen, and the rest goes after it; the likeliest order is then kept beside it.
    fn put_in_place(
        &self,
        results: &mut (String, Vec<AppSummary>),
        query: &str,
        ranked: Vec<AppSummary>,
        was_out: bool,
        held: bool,
    ) {
        use crumpet_fetch::refine::{arrange, Order};
        let mut best = None;
        let mut shown = ranked.clone();
        if held && !query.is_empty() && results.0 == query {
            let order = Order::from_number(self.result_refine.lock().unwrap().0);
            let chosen = |apps: Vec<AppSummary>| arrange(apps, order, false);
            // (Held before, they are listed as they stand; else in the order chosen.)
            let now = std::mem::take(&mut results.1);
            let now = if was_out { now } else { chosen(now) };
            let ids: Vec<AppId> = now.into_iter().map(|app| app.id).collect();
            let mut placed = ranked.clone();
            in_their_places(&ids, &mut placed, |app| &app.id);
            if !placed.iter().map(|app| &app.id).eq(chosen(ranked.clone()).iter().map(|app| &app.id)) {
                best = Some((query.to_string(), ranked));
                shown = placed;
            }
        }
        *self.best_order.lock().unwrap() = best;
        *results = (query.to_string(), shown);
    }

    /// Show what a search has found so far; `more` while some sources have yet to answer.
    pub fn show_search(&self, ui: &AppWindow, query: &str, outcome: &SearchOutcome, more: bool) {
        let store = ui.global::<Store>();
        let ending = store.get_searching() && !more;
        store.set_searching(more);
        store.set_searched(true);
        // With what the torrent plugins have found so far, if they were quicker.
        let mut apps = outcome.apps.clone();
        {
            let late = self.late_results.lock().unwrap();
            if late.0 == self.search_generation.load(Ordering::SeqCst) {
                for app in &late.1 {
                    if !apps.iter().any(|known| known.id == app.id) {
                        apps.push(app.clone());
                    }
                }
            }
        }
        self.search_hidden.store(outcome.hidden, Ordering::SeqCst);
        *self.search_said.lock().unwrap() = (outcome.meant.clone(), outcome.about.clone(), outcome.meant_first);
        *self.search_absent.lock().unwrap() = outcome.absent.clone();
        store.set_search_error(l(outcome.errors.join("\n")));
        let shown = tiles(query, &apps);
        // Somebody is among the results, or on the page of one: what they see keeps its
        // place, and what came since goes after it. The likeliest came to the top at
        // every answer, and OK on Discord opened a game that had just taken its place.
        let held = self.results_keep_their_places(ui);
        let was_out = self.out_of_order();
        self.put_in_place(&mut self.results.lock().unwrap(), query, apps, was_out, held);
        store.set_search_note(self.search_note(query, shown));
        let before = shown_now(&store);
        self.refresh(ui);
        // On a desk and a phone the ways to narrow the results come in above them with the
        // last answer, and move them all. (On a TV this is for a pointer: it watches what its
        // remote is on itself.)
        let pushed = ending && !self.inline && before.iter().any(|row| !row.is_empty());
        if pushed || moved(&before, &shown_now(&store)) {
            self.results_moved(ui);
        }
    }

    /// The results are not where they were a moment ago: for as long as it takes to see
    /// that, pressing one does nothing, since it may not be the one that was meant.
    fn results_moved(&self, ui: &AppWindow) {
        ui.global::<Store>().set_results_just_moved(true);
        let latest = self.results_moves.clone();
        let this = latest.fetch_add(1, Ordering::SeqCst) + 1;
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(800), move || {
            if let Some(ui) = weak.upgrade().filter(|_| latest.load(Ordering::SeqCst) == this) {
                ui.global::<Store>().set_results_just_moved(false);
            }
        });
    }
}

/// How many tiles the results for `query` make: one an app found in several sources is shown
/// once, as the page groups them (see `refresh`), and counted once; of a game's many add-ons
/// only a few are shown where the game was not named.
pub(crate) fn tiles(query: &str, apps: &[AppSummary]) -> usize {
    let groups = crumpet_fetch::merge::group(apps.to_vec());
    crumpet_fetch::addons::under_their_games(query, groups, |group| group.members().collect()).len()
}

/// Put what is already on screen first, in the order it is shown in, and what is new after
/// it as it comes. `shown` is what tells each from the others.
pub(crate) fn in_their_places<T, K: Eq + Hash>(shown: &[K], found: &mut [T], which: impl Fn(&T) -> &K) {
    let places: HashMap<&K, usize> = shown.iter().enumerate().map(|(at, which)| (which, at)).collect();
    found.sort_by_key(|one| places.get(which(one)).copied().unwrap_or(usize::MAX));
}

/// Results with each add-on under its game (`true`), but with those that are `on_screen` where
/// they are, by any listing each stands for, and what is new after them. An add-on that then
/// no longer stands right behind its game is under none.
pub(crate) fn hold<T>(
    on_screen: &[SharedString],
    placed: Vec<(T, bool)>,
    of: impl for<'a> Fn(&'a T) -> Vec<&'a AppSummary>,
) -> Vec<(T, bool)> {
    if on_screen.is_empty() || !placed.iter().any(|(_, under)| *under) {
        return placed;
    }
    let places: HashMap<&str, usize> = on_screen.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
    let place = |one: &T| of(one).iter().filter_map(|app| places.get(app.id.to_string().as_str()).copied()).min();
    // Each with the place of its game, or its own.
    let mut game = 0;
    let mut held: Vec<(usize, usize, T)> = Vec::with_capacity(placed.len());
    for (at, (one, under)) in placed.into_iter().enumerate() {
        if !under {
            game = at;
        }
        held.push((at, game, one));
    }
    held.sort_by_key(|(_, _, one)| place(one).unwrap_or(usize::MAX));
    let mut over = usize::MAX;
    let still_under = |(at, game, one)| {
        let under = at != game && game == over;
        if !under {
            over = at;
        }
        (one, under)
    };
    held.into_iter().map(still_under).collect()
}

/// What the page of results shows, for `moved`: the results and, on a TV, the rows under
/// the first (whose own words change with the order, not its place).
fn shown_now(store: &Store) -> [Vec<SharedString>; 2] {
    let rows = match store.get_shell() {
        Shell::Tv => store.get_tv_rows().iter().skip(1).map(|row| row.title).collect(),
        // (What stands over them there, and pushes them down when it comes: see `absent`.)
        _ => vec![store.get_absent_title()],
    };
    [store.get_results().iter().map(|card| card.id).collect(), rows]
}

/// Is anything that was listed no longer where it was? What is only added after it moves
/// nothing.
fn moved(before: &[Vec<SharedString>; 2], after: &[Vec<SharedString>; 2]) -> bool {
    !before[0].is_empty() && before.iter().zip(after).any(|(before, after)| !after.starts_with(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_on_screen_keeps_its_place_and_what_is_new_comes_after_it() {
        let ranked = ["Disco", "Vesktop", "Discord", "Disc"];
        let placed = |shown: &[&'static str]| {
            let mut found = ranked;
            in_their_places(shown, &mut found, |name| name);
            found
        };
        assert_eq!(placed(&["Discord", "Vesktop", "Gone"]), ["Discord", "Vesktop", "Disco", "Disc"]);
        assert_eq!(placed(&[]), ranked, "nothing is there yet: the likeliest first");
    }

    #[test]
    fn an_add_on_that_comes_late_moves_no_result_that_is_on_screen() {
        let one = |name: &str| AppSummary::new(AppId::parse(&format!("steam:{name}")).unwrap(), name);
        let placed = || vec![(one("1"), false), (one("2"), true), (one("3"), true), (one("4"), false)];
        let held = |on_screen: &[&str]| -> Vec<(String, bool)> {
            let on_screen: Vec<SharedString> = on_screen.iter().map(|id| format!("steam:{id}").into()).collect();
            let held = hold(&on_screen, placed(), |app| vec![app]);
            held.into_iter().map(|(app, under)| (app.name, under)).collect()
        };
        let said = |all: &[(&str, bool)]| all.iter().map(|(id, under)| (id.to_string(), *under)).collect::<Vec<_>>();
        assert_eq!(held(&[]), said(&[("1", false), ("2", true), ("3", true), ("4", false)]));
        assert_eq!(held(&["1", "4"]), said(&[("1", false), ("4", false), ("2", false), ("3", false)]));
        assert_eq!(held(&["1", "2", "4"]), said(&[("1", false), ("2", true), ("4", false), ("3", false)]));
        assert_eq!(held(&["2", "4"]), said(&[("2", false), ("4", false), ("1", false), ("3", true)]));
    }

    #[test]
    fn results_have_moved_only_when_one_is_not_where_it_was() {
        let names = |names: &[&str]| [names.iter().map(|name| SharedString::from(*name)).collect(), Vec::new()];
        assert!(!moved(&names(&[]), &names(&["Discord"])), "nothing was there to press");
        assert!(!moved(&names(&["Discord"]), &names(&["Discord", "Disco"])));
        assert!(moved(&names(&["Discord"]), &names(&["Disco", "Discord"])));
        assert!(moved(&names(&["Discord", "Disco"]), &names(&["Discord"])));
        // The rows of a TV count as well: one that comes in between pushes the rest down.
        let rows = |rows: &[&str]| {
            [vec!["harbor".into()], rows.iter().map(|row| SharedString::from(*row)).collect::<Vec<_>>()]
        };
        assert!(moved(&rows(&["Web apps"]), &rows(&["Apps", "Web apps"])));
        assert!(!moved(&rows(&["Web apps"]), &rows(&["Web apps", "Apps"])));
    }
}
