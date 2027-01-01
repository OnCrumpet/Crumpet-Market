//! What a price on sale is shown with, in every place that shows one: how much is off, the
//! usual price (grey, struck through) and the price now, whole and inside its place.
//!
//! (Not looked at here: that the usual price has its line and that the price now is green.
//! Those are for the eye, in pictures of the real app; `contrast.rs` checks they can be read.)

use super::*;
use crumpet_market::{CompareCell, CompareRow, CompareSource, Section, SourceTab, Weighed};
use slint::{LogicalSize, ModelRc, VecModel};

/// What must be read in a place: the price now, the usual one and how much is off.
type Sale<'a> = (&'a str, &'a str, &'a str);

const HOLLOW_PEAKS: Sale = ("$5.99", "$19.99", "−70%");
const MADE_UP: Sale = ("$7.29", "$24.28", "−71%");
/// The same in one of the longest ways a store writes a price.
const LONG: Sale = ("CDN$ 39.98", "CDN$ 79.98", "−51%");

fn list<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
}

/// The place (a component by its name, or the whole window for "") that has all three words
/// of this sale; and that none of them is cut short or runs out of it.
fn whole(s: &Session, inside: &str, (now, was, off): Sale, what: &str) {
    settle();
    let root = s.ui.root_element();
    let places = match inside {
        "" => vec![root.clone()],
        name => root.query_descendants().match_inherits(name).find_all(),
    };
    assert!(!places.is_empty(), "{what}: no {inside} is drawn");
    let usual = format!("Usually {was}");
    let found = |place: &ElementHandle, words: &str| {
        place.query_descendants().match_accessible_label(words).find_all().into_iter().next()
    };
    let place = places.iter().find(|place| found(place, now).is_some());
    let place = place.unwrap_or_else(|| {
        let words = |place: &ElementHandle| -> Vec<String> {
            let all = place.query_descendants().match_predicate(|_| true).find_all();
            all.iter().filter_map(|one| Some(one.accessible_label()?.to_string())).collect()
        };
        panic!("{what}: {now} is in no {inside}, only {:?}", places.iter().map(words).collect::<Vec<_>>())
    });
    let (at, size) = (place.absolute_position(), place.size());
    assert!(at.x + size.width <= root.size().width + 0.5, "{what}: {inside} runs out of the window");
    for words in [now, &usual, off] {
        let word = found(place, words).unwrap_or_else(|| panic!("{what}: {words} is missing"));
        let (w_at, w_size) = (word.absolute_position(), word.size());
        assert!(
            w_at.x >= at.x - 0.5 && w_at.x + w_size.width <= at.x + size.width + 0.5,
            "{what}: {words} runs from {} to {}, its place from {} to {}",
            w_at.x,
            w_at.x + w_size.width,
            at.x,
            at.x + size.width
        );
        assert!(w_at.y >= at.y - 0.5 && w_at.y + w_size.height <= at.y + size.height + 0.5, "{what}: {words}");
    }
    // What is in the corner of its card does not run out of it either.
    for pill in place.query_descendants().match_inherits("CornerPill").find_all() {
        let (from, to) = (pill.absolute_position().x, pill.absolute_position().x + pill.size().width);
        assert!(
            from >= at.x - 0.5 && to <= at.x + size.width + 0.5,
            "{what}: the corner runs from {from} to {to}, its place from {} to {}",
            at.x,
            at.x + size.width
        );
    }
    // Cut short, the price now would be narrower for its letters than the usual one, which
    // is in smaller ones ("$…" beside "$19.99").
    let wide = |words: &str, letters: &str| found(place, words).unwrap().size().width / letters.chars().count() as f32;
    assert!(wide(now, now) >= wide(&usual, was) * 0.95, "{what}: {now} is cut short");
}

fn on_sale() -> AppCard {
    priced(MADE_UP)
}

fn priced((now, was, off): Sale) -> AppCard {
    AppCard {
        id: "made-up".into(),
        name: "Salegame".into(),
        source: "Steam".into(),
        source_hue: 1,
        summary: "A made-up game.".into(),
        price: now.into(),
        was: was.into(),
        discount: off.into(),
        ..Default::default()
    }
}

/// A game's wide picture, in the shape Steam has it.
fn wide_picture() -> slint::Image {
    slint::Image::from_rgba8(slint::SharedPixelBuffer::new(616, 353))
}

/// The same, with something else than how much is off in the corner of its card.
fn with_other_corners(sale: Sale) -> Vec<(&'static str, AppCard)> {
    vec![
        ("on sale", priced(sale)),
        ("installed", AppCard { installed: true, ..priced(sale) }),
        ("a word of caution", AppCard { alert: "Anti-cheat may not work".into(), ..priced(sale) }),
    ]
}

/// Home, with one row of this look and these apps.
fn home_with(s: &Session, look: i32, apps: Vec<AppCard>) {
    // (The lists that the end of the page brings come first, not in place of this one.)
    for _ in 0..12 {
        let Some(last) = s.store().get_sections().iter().last() else { break };
        s.store().invoke_row_seen(last.title);
    }
    let section = Section { title: "Test".into(), look, apps: list(apps), ..Default::default() };
    s.store().set_sections(list(vec![section]));
}

/// The same on a TV. (Empty rows after it: near the end of them more are fetched.)
fn tv_home_with(s: &Session, look: i32, apps: Vec<AppCard>) {
    let row = Section { title: "Test".into(), look, apps: list(apps), ..Default::default() };
    let after = (0..5).map(|i| Section { title: format!("After {i}").into(), ..Default::default() });
    s.store().set_tv_rows(list(std::iter::once(row).chain(after).collect()));
}

#[test]
fn a_sale_is_whole_on_every_card_of_a_computers_and_a_phones_home() {
    for (shell, width, looks) in [
        (Shell::Desktop, 700.0, [(0, "AppTile"), (1, "SaleTile"), (5, "SideRow"), (10, "ChartEntry")]),
        (Shell::Desktop, 900.0, [(0, "AppTile"), (1, "SaleTile"), (5, "SideRow"), (10, "ChartEntry")]),
        (Shell::Desktop, 1280.0, [(0, "AppTile"), (1, "SaleTile"), (5, "SideRow"), (10, "ChartEntry")]),
        (Shell::Mobile, 360.0, [(0, "AppRow"), (1, "SaleTile"), (5, "SideRow"), (10, "ChartEntry")]),
    ] {
        let s = start(if shell == Shell::Mobile { "android-arm64" } else { "windows-x64" }, shell);
        s.ui.window().set_size(LogicalSize::new(width, 3000.0));
        for (look, place) in looks {
            for sale in [MADE_UP, LONG] {
                for (corner, card) in with_other_corners(sale) {
                    // (With a wide picture, as most games come: how much is off may be on it.)
                    let card = if look == 1 { AppCard { icon: wide_picture(), ..card } } else { card };
                    home_with(&s, look, vec![card.clone(), card]);
                    whole(&s, place, sale, &format!("{shell:?} {width}, {place}, {corner}"));
                }
            }
        }
    }
}

/// What a game is, in more than the two lines a tile has for it.
const ABOUT: &str = "A made-up game about a forge under a mountain, its last smith and the winter that will not \
    end, told over nine evenings by everybody who ever owed them anything, and by one who still does today.";
const DEAR: Sale = ("$38.99", "$59.99", "−35%");

/// A game on sale with all a store says of it.
fn told(sale: Sale) -> AppCard {
    AppCard {
        icon: wide_picture(),
        summary: ABOUT.into(),
        byline: "Quiet Forge".into(),
        rating: "4.7".into(),
        rating_mark: "94%".into(),
        rating_said: "94% · 28K".into(),
        ..priced(sale)
    }
}

/// The tiles of the banner of what is on sale, with these games in it.
fn sale_tiles(s: &Session, games: Vec<AppCard>) -> Vec<ElementHandle> {
    let count = games.len();
    home_with(s, 1, games);
    settle();
    let tiles = s.ui.root_element().query_descendants().match_inherits("SaleTile").find_all();
    assert_eq!(tiles.len(), count);
    tiles
}

/// These words in a tile, all of them inside it and each under the one before.
fn in_order(tile: &ElementHandle, words: &[&str], what: &str) {
    let mut under = tile.absolute_position().y;
    let foot = under + tile.size().height;
    for said in words {
        let word = tile.query_descendants().match_accessible_label(*said).find_all().into_iter().next();
        let word = word.unwrap_or_else(|| panic!("{what}: {said:?} is not on the tile"));
        let (y, height) = (word.absolute_position().y, word.size().height);
        assert!(height > 1.0 && word.size().width > 1.0, "{what}: {said:?} has no room");
        assert!(y >= under - 0.5, "{what}: {said:?} at {y} lies on what is above it, which ends at {under}");
        assert!(y + height <= foot + 0.5, "{what}: {said:?} ends at {}, its tile at {foot}", y + height);
        under = y + height;
    }
}

#[test]
fn a_game_on_sale_says_who_made_it_and_what_players_think_of_it() {
    let broad: &[&str] = &["Salegame", "Quiet Forge", "94% · 28K", "Steam", DEAR.0, ABOUT];
    let narrow: &[&str] = &["Salegame", "Quiet Forge", "94% · 28K", DEAR.0];
    for (shell, width, games, words) in [
        (Shell::Desktop, 2293.0, 4, broad),
        (Shell::Desktop, 1920.0, 4, broad),
        (Shell::Desktop, 1600.0, 4, narrow),
        (Shell::Desktop, 1280.0, 4, narrow),
        // (Three share the room of four, and one has it to itself.)
        (Shell::Desktop, 1600.0, 3, broad),
        (Shell::Desktop, 1280.0, 1, broad),
        (Shell::Desktop, 900.0, 4, narrow),
        (Shell::Mobile, 800.0, 4, narrow),
        (Shell::Mobile, 412.0, 4, narrow),
        (Shell::Mobile, 360.0, 2, narrow),
    ] {
        let what = format!("{shell:?} {width}, {games} games");
        let s = start(if shell == Shell::Mobile { "android-arm64" } else { "windows-x64" }, shell);
        s.ui.window().set_size(LogicalSize::new(width, 3000.0));
        for (corner, card) in [
            ("on sale", told(DEAR)),
            ("installed", AppCard { installed: true, ..told(DEAR) }),
            ("a word of caution", AppCard { alert: "Anti-cheat may not work".into(), ..told(DEAR) }),
        ] {
            // (With how much is off beside it, a phone's price takes the maker's line.)
            let words: &[&str] =
                if shell == Shell::Mobile && corner != "on sale" { &["Salegame", "94% · 28K", DEAR.0] } else { words };
            for tile in sale_tiles(&s, vec![card; games]) {
                in_order(&tile, words, &format!("{what}, {corner}"));
            }
            whole(&s, "SaleTile", DEAR, &format!("{what}, {corner}"));
        }
        // A long price takes two lines, and all of the tile still fits. (On a narrow one the
        // second is the maker's.)
        let long: &[&str] = if words == broad {
            &["Salegame", "Quiet Forge", "94% · 28K", "Steam", LONG.0, ABOUT]
        } else {
            &["Salegame", "94% · 28K", LONG.0]
        };
        for tile in sale_tiles(&s, vec![AppCard { installed: true, ..told(LONG) }; games]) {
            in_order(&tile, long, &format!("{what}, a long price"));
        }
        whole(&s, "SaleTile", LONG, &format!("{what}, a long price"));
    }
}

#[test]
fn a_game_on_sale_with_little_known_of_it_says_that_much() {
    let s = start("windows-x64", Shell::Desktop);
    let bare = |summary: &str| AppCard { summary: summary.into(), more: "Version 2".into(), ..priced(DEAR) };
    s.ui.window().set_size(LogicalSize::new(2293.0, 3000.0));
    for tile in sale_tiles(&s, vec![AppCard { byline: "Puzzle".into(), ..bare("") }; 4]) {
        in_order(&tile, &["Salegame", "Puzzle", "Steam", DEAR.0, "Version 2"], "little known");
    }
    // Where the tile is narrow, what the game is stands in the place of what is not known.
    s.ui.window().set_size(LogicalSize::new(1280.0, 3000.0));
    for tile in sale_tiles(&s, vec![bare("A made-up game."); 4]) {
        in_order(&tile, &["Salegame", "Version 2", "A made-up game.", DEAR.0], "no maker, no rating");
    }
}

#[test]
fn a_sale_is_whole_among_a_searchs_results() {
    for (shell, width, place) in [
        (Shell::Desktop, 700.0, "ResultRow"),
        (Shell::Desktop, 900.0, "ResultRow"),
        (Shell::Desktop, 1080.0, "ResultRow"),
        (Shell::Desktop, 1280.0, "ResultRow"),
        (Shell::Mobile, 360.0, "AppRow"),
    ] {
        let s = start("linux-x64-fedora", shell);
        s.ui.window().set_size(LogicalSize::new(width, 1500.0));
        s.app.search(&s.ui, "orchard");
        let found = |card| AppCard { matched: "Salegame".into(), matched_what: "Name".into(), ..card };
        for (corner, card) in with_other_corners(MADE_UP) {
            s.store().set_results(list(vec![found(card)]));
            whole(&s, place, MADE_UP, &format!("{shell:?} {width}, a result, {corner}"));
        }
        // Another of its sources has it for less, and that is a sale.
        let card = AppCard {
            price: "$29.99".into(),
            was: SharedString::new(),
            discount: SharedString::new(),
            cheaper: "$7.29 on GOG".into(),
            cheaper_was: MADE_UP.1.into(),
            cheaper_off: MADE_UP.2.into(),
            ..on_sale()
        };
        s.store().set_results(list(vec![found(card)]));
        whole(&s, place, ("$7.29 on GOG", MADE_UP.1, MADE_UP.2), &format!("{shell:?} {width}, less elsewhere"));
    }
}

#[test]
fn a_sale_is_whole_on_every_row_of_a_tvs_home() {
    for (width, height) in [(1920.0, 1080.0), (1280.0, 800.0)] {
        let s = start("linux-tv", Shell::Tv);
        s.ui.window().set_size(LogicalSize::new(width, height));
        for (look, place) in [(0, "TvTile"), (1, "TvSaleBanner"), (3, "TvPicksBanner")] {
            for (corner, card) in with_other_corners(LONG) {
                // By itself, and as most games come: with a wide picture.
                for card in [card.clone(), AppCard { icon: wide_picture(), ..card }] {
                    tv_home_with(&s, look, vec![card]);
                    whole(&s, place, LONG, &format!("{width}: {place}, {corner}"));
                }
            }
        }
    }
}

/// Nothing on the first of these tiles' pictures lies on something else there: how much is
/// off, what the corner says and where the app is from. (Says whether the last was there: a
/// low picture goes without.)
fn apart(s: &Session, inside: &str, off: &str, what: &str) -> bool {
    let places = s.ui.root_element().query_descendants().match_inherits(inside).find_all();
    let place = places.first().unwrap_or_else(|| panic!("{what}: no {inside}"));
    let mut on_it: Vec<(String, ElementHandle)> = Vec::new();
    for kind in ["CornerPill", "SourceChip"] {
        let found = place.query_descendants().match_inherits(kind).find_all();
        on_it.extend(found.into_iter().map(|one| (kind.to_string(), one)));
    }
    // (In the corner itself, where that has nothing else to say.)
    let in_the_corner = on_it.iter().any(|(_, one)| one.accessible_label().is_some_and(|said| said == off));
    if !in_the_corner {
        let found = place.query_descendants().match_accessible_label(off).find_all();
        on_it.extend(found.into_iter().map(|one| (off.to_string(), one)));
    }
    assert!(on_it.len() >= if in_the_corner { 1 } else { 2 }, "{what}: only {} on the picture", on_it.len());
    for (i, (name, one)) in on_it.iter().enumerate() {
        for (other_name, other) in &on_it[i + 1..] {
            let (a, a_size, b, b_size) = (one.absolute_position(), one.size(), other.absolute_position(), other.size());
            let across = (a.x + a_size.width).min(b.x + b_size.width) - a.x.max(b.x);
            let down = (a.y + a_size.height).min(b.y + b_size.height) - a.y.max(b.y);
            assert!(across <= 0.5 || down <= 0.5, "{what}: {name} and {other_name} share {across} by {down}");
        }
    }
    on_it.iter().any(|(name, _)| name == "SourceChip")
}

/// The banners among those rows, as full as they come and at the sizes that leave each game
/// the least room (the narrowest tile, the lowest picture), with the longest of what may
/// stand beside a sale: another thing in the corner, a source with others that is for TVs,
/// and a price of twelve letters.
#[test]
fn a_sale_is_whole_in_each_banner_of_a_tvs_home() {
    const LONGEST: Sale = ("COL$ 199.900", "COL$ 249.900", "−20%");
    let (full, small) = ((1920.0, 1080.0), (1280.0, 800.0));
    for (text_size, (width, height)) in [(1.0, full), (1.15, full), (1.3, full), (1.0, small), (1.3, small)] {
        let s = start("linux-tv", Shell::Tv);
        s.ui.window().set_size(LogicalSize::new(width, height));
        s.store().set_text_size(text_size);
        let cards = |sale| {
            let mut cards = with_other_corners(sale);
            cards.push(("an update", AppCard { installed: true, has_update: true, ..priced(sale) }));
            cards.into_iter().map(|(corner, card)| (corner, AppCard { fit: 1, more_sources: 1, ..card }))
        };
        for (look, count) in [(1, 5), (5, 4), (10, 6)] {
            for sale in [LONG, LONGEST] {
                for (corner, card) in cards(sale) {
                    for card in [card.clone(), AppCard { icon: wide_picture(), ..card }] {
                        let what = format!("{width} at {text_size}: look {look}, {corner}");
                        tv_home_with(&s, look, vec![card; count]);
                        whole(&s, "TvStop", sale, &what);
                        if look != 5 {
                            let from = apart(&s, "TvStop", sale.2, &what);
                            assert!(from || width < 1900.0, "{what}: no source on the picture");
                        }
                    }
                }
            }
        }
        for (sale, (corner, app)) in
            [LONG, LONGEST].into_iter().flat_map(|sale| cards(sale).map(move |card| (sale, card)))
        {
            let review = crumpet_market::HomeReview {
                app: app.clone(),
                stars: 5,
                title: "It runs well".into(),
                text: "Not one crash in a week.".into(),
                by: "Marta".into(),
            };
            s.store().set_home_review(review);
            tv_home_with(&s, 7, vec![app]);
            let what = format!("{width} at {text_size}: a review, {corner}");
            whole(&s, "TvReviewBanner", sale, &what);
            apart(&s, "TvReviewBanner", sale.2, &what);
        }
    }
}

#[test]
fn a_sale_is_whole_on_todays_picks() {
    for (shell, width, place) in
        [(Shell::Desktop, 900.0, "Picks"), (Shell::Desktop, 1280.0, "Picks"), (Shell::Mobile, 360.0, "Picks")]
    {
        let s = start("linux-x64-fedora", shell);
        s.ui.window().set_size(LogicalSize::new(width, 1080.0));
        s.store().set_picks(list(vec![on_sale()]));
        s.store().set_pick_looks(list(vec![PickLook::default()]));
        whole(&s, place, MADE_UP, &format!("{shell:?} {width}, a pick"));
    }
}

/// The top of a TV's home page, for the game the remote is on. (The banner under it says
/// the same prices: looked for in the header's own label.)
#[test]
fn the_top_of_a_tvs_home_says_the_whole_sale() {
    for (width, height) in [(1920.0, 1080.0), (1280.0, 800.0)] {
        let s = start("linux-x64-fedora", Shell::Tv);
        s.ui.window().set_size(LogicalSize::new(width, height));
        s.tv_down_to("Hollow Peaks");
        whole(&s, "TvChip", HOLLOW_PEAKS, &format!("{width}: the header"));
    }
}

/// The button that buys it, in each of its forms: all on one line, over two on a handheld,
/// and on a narrow phone with the price under the button.
#[test]
fn the_button_that_buys_it_says_the_whole_sale() {
    for (shell, width, height, place) in [
        (Shell::Desktop, 1280.0, 1000.0, "MainBar"),
        (Shell::Mobile, 412.0, 1000.0, "MainBar"),
        (Shell::Mobile, 320.0, 1000.0, "DetailsBody"),
        (Shell::Tv, 1920.0, 1080.0, "TvButton"),
        (Shell::Tv, 1280.0, 800.0, "TvButton"),
    ] {
        // (Steam is there: without it the button is for getting Steam.)
        STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![std::env::temp_dir()]));
        let s = start("linux-x64-arch", shell);
        STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
        s.ui.window().set_size(LogicalSize::new(width, height));
        s.app.open(&s.ui, "steam:4100010");
        whole(&s, place, HOLLOW_PEAKS, &format!("{shell:?} {width}, the button"));
    }
}

/// The switch between an app's sources, and the sources side by side.
#[test]
fn a_source_that_has_it_on_sale_says_the_whole_sale() {
    let (now, was, off) = MADE_UP;
    let sources = || {
        let steam = SourceTab { id: "steam:1".into(), label: "Steam".into(), hue: 1, on: true, ..Default::default() };
        let gog = SourceTab {
            id: "gog:1".into(),
            label: "GOG".into(),
            hue: 2,
            fact: now.into(),
            was: was.into(),
            off: off.into(),
            why: "No copy protection".into(),
            ..Default::default()
        };
        list(vec![steam, gog])
    };
    for (shell, width) in [(Shell::Desktop, 1280.0), (Shell::Mobile, 412.0), (Shell::Tv, 1920.0)] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(LogicalSize::new(width, 1080.0));
        s.app.open(&s.ui, "steam:4100010");
        s.store().set_source_tabs(sources());
        whole(&s, "", MADE_UP, &format!("{shell:?}, a source's tab"));
        // Installed from there, or theirs: what it is sold for now is nothing to them.
        for (state, said) in [(1, "Installed"), (2, "Yours")] {
            let all = sources();
            let theirs = all.iter().map(|tab| match tab.was.is_empty() {
                true => tab,
                false => SourceTab { state, fact: said.into(), ..tab },
            });
            s.store().set_source_tabs(list(theirs.collect()));
            settle();
            assert!(s.has(said), "{shell:?}");
            assert!(!s.has(&format!("Usually {was}")) && !s.has(off), "{shell:?}: {said}, and no sale");
        }
        // Set side by side, by itself: the tabs say no price now.
        s.store().set_source_list(sources());
        let bare = sources();
        let bare = bare.iter().map(|tab| SourceTab { was: "".into(), off: "".into(), fact: "".into(), ..tab });
        s.store().set_source_tabs(list(bare.collect()));
        settle();
        s.activate("Compare");
        let price = |text: &str| CompareCell { text: text.into(), ..Default::default() };
        let sale = CompareCell { was: was.into(), off: off.into(), ..price(now) };
        s.store().set_compare_sources(list(vec![
            CompareSource { id: "steam:1".into(), label: "Steam".into(), on: true, ..Default::default() },
            CompareSource { id: "gog:1".into(), label: "GOG".into(), ..Default::default() },
        ]));
        let cells = list(vec![price("$24.28"), sale]);
        s.store().set_compare_rows(list(vec![CompareRow { name: "Price".into(), price: true, cells }]));
        if shell == Shell::Tv {
            // (On the left each source has its fact, on the right what the one the remote is
            // on has: the first has no sale, the second has.)
            s.store().set_source_list(list(
                sources().iter().map(|tab| SourceTab { was: "".into(), fact: "".into(), ..tab }).collect(),
            ));
            settle();
            assert!(!s.has(&format!("Usually {was}")), "{shell:?}: the first is not on sale");
            s.press(Key::DownArrow);
            whole(&s, "TvCompareFact", MADE_UP, &format!("{shell:?}, what a source has"));
            continue;
        }
        whole(&s, "ComparePanel", MADE_UP, &format!("{shell:?}, the sources side by side"));
    }
}

/// Apps that do the same job, in their list and set side by side.
#[test]
fn a_similar_app_on_sale_says_the_whole_sale() {
    let (now, was, off) = MADE_UP;
    let one = |name: &str| Weighed { name: name.into(), price: "Free".into(), ..Default::default() };
    let s = start("linux-x64-arch", Shell::Desktop).tall();
    s.app.open(&s.ui, "steam:4100010");
    s.store().set_similar_kind("Roguelite".into());
    s.store().set_similar(list(vec![on_sale()]));
    whole(&s, "SimilarPanel", MADE_UP, "its row");
    // (The row gives way to a card without a price, so that only the table can say it.)
    s.store().set_similar(list(vec![AppCard { price: "".into(), was: "".into(), discount: "".into(), ..on_sale() }]));
    let dear = Weighed { price: now.into(), was: was.into(), off: off.into(), ..one("Salegame") };
    s.store().set_weighed(list(vec![one("Hollow Peaks"), dear]));
    settle();
    s.click("Compare these apps side by side");
    whole(&s, "WeighCell", MADE_UP, "the comparison");
}

/// What it costs at each store, and what is sold to add to it.
#[test]
fn its_prices_and_its_add_ons_say_the_whole_sale() {
    let addon = AppCard { name: "Addon".into(), ..on_sale() };
    for (shell, width) in [(Shell::Desktop, 1280.0), (Shell::Mobile, 412.0), (Shell::Tv, 1920.0), (Shell::Tv, 1280.0)] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(LogicalSize::new(width, if shell == Shell::Tv { width * 0.5625 } else { 2000.0 }));
        s.app.open(&s.ui, "steam:4100010");
        let row = s.store().get_price_rows().row_data(0).expect("its price at Steam");
        assert_eq!((row.price.as_str(), row.was.as_str(), row.off.as_str()), HOLLOW_PEAKS, "{shell:?}");
        s.store().set_price_rows(list(vec![crumpet_market::PriceRow {
            price: MADE_UP.0.into(),
            was: MADE_UP.1.into(),
            off: MADE_UP.2.into(),
            ..row
        }]));
        settle();
        if shell == Shell::Tv {
            s.activate("About");
            // (They are in a column that shows nothing past its edge.)
            whole(&s, "TvAside", MADE_UP, &format!("{shell:?} {width}, its prices"));
            // The same facts again, on the page that reads them in full.
            s.tv_down_to("Technical details");
            s.press(Key::Return);
            whole(&s, "TvReader", MADE_UP, &format!("TV {width}, the facts in full"));
            s.press(Key::Return);
        }
        // On a desk and a phone they are under Compare, beside the sources.
        if shell != Shell::Tv {
            let shop = s.store().get_price_rows().row_data(0).unwrap();
            s.store().set_price_rows(list(vec![crumpet_market::PriceRow {
                store: "Made-up Shop".into(),
                link: "https://shop.invalid/".into(),
                id: "".into(),
                ..shop
            }]));
            s.store().set_price_elsewhere(true);
            s.store().set_price_more(true);
            settle();
            s.activate("Prices");
            whole(&s, "ComparePanel", MADE_UP, &format!("{shell:?} {width}, another shop's"));
            s.activate("Close the list of sources");
        }
        s.store().set_price_rows(ModelRc::default());
        s.store().set_add_ons(list(vec![addon.clone()]));
        settle();
        s.activate("Add-ons");
        if shell == Shell::Tv {
            // (The remote on it brings the whole card into view.)
            s.press(Key::DownArrow);
        }
        whole(&s, "", MADE_UP, &format!("{shell:?} {width}, an add-on"));
    }
}

/// The page of a game on sale in a window of this size. (Steam is there: without it the button is for
/// getting Steam.)
fn a_games_page(shell: Shell, width: f32, height: f32) -> Session {
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![std::env::temp_dir()]));
    let s = start("linux-x64-arch", shell);
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
    s.ui.window().set_size(LogicalSize::new(width, height));
    s.app.open(&s.ui, "steam:4100010");
    s
}

/// The main button of a TV app's page, with larger text, one of the longest prices and in
/// every language: it keeps all its words beside the price.
#[test]
fn a_tvs_button_keeps_its_words_beside_a_sale_in_every_language() {
    for (width, height) in [(1920.0, 1080.0), (1280.0, 800.0)] {
        let s = a_games_page(Shell::Tv, width, height);
        for (size, (now, was, off)) in
            [1.0, 1.15, 1.3].into_iter().flat_map(|size| [(size, HOLLOW_PEAKS), (size, LONG)])
        {
            s.store().set_text_size(size);
            let app = s.store().get_app();
            s.store().set_app(AppCard { price: now.into(), was: was.into(), discount: off.into(), ..app });
            whole(&s, "TvButton", (now, was, off), &format!("{width}, text {size}, {now}, the button"));
            for language in ["en", "ar", "de", "es", "fr", "hi", "it", "ja", "ko", "pt", "ru", "zh"] {
                let words = button_says(&s, language);
                button_keeps_its_words(&s, &words, now, &format!("{width}, text {size}, {now}"));
            }
        }
    }
}

/// The same with the facts beside a TV app's page: they are in a column that shows nothing
/// past its edge.
#[test]
fn a_long_price_stays_inside_the_facts_of_a_tvs_app_page() {
    for (width, height) in [(1920.0, 1080.0), (1280.0, 800.0)] {
        for size in [1.0, 1.3] {
            let s = a_games_page(Shell::Tv, width, height);
            s.store().set_text_size(size);
            let row = s.store().get_price_rows().row_data(0).expect("its price at Steam");
            s.activate("About");
            // (Further down, so that the top of the page makes room for them.)
            s.tv_down_to("Is this the same app as another listing?");
            for (now, was, off) in [HOLLOW_PEAKS, LONG] {
                let row =
                    crumpet_market::PriceRow { price: now.into(), was: was.into(), off: off.into(), ..row.clone() };
                s.store().set_price_rows(list(vec![row]));
                whole(&s, "TvAside", (now, was, off), &format!("{width}, text {size}, {now}, the facts"));
            }
        }
    }
}

/// The main button's words are now "Open its store page" as this language has it.
/// (Words are put into it: what the code says is in one language for all these tests.)
fn button_says(s: &Session, language: &str) -> String {
    let says = "Open its store page";
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("i18n/{language}.json"));
    let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let words = if language == "en" { says } else { all[says].as_str().expect("it is translated") };
    let mut option = s.store().get_options().row_data(0).expect("a way to get it");
    option.verb = words.into();
    s.store().get_options().set_row_data(0, option);
    settle();
    words.to_string()
}

/// The button with this price says these words, and they are no higher than it is: of three
/// lines in it, only the middle one was to be seen.
fn button_keeps_its_words(s: &Session, said: &str, price: &str, what: &str) {
    let buttons = s.ui.root_element().query_descendants().match_inherits("TvButton").find_all();
    let has = |button: &ElementHandle| button.query_descendants().match_accessible_label(price).find_first().is_some();
    let button = buttons.into_iter().find(has).unwrap_or_else(|| panic!("{what}: no button with {price}"));
    assert_eq!(button.accessible_label().unwrap_or_default(), said, "{what}");
    let words = button.query_descendants().match_accessible_label(said).find_all();
    let words = words.iter().map(|words| words.size().height).fold(0.0, f32::max);
    assert!(words > 0.0, "{what}: {said:?} is not drawn");
    // (Less than the button, not as high: then it would be the room for them that is measured.)
    assert!(words < button.size().height - 0.5, "{what}: {said:?} is {words} high in {}", button.size().height);
}

/// The figures beside a computer's main button, which carries the price before the sale too, stay
/// clear of the checks beside them: where there is no room for both, they are under the button.
#[test]
fn the_figures_beside_a_sale_stay_clear_of_the_checks() {
    let (mut beside, mut below) = (0, 0);
    for width in [1000.0, 1100.0, 1280.0, 1440.0, 1920.0] {
        let s = a_games_page(Shell::Desktop, width, 800.0);
        for (now, was, off) in [HOLLOW_PEAKS, LONG] {
            let app = s.store().get_app();
            let (fig1, fig2) = ("96%".into(), "920k".into());
            let (fig1_note, fig2_note) = ("say it is good".into(), "reviews on Steam".into());
            let sale = AppCard { price: now.into(), was: was.into(), discount: off.into(), ..app };
            s.store().set_app(AppCard { fig1, fig1_note, fig2, fig2_note, ..sale });
            for language in ["en", "ru"] {
                button_says(&s, language);
                let what = format!("{width}, {now}, {language}");
                let all = s.store().get_glance_all().row_count();
                assert!(all > 1, "{what}: there are checks");
                let checks = s.labelled(&format!("All {all} things about it"));
                let checks = checks.first().unwrap_or_else(|| panic!("{what}: no checks"));
                let edge = checks.absolute_position().x;
                let drawn =
                    |words: &str| s.labelled(words).first().cloned().unwrap_or_else(|| panic!("{what}: {words}"));
                let last = drawn("reviews on Steam");
                let right = last.absolute_position().x + last.size().width;
                // (In a narrow window the checks are a line of their own, under all of this.)
                let over = last.absolute_position().y + last.size().height <= checks.absolute_position().y;
                assert!(right <= edge || over, "{what}: to {right}, and the checks begin at {edge}");
                let bars = s.ui.root_element().query_descendants().match_inherits("MainBar").find_all();
                let bar = bars.first().unwrap();
                let under = last.absolute_position().y > bar.absolute_position().y + bar.size().height;
                *(if under { &mut below } else { &mut beside }) += 1;
            }
        }
    }
    assert!(beside > 0 && below > 0, "{beside} beside it, {below} below");
}

/// The bar that stays on a computer while reading down an app's page: its button is inside the
/// window, and has the whole sale or, where there is no room for it, no price at all.
#[test]
fn the_bar_that_stays_says_the_whole_sale_or_no_price() {
    for width in [700.0, 760.0, 820.0, 900.0, 1100.0, 1280.0] {
        let s = a_games_page(Shell::Desktop, width, 500.0);
        settle();
        for _ in 0..3 {
            let position = slint::LogicalPosition::new(width * 0.6, 300.0);
            s.ui.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -200.0 });
            settle();
        }
        for (now, was, off) in [HOLLOW_PEAKS, LONG] {
            let app = s.store().get_app();
            s.store().set_app(AppCard { price: now.into(), was: was.into(), discount: off.into(), ..app });
            for language in ["en", "ru"] {
                let said = button_says(&s, language);
                let what = format!("{width}, {now}, {language}: the bar that stays");
                let bars = s.ui.root_element().query_descendants().match_inherits("MainBar").find_all();
                let bar = bars.iter().find(|bar| bar.absolute_position().y < 120.0);
                let bar = bar.unwrap_or_else(|| panic!("{what} is not there"));
                assert!(bar.absolute_position().x + bar.size().width <= width - 16.0, "{what} runs out of the window");
                let has = |words: &str| bar.query_descendants().match_accessible_label(words).find_first().is_some();
                assert!(has(&said), "{what} does not say {said}");
                if width >= 900.0 || has(now) || has(off) {
                    whole(&s, "MainBar", (now, was, off), &what);
                }
            }
        }
    }
}
