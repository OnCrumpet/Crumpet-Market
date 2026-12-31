//! What other places say of the app on the page, each said with where it is from:
//! Wikipedia's few lines about it, Wikidata's publisher, series and age ratings, and
//! its store's word on cloud saves, accessibility and controllers. Crumpet Fetch's `meta`
//! gathers them; this shows them, in About, with a credit beside each and a list of every
//! place at its end. What the files of an installed game say it is made with stands there too.
//! Nothing here decides anything: not whether it is safe, not which source is best.

use crate::app_safety as known;
use crate::i18n::{tr, trn};
use crate::text::counted;
use crate::{App, AppWindow, Credit, CreditedNote, FactRow, MatchChoice, PageLink, PriceRow, Shell, Store};
use crumpet_fetch::made::{Kind, Made};
use crumpet_fetch::marks::{Group, Mark};
use crumpet_fetch::meta::arm::Runs as OnApples;
use crumpet_fetch::meta::{self, Ask, Choice, Known, Meta};
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::platform::Platform;
use crumpet_fetch::similar::Similar;
use crumpet_fetch::windows_arm::{self, Runs};
use crumpet_fetch::Catalog;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The title of the line on how an app runs on a Mac with one of Apple's chips.
pub(crate) const ON_APPLES_CHIPS: &str = "On Apple's chips";

impl App {
    /// Ask other places about the app on the page, once it has opened: what was found
    /// before at once, then each part as it comes. `id` is the app the page is about
    /// (a store's, for one of its torrents), by its own name (see `known_as`).
    pub(crate) fn load_borrowed(self: &Arc<Self>, id: AppId, generation: u64) {
        let Some(ui) = self.ui.upgrade() else { return };
        let store = ui.global::<Store>();
        let catalog = self.catalog();
        // (Where only the source changed, what is known of the app stays until the answer:
        // but not what was said of the last source's version of it.)
        let switching = self.is_switch(generation);
        show_safety(&store, &Meta::default());
        let shown: Option<AppSummary> = {
            let current = self.current.lock().unwrap();
            current.details.as_ref().map(|details| details.summary.clone()).filter(|summary| summary.id == id)
        };
        let mut known =
            Known::of(&shown.clone().unwrap_or_else(|| AppSummary::new(id.clone(), store.get_app().name.to_string())));
        for (member, _) in self.sources_of(&id.to_string()) {
            if let Some(other) = AppId::parse(&member).filter(|other| *other != id && !private(&catalog, other)) {
                known.also(&AppSummary::new(other, known.name.clone()));
            }
        }
        // The version and, for an Android app, the very file on offer: what is known of it.
        if let Some(details) = self.current.lock().unwrap().details.as_ref().filter(|details| details.summary.id == id)
        {
            let offered = details.release.as_ref().and_then(|release| release.options.first());
            known.apk = offered.and_then(|offered| meta::Apk::of(&details.summary, &offered.asset, &offered.info));
        }
        let cloud = shown.filter(|summary| summary.cloud_saves).map(|summary| summary.id.source);
        let dir = meta::folder(&self.dirs.cache);
        let ask = Ask {
            language: crate::i18n::language().to_string(),
            country: self.country(),
            choices: meta::choices_file(&self.dirs.config),
            price_record: meta::price_record_file(&self.dirs.config),
            // (On a Mac with one of them, where alone it matters.)
            apple_chips: self.on_apples_chips(),
            // The person's own keys, where they gave them: without, neither is asked.
            steamgriddb_key: Some(self.state().sign_ins.steamgriddb_key.clone()).filter(|key| !key.trim().is_empty()),
            itad_key: Some(self.state().sign_ins.itad_key.clone()).filter(|key| !key.trim().is_empty()),
            // The places switched off in Plugins.
            leave_out: self.state().settings.left_out(),
        };
        // What was found before is shown straight away; nothing is asked for it.
        let kept = meta::kept(&dir, &known);
        if private(&catalog, &id) {
            // Nobody is asked. What was seen here in its file is nobody else's word, and what
            // comes with the store itself is said all the same.
            clear(&store);
            let looked = kept.and_then(|kept| kept.looked);
            self.show_borrowed(&store, &known.app, &Meta { looked, ..Meta::default() }, None);
            return;
        }
        let mut before = match kept {
            // (Nobody has said anything of this source: what its last source's page said of the
            // app still holds.)
            kept if switching && kept.as_ref().is_none_or(nobody_said) => {
                let own = kept.unwrap_or_default();
                Meta { looked: own.looked, recommended: own.recommended, ..self.said_at_its_last_source(&id) }
            }
            kept => kept.unwrap_or_default(),
        };
        before.leave_out(&ask.leave_out);
        clear(&store);
        self.show_borrowed(&store, &known.app, &before, cloud);
        let me = self.clone();
        let inline = self.inline;
        let app_key = known.app.clone();
        let shown_key = known.app.clone();
        self.job(
            move |app| {
                // Each part as it comes in, while the rest are asked.
                let weak = app.ui.clone();
                let partial = move |so_far: &Meta| {
                    if inline || switching {
                        return;
                    }
                    let (me, weak, so_far, key) = (me.clone(), weak.clone(), so_far.clone(), app_key.clone());
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade() {
                            if me.details_generation.load(Ordering::SeqCst) == generation {
                                // (One of them may have been switched off since.)
                                let mut so_far = so_far;
                                so_far.leave_out(&me.state().settings.left_out());
                                me.show_borrowed(&ui.global::<Store>(), &key, &so_far, cloud);
                            }
                        }
                    });
                };
                meta::gather(app.catalog().http().as_ref(), &dir, &known, &ask, &partial)
            },
            move |app, ui, mut found| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                found.leave_out(&app.state().settings.left_out());
                app.show_borrowed(&ui.global::<Store>(), &shown_key, &found, cloud);
            },
        );
    }

    /// Another version was chosen on the page: what is known of the file that was on offer
    /// is not known of this one.
    pub(crate) fn show_safety_of_version(&self, store: &Store) {
        let (app, found) = self.borrowed.lock().unwrap().clone();
        if app.eq_ignore_ascii_case(&store.get_app().id) {
            let found = self.of_chosen(&found);
            show_safety(store, &found);
            show_credits(store, self.with_lists_credited(credits_of(&found), self.arm_fact().as_ref()));
        }
    }

    /// What was found, without what is of another file than the version chosen.
    fn of_chosen(&self, found: &Meta) -> Meta {
        let current = self.current.lock().unwrap();
        let offered = current.details.as_ref().and_then(|details| details.release.as_ref());
        let same = offered.map(|release| &release.version) == current.release().map(|release| &release.version);
        match same {
            true => found.clone(),
            false => Meta { rebuilt: None, trackers: None, ..found.clone() },
        }
    }

    /// What was found of the app whose page has just gone over to `id`, another of its
    /// sources: as true there, until what is asked for that one has come. Not what was said of
    /// the last source's own version of it; nor where it takes donations, whose link would
    /// stand among this source's own, and move those after it if it went again.
    fn said_at_its_last_source(&self, id: &AppId) -> Meta {
        use meta::Section::{AntiFeatures, Attacked, Funding, Newest, Rebuilt, Scorecard, Security, Support, Trackers};
        // (The person has said of this one that it is none of those.)
        if meta::chosen(&meta::choices_file(&self.dirs.config), &id.to_string()) == Some(Choice::None) {
            return Meta::default();
        }
        let (of, mut found) = self.borrowed.lock().unwrap().clone();
        // (Nothing was asked for some sources, a torrent's: that is of an earlier page.)
        if !self.sources_of(&id.to_string()).iter().any(|(member, _)| member.eq_ignore_ascii_case(&of)) {
            return Meta::default();
        }
        found.leave_out(&[Security, Scorecard, Support, Newest, AntiFeatures, Attacked, Rebuilt, Trackers, Funding]);
        found
    }

    /// Put what was found of `app` on the page: Wikipedia's words, the facts, the
    /// credits, and what it might be where nothing was sure. `cloud` is the store that
    /// says its saves are kept in its cloud, where one does.
    pub fn show_borrowed(&self, store: &Store, app: &str, found: &Meta, cloud: Option<SourceKind>) {
        // (What "Which of these is it?" will keep a choice for, with what it offers.)
        *self.match_items.lock().unwrap() = (app.to_string(), items_of(found));
        let (text, credit) = match &found.about {
            Some(about) if !about.text.trim().is_empty() => (about.text.trim().to_string(), credit_of(&about.credit)),
            _ => (String::new(), Credit::default()),
        };
        store.set_borrowed_about(text.into());
        store.set_borrowed_about_credit(credit);
        let maker = store.get_app().author.to_string();
        let released = store.get_release_date().to_string();
        let page = store.get_source_page().to_string();
        let mut facts = facts_of(found, &maker, &released, cloud.map(|kind| (kind, page.clone())));
        let marks = {
            let current = self.current.lock().unwrap();
            let details = current.details.as_ref().filter(|details| details.summary.id.to_string() == app);
            details.map(|details| (details.summary.id.source, details.marks.clone()))
        };
        if let Some((kind, marks)) = marks {
            facts.extend(marks_of(&marks, kind, &page));
        }
        if let Some((_, made)) = self.made.lock().unwrap().as_ref().filter(|(of, _)| of == app) {
            let engine_known = found.identity.as_ref().is_some_and(|identity| !identity.engines.is_empty());
            facts.extend(made_of(made, engine_known));
        }
        let arm = self.arm_fact();
        let credits = self.with_lists_credited(credits_of(&self.of_chosen(found)), arm.as_ref());
        facts.extend(arm);
        facts.extend(self.show_funding(store, found));
        store.set_borrowed_facts(ModelRc::new(VecModel::from(facts)));
        show_credits(store, credits);
        let by_name = found.identity.as_ref().map(|identity| identity.credit.matched).filter(|how| how.by_name());
        store.set_matched_by(by_name.map(|how| tr(how.describe())).unwrap_or_default().into());
        store.set_match_choices(ModelRc::new(VecModel::from(choices_of(found))));
        show_safety(store, &self.of_chosen(found));
        show_service(store, found);
        self.show_tab_prices(store, Some(found));
        self.fill_art(store, found);
        // What the glance beside the button says of it: known vulnerabilities, and
        // an end of support that has come (see `show_glance`).
        *self.borrowed.lock().unwrap() = (app.to_string(), found.clone());
        self.keep_proton(app, found);
        self.show_glance(store);
    }

    /// Read what an installed game is made with from the names of its files: its engine,
    /// what enlarges its picture, what watches for cheating. Nothing is asked of anyone.
    pub(crate) fn load_made(self: &Arc<Self>, id: AppId, generation: u64) {
        let shown = id.to_string();
        // (A game several stores have is the one that is installed.)
        let copies = self.copies_of(&id);
        self.job(
            move |app| {
                let folder = app.folder_of_game(&copies)?;
                Some(crumpet_fetch::made::of_folder(&folder)).filter(|made| !made.is_empty())
            },
            move |app, ui, made| {
                if app.details_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                // (Nothing now, where the page's last source had something: taken away.)
                if made.is_some() || app.made.lock().unwrap().is_some() {
                    app.show_made(&ui.global::<Store>(), &shown, made);
                }
            },
        );
    }

    /// Put it among the facts of the page of `id`, beside what is there.
    pub fn show_made(&self, store: &Store, id: &str, made: Option<Made>) {
        *self.made.lock().unwrap() = made.map(|made| (id.to_string(), made));
        let kept = self.borrowed.lock().unwrap().clone();
        let found = if kept.0 == id { kept.1 } else { Meta::default() };
        let cloud = {
            let current = self.current.lock().unwrap();
            let details = current.details.as_ref().filter(|details| details.summary.id.to_string() == id);
            details.filter(|details| details.summary.cloud_saves).map(|details| details.summary.id.source)
        };
        self.show_borrowed(store, id, &found, cloud);
    }

    /// The pages where the app's makers take money, by their own file at GitHub: the
    /// first is the page's "Donate" button where its store names none, and what is not
    /// a button is a line in About. (A button lent before goes first: what was found may
    /// have been another app, which the person has just said.)
    fn show_funding(&self, store: &Store, found: &Meta) -> Vec<FactRow> {
        let donate = tr("Donate");
        let mut lent = self.lent_donate.lock().unwrap();
        let before: Vec<PageLink> = store.get_links().iter().collect();
        let mut links = before.clone();
        links.retain(|link| lent.is_empty() || link.label != donate.as_str() || link.url != lent.as_str());
        lent.clear();
        let ways = found.funding.as_ref().map(|funding| funding.ways.as_slice()).unwrap_or(&[]);
        if let Some(first) = ways.first().filter(|_| !links.iter().any(|link| link.label == donate.as_str())) {
            links.push(PageLink { label: donate.clone().into(), url: first.link.clone().into() });
            *lent = first.link.clone();
        }
        // (Set only when they differ: made anew, the one a keyboard is on would lose it.)
        if links != before {
            store.set_links(ModelRc::new(VecModel::from(links.clone())));
            // And where a remote picks them, beside the description.
            self.show_links(store, &lent);
        }
        let Some(funding) = &found.funding else { return Vec::new() };
        // (A TV opens nothing from About: there the address is said, to be typed elsewhere.)
        let on_tv = store.get_shell() == Shell::Tv;
        ways.iter()
            .filter(|way| !links.iter().any(|link| crate::details::same_page(&link.url, &way.link)))
            .map(|way| {
                let address = way.link.trim_start_matches("https://").trim_start_matches("www.");
                FactRow {
                    name: donate.clone().into(),
                    value: match on_tv {
                        true => format!("{}  ·  {address}", way.place).into(),
                        false => way.place.clone().into(),
                    },
                    link: if on_tv { SharedString::new() } else { way.link.clone().into() },
                    credit: credit_of(&funding.credit),
                }
            })
            .collect()
    }

    /// What `arm_row` says of the app on the page.
    fn arm_fact(&self) -> Option<FactRow> {
        let summary = self.current.lock().unwrap().details.as_ref().map(|details| details.summary.clone())?;
        arm_row(&self.platform.read().unwrap(), &summary)
    }

    /// The credits of what was found, and of the lists that come with the store.
    fn with_lists_credited(&self, mut credits: Vec<Credit>, arm: Option<&FactRow>) -> Vec<Credit> {
        for credit in arm.map(|fact| fact.credit.clone()).into_iter().chain(self.similar_from.lock().unwrap().clone()) {
            add_credit(&mut credits, credit);
        }
        credits
    }

    /// Whose lists the apps like this one were picked with, credited with everything
    /// else the page borrows.
    pub fn credit_similar(&self, store: &Store, from: &[meta::Credit]) {
        let from: Vec<Credit> = from.iter().map(credit_of).collect();
        let before = std::mem::replace(&mut *self.similar_from.lock().unwrap(), from.clone());
        // (Those of the last source's lists go, where this one's are others.)
        let mut credits: Vec<Credit> = store.get_credits().iter().filter(|credit| !before.contains(credit)).collect();
        for credit in from {
            add_credit(&mut credits, credit);
        }
        show_credits(store, credits);
    }

    /// What players report at ProtonDB of the page's game, on Linux and where Steam
    /// runs it through Proton only: "ProtonDB: Gold · 765 reports", and its credit.
    /// (It informs nothing else: which source is best here goes by Valve's word and
    /// the sources' own, as before.)
    pub(crate) fn proton_line(&self, shown: &str) -> Option<(String, Credit)> {
        // (Kept when the page's borrowed facts were shown: the glance is drawn while
        // the page's own details are held, and asks nothing of them.)
        let (app, proton) = self.proton_shown.lock().unwrap().clone()?;
        if !app.eq_ignore_ascii_case(shown) {
            return None;
        }
        let tier = meta::protondb::tier_label(&proton.tier);
        if tier.is_empty() {
            return None;
        }
        let reports = trn("{n} report", "{n} reports", proton.reports as usize);
        let line = tr("ProtonDB: {}").replacen("{}", &format!("{}  ·  {reports}", tr(tier)), 1);
        Some((line, credit_of(&proton.credit)))
    }

    /// A page opening, with nothing left of the last app: neither what was found about it
    /// nor what it costs.
    pub(crate) fn forget_borrowed(&self, store: &Store) {
        *self.borrowed.lock().unwrap() = Default::default();
        clear(store);
        store.set_price_rows(ModelRc::default());
        store.set_price_lowest(SharedString::new());
        store.set_price_seen(SharedString::new());
        store.set_price_credit(Credit::default());
        store.set_price_more(false);
        store.set_price_elsewhere(false);
        store.set_price_ask_key(false);
    }

    /// What the app costs at each store that sells it, then, with the person's own
    /// IsThereAnyDeal key, every authorised store's price and the lowest it has been; and
    /// the lowest the person has seen it themselves: for the comparison of its sources. Stores only:
    /// never a torrent, which has no price. Nothing for an app nobody sells.
    pub(crate) fn show_tab_prices(&self, store: &Store, found: Option<&Meta>) {
        let kept;
        let found = match found {
            Some(found) => found,
            None => {
                kept = self.borrowed.lock().unwrap().1.clone();
                &kept
            }
        };
        let shop = |id: &str| {
            AppId::parse(id).is_some_and(|id| {
                matches!(
                    id.source,
                    SourceKind::Steam
                        | SourceKind::Gog
                        | SourceKind::Epic
                        | SourceKind::Amazon
                        | SourceKind::Launchers
                        | SourceKind::XboxCloud
                        | SourceKind::MicrosoftStore
                        | SourceKind::MacAppStore
                        | SourceKind::GooglePlay
                )
            })
        };
        // Each of the app's stores, at its price: as its tab says it.
        let mut rows: Vec<PriceRow> = store
            .get_source_list()
            .iter()
            .filter(|tab| {
                shop(&tab.id) && !tab.price.is_empty() && crumpet_fetch::safety::price_cents(&tab.price).is_some()
            })
            .map(|tab| PriceRow {
                store: tab.label.clone(),
                price: tab.price.clone(),
                was: tab.was.clone(),
                off: tab.off.clone(),
                note: SharedString::new(),
                link: SharedString::new(),
                id: tab.id.clone(),
            })
            .collect();
        // (An app at one store only has no tabs of its sources: its own price.)
        let card = store.get_app();
        if rows.is_empty() && shop(&card.id) && crumpet_fetch::safety::price_cents(&card.price).is_some() {
            rows.push(PriceRow {
                store: card.source.clone(),
                price: card.price.clone(),
                was: card.was.clone(),
                off: card.discount.clone(),
                note: SharedString::new(),
                link: SharedString::new(),
                id: card.id.clone(),
            });
        }
        let own: Vec<(SharedString, SharedString)> = store
            .get_source_list()
            .iter()
            .map(|tab| (tab.label, tab.id))
            .chain([(card.source.clone(), card.id.clone())])
            .filter(|(_, id)| shop(id))
            .collect();
        let mut credit = Credit::default();
        let mut lowest = String::new();
        if let Some(prices) = &found.prices {
            credit = credit_of(&prices.credit);
            for deal in &prices.deals {
                let money = |m: &meta::prices::Money| format_money(m.hundredths, &m.currency);
                rows.push(PriceRow {
                    store: deal.store.clone().into(),
                    price: money(&deal.price).into(),
                    was: if deal.cut > 0 { money(&deal.regular).into() } else { SharedString::new() },
                    off: if deal.cut > 0 { format!("−{}%", deal.cut).into() } else { SharedString::new() },
                    note: deal
                        .store_low
                        .as_ref()
                        .map(|low| tr("Lowest there: {}").replacen("{}", &money(low), 1))
                        .unwrap_or_default()
                        .into(),
                    link: deal.link.clone().into(),
                    // (One of the app's own sources by another name: "Epic Game Store".)
                    id: own
                        .iter()
                        .find(|(name, _)| same_store(name, &deal.store))
                        .map(|(_, id)| id.clone())
                        .unwrap_or_default(),
                });
            }
            if let Some(low) = &prices.lowest_ever {
                lowest = tr("Lowest it has been: {}").replacen(
                    "{}",
                    &format_money(low.price.hundredths, &low.price.currency),
                    1,
                );
            }
        }
        let seen = found
            .seen
            .as_ref()
            .map(|seen| {
                tr("The lowest you have seen it was {}, on {}").replacen("{}", &seen.lowest, 1).replacen(
                    "{}",
                    &seen.lowest_on,
                    1,
                )
            })
            .unwrap_or_default();
        let paid = rows.iter().any(|row| crumpet_fetch::safety::price_cents(&row.price).is_some_and(|cents| cents > 0));
        if !paid {
            rows.clear();
        }
        let ask_key = paid
            && found.prices.is_none()
            && self.state().sign_ins.itad_key.trim().is_empty()
            && self.state().settings.asks(crate::information::ISTHEREANYDEAL);
        let elsewhere = rows.iter().any(|row| !row.link.is_empty() && row.id.is_empty());
        store.set_price_elsewhere(elsewhere);
        store.set_price_more(paid && (elsewhere || !lowest.is_empty() || !seen.is_empty()));
        store.set_price_rows(ModelRc::new(VecModel::from(rows)));
        store.set_price_lowest(if paid { lowest.into() } else { SharedString::new() });
        store.set_price_seen(if paid { seen.into() } else { SharedString::new() });
        store.set_price_credit(credit);
        store.set_price_ask_key(ask_key);
    }

    /// SteamGridDB's artwork, with the person's own key, where the game's page has
    /// none of its own: its wide picture and its cover, fetched once and kept.
    fn fill_art(&self, store: &Store, found: &Meta) {
        let Some(art) = found.art.as_ref() else { return };
        let (want_hero, want_poster) = (store.get_hero().size().width == 0, store.get_poster().size().width == 0);
        if !(want_hero || want_poster) {
            return;
        }
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let (hero, poster) = (art.hero.as_ref().map(|p| p.url.clone()), art.poster.as_ref().map(|p| p.url.clone()));
        let shown = store.get_app().id.to_string();
        me.job(
            move |app| {
                let http = app.catalog().http();
                let icons = app.dirs.cache.join("icons");
                let key = format!("steamgriddb-{}", crumpet_fetch::http::url_encode(&shown));
                let fetch = |url: Option<String>, kind: &str| {
                    url.and_then(|url| {
                        crumpet_fetch::icons::fetch_exactly(
                            http.as_ref(),
                            &icons,
                            &format!("{key}.{kind}"),
                            &url,
                            8 * 1024 * 1024,
                        )
                        .ok()
                        .flatten()
                    })
                };
                let hero = fetch(hero.filter(|_| want_hero), "hero")
                    .and_then(|path| crate::pictures::decode_pixels(&path, 1920));
                let poster = fetch(poster.filter(|_| want_poster), "poster")
                    .and_then(|path| crate::pictures::decode_pixels(&path, 360));
                (shown, hero, poster)
            },
            |_, ui, (shown, hero, poster)| {
                let store = ui.global::<Store>();
                if store.get_app().id != shown.as_str() {
                    return;
                }
                if let Some(hero) = hero.filter(|_| store.get_hero().size().width == 0) {
                    store.set_hero(slint::Image::from_rgba8(hero));
                    store.set_hero_behind(true);
                }
                if let Some(poster) = poster.filter(|_| store.get_poster().size().width == 0) {
                    store.set_poster(slint::Image::from_rgba8(poster));
                }
            },
        );
    }

    /// Keep what ProtonDB says of the page's game, where it is for this device: on
    /// Linux, and a game Steam runs here through Proton only.
    fn keep_proton(&self, app: &str, found: &Meta) {
        let linux = self.platform.read().unwrap().os == crumpet_fetch::platform::Os::Linux;
        let through = {
            let current = self.current.lock().unwrap();
            current.details.as_ref().is_some_and(|details| {
                details.summary.through_proton && details.summary.id.to_string().eq_ignore_ascii_case(app)
            })
        };
        *self.proton_shown.lock().unwrap() =
            found.proton.clone().filter(|_| linux && through).map(|proton| (app.to_string(), proton));
    }

    /// What the glance says of what other places know of the app's safety, as
    /// (mark, title, note, the whole of it): known vulnerabilities in the version on
    /// offer, and its end of support once that has come. Nothing else of theirs:
    /// the rest is under Safety.
    pub(crate) fn borrowed_glance(&self, shown: &str) -> Vec<(i32, String, String, String)> {
        let (app, found) = self.borrowed.lock().unwrap().clone();
        let mut said = Vec::new();
        if !app.eq_ignore_ascii_case(shown) {
            return said;
        }
        if let Some(note) = known::attacked_now(&found) {
            let whole = format!("{}  ·  {}", note.text, note.credit.source);
            said.push((2, note.title.to_string(), note.text.to_string(), whole));
        }
        if let Some(security) = found.security.as_ref().filter(|security| !security.advisories.is_empty()) {
            let n = security.advisories.len();
            let title = trn("{n} known vulnerability", "{n} known vulnerabilities", n);
            let note = tr("In version {}").replacen("{}", &security.version, 1);
            said.push((2, title, note, vulnerable_line(security)));
        }
        // How it runs on Apple's chips (asked on a Mac with one).
        if let Some(report) = &found.apple_chips {
            let mark = match report.runs {
                OnApples::Native => 0,
                OnApples::Rosetta | OnApples::ReportedNot => 1,
            };
            let mut whole = tr(report.runs.describe());
            if !report.said.is_empty() {
                whole += &format!("\n{}", report.said);
            }
            whole += &format!("\n{}  ·  {}", report.credit.source, report.credit.licence);
            said.push((mark, tr(ON_APPLES_CHIPS), tr(report.runs.describe()), whole));
        }
        // (Said here only, with where it is from: not again under Safety.)
        if let Some(support) = found.support.as_ref().filter(|support| support.ended) {
            let whole = format!("{}  ·  {}", support_of(support), support.credit.source);
            said.push((2, tr("No longer supported"), support_of(support), whole));
        }
        said
    }

    /// The person says which of the candidates the app is (`index`), or none of them
    /// (-1): kept, and the page asks again by it.
    pub(crate) fn choose_match(self: &Arc<Self>, ui: &AppWindow, index: i32) {
        let store = ui.global::<Store>();
        store.set_picker_open(false);
        let (app_key, items) = self.match_items.lock().unwrap().clone();
        let choice = match usize::try_from(index).ok().and_then(|at| items.get(at)) {
            Some(item) => Choice::Item(item.clone()),
            None => Choice::None,
        };
        if app_key.is_empty() {
            return;
        }
        if let Err(error) = meta::choose(&meta::choices_file(&self.dirs.config), &app_key, Some(choice)) {
            self.toast(ui, &error.to_string(), true);
            return;
        }
        if let Some(id) = AppId::parse(&app_key) {
            self.load_borrowed(id, self.details_generation.load(Ordering::SeqCst));
        }
    }

    /// The country whose prices matter, as Settings has it.
    pub(crate) fn country(&self) -> String {
        let chosen = self.state.lock().unwrap().settings.country.clone();
        crumpet_fetch::region::country(&chosen).unwrap_or_else(crate::settings::system_country)
    }
}

/// Is this an app nobody is asked about? A torrent by itself is: nothing ties it to
/// anything. So is one from a list, a store or a repository the person added, whose name
/// may be nobody else's to know, or by a recipe of their own.
pub(crate) fn private(catalog: &Catalog, id: &AppId) -> bool {
    match id.source {
        SourceKind::Torrent | SourceKind::Own | SourceKind::FlatpakStore => true,
        // (A shared recipe has a page where it is written. One's own has none.)
        SourceKind::Recipe => catalog.recipe_page(id).is_none(),
        SourceKind::Repo => {
            let repository = id.key.split('/').next().unwrap_or_default();
            // (With none added, those that come with Crumpet Fetch are left.)
            let ours = crumpet_fetch::fdroid::listed(&crumpet_fetch::fdroid::Settings::default());
            !ours.iter().any(|one| one.id.eq_ignore_ascii_case(repository))
        }
        _ => false,
    }
}

/// The same app at the other stores in use (see [`Catalog::elsewhere`]), which are asked for
/// it by its name: so none is where that name may be nobody else's to know.
pub(crate) fn same_elsewhere(catalog: &Catalog, app: &AppSummary) -> Vec<AppSummary> {
    match private(catalog, &app.id) {
        true => Vec::new(),
        false => catalog.elsewhere(app),
    }
}

/// Apps that do the same job (see [`Catalog::similar`]). The stores may be asked for them by
/// words of what the app says of itself: so none is for an app such as those.
pub(crate) fn similar_to(catalog: &Catalog, app: &AppSummary, also: &[AppId], limit: usize) -> Similar {
    match private(catalog, &app.id) {
        true => Similar::default(),
        false => catalog.similar(app, also, limit),
    }
}

/// Is this the same store by two names ("Epic Games", "Epic Game Store")? By their first
/// words: the stores asked about are known, and no two of them begin alike.
fn same_store(one: &str, other: &str) -> bool {
    let first = |name: &str| name.split_whitespace().next().unwrap_or_default().to_lowercase();
    first(one) == first(other)
}

/// The id that what is known of a page's app goes by. Asked for by a name it no longer goes
/// by, by its project's or in other letters, an app is known by its own, `own`; a torrent's
/// page is about the app `asked` names, which is at a store.
pub(crate) fn known_as(asked: &AppId, own: &AppId) -> AppId {
    if own.source == asked.source { own } else { asked }.clone()
}

/// Is there nothing in `kept` but what this device knows by itself: what was seen in the
/// app's file, and the list that comes with Crumpet Fetch?
pub(crate) fn nobody_said(kept: &Meta) -> bool {
    Meta { looked: None, recommended: None, ..kept.clone() } == Meta::default()
}

/// Nothing borrowed shown: a page opening, or one there is nothing to ask about.
fn clear(store: &Store) {
    store.set_borrowed_about(SharedString::new());
    store.set_borrowed_about_credit(Credit::default());
    store.set_borrowed_facts(ModelRc::default());
    store.set_credits(ModelRc::default());
    store.set_matched_by(SharedString::new());
    store.set_match_choices(ModelRc::default());
    store.set_picker_open(false);
    show_safety(store, &Meta::default());
    show_service(store, &Meta::default());
}

/// Safety's part of what was found: vulnerabilities, Scorecard, support, anti-features,
/// and what is known of the file on offer. What is known of its service is shown by
/// [`show_service`]: it stays where the page goes from one source to another.
fn show_safety(store: &Store, found: &Meta) {
    let notes = |notes: Vec<CreditedNote>| ModelRc::new(VecModel::from(notes));
    match &found.security {
        Some(security) => {
            let n = security.advisories.len();
            let head = match n {
                0 => tr("No known vulnerabilities in version {}"),
                _ => trn("{n} known vulnerability in version {}", "{n} known vulnerabilities in version {}", n),
            };
            store.set_vulnerable(head.replacen("{}", &security.version, 1).into());
            store.set_vulnerable_any(n > 0);
            store.set_vulnerable_line(if n > 0 { vulnerable_line(security) } else { String::new() }.into());
            store.set_vulnerable_credit(credit_of(&security.credit));
            let first = known::attacked_now(found);
            store.set_vulnerabilities(notes(
                first.into_iter().chain(security.advisories.iter().map(advisory_note)).collect(),
            ));
        }
        None => {
            store.set_vulnerable(SharedString::new());
            store.set_vulnerable_any(false);
            store.set_vulnerable_line(SharedString::new());
            store.set_vulnerable_credit(Credit::default());
            store.set_vulnerabilities(ModelRc::default());
        }
    }
    match &found.scorecard {
        Some(card) => {
            let line = tr("{} out of 10, scanned {}")
                .replacen("{}", &format!("{:.1}", card.score), 1)
                .replacen("{}", &card.date, 1);
            store.set_scorecard_line(line.into());
            store.set_scorecard_credit(credit_of(&card.credit));
            store.set_scorecard_weakest(notes(weakest(card)));
        }
        None => {
            store.set_scorecard_line(SharedString::new());
            store.set_scorecard_credit(Credit::default());
            store.set_scorecard_weakest(ModelRc::default());
        }
    }
    let mut said = known::of_this_file(found);
    said.extend(safety_notes(found));
    store.set_borrowed_safety(notes(said));
}

/// What is known of the service the app belongs to: leaks, second steps, terms, leaving.
fn show_service(store: &Store, found: &Meta) {
    let notes = known::of_its_service(found, crumpet_fetch::library::now_unix());
    store.set_service_safety(ModelRc::new(VecModel::from(notes)));
}

/// How bad they are and what fixes them: "The worst is high. Version 1.4.3 fixes
/// them all." Or that some are not fixed in any version yet.
pub(crate) fn vulnerable_line(security: &meta::security::Security) -> String {
    let rank = |severity: &str| match severity.to_lowercase().as_str() {
        "critical" => 4,
        "high" => 3,
        "moderate" | "medium" => 2,
        "low" => 1,
        _ => 0,
    };
    let mut line = Vec::new();
    if let Some(worst) =
        security.advisories.iter().map(|a| a.severity.as_str()).max_by_key(|s| rank(s)).filter(|s| rank(s) > 0)
    {
        line.push(tr("The worst is {}.").replacen("{}", &severity_word(worst), 1));
    }
    let unfixed = security.advisories.iter().any(|advisory| advisory.fixed.is_empty());
    let fixed = security
        .advisories
        .iter()
        .map(|advisory| advisory.fixed.as_str())
        .filter(|fixed| !fixed.is_empty())
        .max_by(|a, b| crumpet_fetch::version::compare(a, b).unwrap_or(std::cmp::Ordering::Equal));
    match (unfixed, fixed) {
        (false, Some(fixed)) => line.push(tr("Version {} fixes them all.").replacen("{}", fixed, 1)),
        _ => line.push(tr("Not all of them are fixed in a version yet.")),
    }
    line.join(" ")
}

/// A severity as the page says it.
fn severity_word(severity: &str) -> String {
    match severity.to_lowercase().as_str() {
        "critical" => tr("critical"),
        "high" => tr("high"),
        "moderate" | "medium" => tr("moderate"),
        "low" => tr("low"),
        _ => severity.to_string(),
    }
}

/// One advisory, as a note: its id and how bad, what it is, and what fixes it.
fn advisory_note(advisory: &meta::security::Advisory) -> CreditedNote {
    let bad = matches!(advisory.severity.to_lowercase().as_str(), "critical" | "high");
    let title = match advisory.severity.is_empty() {
        true => advisory.id.clone(),
        false => format!("{}  ·  {}", advisory.id, severity_word(&advisory.severity)),
    };
    let mut text = advisory.summary.trim().to_string();
    if !advisory.fixed.is_empty() {
        text = format!("{text} {}", tr("Fixed in {}.").replacen("{}", &advisory.fixed, 1)).trim().to_string();
    }
    CreditedNote {
        mark: if bad { 2 } else { 1 },
        title: title.into(),
        text: text.into(),
        link: advisory.credit.link.clone().into(),
        credit: credit_of(&advisory.credit),
    }
}

/// Scorecard's three weakest checks of those kept, each in plain words with its score.
pub(crate) fn weakest(card: &meta::scorecard::Scorecard) -> Vec<CreditedNote> {
    let mut scored: Vec<(&meta::scorecard::Check, u8)> =
        card.checks.iter().filter_map(|check| check.score.map(|score| (check, score))).collect();
    scored.sort_by_key(|(_, score)| *score);
    scored
        .into_iter()
        .filter(|(_, score)| *score < 10)
        .take(3)
        .map(|(check, score)| CreditedNote {
            mark: if score <= 3 {
                2
            } else if score <= 6 {
                1
            } else {
                0
            },
            title: check_words(&check.name).into(),
            text: tr("{} out of 10").replacen("{}", &score.to_string(), 1).into(),
            link: SharedString::new(),
            credit: credit_of(&card.credit),
        })
        .collect()
}

/// What one of Scorecard's checks looks at, in words for anyone. Its subject and not its
/// answer: the score beside it is the answer, and here a low one ("Releases signed, 0 out
/// of 10" said two things at once).
fn check_words(name: &str) -> String {
    // (Scorecard's names, compared in lower case: never shown.)
    match name.to_ascii_lowercase().as_str() {
        "maintained" => tr("How actively it is worked on"),
        "code-review" => tr("Review of changes by a second person"),
        "signed-releases" => tr("Signing of releases"),
        "dangerous-workflow" => tr("Safety of its build automation"),
        "vulnerabilities" => tr("Fixing of known vulnerabilities"),
        "binary-artifacts" => tr("Keeping unreadable files out of its code"),
        "security-policy" => tr("Instructions for reporting a security problem"),
        _ => name.to_string(),
    }
}

/// Its support, in a sentence: until when, or since when not.
fn support_of(support: &meta::eol::Support) -> String {
    let which = format!("{} {}", support.product, support.cycle);
    let mut text = match (support.ended, support.ends.is_empty()) {
        (true, false) => tr("Support for {} ended on {}.").replacen("{}", &which, 1).replacen("{}", &support.ends, 1),
        (true, true) => tr("Support for {} has ended.").replacen("{}", &which, 1),
        (false, false) => {
            tr("Support for {} lasts until {}.").replacen("{}", &which, 1).replacen("{}", &support.ends, 1)
        }
        (false, true) => tr("{} is supported.").replacen("{}", &which, 1),
    };
    if support.ended && !support.newest_cycle.is_empty() && support.newest_cycle != support.cycle {
        text = format!("{text} {}", tr("The newest is {}.").replacen("{}", &support.newest_cycle, 1));
    }
    text
}

/// Its end of support, and F-Droid's anti-features, each a note of its own.
pub(crate) fn safety_notes(found: &Meta) -> Vec<CreditedNote> {
    let mut notes = Vec::new();
    // (Support that has ended is among the few things beside the button, and in
    // Safety's list of everything known: not said a third time.)
    if let Some(support) = found.support.as_ref().filter(|support| !support.ended) {
        notes.push(CreditedNote {
            mark: if support.ended { 2 } else { 0 },
            title: if support.ended { tr("No longer supported") } else { tr("Supported") }.into(),
            text: support_of(support).into(),
            link: SharedString::new(),
            credit: credit_of(&support.credit),
        });
    }
    if let Some(anti) = &found.anti_features {
        if anti.found.is_empty() {
            notes.push(CreditedNote {
                mark: 0,
                title: tr("No anti-features").into(),
                text: tr("F-Droid lists none for it.").into(),
                link: SharedString::new(),
                credit: credit_of(&anti.credit),
            });
        }
        for feature in &anti.found {
            let risk = matches!(feature.id.as_str(), "KnownVuln" | "DisabledAlgorithm" | "NoSourceSince"); // (not shown)
            notes.push(CreditedNote {
                mark: if risk { 2 } else { 1 },
                title: tr(&feature.meaning).into(),
                text: feature.detail.clone().into(),
                link: SharedString::new(),
                credit: credit_of(&anti.credit),
            });
        }
    }
    notes
}

/// A credit as the page shows it.
pub(crate) fn credit_of(credit: &meta::Credit) -> Credit {
    Credit {
        source: credit.source.clone().into(),
        link: credit.link.clone().into(),
        licence: credit.licence.clone().into(),
        licence_link: credit.licence_link.clone().into(),
        how: tr(credit.matched.describe()).into(),
    }
}

/// The facts About lists, in the order a person asks them: who made it (only where
/// that is not what its store says, which the page already shows), who sold it, its
/// series, a game's genres and how it is played, when it first came out (where that is
/// older than the page's own date), what critics gave it, what each rating board says, how
/// long it takes, whether its saves follow the person, and how many people read about it.
pub(crate) fn facts_of(found: &Meta, maker: &str, released: &str, cloud: Option<(SourceKind, String)>) -> Vec<FactRow> {
    let mut facts = Vec::new();
    if let Some(identity) = &found.identity {
        let credit = credit_of(&identity.credit);
        let fact = |name: String, value: String, link: &str| FactRow {
            name: name.into(),
            value: value.into(),
            link: link.into(),
            credit: credit.clone(),
        };
        let said = meta::plain_name(maker);
        let others = !identity.developers.is_empty()
            && !identity.developers.iter().any(|developer| !said.is_empty() && meta::plain_name(developer) == said);
        if others {
            facts.push(fact(tr("Developer"), identity.developers.join(", "), ""));
        }
        if !identity.publishers.is_empty() {
            facts.push(fact(tr("Publisher"), identity.publishers.join(", "), ""));
        }
        if !identity.series.is_empty() {
            facts.push(fact(tr("Series"), identity.series.join(", "), ""));
        }
        if !identity.genres.is_empty() {
            // (Wikidata writes them as in the middle of a sentence.)
            let genres = identity.genres.join(", ");
            let mut letters = genres.chars();
            let first: String = letters.next().into_iter().flat_map(char::to_uppercase).collect();
            facts.push(fact(tr("Genre"), first + letters.as_str(), ""));
        }
        if !identity.modes.is_empty() {
            let modes: Vec<String> = identity.modes.iter().map(|mode| tr(mode)).collect();
            facts.push(fact(tr("Ways to play"), modes.join(", "), ""));
        }
        // When it first came out, where that is older than the date the page gives
        // (often its newest version's: VLC's "2026-09-17"), or the page gives none.
        let year = |date: &str| date.get(..4).and_then(|year| year.parse::<u16>().ok());
        let older = match (year(&identity.released), year(released)) {
            (Some(first), Some(shown)) => first < shown,
            (Some(_), None) => true,
            _ => false,
        };
        if older {
            facts.push(fact(tr("First released"), identity.released.clone(), ""));
        }
        if let Some(score) = &identity.score {
            // (Two sites' numbers are not one scale: whose it is stands beside it.)
            let mut said = format!("{}/100  ·  {}", score.score, score.by);
            if let Some(reviews) = score.reviews {
                said += &format!("  ·  {}", trn("{n} review", "{n} reviews", reviews as usize));
            }
            facts.push(fact(tr("Critics' score"), said, ""));
        }
        if let Some(players) = &identity.players {
            let most = players.most.to_string();
            let said = match players.fewest {
                Some(fewest) if fewest != players.most => format!("{fewest} – {most}"),
                Some(_) => most,
                None if players.most == 1 => most,
                None => trn("Up to {n} player", "Up to {n} players", players.most as usize),
            };
            facts.push(fact(tr("Players"), said, ""));
        }
        if !identity.engines.is_empty() {
            facts.push(fact(tr("Game engine"), identity.engines.join(", "), ""));
        }
        if !identity.composers.is_empty() {
            facts.push(fact(tr("Music by"), identity.composers.join(", "), ""));
        }
        if !identity.trailer.is_empty() {
            // (Opened in the browser, and nothing asked of it before: its own name, which
            // is not translated.)
            facts.push(fact(tr("Trailer"), "YouTube".to_string(), &identity.trailer));
        }
        for rating in &identity.ratings {
            facts.push(fact(rating.board.clone(), rating.rating.clone(), ""));
        }
        if !identity.how_long_to_beat.is_empty() {
            // (Its own name, which is not translated.)
            facts.push(fact(tr("How long to beat"), "HowLongToBeat".to_string(), &identity.how_long_to_beat));
        }
    }
    if let Some((kind, page)) = cloud {
        let kept = tr("Kept on {}").replacen("{}", kind.label(), 1);
        facts.push(by_its_store(tr("Cloud saves"), kept, kind, &page));
    }
    if let Some(views) = &found.views {
        // (Of one article, in one language: it says which.)
        let times = tr(&counted(views.views, "{n} time a month", "{n} times a month"));
        let spoken = crate::i18n::languages().into_iter().find(|(code, _)| *code == views.language);
        facts.push(FactRow {
            name: tr("Read on Wikipedia").into(),
            value: spoken.map(|(_, name)| format!("{times}  ·  {name}")).unwrap_or(times).into(),
            link: SharedString::new(),
            credit: credit_of(&views.credit),
        });
    }
    facts
}

/// Its store's own word, not borrowed: credited to the store, under no licence.
fn by_its_store(name: String, value: String, kind: SourceKind, page: &str) -> FactRow {
    FactRow {
        name: name.into(),
        value: value.into(),
        link: SharedString::new(),
        credit: Credit {
            source: kind.label().into(),
            link: page.into(),
            how: tr("From its own entry there").into(),
            ..Credit::default()
        },
    }
}

/// What its store marks a game with, a line for each kind: what makes it easier to see,
/// hear and play, the controllers it knows, who may borrow it.
pub(crate) fn marks_of(marks: &[Mark], kind: SourceKind, page: &str) -> Vec<FactRow> {
    let mut groups: Vec<(Group, Vec<String>)> = Vec::new();
    for mark in marks {
        let said = tr(mark.label());
        match groups.iter_mut().find(|(group, _)| *group == mark.group()) {
            Some((_, all)) => all.push(said),
            None => groups.push((mark.group(), vec![said])),
        }
    }
    groups.into_iter().map(|(group, all)| by_its_store(tr(group.label()), all.join("  ·  "), kind, page)).collect()
}

/// What the files of an installed game say of it, a line for each kind a person may choose
/// by. (Never that something is not there: it may be under a name nobody knows.) Its engine
/// only where nobody has named it: a file knows "Unreal", Wikidata which one.
pub(crate) fn made_of(made: &Made, engine_known: bool) -> Vec<FactRow> {
    let told = made.groups().into_iter().filter(|(kind, _)| !kind.is_technical());
    told.filter(|(kind, _)| !(engine_known && *kind == Kind::Engine))
        .map(|(kind, names)| FactRow {
            name: tr(kind.label()).into(),
            value: names.join(", ").into(),
            link: SharedString::new(),
            credit: Credit {
                source: tr("Its own files").into(),
                link: "https://github.com/SteamDatabase/FileDetectionRuleSets".into(),
                licence: "MIT".into(),
                licence_link: "https://github.com/SteamDatabase/FileDetectionRuleSets/blob/main/LICENSE".into(),
                how: tr("Told by the names of its files, by SteamDB's rules").into(),
            },
        })
        .collect()
}

/// An amount in a currency's own sign where it has a common one ("$19.99",
/// "€19.99"), else after its code ("19.99 PLN").
fn format_money(hundredths: u64, currency: &str) -> String {
    let amount = format!("{}.{:02}", hundredths / 100, hundredths % 100);
    match currency {
        "USD" => format!("${amount}"),
        "EUR" => format!("€{amount}"),
        "GBP" => format!("£{amount}"),
        "" => amount,
        code => format!("{amount} {code}"),
    }
}

/// On a Windows computer with an Arm processor: whether an app is made for one, runs
/// through Windows' translation, or does not run (see Crumpet Fetch's `windows_arm`).
/// Nothing anywhere else, or where nobody has said.
fn arm_row(platform: &Platform, app: &AppSummary) -> Option<FactRow> {
    if !crumpet_fetch::platform::windows_on_arm(platform) {
        return None;
    }
    let said = windows_arm::said_of(app)?;
    let value = match said.runs {
        Runs::Made => tr("Made for it"),
        Runs::Translated => tr("Runs, but slower than an app made for it"),
        Runs::Not => tr("Does not run on it"),
    };
    Some(FactRow {
        name: tr("Arm processor").into(),
        value: value.into(),
        link: SharedString::new(),
        credit: credit_of(&said.credit),
    })
}

/// Put the credits on the page. Those that are there stay where they are and the others come
/// after them, or a TV's remote would open another one's page than the one it is on.
fn show_credits(store: &Store, credits: Vec<Credit>) {
    let now: Vec<Credit> = store.get_credits().iter().collect();
    let there = |among: &[Credit], credit: &Credit| among.iter().any(|known| known.source == credit.source);
    let stay = now.iter().filter_map(|known| credits.iter().find(|credit| credit.source == known.source));
    let new = credits.iter().filter(|credit| !there(&now, credit));
    let shown: Vec<Credit> = stay.chain(new).cloned().collect();
    if shown != now {
        store.set_credits(ModelRc::new(VecModel::from(shown)));
    }
}

/// One more place to credit, where it is not there yet.
fn add_credit(credits: &mut Vec<Credit>, credit: Credit) {
    if !credits.iter().any(|known| known.source == credit.source) {
        credits.push(credit);
    }
}

/// Each place something was borrowed from, once, in the order the page shows them.
pub(crate) fn credits_of(found: &Meta) -> Vec<Credit> {
    let mut credits: Vec<Credit> = Vec::new();
    let mut add = |credit: &meta::Credit| add_credit(&mut credits, credit_of(credit));
    if let Some(about) = &found.about {
        add(&about.credit);
    }
    if let Some(identity) = &found.identity {
        add(&identity.credit);
    }
    if let Some(security) = &found.security {
        add(&security.credit);
    }
    if let Some(card) = &found.scorecard {
        add(&card.credit);
    }
    if let Some(support) = &found.support {
        add(&support.credit);
    }
    if let Some(anti) = &found.anti_features {
        add(&anti.credit);
    }
    // What is known of its file and its service (see `known`), in the order it is shown.
    for flaw in found.attacked.iter().flat_map(|attacked| attacked.here.iter().chain(&attacked.before)) {
        add(&flaw.credit);
    }
    if let Some(rebuilt) = &found.rebuilt {
        add(&rebuilt.credit);
    }
    let in_file = found.looked.as_ref().and_then(|looked| looked.trackers.as_ref());
    if let Some(trackers) = in_file.or(found.trackers.as_ref()) {
        add(&trackers.credit);
    }
    for breach in found.breaches.iter().flat_map(|breaches| &breaches.found) {
        add(&breach.credit);
    }
    if let Some(two_step) = &found.two_step {
        add(&two_step.credit);
    }
    if let Some(terms) = &found.terms {
        add(&terms.credit);
    }
    if let Some(leaving) = &found.leaving {
        add(&leaving.credit);
    }
    if let Some(recommended) = &found.recommended {
        add(&recommended.credit);
    }
    if let Some(chips) = &found.apple_chips {
        add(&chips.credit);
    }
    // Where what players report (ProtonDB), the prices (IsThereAnyDeal) and the
    // artwork (SteamGridDB) are from.
    if let Some(proton) = &found.proton {
        add(&proton.credit);
    }
    if let Some(prices) = &found.prices {
        add(&prices.credit);
    }
    if let Some(art) = &found.art {
        if let Some(picture) = art.hero.as_ref().or(art.poster.as_ref()) {
            add(&picture.credit);
        }
    }
    if let Some(views) = &found.views {
        add(&views.credit);
    }
    if let Some(funding) = &found.funding {
        add(&funding.credit);
    }
    credits
}

/// What "Which of these is it?" offers: the candidates where nothing was sure, or
/// the one matched only by its name, to be told it is not that one.
pub(crate) fn choices_of(found: &Meta) -> Vec<MatchChoice> {
    if !found.candidates.is_empty() {
        return found
            .candidates
            .iter()
            .map(|candidate| MatchChoice {
                name: candidate.name.clone().into(),
                line: candidate.description.clone().into(),
                link: candidate.link.clone().into(),
                shown: false,
            })
            .collect();
    }
    match &found.identity {
        Some(identity) if identity.credit.matched.by_name() => vec![MatchChoice {
            name: identity.name.clone().into(),
            line: identity.description.clone().into(),
            link: identity.credit.link.clone().into(),
            shown: true,
        }],
        _ => Vec::new(),
    }
}

/// The Wikidata items behind `choices_of`, in its order.
fn items_of(found: &Meta) -> Vec<String> {
    if !found.candidates.is_empty() {
        return found.candidates.iter().map(|candidate| candidate.item.clone()).collect();
    }
    found
        .identity
        .iter()
        .filter(|identity| identity.credit.matched.by_name())
        .map(|identity| identity.item.clone())
        .collect()
}

/// What other places might say of an app's safety, made up, for a picture of all of
/// it at once (`--script show:vulnerable`). Not one of these is real.
pub(crate) fn made_up_safety() -> Meta {
    use meta::{antifeatures, eol, scorecard, security, Matched};
    let credit = |source: &str, link: &str, licence: &str| meta::Credit {
        source: source.to_string(),
        link: link.to_string(),
        licence: licence.to_string(),
        licence_link: String::new(),
        matched: Matched::Repository,
        by: String::new(),
    };
    let osv = credit("OSV.dev", "https://osv.dev/", "CC BY 4.0"); // (not shown)
    let advisory = |id: &str, summary: &str, severity: &str, fixed: &str| security::Advisory {
        id: id.to_string(),
        aliases: Vec::new(),
        summary: summary.to_string(),
        severity: severity.to_string(),
        fixed: fixed.to_string(),
        credit: meta::Credit { link: format!("https://osv.dev/vulnerability/{id}"), ..osv.clone() }, // (not shown)
    };
    let check =
        |name: &str, score: u8| scorecard::Check { name: name.to_string(), score: Some(score), reason: String::new() };
    Meta {
        security: Some(security::Security {
            version: "1.4.2".to_string(), // (not shown)
            asked: Vec::new(),
            advisories: vec![
                advisory("GHSA-xxxx-0001", "A crafted image file can run code when it is opened.", "high", "1.4.3"), // (not shown)
                advisory(
                    "GHSA-xxxx-0002",
                    "Thumbnails of private files are kept in a shared folder.", // (not shown)
                    "moderate",
                    "1.4.3",
                ), // (not shown)
            ],
            credit: osv,
        }),
        scorecard: Some(scorecard::Scorecard {
            score: 5.4,
            date: "2026-12-07".to_string(), // (not shown)
            checks: vec![
                check("Maintained", 10), // (not shown)
                check("Code-Review", 2),
                check("Signed-Releases", 0),
                check("Security-Policy", 4),
            ],
            credit: credit("OpenSSF Scorecard", "https://scorecard.dev/", "CDLA-Permissive-2.0"), // (not shown)
        }),
        support: Some(eol::Support {
            product: "Lumen".to_string(), // (not shown)
            cycle: "1.4".to_string(),     // (not shown)
            ended: true,
            ends: "2026-11-30".to_string(),       // (not shown)
            latest_in_cycle: "1.4.3".to_string(), // (not shown)
            newest_cycle: "2.0".to_string(),      // (not shown)
            credit: credit("endoflife.date", "https://endoflife.date/", "MIT"), // (not shown)
        }),
        anti_features: Some(antifeatures::AntiFeatures {
            found: vec![antifeatures::AntiFeature {
                id: "Tracking".to_string(), // (not shown)
                meaning: "Tracks or reports your activity, even if that can be turned off".to_string(), // (not shown)
                detail: "Sends crash reports unless they are turned off.".to_string(), // (not shown)
            }],
            credit: credit("F-Droid", "https://f-droid.org/", "AGPL-3.0"), // (not shown)
        }),
        ..Meta::default()
    }
}

#[cfg(test)]
mod tests;
