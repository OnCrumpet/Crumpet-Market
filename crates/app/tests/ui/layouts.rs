//! The desktop and phone layouts: keys, fitting the screen, names for screen readers.

use super::*;

#[test]
fn escape_leaves_the_app_page_on_desktop() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Tidewave");
    assert!(s.store().get_details_open());
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
}

#[test]
fn desktop_works_without_a_mouse() {
    let s = start("linux-x64-debian", Shell::Desktop);
    // Tab walks the sidebar: Discover, Search, Library, Plugins, Settings.
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 2, "third Tab stop is Library");
    s.press(Key::Tab);
    s.press(" ");
    assert_eq!(s.store().get_page(), 6, "Space activates like Enter");
    s.press(Key::Tab);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 3, "and Settings is the last");

    // Keep tabbing from the sidebar into the page until an app opens with Enter.
    let s = start("linux-x64-debian", Shell::Desktop);
    let mut opened = false;
    for _ in 0..12 {
        s.press(Key::Tab);
        if s.labelled("View Tidewave").is_empty() {
            break;
        }
    }
    for _ in 0..12 {
        s.press(Key::Return);
        if s.store().get_details_open() {
            opened = true;
            break;
        }
        s.press(Key::Tab);
    }
    assert!(opened, "an app can be opened with Tab and Enter alone");
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
}

/// Everything that can be pressed can be reached with Tab, on the desktop and on a
/// phone with a keyboard: a person who cannot use a pointer misses nothing.
#[test]
fn tab_reaches_everything_that_can_be_pressed() {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    use std::collections::BTreeSet;
    let seed = r#"{"settings":{"welcomed":true},"recent_searches":["editor"],"library":[
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","label":"AppImage · x86_64","installed_at":1794000000},
        {"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0"}]}"#;
    let misses = std::cell::RefCell::new(Vec::new());
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start_with(preset, shell, Some(seed));
        // Tall enough for every page to be in view at once: what has scrolled out of
        // view cannot be looked for, and Tab scrolls the page as it goes.
        let width = if shell == Shell::Mobile { 400.0 } else { 1280.0 };
        s.ui.window().set_size(slint::LogicalSize::new(width, 12000.0));
        s.app.check_updates(&s.ui, false);
        let walk = |what: &str| {
            // What comes into view fades in, once a moment has passed: a control halfway
            // there is still a control.
            for _ in 0..2 {
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
            }
            let mut wanted = BTreeSet::new();
            for role in [AccessibleRole::Button, AccessibleRole::Tab, AccessibleRole::Switch] {
                for element in s.ui.root_element().query_descendants().match_accessible_role(role).find_all() {
                    let size = element.size();
                    // (One that cannot be pressed yet is passed over, as it should be.)
                    let shown = size.width > 0.0 && size.height > 0.0 && element.computed_opacity() > 0.0;
                    if shown && element.accessible_enabled() != Some(false) {
                        wanted.insert(element.accessible_label().unwrap_or_default().to_string());
                    }
                }
            }
            let mut reached = BTreeSet::new();
            for _ in 0..400 {
                s.press(Key::Tab);
                reached.extend(s.focused());
                if reached.is_superset(&wanted) {
                    break;
                }
            }
            let missed: Vec<_> = wanted.difference(&reached).collect();
            if !missed.is_empty() {
                misses.borrow_mut().push(format!("{preset} {what}: {missed:?}"));
            }
        };
        // Tab to a control and press it with Return, as the person would.
        let press = |label: &str| {
            for _ in 0..400 {
                s.press(Key::Tab);
                if s.focused().as_deref() == Some(label) {
                    s.press(Key::Return);
                    return;
                }
            }
            panic!("{preset}: Tab never reaches {label:?}");
        };
        walk("discover");
        for page in 1..=6 {
            s.store().set_page(page);
            walk(&format!("page {page}"));
        }
        s.store().set_page(3);
        for section in 0..=6 {
            s.store().set_settings_section(section);
            walk(&format!("settings section {section}"));
        }
        s.store().set_page(0);
        s.app.search(&s.ui, "lumen");
        walk("search results");
        s.app.open(&s.ui, "github:tidewave/tidewave");
        walk("app page");
        // (What each is called once it is open.)
        // Each tab of the page in turn, and what lies folded under two of them.
        for tab in ["Files and versions", "Reviews", "News", "About", "Safety"] {
            if s.has(tab) {
                press(tab);
                walk(&format!("app page under {tab}"));
            }
        }
        for (tab, label, open, opened) in [
            ("Safety", "Show the security details", "Hide the security details", "security details"),
            ("About", "Technical details", "Technical details", "technical details"),
        ] {
            press(tab);
            press(label);
            assert!(
                s.labelled(open).iter().any(|e| e.accessible_expanded() == Some(true)),
                "{preset}: Return on {label:?} opens it"
            );
            walk(&format!("app page with the {opened} open"));
        }
        s.app.open(&s.ui, "github:nobody/nothing");
        walk("app page with an error");
        press("About");
        press("Is this the same app as another listing?");
        walk("app page asking whether it is the same app");
    }
    let misses = misses.into_inner();
    assert!(misses.is_empty(), "Tab never reaches:\n{}", misses.join("\n"));
}

/// On a phone a small chip takes a press a little outside what is drawn, as a finger
/// lands; with a mouse, only what is drawn does.
#[test]
fn a_finger_need_not_land_exactly_on_a_small_chip() {
    for (preset, shell, takes) in [("android-arm64", Shell::Mobile, true), ("linux-x64-arch", Shell::Desktop, false)] {
        let s = start(preset, shell);
        let chip = s.labelled("Utilities").into_iter().next().expect("the Utilities chip");
        let (at, size) = (chip.absolute_position(), chip.size());
        assert!(size.height < 44.0, "{preset}: the chip is drawn smaller than a fingertip");
        // Just under its bottom edge, where a finger aiming at it often lands. (Not
        // above: the chips are the top of a scrolling row, which cuts off presses
        // beyond its own edge.)
        let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height + 4.0);
        s.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        s.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        assert_eq!(s.store().get_category() == "Utilities", takes, "{preset}");
    }
}

#[test]
fn mobile_has_bottom_navigation_and_back() {
    let s = start("android-arm64", Shell::Mobile);
    assert_eq!(s.ui.get_effective(), Shell::Mobile);
    // (Asked of the lists, not the screen: a phone draws only the rows near what is in
    // view, and today's picks above them take a good part of it.)
    let listed: Vec<String> = s.section_names().into_iter().flat_map(|(_, apps)| apps).collect();
    assert!(listed.contains(&"Fern Launcher".to_string()), "Android-only apps are listed on a phone");
    assert!(!listed.contains(&"Lumen".to_string()), "desktop-only apps are not");
    s.click("Tidewave");
    assert!(s.store().get_details_open());
    assert_eq!(s.option_labels()[0], "APK · arm64");
    assert!(!s.option_labels().iter().any(|l| l.contains("TV")), "TV builds are hidden on a phone");
    s.click("Back");
    assert!(!s.store().get_details_open());
    // Android's Back button does the same.
    s.click("Tidewave");
    s.press(Key::Back);
    assert!(!s.store().get_details_open());
    s.click("Library");
    assert_eq!(s.store().get_page(), 2);
    s.click("Settings");
    assert_eq!(s.store().get_page(), 3);
    s.click("Discover");
    assert_eq!(s.store().get_page(), 0);
}

#[test]
fn everything_fits_on_the_narrowest_phone() {
    let seed = r#"{"settings":{"welcomed":true},"recent_searches":["editor","backup"],"library":[
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","label":"APK · arm64","installed_at":1794000000},
        {"id":"github:relay-app/relay","name":"Relay","version":"v1.15.0","label":"APK · arm64","installed_at":1790000000}]}"#;
    let s = start_with("android-arm64", Shell::Mobile, Some(seed));
    s.ui.window().set_size(slint::LogicalSize::new(320.0, 640.0));
    s.app.check_updates(&s.ui, true);
    assert_eq!(s.store().get_updates_count(), 2, "so that Update all is on the page being measured");
    assert_fits(&s, "discover");
    for (page, name) in [(1, "search"), (2, "library"), (3, "settings"), (5, "tips"), (6, "plugins")] {
        s.store().set_page(page);
        assert_fits(&s, name);
    }
    s.app.search(&s.ui, "play");
    assert_fits(&s, "search results");
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert_fits(&s, "app page");
    s.app.open(&s.ui, "github:nobody/nothing");
    assert_fits(&s, "app page with an error");

    // And the first-run welcome.
    let fresh = start_with("android-arm64", Shell::Mobile, None);
    fresh.ui.window().set_size(slint::LogicalSize::new(320.0, 640.0));
    assert_fits(&fresh, "welcome");
}

#[test]
fn every_button_has_a_name_a_screen_reader_can_say() {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    let seed = r#"{"recent_searches":["editor"],"library":[{"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0"}]}"#;
    for (preset, shell) in
        [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile), ("android-tv", Shell::Tv)]
    {
        let s = start_with(preset, shell, Some(seed));
        s.app.check_updates(&s.ui, false);
        let check = |what: &str| {
            for role in [AccessibleRole::Button, AccessibleRole::Tab, AccessibleRole::Switch] {
                for element in s.ui.root_element().query_descendants().match_accessible_role(role).find_all() {
                    let label = element.accessible_label().unwrap_or_default();
                    assert!(!label.trim().is_empty(), "{preset} {what}: a control has no accessible label");
                }
            }
        };
        check("welcome and discover");
        if shell == Shell::Tv {
            // The TV's tiles are said as what they are, by name.
            let tile = s.labelled("Tidewave").into_iter().next().expect("a tile for Tidewave");
            assert_eq!(tile.accessible_role(), Some(AccessibleRole::Button), "the TV's tile is a button");
        }
        for page in 1..=3 {
            s.store().set_page(page);
            check(&format!("page {page}"));
        }
        s.app.search(&s.ui, "lumen");
        check("search results");
        s.app.open(&s.ui, "github:tidewave/tidewave");
        check("app page");
        s.app.open(&s.ui, "github:nobody/nothing");
        check("app page with an error");
    }
}

#[test]
fn window_width_picks_desktop_or_mobile() {
    init_backend();
    let root = temp_root();
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-x64-debian").unwrap()),
        dirs: Some(dirs_in(&root)),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    ui.show().unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    assert_eq!(ui.get_effective(), Shell::Desktop);
    ui.window().set_size(slint::LogicalSize::new(420.0, 800.0));
    assert_eq!(ui.get_effective(), Shell::Mobile);
    ui.window().set_size(slint::LogicalSize::new(900.0, 800.0));
    assert_eq!(ui.get_effective(), Shell::Desktop);
}

/// What a tile says along its edges (where it comes from and its corner's word at
/// the top, what it costs at the bottom) stays inside the tile, however much a tile
/// has to say. A long name is cut short instead of pushing the rest out.
#[test]
fn a_tiles_words_stay_inside_the_tile() {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    let mut checked = 0;
    // Tiles are narrowest just above where the phone layout takes over, and where a
    // row of three becomes a row of two.
    for width in [720.0, 780.0, 860.0, 1000.0] {
        let s = start("windows-x64", Shell::Desktop);
        s.ui.window().set_size(slint::LogicalSize::new(width, 3000.0));
        // (The lists that come each time the end of the page is seen, Epic's here, come now,
        // not when the one row below is seen.)
        for _ in 0..12 {
            let last = s.store().get_sections().iter().last().unwrap().title;
            s.store().invoke_row_seen(last);
        }
        // The fullest a tile can be: stars, a sale price and a word of caution, as a
        // game on Steam can have, from a source with a long name and two others.
        let mut full = s.store().get_sections().row_data(0).unwrap().apps.row_data(0).unwrap();
        full.name = "Fullrow".into();
        full.summary = "A game with everything to say.".into();
        full.source = "A source with a long name of its own".into();
        full.more_sources = 2;
        (full.rating, full.rating_count) = ("4.8".into(), "120k ratings".into());
        (full.price, full.was, full.discount) = ("€59.99".into(), "€79.99".into(), "−25%".into());
        full.alert = "Anti-cheat may not work".into();
        let section = crumpet_market::Section {
            title: "Test".into(),
            apps: slint::ModelRc::new(slint::VecModel::from(vec![full])),
            ..Default::default()
        };
        s.store().set_sections(slint::ModelRc::new(slint::VecModel::from(vec![section])));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        let root = s.ui.root_element();
        let tile = root
            .query_descendants()
            .match_accessible_role(AccessibleRole::Button)
            .find_all()
            .into_iter()
            .find(|b| b.accessible_label().unwrap_or_default() == "Fullrow")
            .expect("the tile is shown");
        let (at, size) = (tile.absolute_position(), tile.size());
        for words in ["€59.99", "Usually €79.99", "−25%", "Anti-cheat may not work"] {
            let found = root.query_descendants().match_accessible_label(words).find_all();
            let word = found.first().unwrap_or_else(|| panic!("{words} is on the tile at {width}"));
            let (w_at, w_size) = (word.absolute_position(), word.size());
            assert!(
                w_at.x >= at.x - 0.5 && w_at.x + w_size.width <= at.x + size.width + 0.5,
                "at {width}: {words} runs from {} to {}, the tile from {} to {}",
                w_at.x,
                w_at.x + w_size.width,
                at.x,
                at.x + size.width
            );
            checked += 1;
        }
    }
    assert!(checked >= 16, "only {checked} words looked at");
}

/// A game's wide art is as wide as its tile on a TV, whole, and under it are its name,
/// what players think of it and what it costs.
#[test]
fn a_games_art_fills_its_tile_on_a_tv_with_its_figures_under_it() {
    let s = start("linux-tv", Shell::Tv);
    // (At 1.3 a row has less room: the tile is smaller, its art still as wide as it.)
    for (text_size, unit) in [(1.0, 2.0), (1.3, 2.6)] {
        s.store().set_text_size(text_size);
        art_and_figures(&s, unit);
    }
}

fn art_and_figures(s: &Session, unit: f32) {
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    // Steam's capsule, GOG's card, and Steam's older, lower picture.
    // Where the figures don't all fit beside the price, the first of them, not a cut word.
    let long = format!("87% · {}", "very many reviews ".repeat(4));
    for (width, height, said, figures) in
        [(616, 353, "87% · 9k", "87% · 9k"), (639, 361, long.as_str(), "87%"), (460, 215, "87% · 9k", "87% · 9k")]
    {
        let icon = slint::Image::from_rgba8(slint::SharedPixelBuffer::new(width, height));
        let game = crumpet_market::AppCard {
            // (No app's id: nothing is looked up for it.)
            id: "made-up".into(),
            name: "Widegame".into(),
            icon,
            rating: "4.4".into(),
            rating_mark: "87%".into(),
            rating_said: said.into(),
            price: "€17.99".into(),
            was: "€59.99".into(),
            discount: "−70%".into(),
            ..Default::default()
        };
        let played = crumpet_market::AppCard {
            name: "Playedgame".into(),
            recent: true,
            summary: "13 hours  ·  2 days ago".into(),
            ..game.clone()
        };
        let section = crumpet_market::Section {
            title: "Test".into(),
            apps: slint::ModelRc::new(slint::VecModel::from(vec![game, played])),
            ..Default::default()
        };
        // (With rows after it: the end of the page coming into view has more lists fetched,
        // and the app's own rows put in place of these.)
        let after =
            (0..5).map(|i| crumpet_market::Section { title: format!("After {i}").into(), ..Default::default() });
        let rows: Vec<_> = std::iter::once(section).chain(after).collect();
        s.store().set_tv_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        let root = s.ui.root_element();
        let tiles = root.query_descendants().match_inherits("TvTile").find_all();
        assert_eq!(tiles.len(), 2);
        for (tile, words) in tiles.iter().zip([
            ["Widegame", figures, "Usually €59.99", "€17.99"].as_slice(),
            ["Playedgame", "87%  ·  13 hours  ·  2 days ago"].as_slice(),
        ]) {
            let (at, size) = (tile.absolute_position(), tile.size());
            let art = tile.query_descendants().match_inherits("Image").find_first().expect("its art");
            assert!((art.size().width - size.width).abs() < 3.0, "{} of {}", art.size().width, size.width);
            // Clear of the edge a TV may cut off, at the bottom.
            assert!(at.y + size.height <= 1080.0 - 27.0 * unit + 0.5, "{} ends the tile", at.y + size.height);
            let art_ends = art.absolute_position().y + art.size().height;
            for words in words {
                let found = tile.query_descendants().match_accessible_label(*words).find_all();
                let word = found.last().unwrap_or_else(|| panic!("{words} is on the tile"));
                let (w_at, w_size) = (word.absolute_position(), word.size());
                assert!(w_at.y >= art_ends - 0.5, "{words} is under the art");
                assert!(w_at.y + w_size.height <= at.y + size.height + 0.5, "{words} is on the tile");
                assert!(w_at.x + w_size.width <= at.x + size.width + 0.5, "{words} is on the tile");
            }
        }
    }
}

/// What a desktop shows as a panel of its own is a banner of its own on a TV, never one
/// more row of tiles, and all it holds is inside it and on the screen, at either end of
/// the sizes of text.
#[test]
fn each_banner_on_a_tv_is_its_own_and_holds_what_is_in_it() {
    let s = start("linux-tv", Shell::Tv);
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    let app = |name: &str, wide: bool| crumpet_market::AppCard {
        id: format!("made-up-{name}").into(),
        name: name.into(),
        icon: slint::Image::from_rgba8(slint::SharedPixelBuffer::new(
            if wide { 616 } else { 128 },
            if wide { 353 } else { 128 },
        )),
        rating: "4.4".into(),
        rating_mark: "87%".into(),
        rating_said: "87%  ·  139k reviews".into(),
        price: "€17.99".into(),
        was: "€59.99".into(),
        discount: "−70%".into(),
        size: "12.9 GB".into(),
        source: "Steam".into(),
        source_hue: 15,
        ..Default::default()
    };
    let post = |app: &crumpet_market::AppCard| crumpet_market::HomeNews {
        app: app.clone(),
        title: format!("{} has a very long title that goes on over a second line", app.name).into(),
        text: "What it says. ".repeat(20).into(),
        ..Default::default()
    };
    let mut six: Vec<_> = (0..6).map(|n| app(&format!("App {n}"), n % 2 == 0)).collect();
    // One with the longest that a corner label says.
    (six[1].was, six[1].discount, six[1].alert) = ("".into(), "".into(), "Anti-cheat fails on Linux".into());
    s.store().set_home_news(slint::ModelRc::new(slint::VecModel::from(six[..3].iter().map(post).collect::<Vec<_>>())));
    s.store().set_home_review(crumpet_market::HomeReview {
        app: six[0].clone(),
        stars: 5,
        title: "Exactly what I wanted".into(),
        // As long as one may be (`load_home_review`).
        text: "It does all of it. ".repeat(22).into(),
        by: "Marta".into(),
    });
    s.store().set_home_room_shares(slint::ModelRc::new(slint::VecModel::from(vec![0.4, 0.2, 0.1, 0.001, 0.0])));
    s.store().set_home_room_free(0.2);
    // A television, and a handheld on its dock.
    for (text_size, (width, height)) in
        [1.0f32, 1.3].into_iter().flat_map(|text| [(text, (1920.0f32, 1080.0f32)), (text, (1280.0, 800.0))])
    {
        let unit = height / 540.0 * text_size;
        s.ui.window().set_size(slint::LogicalSize::new(width, height));
        s.store().set_text_size(text_size);
        for (look, many, kind) in [
            (1, 6, "TvSaleBanner"),
            (2, 1, "TvUpdateBanner"),
            (5, 4, "TvBesideBanner"),
            (6, 3, "TvNewsBanner"),
            (7, 1, "TvReviewBanner"),
            (9, 5, "TvRoomBanner"),
            (10, 6, "TvChartBanner"),
        ] {
            let section = crumpet_market::Section {
                title: "Test".into(),
                note: "How it was made".into(),
                look,
                apps: slint::ModelRc::new(slint::VecModel::from(six[..many].to_vec())),
                ..Default::default()
            };
            // (With rows after it: see `art_and_figures`.)
            let after =
                (0..5).map(|i| crumpet_market::Section { title: format!("After {i}").into(), ..Default::default() });
            let rows: Vec<_> = std::iter::once(section).chain(after).collect();
            s.store().set_tv_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
            let root = s.ui.root_element();
            assert_eq!(root.query_descendants().match_inherits("TvTile").find_all().len(), 0, "{kind}: not tiles");
            let banner =
                root.query_descendants().match_inherits(kind).find_first().unwrap_or_else(|| panic!("no {kind}"));
            let (at, size) = (banner.absolute_position(), banner.size());
            assert!(
                at.y + size.height <= height - 27.0 * unit + 0.5,
                "{kind} at {text_size} ends at {}",
                at.y + size.height
            );
            let words = banner
                .query_descendants()
                .match_accessible_role(slint::private_unstable_api::re_exports::AccessibleRole::Text)
                .find_all();
            assert!(!words.is_empty(), "{kind}");
            let shown = |word: &i_slint_backend_testing::ElementHandle| {
                word.computed_opacity() > 0.0 && word.size().height > 0.0
            };
            for word in words.iter().filter(|word| shown(word)) {
                let (w_at, w_size, said) = (word.absolute_position(), word.size(), word.accessible_label());
                assert!(
                    w_at.y >= at.y - 0.5 && w_at.y + w_size.height <= at.y + size.height + 0.5,
                    "{kind} at {text_size}: {said:?} from {} by {}, in {} by {}",
                    w_at.y,
                    w_size.height,
                    at.y,
                    size.height
                );
                assert!(w_at.x >= at.x - 0.5, "{kind} at {text_size}: {said:?} from {}, in from {}", w_at.x, at.x);
            }
            // What an app takes is said with its unit, inside its tile.
            let within = |tile: &i_slint_backend_testing::ElementHandle, kind: &str| {
                tile.query_descendants().match_inherits(kind).find_all()
            };
            for tile in within(&banner, "TvStop") {
                let ends = tile.absolute_position().x + tile.size().width;
                if kind == "TvRoomBanner" {
                    let sizes = tile
                        .query_descendants()
                        .match_accessible_role(slint::private_unstable_api::re_exports::AccessibleRole::Text);
                    for word in
                        sizes.find_all().iter().filter(|word| word.accessible_label().as_deref() == Some("12.9 GB"))
                    {
                        let word_ends = word.absolute_position().x + word.size().width;
                        assert!(word_ends <= ends, "{width} at {text_size}: the size ends at {word_ends} of {ends}");
                    }
                }
                // A corner label lies beside the place in the chart, never under it.
                if kind == "TvChartBanner" {
                    for label in within(&tile, "CornerPill").iter().filter(|label| label.size().width > 0.0) {
                        let from = label.absolute_position().x - tile.absolute_position().x;
                        assert!(from >= 32.0 * unit, "{width} at {text_size}: a label from {from}");
                    }
                }
            }
        }
    }
}

/// With text drawn as large as it goes not all that a banner holds fits beside each other:
/// the remote goes along to the last of it, and what it is on is seen whole.
#[test]
fn a_tvs_remote_reaches_all_that_a_banner_holds() {
    let app = |n: usize| crumpet_market::AppCard {
        id: format!("made-up-{n}").into(),
        name: format!("App {n}").into(),
        price: "Free".into(),
        size: "12.9 GB".into(),
        ..Default::default()
    };
    for (look, many) in [(1, 6), (5, 4), (6, 3), (9, 5), (10, 6)] {
        let s = start("linux-tv", Shell::Tv);
        s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
        s.store().set_text_size(1.3);
        let apps: Vec<_> = (0..many).map(app).collect();
        let posts: Vec<_> = apps
            .iter()
            .map(|app| crumpet_market::HomeNews { app: app.clone(), title: "Post".into(), ..Default::default() })
            .collect();
        s.store().set_home_news(slint::ModelRc::new(slint::VecModel::from(posts)));
        let section = crumpet_market::Section {
            title: "Test".into(),
            look,
            apps: slint::ModelRc::new(slint::VecModel::from(apps)),
            ..Default::default()
        };
        // (With rows after it: see `art_and_figures`.)
        let after =
            (0..5).map(|i| crumpet_market::Section { title: format!("After {i}").into(), ..Default::default() });
        let rows: Vec<_> = std::iter::once(section).chain(after).collect();
        s.store().set_tv_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        let named = |n: usize| if look == 6 { format!("App {n}: Post") } else { format!("App {n}") };
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        for n in 0..many {
            assert_eq!(s.focused(), Some(named(n)), "look {look}");
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
            let banner = s.ui.root_element().query_descendants().match_inherits("TvRowBanner").find_first().unwrap();
            let on = banner
                .query_descendants()
                .match_inherits("TvStop")
                .find_all()
                .into_iter()
                .find(|tile| tile.accessible_label().as_deref() == Some(&named(n)))
                .unwrap_or_else(|| panic!("look {look}: {n} is not drawn"));
            let (from, to) = (on.absolute_position().x, on.absolute_position().x + on.size().width);
            let (left, right) = (banner.absolute_position().x, banner.absolute_position().x + banner.size().width);
            assert!(from >= left && to <= right + 0.5, "look {look}: {n} is from {from} to {to}, of {left} to {right}");
            s.press(Key::RightArrow);
        }
    }
}

/// Under Today's picks, where a TV's home page opens, the first row's tiles are whole.
#[test]
fn the_row_under_todays_picks_is_whole_on_a_tv() {
    let s = start("linux-tv", Shell::Tv);
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
    assert_eq!(s.store().get_tv_rows().row_data(0).unwrap().look, 3, "the picks are there");
    let tiles = s.ui.root_element().query_descendants().match_inherits("TvTile").find_all();
    let first = tiles.first().expect("a tile");
    let ends = first.absolute_position().y + first.size().height;
    assert!(ends <= 1080.0 - 27.0 * 2.0 + 0.5, "the first row ends at {ends}");
}

/// On a computer "Continue playing" says how long a game was played, also of one whose
/// rating is known.
#[test]
fn a_game_to_go_on_with_says_how_long_it_was_played_on_a_computer() {
    let s = start("windows-x64", Shell::Desktop);
    let game = crumpet_market::AppCard {
        id: "made-up".into(),
        name: "Playedgame".into(),
        icon: slint::Image::from_rgba8(slint::SharedPixelBuffer::new(616, 353)),
        recent: true,
        rating: "4.4".into(),
        rating_mark: "87%".into(),
        rating_said: "87% · 139k reviews".into(),
        summary: "13 hours  ·  2 days ago".into(),
        ..Default::default()
    };
    let section = crumpet_market::Section {
        title: "Test".into(),
        apps: slint::ModelRc::new(slint::VecModel::from(vec![game])),
        ..Default::default()
    };
    // (The lists that the end of the page brings come first, not in place of this one.)
    for _ in 0..12 {
        let last = s.store().get_sections().iter().last().unwrap().title;
        s.store().invoke_row_seen(last);
    }
    s.store().set_sections(slint::ModelRc::new(slint::VecModel::from(vec![section])));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
    assert!(!s.labelled("87%  ·  13 hours  ·  2 days ago").is_empty());
}

/// A tile is pressed as a whole, to open the app's page: it has no buttons of its
/// own, on the desktop or the phone. What is installed is chosen on the page.
#[test]
fn a_tile_has_no_buttons_of_its_own() {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    for (shell, layout) in [(Shell::Desktop, "desktop"), (Shell::Mobile, "phone")] {
        let s = start("linux-x64-debian", shell);
        s.app.search(&s.ui, "player");
        let labels: Vec<String> =
            s.ui.root_element()
                .query_descendants()
                .match_accessible_role(AccessibleRole::Button)
                .find_all()
                .iter()
                .map(|b| b.accessible_label().unwrap_or_default().to_string())
                .collect();
        assert!(labels.iter().any(|label| label == "Tidewave"), "{layout}: the tile is there: {labels:?}");
        for verb in ["Install Tidewave now", "Download Tidewave", "Add Tidewave", "Update Tidewave now"] {
            assert!(!labels.iter().any(|label| label == verb), "{layout}: {verb}");
        }
    }
}

/// The bar of an install under way has its words whole: the main button keeps the
/// room for its own words and its "Log ›", nothing in the bar runs into another
/// thing or under the card of checks beside it, and the word on what is going on
/// has a line of its own under the buttons. At 1280, 1600 and 2560 wide, downloading,
/// installing, paused and waiting. (With the typeface CI has, DejaVu Sans, wider than
/// Inter: it was "Downloadi…" and "It carries on if you leave this p…" there.)
#[test]
fn an_installs_bar_has_its_words_whole_beside_its_buttons() {
    type Rect = (f32, f32, f32, f32);
    let rect = |e: &ElementHandle| {
        let (at, size) = (e.absolute_position(), e.size());
        (at.x, at.y, at.x + size.width, at.y + size.height)
    };
    let apart = |a: Rect, b: Rect| a.2 <= b.0 + 0.5 || b.2 <= a.0 + 0.5 || a.3 <= b.1 + 0.5 || b.3 <= a.1 + 0.5;
    // (The main button is named by its words: the one holds the other.)
    let holds = |a: Rect, b: Rect| a.0 <= b.0 + 0.5 && a.1 <= b.1 + 0.5 && b.2 <= a.2 + 0.5 && b.3 <= a.3 + 0.5;
    // (1180 as well: the window on the desktop where it was seen cut.)
    for width in [1180.0, 1280.0, 1600.0, 2560.0] {
        let s = start("linux-x64-arch", Shell::Desktop);
        s.ui.window().set_size(slint::LogicalSize::new(width, 800.0));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        let store = s.store();
        let stages = [
            (1, "", false, "Downloading  ·  39%", "It carries on if you leave this page."),
            (1, "Installing…", false, "Installing…", "It carries on if you leave this page."),
            (4, "", false, "Paused  ·  39%", "It carries on from where it stopped."),
            (0, "", true, "Queued  ·  waiting its turn", "It starts when the download before it has finished."),
        ];
        for (state, step, queued, words, says) in stages {
            store.set_install_index(0);
            store.set_install_state(state);
            store.set_install_step(step.into());
            store.set_queued(queued);
            store.set_install_progress(0.39);
            store.set_install_live("Fetching it…".into());
            let what = format!("{width} wide, {words}");
            // The card of checks beside the bar: where its lines are, and the room
            // around them.
            let card: Vec<Rect> = store
                .get_glance()
                .iter()
                .flat_map(|check| {
                    // (The sign beside each is said as a word before it.)
                    ["", "Good: ", "Caution: ", "Problem: "]
                        .into_iter()
                        .flat_map(|sign| s.labelled(&format!("{sign}{}", check.title)))
                        .collect::<Vec<_>>()
                })
                .map(|e| rect(&e))
                .collect();
            assert!(!card.is_empty(), "{what}: the checks are beside the bar");
            let card = card.iter().fold((f32::MAX, f32::MAX, 0.0f32, 0.0f32), |a, r| {
                (a.0.min(r.0 - 16.0), a.1.min(r.1 - 12.0), a.2.max(r.2), a.3.max(r.3 + 12.0))
            });
            // What the bar holds: its words, its note, its buttons, and what it says.
            let mut bar: Vec<(String, Rect)> = Vec::new();
            for label in [words, says] {
                let found = s.labelled(label);
                assert!(!found.is_empty(), "{what}: {label:?} is on the page");
                bar.extend(found.iter().map(|e| (label.to_string(), rect(e))));
            }
            // The main button's words have the room they take: no typeface sets a
            // line of letters, spaces and figures narrower than about 0.4 of its size
            // a letter (Inter takes 0.55, DejaVu Sans 0.6), and cut it was 105 px for
            // "Downloading  ·  39%". (A test cannot ask a text how wide it would be.)
            let narrowest = s.labelled(words).iter().map(|e| e.size().width).fold(f32::MAX, f32::min);
            let least = words.chars().count() as f32 * 15.0 * 0.4;
            assert!(narrowest >= least, "{what}: the main button's words have {narrowest} px, cut short of {least}");
            for e in
                s.ui.root_element()
                    .query_descendants()
                    .match_accessible_role(slint::private_unstable_api::re_exports::AccessibleRole::Button)
                    .find_all()
            {
                let label = e.accessible_label().unwrap_or_default().to_string();
                let second = ["Pause downloading", "Cancel", "Resume", "Queued · take it out"];
                if second.iter().any(|start| label.starts_with(start)) {
                    bar.push((label, rect(&e)));
                }
            }
            for (label, r) in &bar {
                assert!(r.2 <= width + 0.5, "{what}: {label:?} ends at {}, past the window", r.2);
                assert!(apart(*r, card), "{what}: {label:?} ({r:?}) runs under the checks ({card:?})");
            }
            for (i, (a, ra)) in bar.iter().enumerate() {
                for (b, rb) in &bar[i + 1..] {
                    let inside = holds(*ra, *rb) || holds(*rb, *ra);
                    assert!(inside || apart(*ra, *rb), "{what}: {a:?} ({ra:?}) runs into {b:?} ({rb:?})");
                }
            }
        }
    }
}

/// A Windows program's own download is over in a moment, and Proton is fetched for
/// minutes after it: what it is on is said in every layout, in place of "Downloading ·
/// 100%". It can be stopped then, but not paused: there is nothing to carry on from.
#[test]
fn a_windows_program_being_set_up_says_what_it_is_on_in_every_layout() {
    use crumpet_fetch_install::install::stage::Stage;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        let store = s.store();
        store.set_install_index(0);
        store.set_install_state(1);
        store.set_install_progress(1.0);
        assert!(s.has("Pause"), "{shell:?}: a download can be paused");
        for stage in [Stage::DownloadingProton(341_000_000), Stage::Installing] {
            let words = match stage.downloaded() {
                Some(size) => format!("{}  ·  {size}", stage.line("Tidewave")),
                None => stage.line("Tidewave"),
            };
            store.set_install_step(words.as_str().into());
            store.set_install_progress(stage.share());
            assert!(s.has(&words), "{shell:?}: {words:?} is on the page");
            assert!(!s.has("Downloading  ·  100%") && !s.has("Pause"), "{shell:?}");
            assert!(s.has("Cancel"), "{shell:?}: it can be stopped");
        }
    }
}

/// On a phone "Downloading Proton · 181 MB" pushed Cancel off the screen. The longest
/// words of any language, and an app's name of any length, leave it where it is.
#[test]
fn on_a_phone_the_step_leaves_room_for_cancel() {
    let s = start("android-arm64", Shell::Mobile);
    s.ui.window().set_size(slint::LogicalSize::new(320.0, 640.0));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();
    store.set_install_index(0);
    store.set_install_state(1);
    store.set_install_live("Fetching it…".into());
    for step in [
        "Unpacking Proton…",
        "Téléchargement de ses composants  ·  181 MB",
        "Installing The Witcher 3: Wild Hunt - Complete Edition…",
    ] {
        store.set_install_step(step.into());
        assert!(s.has(step) && s.has("Cancel"), "{step}");
        assert_fits(&s, step);
    }
}

/// On a TV the remote was on Pause when Pause went away: OK pressed then must not
/// stop the install, which is what the button in its place does.
#[test]
fn on_a_tv_ok_does_not_cancel_when_pause_gives_way_to_cancel() {
    let s = start("linux-x64-arch", Shell::Tv);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();
    let cancelled = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = cancelled.clone();
    store.on_cancel_install(move || count.set(count.get() + 1));
    store.set_install_index(0);
    store.set_install_state(1);
    store.set_install_live("Fetching it…".into());
    // To Pause, and then its own download is over.
    s.press(Key::RightArrow);
    store.set_install_step("Downloading Proton".into());
    slint::platform::update_timers_and_animations();
    s.press(Key::Return);
    assert_eq!(cancelled.get(), 0, "the log is opened, nothing is stopped");
    s.press(Key::Escape);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(cancelled.get(), 1, "Cancel is one step to the right");
}
