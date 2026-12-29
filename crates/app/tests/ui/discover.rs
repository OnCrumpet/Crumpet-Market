//! The home page.

use super::*;

#[test]
fn first_run_explains_the_store_once() {
    let s = start_with("linux-x64-debian", Shell::Desktop, None);
    assert!(s.store().get_show_welcome());
    assert!(s.has("Welcome to Crumpet Market"));
    assert!(!s.has(&view_first_pick(&s)), "the welcome takes the picks' place");
    s.click("Got it");
    assert!(!s.store().get_show_welcome());
    assert!(!s.has("Welcome to Crumpet Market"));
    assert!(s.has(&view_first_pick(&s)));
    assert!(s.saved().settings.welcomed);

    let saved = std::fs::read_to_string(&s.state_file).unwrap();
    let again = start_with("linux-x64-debian", Shell::Desktop, Some(&saved));
    assert!(!again.has("Welcome to Crumpet Market"), "it does not come back");

    let phone = start_with("android-arm64", Shell::Mobile, None);
    assert!(phone.has("Welcome to Crumpet Market"));
    phone.click("Got it");
    assert!(!phone.has("Welcome to Crumpet Market"));
}

#[test]
fn discover_shows_only_what_runs_on_this_machine() {
    let s = start("linux-x64-debian", Shell::Desktop);
    assert!(s.has("Tidewave") && s.has("Lumen") && s.has("Relay"));
    // Windows-only, macOS-only and Android-only apps are not there at all.
    for absent in ["Winspect", "Barley", "Fern Launcher", "Atlas"] {
        assert!(!s.has(absent), "{absent} must not be listed on Linux");
    }
    // No AUR on Debian.
    assert!(!s.section_names().iter().any(|(title, _)| title == "Arch User Repository"));

    let arch = start("linux-x64-arch", Shell::Desktop);
    assert!(arch.section_names().iter().any(|(title, _)| title == "Arch User Repository"));

    let mac = start("macos-arm64", Shell::Desktop);
    assert!(mac.has("Barley") && !mac.has("Winspect"));

    let win = start("windows-x64", Shell::Desktop);
    assert!(win.has("Winspect") && !win.has("Barley"));
}

/// What Home's rows hold, without the row's names: the ids of the apps on it.
fn on_home(s: &Session) -> Vec<String> {
    let rows = s.store().get_sections();
    rows.iter().flat_map(|row| row.apps.iter().map(|card| card.id.to_string()).collect::<Vec<_>>()).collect()
}

/// The names of the tabs, and the one that is chosen as a screen reader is told it.
fn home_tabs(s: &Session) -> (Vec<String>, Vec<String>) {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    let names: Vec<String> = s.store().get_home_tabs().iter().map(|tab| tab.name.to_string()).collect();
    let root = s.ui.root_element();
    let drawn: Vec<_> = root.query_descendants().match_accessible_role(AccessibleRole::Tab).find_all();
    let of = |on: bool| -> Vec<String> {
        let label =
            |tab: &i_slint_backend_testing::ElementHandle| tab.accessible_label().unwrap_or_default().to_string();
        drawn.iter().filter(|tab| !on || tab.accessible_item_selected() == Some(true)).map(label).collect()
    };
    (of(false).into_iter().filter(|name| names.contains(name)).collect(), {
        of(true).into_iter().filter(|name| names.contains(name)).collect()
    })
}

/// A row shown in full has a way back to all of them: the button, Escape, and Discover.
#[test]
fn a_row_shown_in_full_leads_back_to_all_of_them() {
    for (preset, shell) in [("linux-x64-debian", Shell::Desktop), ("linux-x64-debian", Shell::Mobile)] {
        let s = start(preset, shell);
        assert!(!s.has("Back"), "{shell:?}: nowhere to go back to yet");
        let open = |s: &Session| {
            s.store().set_category("Developer tools".into());
            s.store().invoke_browse_category("Developer tools".into());
            assert_eq!(s.store().get_category(), "Developer tools");
            assert!(s.has("Lumen"));
            // Tidewave is a Media app; with the picks hidden too, it is gone from the page.
            assert!(!s.has("Tidewave") && !s.has(&view_first_pick(s)));
            assert!(home_tabs(s).0.is_empty(), "{shell:?}: Back stands in place of the tabs");
        };
        open(&s);
        s.click("Back");
        assert_eq!(s.store().get_category(), "", "{shell:?}");
        assert!(s.has(&view_first_pick(&s)) && home_tabs(&s).0.len() == 3);
        open(&s);
        s.press(Key::Escape);
        assert_eq!(s.store().get_category(), "", "{shell:?}: Escape");
        open(&s);
        s.click("Discover");
        assert_eq!(s.store().get_category(), "", "{shell:?}: Discover");
    }
}

/// The tabs narrow Home to the apps or to the games, and each app stands under one of them.
#[test]
fn the_tabs_show_only_the_apps_or_only_the_games() {
    // (One store's game, one listed as a game, and one app, in the library.)
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"gog:77001","name":"Played","version":"1.0","played":5400,"last_played":1700500000}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-arch", shell, Some(seed));
        let titles = |s: &Session| -> Vec<String> { s.section_names().into_iter().map(|(title, _)| title).collect() };
        assert_eq!(
            home_tabs(&s),
            (vec!["Apps".to_string(), "Games".to_string(), "Books".to_string()], vec![]),
            "{shell:?}"
        );
        let (everything, picks) = (on_home(&s), s.store().get_picks().row_count());
        assert!(titles(&s).iter().any(|title| title == "Continue playing"));

        s.click("Games");
        assert_eq!(home_tabs(&s).1, ["Games"], "{shell:?}");
        let games = on_home(&s);
        assert!(games.iter().any(|id| id.starts_with("steam:")), "{shell:?}: {games:?}");
        assert!(!s.has("Lumen") && !games.iter().any(|id| id.contains("lumen")), "{shell:?}: an editor is no game");
        for title in titles(&s) {
            assert!(title != "Developer tools" && title != "Web browsers", "{shell:?}: {title}");
        }
        assert!(titles(&s).iter().any(|title| title == "Continue playing"), "{shell:?}");
        let games_picks = s.store().get_picks().row_count();

        s.click("Apps");
        assert_eq!(home_tabs(&s).1, ["Apps"], "{shell:?}");
        let apps = on_home(&s);
        assert!(apps.iter().any(|id| id.contains("lumen")), "{shell:?}: {apps:?}");
        for title in titles(&s) {
            assert!(!["Games", "On sale", "Continue playing"].contains(&title.as_str()), "{shell:?}: {title}");
        }
        assert!(apps.iter().all(|id| !games.contains(id)), "{shell:?}: under one tab only");
        assert_eq!(games_picks + s.store().get_picks().row_count(), picks, "{shell:?}: the day's picks, shared out");

        // The chosen one again, Escape, and Discover, all lead back to everything. (Lists that
        // came in meanwhile stand at its end.)
        let back = |how: &str| {
            assert_eq!(home_tabs(&s).1.len(), 0, "{shell:?}: {how}");
            let all = on_home(&s);
            let gone: Vec<&String> = everything.iter().filter(|id| !all.contains(id)).collect();
            assert!(gone.is_empty(), "{shell:?}: {how}: {gone:?}");
            assert!(all.iter().any(|id| games.contains(id)), "{shell:?}: {how}");
        };
        s.click("Apps");
        back("the tab again");
        s.click("Games");
        s.press(Key::Escape);
        back("Escape");
        s.click("Games");
        s.click("Library");
        s.click("Discover");
        back("Discover");
        // But an app's page, opened from a tab, leads back to that tab.
        s.click("Games");
        s.store().invoke_open("github:tidewave/tidewave".into());
        assert!(home_tabs(&s).0.is_empty());
        s.press(Key::Escape);
        assert_eq!(home_tabs(&s).1, ["Games"], "{shell:?}: back from an app");
        // A tab that is there no more leaves the page with everything, not with nothing.
        s.store().set_home_tab(4);
        s.app.refresh(&s.ui);
        assert_eq!(s.store().get_home_tab(), 0, "{shell:?}");
        back("a tab that has gone");
    }
    // A TV has no tabs, and its Home is not narrowed by one chosen in another layout.
    let tv = start("linux-tv", Shell::Tv);
    let rows =
        |s: &Session| -> Vec<String> { s.store().get_tv_rows().iter().map(|row| row.title.to_string()).collect() };
    let before = rows(&tv);
    tv.store().set_home_tab(2);
    tv.app.refresh(&tv.ui);
    assert_eq!(rows(&tv), before);
}

/// Back from a row shown in full, the page is where it was left; the row itself starts at
/// its top, though the page was far down.
#[test]
fn back_from_a_row_the_page_is_where_it_was() {
    let moment = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    for (shell, width) in [(Shell::Desktop, 1280.0), (Shell::Mobile, 412.0)] {
        let s = start("linux-x64-debian", shell);
        s.ui.window().set_size(slint::LogicalSize::new(width, 700.0));
        // (A window is laid out when it is looked at.)
        let top_of = |label: &str| s.labelled(label).first().map(|found| found.absolute_position().y);
        let row = "Developer tools";
        for _ in 0..40 {
            if top_of(row).is_some_and(|y| y < 320.0) {
                break;
            }
            let position = slint::LogicalPosition::new(width / 2.0, 500.0);
            let event = WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -60.0 };
            s.ui.window().dispatch_event(event);
            moment();
        }
        let was = top_of(row).expect("scrolled to");
        assert!(was < 320.0 && top_of(&view_first_pick(&s)).is_none_or(|y| y < 0.0), "{shell:?}: {was}");
        s.store().set_category(row.into());
        s.store().invoke_browse_category(row.into());
        moment();
        moment();
        let opened = top_of(row).expect("the row's title");
        assert!((60.0..240.0).contains(&opened), "{shell:?}: it starts at its top, not at {opened}");
        s.click("Back");
        moment();
        moment();
        let back = top_of(row).expect("in view again");
        assert!((back - was).abs() < 2.0, "{shell:?}: left at {was}, back at {back}");
        // Discover starts from the top.
        s.store().set_category(row.into());
        s.store().invoke_browse_category(row.into());
        moment();
        s.click("Discover");
        moment();
        moment();
        assert!(top_of(&view_first_pick(&s)).is_some_and(|y| y > 0.0), "{shell:?}: at the top");
    }
}

/// A tab puts other rows in the places of those that were in view: they are told as seen (a
/// website's icon is fetched for rows that were), and so is the one that is last now, which
/// is what brings the rows after it.
#[test]
fn the_rows_a_tab_brings_into_view_are_seen() {
    use slint::{ModelRc, VecModel};
    let moment = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell).tall();
        s.has("Games");
        moment();
        let seen: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
        let told = seen.clone();
        s.store().on_row_seen(move |title| told.borrow_mut().push(title.to_string()));
        s.click("Games");
        moment();
        let rows: Vec<String> = s.store().get_sections().iter().map(|row| row.title.to_string()).collect();
        assert_eq!(rows[0], "Games");
        assert!(seen.borrow().contains(&rows[0]), "{shell:?}: {:?} of {rows:?}", seen.borrow());
        // The same row at the same place, with nothing after it any more.
        let two: Vec<_> = s.store().get_sections().iter().take(2).collect();
        let model = std::rc::Rc::new(VecModel::from(two));
        s.store().set_sections(ModelRc::from(model.clone()));
        s.has("Games");
        moment();
        seen.borrow_mut().clear();
        model.remove(1);
        s.has("Games");
        moment();
        assert_eq!(*seen.borrow(), ["Games"], "{shell:?}: the last one now");
    }
}

/// A tab with fewer of the day's picks starts with its first, wherever the banner was.
#[test]
fn a_tab_starts_with_the_first_of_its_picks() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        let all = s.store().get_picks().row_count();
        // Turned from the keyboard, to the last of them.
        for _ in 0..40 {
            if s.focused().is_some_and(|on| on == view_first_pick(&s)) {
                break;
            }
            s.press(Key::Tab);
        }
        s.press(Key::LeftArrow);
        let last = s.store().get_picks().row_data(all - 1).unwrap().name;
        assert!(s.has(&format!("View {last}")), "{shell:?}: turned");
        s.click("Apps");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
        let picks = s.store().get_picks();
        assert!((2..all).contains(&picks.row_count()), "{shell:?}: {}", picks.row_count());
        assert!(s.has(&view_first_pick(&s)), "{shell:?}");
    }
}

/// The tabs and the search field share a line where there is room, and never overlap: in a
/// narrow window, or with long names, the search has a line of its own.
#[test]
fn the_tabs_and_the_search_do_not_overlap() {
    use slint::{ModelRc, VecModel};
    let s = start("linux-x64-debian", Shell::Desktop);
    let four = |names: [&str; 4]| {
        let tabs = names.iter().enumerate();
        let tabs: Vec<_> = tabs.map(|(at, name)| HomeTabChoice { id: at as i32 + 1, name: (*name).into() }).collect();
        s.store().set_home_tabs(ModelRc::new(VecModel::from(tabs)));
    };
    let english = ["Apps", "Games", "Movies & TV", "Music"];
    let long = ["Anwendungen", "Computerspiele", "Filme und Serien", "Musik und Hörbücher"];
    for (names, width, one_line) in [
        (english, 1280.0, true),
        (english, 1000.0, true),
        (english, 900.0, false),
        (english, 720.0, false),
        (long, 1400.0, true),
        (long, 720.0, false),
    ] {
        four(names);
        s.ui.window().set_size(slint::LogicalSize::new(width, 800.0));
        let place = |label: &str| {
            let element = s.labelled(label).into_iter().next().unwrap_or_else(|| panic!("{label} at {width}"));
            (element.absolute_position(), element.size())
        };
        let (search, field) = place("Search");
        assert!(search.x + field.width <= width, "the search field ends inside a window of {width}");
        assert!(field.width >= 180.0, "{width}: {}", field.width);
        let (last, _) = place(names[0]);
        assert_eq!((last.y - search.y).abs() < 20.0, one_line, "{names:?} at {width}");
        if one_line {
            for name in names {
                let (at, size) = place(name);
                assert!(at.x + size.width < search.x, "{name} at {width} lies under the search field");
            }
        }
    }
}

/// The Games page can be narrowed to one kind of game, and back to all of them.
#[test]
fn the_games_page_is_narrowed_by_its_kinds() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let kinds = |s: &Session| -> Vec<(String, bool)> {
        let shown = s.store().get_browsed().id;
        let kinds = s.store().get_game_kinds();
        kinds.iter().map(|kind| (kind.id.trim_start_matches("category:").to_string(), kind.id == shown)).collect()
    };
    assert!(kinds(&s).is_empty(), "only on the Games page");
    s.store().invoke_open("category:Games".into());
    let all = kinds(&s);
    assert_eq!(all.first(), Some(&("Games".to_string(), true)), "all of them first, and chosen");
    assert!(all.iter().any(|(kind, on)| kind == "Strategy" && !on), "{all:?}");
    assert!(!s.labelled("All games").is_empty(), "shown as tiles");
    s.store().invoke_open("category:Strategy".into());
    let chosen: Vec<String> = kinds(&s).into_iter().filter(|(_, on)| *on).map(|(kind, _)| kind).collect();
    assert_eq!(chosen, ["Strategy"]);
    assert!(s.store().get_search_note().contains("Strategy"), "{}", s.store().get_search_note());
    // Another page has none.
    s.store().invoke_open("category:Utilities".into());
    assert!(kinds(&s).is_empty());
}

#[test]
fn a_category_can_be_chosen_and_browsed_in_full() {
    // On a TV the categories have a page of their own; choosing one gives it the page.
    let s = start("linux-tv", Shell::Tv);
    let rows = |s: &Session| -> Vec<(String, Vec<String>)> {
        let rows = s.store().get_tv_rows();
        rows.iter().map(|row| (row.title.to_string(), row.apps.iter().map(|c| c.id.to_string()).collect())).collect()
    };
    let home = rows(&s);
    assert!(home.iter().all(|(title, _)| title != "Categories"), "the categories are not a row of the home page");
    let kinds: Vec<String> = s.store().get_tv_categories().iter().map(|kind| kind.id.to_string()).collect();
    // (The books come first, which are no category of apps: see `books.rs`.)
    assert_eq!(kinds[0], "books:");
    assert!(kinds.len() > 2 && kinds[1..].iter().all(|id| id.starts_with("category:")), "{kinds:?}");
    // They are kinds of app, not the home page's recommendations or where apps come from.
    let names: Vec<String> = kinds.iter().map(|id| id.trim_start_matches("category:").to_string()).collect();
    for kind in ["Video", "Music", "Games"] {
        assert!(names.iter().any(|name| name == kind), "{kind} in {names:?}");
    }
    for not_a_kind in ["Most popular", "Made for TV", "Web apps", "Developer tools"] {
        assert!(names.iter().all(|name| name != not_a_kind), "{not_a_kind} in {names:?}");
    }
    // The made-up Flathub files one app, under utilities.
    let at = names.iter().position(|name| name == "Utilities").expect("utilities");
    let title = names[at].clone();
    s.store().invoke_open(kinds[at].clone().into());
    assert_eq!(s.store().get_page(), 1);
    assert!(!s.store().get_details_open() && !s.store().get_searching());
    let browsed = rows(&s);
    assert_eq!(browsed[0].0, title, "the category's name heads the page");
    assert!(browsed.iter().all(|(_, apps)| !apps.is_empty()));
    // Then each source's own list, saying whose it is and in what order.
    assert!(browsed.iter().skip(1).any(|(row, _)| row == "Most installed on Flathub"), "{browsed:?}");
    // Back is Home again.
    s.store().invoke_leave_search();
    assert_eq!(s.store().get_page(), 0);
    assert_eq!(rows(&s), home);

    // With the remote: Up to the search bar, Up to the top bar, along to Categories.
    let first = s.store().get_tv_categories().row_data(0).unwrap();
    // A category's tile is a button with its name; a row's heading is only text.
    let tiles_of = |s: &Session, name: &str| {
        let button = Some(slint::private_unstable_api::re_exports::AccessibleRole::Button);
        s.labelled(name).iter().filter(|e| e.accessible_role() == button).count()
    };
    let tiles = |s: &Session| tiles_of(s, &first.name);
    assert_eq!(tiles(&s), 0);
    // Up past the picks to the search bar, up to the tabs, across to Categories.
    for key in [Key::UpArrow, Key::UpArrow, Key::UpArrow, Key::RightArrow, Key::RightArrow, Key::Return] {
        s.press(key);
    }
    assert_eq!(tiles(&s), 1, "the page of categories is up");
    assert_eq!(s.store().get_page(), 0);
    // Three to a row: Down and Right to the one wanted, and OK opens it in full.
    for _ in 0..at / 3 {
        s.press(Key::DownArrow);
    }
    for _ in 0..at % 3 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 1);
    assert_eq!(rows(&s)[0].0, title);
    // Back returns to the categories, with the same one still pointed at.
    s.press(Key::Escape);
    // (The first of them may be out of sight above it.)
    assert_eq!(s.store().get_page(), 0);
    assert_eq!(tiles_of(&s, &title), 1);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 1);
    assert_eq!(rows(&s)[0].0, title);
    // Back twice is Home, where OK opens an app.
    s.press(Key::Escape);
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
    assert_eq!(tiles(&s), 0, "the page of categories is put away");
    s.press(Key::Return);
    assert!(s.store().get_details_open());

    // On a desktop "Show all" does it: the section then holds the category in full.
    let s = start("linux-x64-debian", Shell::Desktop);
    let name: SharedString = "Developer tools".into();
    s.store().invoke_browse_category(name.clone());
    let section = s.store().get_sections().iter().find(|section| section.title == name).unwrap();
    assert!(section.apps.row_count() > 0);
    s.store().invoke_browse_category("".into());
    assert!(s.store().get_sections().row_count() > 1);
}

/// On a computer the categories have an entry in the sidebar and a page of their own, each
/// a tile; one of them is headed by its picture, and the way back is to all of them.
#[test]
fn the_categories_have_a_page_on_a_computer() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Categories");
    assert_eq!(s.store().get_page(), 7);
    assert!(s.has("Browse Video") && s.has("Browse Games"));
    s.store().invoke_open("category:Utilities".into());
    let browsed = s.store().get_browsed();
    assert_eq!((s.store().get_page(), browsed.name.as_str()), (1, "Utilities"));
    assert!(!browsed.summary.is_empty() && s.has(&browsed.summary), "what is in it is said at the top");
    s.press(Key::Escape);
    assert_eq!((s.store().get_page(), s.store().get_browsed().id.as_str()), (7, ""));
    // A list that is no category has no such heading, and goes back to Home.
    s.store().invoke_open("category:On sale".into());
    assert_eq!((s.store().get_page(), s.store().get_browsed().id.as_str()), (1, ""));
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
    // And Return in the search field, with nothing typed, opens the search page: a category
    // is put away.
    s.store().invoke_open("category:Utilities".into());
    s.ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    s.press("k");
    s.ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    s.press(Key::Return);
    assert_eq!((s.store().get_page(), s.store().get_browsed().id.as_str()), (1, ""));

    // A phone has them on its search page, and Back from one leads there.
    let phone = start("android-arm64", Shell::Mobile);
    phone.store().set_page(1);
    phone.store().invoke_open("category:Games".into());
    assert_eq!(phone.store().get_browsed().name, "Games");
    phone.press(Key::Escape);
    assert_eq!((phone.store().get_page(), phone.store().get_browsed().id.as_str()), (1, ""));
    assert!(!phone.store().get_searched());
}

/// Every category is drawn: a picture, and a line on what is in it, in both sizes.
#[test]
fn every_category_has_its_picture_and_its_line() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let kinds: Vec<_> = s.store().get_tv_categories().iter().collect();
    assert!(kinds.len() > 20, "{}", kinds.len());
    for kind in &kinds {
        assert!(!kind.summary.is_empty(), "{}", kind.name);
        for (large, across) in [(false, 240), (true, 480)] {
            let art = s.store().invoke_category_art(kind.id.clone(), large, 0);
            assert_eq!(art.size().width, across, "{}", kind.name);
        }
    }
    assert_eq!(s.store().invoke_category_art("category:On sale".into(), false, 0).size().width, 0);
}

/// What a TV says beside its categories comes from what is known already: a few apps by
/// name, and the sources that have a list of the category.
#[test]
fn a_tv_says_what_the_category_pointed_at_holds() {
    let s = start("linux-tv", Shell::Tv);
    let facts = |id: &str| -> Vec<String> {
        s.store().invoke_category_facts(id.into()).iter().map(|fact| fact.to_string()).collect()
    };
    // (The made-up catalogue names no apps everyone knows: only who lists the category.)
    assert_eq!(facts("category:Utilities"), ["", "Flathub"]);
    assert_eq!(facts("category:Nothing of the kind"), ["", ""]);
    // Up past the picks and the search bar to the tabs, and across.
    for key in [Key::UpArrow, Key::UpArrow, Key::UpArrow, Key::RightArrow, Key::RightArrow, Key::Return] {
        s.press(key);
    }
    let kinds: Vec<_> = s.store().get_tv_categories().iter().take(2).collect();
    assert!(s.has(&kinds[0].summary) && !s.has(&kinds[1].summary));
    s.press(Key::RightArrow);
    assert!(s.has(&kinds[1].summary) && !s.has(&kinds[0].summary), "it follows the remote");
    assert!(s.has("Comes from"));
    // On the page of Games its kinds are the first row, and one of them opens.
    let at = s.store().get_tv_categories().iter().position(|kind| kind.id == "category:Games").unwrap();
    // (Three to a row, from the first of them.)
    s.press(Key::LeftArrow);
    for _ in 0..at / 3 {
        s.press(Key::DownArrow);
    }
    for _ in 0..at % 3 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    let first = s.store().get_tv_rows().row_data(0).unwrap();
    assert_eq!((first.look, first.apps.row_data(0).unwrap().name.as_str()), (15, "All games"));
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_browsed().id, first.apps.row_data(1).unwrap().id);
}

/// A search is headed by what was searched for, wherever it was begun, and not by the
/// category that was on the page before it.
#[test]
fn a_search_from_a_category_is_no_page_of_it() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_open("category:Games".into());
    assert!(s.store().get_browsed().id == "category:Games" && s.store().get_game_kinds().row_count() > 0);
    s.store().set_query("relay".into());
    s.store().invoke_search("relay".into());
    assert_eq!((s.store().get_page(), s.store().get_browsed().id.as_str()), (1, ""));
    assert_eq!(s.store().get_game_kinds().row_count(), 0);
    assert!(s.has("Results for “relay”"));
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0, "back from a search is Home");

    // Nor is the search page headed by what Home was narrowed to.
    let phone = start("android-arm64", Shell::Mobile);
    phone.store().invoke_browse_category("Utilities".into());
    phone.click("Search");
    assert_eq!((phone.store().get_page(), phone.store().get_browsed().id.as_str()), (1, ""));
    // (The made-up catalogue has few categories on a phone; Games is one.)
    assert!(phone.has("Browse Games"));

    // On a TV, what stands under "nothing found" is Home's, not the category's.
    let tv = start("linux-tv", Shell::Tv);
    let first = |tv: &Session| tv.store().get_tv_rows().row_data(0).map(|row| row.look);
    tv.store().invoke_open("category:Games".into());
    assert_eq!(first(&tv), Some(15));
    tv.store().invoke_search("zzqqxx".into());
    assert!(tv.store().get_searched() && tv.store().get_results().row_count() == 0);
    assert!(first(&tv).is_some_and(|look| look != 15));
}

/// A computer's window narrow enough for the phone's layout has the categories where a
/// phone has them: on the way back from one, and when it is made narrow with them open.
#[test]
fn a_narrow_window_has_the_categories_where_a_phone_does() {
    let (ui, _app, _) = start_unforced("linux-x64-arch", r#"{"settings":{"welcomed":true}}"#, false);
    let store = ui.global::<Store>();
    let size = |width: f32| {
        ui.window().set_size(slint::LogicalSize::new(width, 800.0));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    };
    size(420.0);
    store.set_page(1);
    store.invoke_open("category:Utilities".into());
    assert_eq!(store.get_browsed().id, "category:Utilities");
    store.invoke_show_categories();
    assert_eq!(store.get_page(), 1);
    size(1200.0);
    store.invoke_show_categories();
    assert_eq!(store.get_page(), 7);
    size(420.0);
    assert_eq!(store.get_page(), 1);
}

#[test]
fn a_damaged_state_file_does_not_stop_the_app() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some("{{{ not json"));
    assert_eq!(s.store().get_library().row_count(), 0);
    assert!(s.has("Tidewave"), "the store still starts and shows apps");
    // Kept under a name with the time in it, and the person is told where.
    let set_aside = std::fs::read_dir(s.state_file.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_name().unwrap().to_string_lossy().starts_with("demo-settings.json.corrupt-"))
        .expect("set aside");
    assert_eq!(std::fs::read_to_string(&set_aside).unwrap(), "{{{ not json");
    let said = s.store().get_toast().to_string();
    assert!(
        said.starts_with("Your settings file was damaged, so Crumpet Market started afresh.")
            && said.contains(&set_aside.display().to_string()),
        "{said}"
    );
}

#[test]
fn the_home_page_adds_the_lists_a_source_keeps() {
    // On Linux with Flatpak, what is popular on Flathub follows the bundled apps.
    let s = start("linux-x64-debian", Shell::Desktop);
    let titles: Vec<String> = s.store().get_sections().iter().map(|section| section.title.to_string()).collect();
    assert!(titles.iter().any(|t| t == "Popular on Flathub"), "{titles:?}");
    assert!(titles.iter().position(|t| t == "Popular on Flathub") > titles.iter().position(|t| t == "Developer tools"));
    let popular = s.store().get_sections().iter().find(|section| section.title == "Popular on Flathub").unwrap();
    assert_eq!(popular.apps.row_data(0).unwrap().id, "flathub:org.reelstudio.Reel", "most installed first");

    // What Flathub files under a kind joins the row of that kind, among the rows of
    // kinds and ahead of the web apps, and is not then repeated in the lists after it.
    let tools = s.store().get_sections().iter().find(|section| section.title == "Utilities").expect("{titles:?}");
    let tool = tools.apps.row_data(tools.apps.row_count() - 1).unwrap().id;
    assert!(tool.starts_with("flathub:"), "{tool}");
    assert!(titles.iter().position(|t| t == "Utilities") < titles.iter().position(|t| t == "Web apps"));
    // (Home's panels that name apps from its rows, a chart or a table, are not rows.)
    let listed = s
        .store()
        .get_sections()
        .iter()
        .filter(|section| !matches!(section.look, 4 | 5 | 7 | 9 | 10) && section.apps.iter().any(|app| app.id == tool))
        .count();
    assert_eq!(listed, 1, "in one row only");

    // Where Flathub is not a source, there are no such lists and nothing is asked for.
    let windows = start("windows-x64", Shell::Desktop);
    assert!(windows.store().get_sections().iter().all(|section| !section.title.contains("Flathub")));
}

#[test]
fn the_banner_never_offers_what_is_already_installed() {
    // To begin with it shows the first featured app.
    let fresh = start("linux-x64-fedora", Shell::Desktop);
    let first = fresh.store().get_picks().row_data(0).unwrap().id.to_string();
    assert!(!first.is_empty());
    // With that one installed, the banner moves on to the next.
    let seed =
        format!(r#"{{"settings":{{"welcomed":true}},"library":[{{"id":"{first}","name":"It","version":"v1"}}]}}"#);
    let s = start_with("linux-x64-fedora", Shell::Desktop, Some(&seed));
    let now: Vec<AppCard> = s.store().get_picks().iter().collect();
    assert!(!now.is_empty() && now.iter().all(|p| p.id != first.as_str() && !p.installed), "{first} still picked");
}

/// Every card says where its app comes from, in that source's colour: the name on
/// its chip and the colour beside it are of the same source.
#[test]
fn every_card_is_marked_with_its_source() {
    for preset in ["linux-x64-debian", "macos-arm64", "windows-x64"] {
        let s = start(preset, Shell::Desktop);
        // (But for the suggestions for Crumpet Market itself, which are from no source.)
        let rows = s.store().get_sections();
        let cards: Vec<AppCard> =
            rows.iter().filter(|row| row.look != 14).flat_map(|row| row.apps.iter().collect::<Vec<_>>()).collect();
        assert!(cards.len() > 3, "{preset}: {} cards", cards.len());
        for card in &cards {
            let id = AppId::parse(&card.id).unwrap_or_else(|| panic!("{preset}: {}", card.id));
            assert!(card.source_hue > 0, "{preset}: {} has no colour", card.name);
            let same = cards.iter().filter(|other| AppId::parse(&other.id).is_some_and(|o| o.source == id.source));
            assert!(same.clone().all(|other| other.source_hue == card.source_hue), "{preset}: {}", card.name);
        }
    }
}

/// Today's picks are the desktop's banner, a smaller one on a phone, and on a TV a
/// banner of their own above the first row of cards: the same few apps everywhere.
#[test]
fn todays_picks_are_in_every_layout() {
    let desktop = start("linux-x64-fedora", Shell::Desktop);
    let picks: Vec<String> = desktop.store().get_picks().iter().map(|p| p.id.to_string()).collect();
    assert_eq!(picks.len(), 5, "{picks:?}");
    assert!(desktop.has("Today’s picks"));
    let first = desktop.store().get_picks().row_data(0).unwrap();
    assert!(desktop.has(&format!("View {}", first.name)));
    let phone = start("linux-x64-fedora", Shell::Mobile);
    assert_eq!(phone.store().get_picks().iter().map(|p| p.id.to_string()).collect::<Vec<_>>(), picks);
    assert!(phone.has(&format!("View {}", first.name)));
    // A TV's are its own: chosen from its own rows, what was made for a TV first.
    let tv = start("linux-x64-fedora", Shell::Tv);
    let top = tv.store().get_tv_rows().row_data(0).unwrap();
    assert_eq!((top.title.as_str(), top.look), ("Today’s picks", 3));
    let own: Vec<String> = tv.store().get_picks().iter().map(|p| p.id.to_string()).collect();
    assert_eq!(top.apps.iter().map(|p| p.id.to_string()).collect::<Vec<_>>(), own);
    // (Fewer where the catalog has few such things.)
    assert!((1..=5).contains(&own.len()), "{own:?}");
    // Each of them something to watch, hear or play, or made for a TV: none of what this
    // catalog has for a desk is on the screen across the room.
    let for_a_desk = ["relay-app/relay", "mapstack/mapstack", "driftnotes/drift", "kestrel-sh/kestrel"];
    assert!(!own.iter().any(|id| for_a_desk.iter().any(|desk| id.ends_with(desk))), "{own:?}");
    // At the top of the page the picks are a picture across the top, with no app named
    // large above the rows; the remote starts on them.
    let first = tv.store().get_picks().row_data(0).unwrap().name;
    assert!(tv.has(&format!("Today’s picks: {first}")));
    assert!(tv.tv_on(&format!("Today’s picks: {first}")));
}

/// On every system the day's picks are settled once what they are chosen from has come. (They
/// waited for a list that only Linux fetches, and changed all day everywhere else.)
#[test]
fn todays_picks_settle_on_every_system() {
    for preset in ["linux-x64-debian", "windows-x64", "macos-arm64", "android-arm64", "android-tv"] {
        let s = start(preset, Shell::Desktop);
        assert!(!s.app.picks_can_settle(), "{preset}: the ratings are still to come");
        s.app.load_ratings(&s.ui);
        assert!(s.app.picks_can_settle(), "{preset}");
        let picks = |s: &Session| s.store().get_picks().iter().map(|p| p.id.to_string()).collect::<Vec<_>>();
        let settled = picks(&s);
        assert!(!settled.is_empty(), "{preset}");
        s.app.refresh(&s.ui);
        assert_eq!(picks(&s), settled, "{preset}");
    }
}

/// The picks turn: with the arrows on a desktop (and the keyboard, from the banner's
/// button), round from the last to the first.
#[test]
fn the_picks_turn_with_the_arrows() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    let names: Vec<String> = s.store().get_picks().iter().map(|p| p.name.to_string()).collect();
    s.click("Next pick");
    assert!(s.has(&format!("View {}", names[1])), "{names:?}");
    s.click("Previous pick");
    s.click("Previous pick");
    assert!(s.has(&format!("View {}", names[4])), "round to the last");
    s.activate(&format!("View {}", names[4]));
    assert_eq!(s.store().get_app().name, names[4].as_str(), "the one shown is the one opened");
}

/// On a TV the remote starts on the picks: Right turns them, OK opens the one shown,
/// Down leaves them for the first row of cards, a row at a time from there, and Up
/// or Back from further down comes back to the one that was showing.
#[test]
fn a_tv_starts_on_the_picks() {
    let tv = start("linux-x64-fedora", Shell::Tv);
    let rows = tv.store().get_tv_rows();
    let card = |row: usize, at: usize| rows.row_data(row).unwrap().apps.row_data(at).unwrap();
    // (The picks may be the first row's own apps, where a catalog has few things to
    // watch: which one the remote is on says where it is.)
    let (first_card, first_pick, second_pick) = (card(1, 0), card(0, 0), card(0, 1));
    let on_pick = |name: &str| tv.tv_on(&format!("Today’s picks: {name}"));
    assert!(on_pick(&first_pick.name), "the remote starts on the picks");
    tv.press(Key::RightArrow);
    assert!(on_pick(&second_pick.name), "Right turns them");
    tv.press(Key::Return);
    assert_eq!(tv.store().get_app().id, second_pick.id);
    tv.press(Key::Escape);
    // One press Down is the first card of the first row, not a row further.
    tv.press(Key::DownArrow);
    assert!(!on_pick(&second_pick.name));
    tv.press(Key::Return);
    assert_eq!(tv.store().get_app().id, first_card.id);
    tv.press(Key::Escape);
    // Up is the picks again, on the one that was showing.
    tv.press(Key::UpArrow);
    assert!(on_pick(&second_pick.name), "Up is the picks");
    // Further down the page, and Back: the top of the page, which is the picks.
    for key in [Key::DownArrow, Key::DownArrow, Key::DownArrow, Key::Escape] {
        tv.press(key);
    }
    assert!(on_pick(&second_pick.name), "Back is the top of the page");
}

/// A list that costs megabytes to fetch (what F-Droid added lately) is not asked for
/// when Crumpet Market starts: only once the person has come to the end of the home page, where
/// it is then shown.
#[test]
fn a_heavy_list_is_fetched_only_at_the_end_of_the_home_page() {
    // (The rows of apps: Home's panels, the sources' and the room's, stay near the end.)
    let titles = |s: &Session| -> Vec<String> {
        s.store()
            .get_sections()
            .iter()
            .filter(|section| section.look == 0)
            .map(|section| section.title.to_string())
            .collect()
    };
    // What is last on the page, whatever it is: seeing it is reaching the end.
    let last = |s: &Session| -> String { s.store().get_sections().iter().last().unwrap().title.to_string() };
    // (That nothing is asked at the start cannot be seen here: in a test's window every
    // row counts as in view before the page is laid out. In the real app, set as an
    // Android phone: no file fetched without scrolling, one on reaching the end.)
    // Asked once, however often the end is seen.
    let s = start("linux-x64-debian", Shell::Desktop);
    let rows = titles(&s);
    s.store().invoke_row_seen(last(&s).as_str().into());
    s.store().invoke_row_seen(last(&s).as_str().into());
    assert!(s.app.later_lists_asked());
    // A computer's are Epic's other lists (the week's gifts alone are asked for at once) and
    // what is new in Xbox's cloud.
    let later = ["Discounted on Epic", "New in Xbox Cloud Gaming", "New on Epic"].map(str::to_string);
    let grown = [rows, later.to_vec()].concat();
    assert_eq!(titles(&s), grown, "after everything that was there, and once");

    // On an Android phone the list is then shown after the last row, newest first.
    // (Not on a TV: what F-Droid added is a notes app, which a TV does not recommend.)
    let tv = start("android-arm64", Shell::Tv);
    tv.store().invoke_row_seen(last(&tv).as_str().into());
    assert!(!titles(&tv).iter().any(|t| t == "New on F-Droid"), "{:?}", titles(&tv));
    {
        let shell = Shell::Mobile;
        let s = start("android-arm64", shell);
        s.store().invoke_row_seen(last(&s).as_str().into());
        let now = titles(&s);
        assert_eq!(now.iter().filter(|t| *t == "New on F-Droid").count(), 1, "once");
        let row = s.store().get_sections().iter().find(|row| row.title == "New on F-Droid").unwrap();
        assert_eq!(row.apps.row_data(0).unwrap().name, "Pebble Notes", "newest first");

        // The page goes on for as long as a source has more: each coming to its end
        // asks every source for its next helping. (In a test's window each new last
        // row is in view at once, so one coming to the end runs to the end of them.)
        // The made-up F-Droid's second helping has nothing in it, which nobody is
        // left waiting at the end for: its third is asked for at once, and is a row
        // under the same name, told apart by its number.
        assert_eq!(now.last().map(String::as_str), Some("New on F-Droid  ·  2"), "{shell:?}: {now:?}");
        let second = s.store().get_sections().iter().find(|row| row.title == "New on F-Droid  ·  2").unwrap();
        assert_eq!(second.apps.row_count(), 2);
        // Then it has no more, says so, and is not asked again; nor is any other
        // source, all of which ended at their first asking. The page ends there,
        // and says so, with a way back to its top and one to fetch it all afresh.
        let followed = s.app.later_followed();
        let fdroid = followed.iter().find(|(kind, ..)| *kind == crumpet_fetch::model::SourceKind::FDroid);
        assert_eq!(fdroid.map(|(_, step, done)| (*step, *done)), Some((3, true)));
        assert!(followed.iter().all(|(_, _, done)| *done), "{followed:?}");
        s.store().invoke_row_seen(last(&s).as_str().into());
        assert_eq!(titles(&s), now, "the same page, however often its end is seen");
        // (The closing banner is below what a test's window shows; its two buttons
        // are pressed here by what they call.)
        assert!(s.store().get_home_ended(), "{shell:?}");
        // Refresh starts every source again from its beginning, at the top of the
        // page: the first lists are fetched afresh and each source is asked for its
        // further helpings from the first one on, as the end is come to again.
        let (top, starts) = (s.store().get_home_top_tick(), s.app.later_starts());
        assert!(starts > 0);
        s.store().invoke_home_refresh();
        assert_eq!(s.store().get_home_top_tick(), top + 1);
        s.store().invoke_row_seen(last(&s).as_str().into());
        assert_eq!(s.app.later_starts(), starts * 2, "{shell:?}: every source asked again from the start");
        assert!(s.store().get_home_ended(), "{shell:?}");
        assert_eq!(titles(&s), now, "{shell:?}: and the same page comes of it");
        assert!(
            s.store().get_home_end_note().starts_with(&format!("{} rows  ·  ", now.len())),
            "{}",
            s.store().get_home_end_note()
        );
    }
    // A TV's page ends with the same two things, as tiles in a last row of its own.
    let tv = start("android-arm64", Shell::Tv);
    assert!(!tv.store().get_tv_rows().iter().any(|row| row.look == 12));
    // (A TV's page is its own rows: the end is come to at the last of those.)
    let last_row = tv.store().get_tv_rows().iter().last().unwrap().title;
    tv.store().invoke_row_seen(last_row);
    assert!(tv.store().get_home_ended());
    let rows = tv.store().get_tv_rows();
    let end = rows.iter().last().unwrap();
    let buttons: Vec<String> = end.apps.iter().map(|card| card.name.to_string()).collect();
    // One band (look 12), not tiles: what it says, and its two buttons.
    assert_eq!(
        (end.title.as_str(), end.look, buttons),
        ("You have reached the end", 12, vec!["Back to top".to_string(), "Refresh".to_string()])
    );
    assert!(end.note.contains(" rows  ·  ") && end.note.contains("Refresh asks every source again"), "{}", end.note);
    let top = tv.store().get_home_top_tick();
    tv.store().invoke_open("home:top".into());
    assert_eq!(tv.store().get_home_top_tick(), top + 1);
    assert!(tv.store().get_home_ended() && !tv.store().get_details_open());
    tv.store().invoke_open("home:refresh".into());
    assert_eq!(tv.store().get_home_top_tick(), top + 2);
    assert!(!tv.store().get_details_open());
}

/// What a games store has on sale is a banner of its own on a desktop and a phone: how
/// many there are and from where, the first few with their prices, and the rest a
/// press away. A TV keeps the row, with the same line beside its title.
#[test]
fn what_is_on_sale_is_a_banner_of_its_own() {
    // (A phone and a desktop share the rows and the banner; a phone draws only the rows
    // near the screen, so the banner, far down, is pressed here on a desktop.)
    let phone = start("linux-x64-fedora", Shell::Mobile);
    let sale = phone.store().get_sections().iter().find(|row| row.title == "On sale").expect("the demo's Steam");
    assert_eq!((sale.look, sale.note.as_str()), (1, "4 games you can run, from Steam"));
    let s = start("linux-x64-fedora", Shell::Desktop).tall();
    assert!(s.has("On sale now") && s.has("4 games you can run, from Steam"));
    assert!(s.has("Hollow Peaks") && s.has("Usually $19.99"));
    s.click("See all 4 in On sale");
    assert_eq!(s.store().get_category(), "On sale");
    assert!(!s.has("On sale now"), "in full, it is a list like any other");
    assert!(s.has("Small Orchard"));
    let tv = start("linux-x64-fedora", Shell::Tv);
    let row = tv.store().get_tv_rows().iter().find(|row| row.title == "On sale").expect("on a TV too");
    assert_eq!((row.apps.row_count(), row.note.as_str()), (4, "4 games you can run, from Steam"));
    // On a TV its games are chosen right there: the remote moves along them inside
    // the banner, and OK opens the one it is on.
    let first = row.apps.row_data(0).unwrap().name.to_string();
    let second = row.apps.row_data(1).unwrap().name.to_string();
    tv.tv_down_to(&first);
    tv.press(Key::RightArrow);
    assert!(tv.tv_on(&second), "along the banner, game by game");
    tv.press(Key::Return);
    assert_eq!(tv.store().get_app().name, second.as_str(), "its page");
}

/// A new major version of an app the person has is a banner of its own, under the
/// first rows, that opens the app's page; a smaller update is only marked on its card.
#[test]
fn a_big_new_version_has_a_banner_and_a_small_one_does_not() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v2.8.0","installed_at":1790000000},
        {"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0","installed_at":1790000500}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-fedora", shell, Some(seed));
        s.app.check_updates(&s.ui, false);
        let rows = if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() };
        let big: Vec<crumpet_market::Section> = rows.iter().filter(|row| row.look == 2).collect();
        assert_eq!(big.len(), 1, "{shell:?}: Kestrel's 1.21 is a small step");
        assert_eq!((big[0].title.as_str(), big[0].note.as_str()), ("Tidewave 3.4.0 is out", "You have 2.8.0."));
        assert_eq!(big[0].apps.row_data(0).unwrap().id, "github:tidewave/tidewave");
        // What the new version brings, from its release notes, and a picture of it.
        assert_eq!(
            s.store().get_update_brief(),
            "Faster startup  ·  Fixes for reported crashes  ·  Updated translations.",
            "{shell:?}"
        );
        assert!(s.store().get_update_shot().size().width > 0, "{shell:?}");
        // The strip at the top names everything waiting, the big and the small.
        if shell != Shell::Tv {
            assert_eq!(s.store().get_updates_names(), "Tidewave and Kestrel", "{shell:?}");
            assert_eq!(s.store().get_updates_ready().row_count(), 2, "{shell:?}");
            assert!(s.has("Show updates"), "{shell:?}");
        }
        // (A phone draws only the rows near the screen: pressed on a desktop.)
        if shell == Shell::Desktop {
            s.activate("Tidewave 3.4.0 is out");
            assert_eq!(s.store().get_app().id, "github:tidewave/tidewave", "{shell:?}: it opens the page");
        }
    }
}

/// Each row of the home page says under its title how it was made, and a source's own
/// list is marked in its colour. Further down, the day's other picks come back one at a
/// time between the rows, on a desktop and a phone; a TV has them in a row of their own.
#[test]
fn rows_say_how_they_were_made_and_picks_come_back_between_them() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-fedora", shell);
        let rows: Vec<crumpet_market::Section> =
            if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() }.iter().collect();
        // (A TV's own row of the sources to browse is no list of apps.)
        let listed = |row: &&crumpet_market::Section| {
            row.look == 0 && row.apps.row_count() > 0 && row.title != "Browse one source"
        };
        for row in rows.iter().filter(listed) {
            assert!(!row.note.is_empty(), "{shell:?}: {} says nothing of itself", row.title);
            if row.marked {
                assert!(row.note.ends_with("’s own list, kept to what runs here"), "{shell:?}: {}", row.note);
            }
        }
        // (A TV recommends no tools: its own row there is what was made for a TV.)
        let own_row = if shell == Shell::Tv { "Made for TV" } else { "Utilities" };
        let own = rows.iter().find(|row| row.title == own_row).expect("Crumpet Market's own row");
        // By what is most used, with whichever source's list of the same kind joined it.
        let how = if shell == Shell::Tv { "Made to be used on a TV" } else { "The most used across the stores, " };
        assert!(own.note.starts_with(how), "{shell:?}: {}", own.note);
        assert!(!own.marked);

        let again: Vec<&crumpet_market::Section> = rows.iter().filter(|row| row.look == 4).collect();
        if shell == Shell::Tv {
            assert!(again.is_empty(), "a TV's picks are a row of their own");
            continue;
        }
        assert!(!again.is_empty(), "{shell:?}");
        let picks: Vec<AppCard> = s.store().get_picks().iter().collect();
        for row in &again {
            let pick = &picks[row.pick as usize];
            assert!(row.pick > 0, "not the one at the top");
            assert_eq!(row.apps.row_data(0).unwrap().id, pick.id, "{shell:?}");
        }
        // Never first, and never two together.
        let at: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.look == 4).map(|(n, _)| n).collect();
        assert!(at[0] > 0 && at.windows(2).all(|pair| pair[1] - pair[0] > 1), "{shell:?}: {at:?}");
    }
}

/// What is being installed shows on Home, on a desktop and a phone, until it is done.
#[test]
fn what_is_being_installed_shows_on_home() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-fedora", shell);
        assert!(!s.has("Activity: Kestrel"));
        let row = crumpet_market::ActivityRow {
            id: "github:kestrel-sh/kestrel".into(),
            name: "Kestrel".into(),
            status: "Downloading…  40%".into(),
            progress: 0.4,
            ..Default::default()
        };
        s.store().set_activity(slint::ModelRc::new(slint::VecModel::from(vec![row])));
        s.store().set_activity_running(1);
        // (A desktop also has it at the foot of its side bar, on every page.)
        let shown = if shell == Shell::Desktop { 2 } else { 1 };
        assert_eq!(s.labelled("Activity: Kestrel").len(), shown, "{shell:?}: the strip on Home");
        s.store().set_activity_running(0);
        assert!(!s.has("Activity: Kestrel"), "{shell:?}: gone once done");
    }
}

/// A card says "Free" where its source sells nothing, but not of a web app (the site
/// may charge) nor of a store's game whose price it did not give.
#[test]
fn free_is_said_only_where_nothing_is_sold() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    let cards: Vec<AppCard> =
        s.store().get_sections().iter().flat_map(|row| row.apps.iter().collect::<Vec<_>>()).collect();
    let price = |prefix: &str| -> Vec<String> {
        cards.iter().filter(|c| c.id.starts_with(prefix)).map(|c| c.price.to_string()).collect()
    };
    let github = price("github:");
    assert!(!github.is_empty() && github.iter().all(|p| p == "Free"), "{github:?}");
    let web = price("web:");
    assert!(!web.is_empty() && web.iter().all(String::is_empty), "{web:?}");
}

/// Each pick is shown with what its source has: screenshots for a project whose README
/// shows some, only its icon for a website. The slot keeps one height either way.
#[test]
fn each_pick_is_shown_with_its_own_pictures() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-fedora", shell);
        let picks: Vec<AppCard> = s.store().get_picks().iter().collect();
        let looks: Vec<PickLook> = s.store().get_pick_looks().iter().collect();
        assert_eq!(looks.len(), picks.len());
        for (pick, look) in picks.iter().zip(&looks) {
            match pick.id.split(':').next() {
                Some("github") => {
                    assert_eq!(look.shape, 2, "{}", pick.id);
                    assert!(look.first.size().width > 0 && look.second.size().width > 0, "{}", pick.id);
                }
                Some("web") => assert_eq!(look.shape, 0, "{}: nothing pretends to be a picture", pick.id),
                _ => {}
            }
            assert!(!look.trailer, "only a game's store has trailers");
        }
    }
}

/// Home has a chart of what is popular now: each store's own ranking, taken in turn,
/// numbered, saying whose rankings they are.
#[test]
fn home_has_a_chart_of_what_is_popular_now() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian", shell);
        let row = s.store().get_sections().iter().find(|row| row.look == 10).expect("no chart");
        assert_eq!(row.title, "Top this week");
        assert_eq!(row.note, "Trending on Flathub, taken in turn");
        // In the store's own order.
        let ids: Vec<String> = row.apps.iter().map(|card| card.id.to_string()).collect();
        assert_eq!(ids, ["flathub:org.sundial.Sundial", "flathub:io.quillpad.Quillpad", "flathub:org.reelstudio.Reel"]);
        if shell == Shell::Desktop {
            s.activate("Number 2: Quillpad");
            assert_eq!(s.store().get_app().id, "flathub:io.quillpad.Quillpad");
        }
    }
    // A TV charts only what belongs on a TV: here, too few for a chart.
    let tv = start("linux-x64-debian", Shell::Tv);
    assert!(tv.store().get_tv_rows().iter().all(|row| row.look != 10));
}
