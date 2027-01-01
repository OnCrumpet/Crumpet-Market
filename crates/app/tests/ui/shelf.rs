//! The Library's pages of what the person owns, one for each store.

use super::*;
use crumpet_market::{Shelf, ShelfGame};

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
}

/// Settings with this many games for each of these letters on an Epic account, the first of
/// each letter installed.
fn owning(each: usize, letters: &str) -> String {
    let names = letters.chars().flat_map(|letter| (0..each).map(move |n| format!("{letter}mber {n:02}")));
    let owned: Vec<String> = names
        .clone()
        .map(|name| {
            format!(r#"{{"namespace":"{}","title":"{name}","picture":"https://cdn1.epicgames.com/a.png"}}"#, key(&name))
        })
        .collect();
    let here: Vec<String> = names
        .filter(|name| name.ends_with("00"))
        .map(|name| format!(r#"{{"id":"epic:{}","name":"{name}","version":"1"}}"#, key(&name)))
        .collect();
    format!(
        r#"{{"settings":{{"welcomed":true,"reduce_motion":true}},"library":[{}],"epic":{{"name":"Ada","owned":[{}]}}}}"#,
        here.join(","),
        owned.join(",")
    )
}

fn key(name: &str) -> String {
    name.to_lowercase().replace(' ', "")
}

fn shown(s: &Session) -> Vec<String> {
    s.ui.global::<Shelf>().get_games().iter().map(|game| game.name.to_string()).collect()
}

/// With only arrows, OK and Back: to the tabs, along them, to a letter, to a game and its page,
/// and out again the way it was come.
#[test]
fn a_remote_goes_through_a_store_with_hundreds_of_games() {
    let s = start_with("linux-tv", Shell::Tv, Some(&owning(40, "ACTZ")));
    let shelf = s.ui.global::<Shelf>();
    s.tv_tab("Library");
    settle();
    // On this TV's own page first, on the first thing in it.
    assert_eq!(shelf.get_tab(), 0);
    for _ in 0..3 {
        if s.tv_on("On this TV") {
            break;
        }
        s.press(Key::UpArrow);
    }
    assert!(s.tv_on("On this TV"), "{:?}", s.focused());
    s.press(Key::RightArrow);
    settle();
    assert!(s.tv_on("Epic, 160 games"), "{:?}", s.focused());
    // What is installed first, then A to Z.
    assert_eq!(shown(&s)[..6], ["Amber 00", "Cmber 00", "Tmber 00", "Zmber 00", "Amber 01", "Amber 02"]);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Search your Epic games"), "{:?}", s.focused());
    // Beside it the order, turned with OK and turned back.
    s.press(Key::RightArrow);
    assert!(s.tv_on("Order: Installed first"), "{:?}", s.focused());
    s.press(Key::Return);
    assert!(s.tv_on("Order: A to Z"), "{:?}", s.focused());
    assert_eq!(shown(&s)[..3], ["Amber 00", "Amber 01", "Amber 02"]);
    s.press(Key::Return);
    assert_eq!(shown(&s)[..2], ["Amber 00", "Cmber 00"]);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Amber 00"), "{:?}", s.focused());
    // Left of the first column are the letters, and only those with a game are stopped at.
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Go to A"), "{:?}", s.focused());
    for letter in ["Go to C", "Go to T", "Go to Z", "Go to Z"] {
        s.press(Key::DownArrow);
        settle();
        assert!(s.tv_on(letter), "{letter}: {:?}", s.focused());
    }
    s.press(Key::UpArrow);
    s.press(Key::RightArrow);
    settle();
    assert!(s.tv_on("Tmber 00"), "{:?}", s.focused());
    assert_eq!(shelf.get_order(), "A to Z");
    s.press(Key::RightArrow);
    s.press(Key::DownArrow);
    settle();
    let on = s.focused().unwrap();
    let many = ElementHandle::find_by_element_type_name(&s.ui, "ShelfTile").count();
    assert!(many > 8 && many < 50, "{many} tiles were made for 160 games");
    s.press(Key::Return);
    assert!(s.store().get_details_open() && s.store().get_app().name == on.as_str(), "{on}");
    // Back from its page: on the game again. Then to the tabs, the bar and Home.
    s.press(Key::Escape);
    settle();
    assert!(s.tv_on(&on), "{:?}", s.focused());
    s.press(Key::Escape);
    assert!(s.tv_on("Epic, 160 games"), "{:?}", s.focused());
    s.press(Key::Escape);
    assert!(s.focused().unwrap().starts_with("Library"), "{:?}", s.focused());
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
}

/// The search is typed with the keys on the screen; Back puts it away before anything else.
#[test]
fn a_remote_searches_what_the_person_owns() {
    let s = start_with("linux-tv", Shell::Tv, Some(&owning(12, "AC")));
    s.store().set_page(2);
    s.ui.global::<Shelf>().invoke_choose(3);
    settle();
    s.press(Key::DownArrow);
    settle();
    s.tv_up_to("Search your Epic games");
    s.press(Key::Return);
    settle();
    assert_eq!(s.store().get_osk_target(), 5, "OK brings up the keyboard");
    assert!(!s.has("A plugin's file or address"), "the keyboard says what it is for");
    for letter in ["c", "m", " ", "0", "3"] {
        s.press(letter);
    }
    s.press(Key::Menu);
    settle();
    assert_eq!(shown(&s), ["Cmber 03"]);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Cmber 03"), "{:?}", s.focused());
    s.press(Key::Escape);
    assert_eq!(shown(&s).len(), 24, "the search is put away first");
    assert!(s.tv_on("Search your Epic games"), "{:?}", s.focused());
}

#[test]
fn a_computer_and_a_phone_have_the_same_pages() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-debian", shell, Some(&owning(40, "ACTZ")));
        let shelf = s.ui.global::<Shelf>();
        s.store().set_page(2);
        settle();
        assert!(s.has("Amber 00"), "what is installed is on this device's page: {shell:?}");
        s.click("Epic, 160 games");
        settle();
        assert_eq!(shelf.get_tab(), 3, "{shell:?}");
        assert!(s.has("Zmber 00") && !s.has("Zmber 30"), "{shell:?}: only what is on the screen is drawn");
        s.click("Order: Installed first");
        settle();
        assert_eq!((shown(&s)[1].as_str(), shelf.get_order().as_str()), ("Amber 01", "A to Z"), "{shell:?}");
        s.click("Order: A to Z");
        settle();
        assert_eq!(shown(&s)[1], "Cmber 00", "{shell:?}");
        // A letter: its games are on the screen, and everything is in the order of the names.
        s.click("Go to T");
        settle();
        assert!(s.has("Tmber 00") && !s.has("Amber 00"), "{shell:?}");
        assert_eq!(shown(&s)[40], "Cmber 00");
        // The search narrows as it is typed, by words in any order.
        s.click("Search your Epic games");
        for letter in ["2", "0", " ", "z", "m"] {
            s.press(letter);
        }
        settle();
        assert_eq!(shown(&s), ["Zmber 20"], "{shell:?}");
        let tile = ElementHandle::find_by_element_type_name(&s.ui, "ShelfTile").next().expect("its tile");
        tile.mock_single_click(PointerEventButton::Left);
        assert!(s.store().get_details_open() && s.store().get_app().name == "Zmber 20", "{shell:?}");
        s.store().invoke_close_details();
        shelf.invoke_search("nothing like it".into());
        settle();
        assert!(s.has("None of your Epic games has that in its name."), "{shell:?}");
        // Escape: out of the search, then back to this device's page.
        for _ in 0..2 {
            if shelf.get_tab() != 0 {
                s.press(Key::Escape);
            }
        }
        assert_eq!(shelf.get_tab(), 0, "{shell:?}");
        assert_eq!(s.store().get_page(), 2, "{shell:?}");
    }
}

/// The keyboard goes through the games by the arrows, and the page with it.
#[test]
fn a_keyboard_goes_through_the_games() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&owning(40, "AC")));
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    s.store().set_page(2);
    s.ui.global::<Shelf>().invoke_choose(3);
    settle();
    for _ in 0..40 {
        if s.focused().as_deref() == Some("Amber 00") {
            break;
        }
        s.press(Key::Tab);
    }
    assert_eq!(s.focused().as_deref(), Some("Amber 00"));
    for _ in 0..10 {
        s.press(Key::DownArrow);
    }
    settle();
    let on = s.focused().unwrap();
    let tile = |name: &str| {
        ElementHandle::find_by_element_type_name(&s.ui, "ShelfTile")
            .find(|tile| tile.accessible_label().as_deref() == Some(name))
    };
    let at = tile(&on).expect("the one the keyboard is on is drawn");
    let (top, high) = (at.absolute_position().y, at.size().height);
    assert!(top > 100.0 && top + high < 800.0, "{on:?} is on the screen: {top}");
    assert!(tile("Amber 00").is_none(), "the page went along");
    s.press(Key::Return);
    assert_eq!(s.store().get_app().name, on.as_str());
}

/// An account can own thousands of games: pictures are fetched of those on the screen.
#[test]
fn only_the_games_on_the_screen_have_their_pictures_fetched() {
    for shell in [Shell::Tv, Shell::Desktop] {
        let s = start_with("linux-x64-debian", shell, Some(&owning(60, "AZ")));
        if shell == Shell::Desktop {
            s.ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
        }
        let asked = |name: &str| s.app.asked_for_picture(&format!("epic:{}", key(name)));
        s.app.load_pictures(&s.ui);
        s.store().set_page(2);
        settle();
        assert!(!asked("Amber 20") && !asked("Zmber 20"), "{shell:?}: nobody has looked at them");
        s.ui.global::<Shelf>().invoke_choose(3);
        settle();
        assert!(asked("Amber 05") && !asked("Amber 55") && !asked("Zmber 30"), "{shell:?}");
        s.activate("Go to Z");
        settle();
        // (A few at a time, and what Home shows before them. In the app the next are asked for as
        // those arrive.)
        for _ in 0..4 {
            s.app.load_pictures(&s.ui);
        }
        // (A row above the first is fetched too.)
        assert!(asked("Zmber 05") && !asked("Amber 45"), "{shell:?}");
    }
}

/// Steam gives only numbers; what the games are called is asked for once the Library is opened.
#[test]
fn steams_games_are_named_when_the_library_is_opened() {
    let seed = r#"{"settings":{"welcomed":true},"steam":{"steamid":"76561190000000001","owned":[11,12,13]}}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let shelf = s.ui.global::<Shelf>();
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    let kept = r#"[{"id":11,"title":"Tarn","kind":"game"},{"id":12,"title":"Brook","kind":"game"},{"id":13,"title":"Brook: the music","kind":"other"}]"#;
    std::fs::write(s.dirs.cache.join("steam-owned.json"), kept).unwrap();
    s.store().set_page(2);
    settle();
    s.click("Steam, 2 games");
    settle();
    assert_eq!(shelf.get_order(), "Played last");
    assert_eq!(shown(&s), ["Brook", "Tarn"], "the music is no game");
    // In Family mode none is listed: nothing says for whom each is.
    s.store().invoke_set_family_mode(true);
    settle();
    assert_eq!((shelf.get_tabs().row_count(), shelf.get_tab(), shelf.get_games().row_count()), (0, 0, 0));
}

/// A Steam account that owns two games, one of them here and played, and a piece of music.
const ON_STEAM: &str = r#""steam":{"steamid":"76561190000000001","owned":[11,12,13]}"#;
const NAMES: &str = r#"[{"id":11,"title":"Tarn","kind":"game"},{"id":12,"title":"Brook","kind":"game"},{"id":13,"title":"Brook: the music","kind":"other"}]"#;

fn name_them(s: &Session, kept: &str) {
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(s.dirs.cache.join("steam-owned.json"), kept).unwrap();
}

/// From one store straight to another, with nothing scrolled: the pictures of that one come.
#[test]
fn the_next_stores_pictures_come_without_scrolling() {
    for shell in [Shell::Tv, Shell::Desktop] {
        let seed = owning(60, "AZ").replacen(r#""epic":"#, &format!(r#"{ON_STEAM},"epic":"#), 1);
        let s = start_with("linux-x64-debian", shell, Some(&seed));
        name_them(&s, NAMES);
        s.store().set_page(2);
        settle();
        s.ui.global::<Shelf>().invoke_choose(1);
        settle();
        let sixteenth = format!("epic:{}", key("Amber 14"));
        assert!(!s.app.asked_for_picture(&sixteenth), "{shell:?}");
        s.ui.global::<Shelf>().invoke_choose(3);
        settle();
        assert!(s.app.asked_for_picture(&sixteenth), "{shell:?}");
    }
}

/// A picture that comes while the page is open is put on its tile, and the list stays.
#[test]
fn a_picture_that_comes_later_is_shown() {
    for shell in [Shell::Tv, Shell::Desktop] {
        let s = start_with("linux-x64-debian", shell, Some(&owning(60, "AZ")));
        let own = AppId::parse(&format!("epic:{}", key("Amber 14"))).unwrap();
        let icons = s.dirs.cache.join("icons");
        std::fs::create_dir_all(&icons).unwrap();
        let picture = image::RgbaImage::from_pixel(64, 36, image::Rgba([40, 90, 200, 255]));
        picture.save(icons.join(format!("{}.png", crumpet_fetch::icons::app_key(&own)))).unwrap();
        s.store().set_page(2);
        s.ui.global::<Shelf>().invoke_choose(3);
        let list = s.ui.global::<Shelf>().get_games();
        let wide = || list.iter().find(|game| game.name == "Amber 14").unwrap().icon.size().width;
        assert_eq!(wide(), 0, "{shell:?}: it has not come yet");
        settle();
        s.app.load_pictures(&s.ui);
        settle();
        assert!(wide() > 0, "{shell:?}");
        assert!(s.ui.global::<Shelf>().get_games() == list, "{shell:?}: the list is the same");
    }
}

#[test]
fn steams_page_opens_with_what_was_played_last() {
    let seed = format!(
        r#"{{"settings":{{"welcomed":true}},"library":[{{"id":"steam:11","name":"Tarn","version":"1","last_played":1700000000}}],{ON_STEAM}}}"#
    );
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&seed));
    name_them(&s, NAMES);
    s.store().set_page(2);
    settle();
    s.click("Steam, 2 games");
    settle();
    assert_eq!(shown(&s), ["Tarn", "Brook"]);
    let games: Vec<ShelfGame> = s.ui.global::<Shelf>().get_games().iter().collect();
    assert!(games[0].here && !games[1].here);
    assert!(games[0].line != "Not on this device" && games[0].line != "Installed", "{}", games[0].line);
    assert_eq!(games[1].line, "Not on this device");
}

/// The made-up network, where Steam does not answer.
struct NoSteam;

impl crumpet_fetch::http::Http for NoSteam {
    fn get(&self, url: &str) -> crumpet_fetch::Result<String> {
        match url.contains("api.steampowered.com") {
            true => Err(crumpet_fetch::Error::Network("cut off".into())),
            false => crumpet_fetch::demo::DemoHttp.get(url),
        }
    }
    fn download(
        &self,
        url: &str,
        to: &std::path::Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<String> {
        crumpet_fetch::demo::DemoHttp.download(url, to, progress)
    }
}

/// Signed in to Steam, which does not answer: only the names that are kept are known.
fn on_steam(shell: Shell) -> Session {
    let made: crumpet_market::CatalogFactory = Arc::new(|platform, _, _, _| {
        let http: Arc<dyn crumpet_fetch::http::Http> = Arc::new(NoSteam);
        let steam = crumpet_fetch::source::steam::Steam::new(http.clone(), platform);
        let sources: Vec<Arc<dyn crumpet_fetch::source::Source>> = vec![Arc::new(steam)];
        let index = crumpet_fetch::demo::index();
        Arc::new(crumpet_fetch::Catalog::with_sources(platform.clone(), http, sources, index))
    });
    CATALOG.with(|catalog| *catalog.borrow_mut() = Some(made));
    let s = start_with("linux-x64-debian", shell, Some(&format!(r#"{{"settings":{{"welcomed":true}},{ON_STEAM}}}"#)));
    CATALOG.with(|catalog| *catalog.borrow_mut() = None);
    s
}

/// Names that did not come are not said to be no games, and are asked for again.
#[test]
fn names_that_did_not_come_are_asked_for_again() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = on_steam(shell);
        let shelf = s.ui.global::<Shelf>();
        s.store().set_page(2);
        shelf.invoke_choose(1);
        settle();
        assert!(s.has("Steam could not be asked what your games are called."), "{shell:?}: {}", shelf.get_note());
        // (Two of them are kept from before, and the third is still not known.)
        name_them(&s, &format!("{}]", NAMES.split(r#",{"id":13"#).next().unwrap()));
        let again = || match shell {
            Shell::Tv => {
                for _ in 0..8 {
                    if s.tv_on("Try again") {
                        return s.press(Key::Return);
                    }
                    // Down to the one under the note, or along to the one beside the order.
                    let key =
                        if shelf.get_failed() || shelf.get_tv_place() == 0 { Key::DownArrow } else { Key::RightArrow };
                    s.press(key);
                }
                panic!("no way to it: {:?}", s.focused());
            }
            _ => s.click("Try again"),
        };
        if shell == Shell::Tv {
            s.store().set_page(0);
            s.tv_tab("Library");
            settle();
            s.tv_up_to("On this TV");
            s.press(Key::RightArrow);
            settle();
        }
        again();
        settle();
        assert_eq!(shown(&s), ["Brook", "Tarn"], "{shell:?}");
        assert!(s.has("Some of your Steam games could not be named."), "{shell:?}");
        shelf.invoke_search("dale".into());
        assert!(shelf.get_note().starts_with("Some of your Steam games"), "{shell:?}: {}", shelf.get_note());
        shelf.invoke_search("".into());
        name_them(&s, NAMES);
        if shell == Shell::Tv {
            s.tv_up_to("Steam, 2 games");
        }
        again();
        settle();
        assert!(!s.has("Some of your Steam games could not be named.") && !s.has("Try again"), "{shell:?}");
        assert!(shell != Shell::Tv || s.focused().is_some(), "the remote is somewhere");
    }
}

/// What the account owns is asked again each day, unseen: the open page stays as it is.
#[test]
fn a_page_stays_when_the_account_is_asked_again() {
    let s = on_steam(Shell::Desktop);
    name_them(&s, NAMES);
    s.store().set_page(2);
    s.ui.global::<Shelf>().invoke_choose(1);
    settle();
    assert_eq!(shown(&s), ["Brook", "Tarn"]);
    let mut account = s.saved().shared.steam.expect("signed in");
    account.owned.push(14);
    s.app.take_steam_account(&s.ui, account, true);
    settle();
    assert_eq!(shown(&s), ["Brook", "Tarn"]);
    assert!(s.has("Some of your Steam games could not be named."), "the new one is asked for at once");
    // Nor is its tab gone while another page is open.
    s.ui.global::<Shelf>().invoke_choose(0);
    let account = s.saved().shared.steam.expect("signed in");
    s.app.take_steam_account(&s.ui, account, true);
    settle();
    assert!(s.has("Steam, 2 games"));
}

/// A finger on the tab of this device: the remote is on that tab, and goes on from there.
#[test]
fn a_finger_on_a_tab_takes_the_remote_along() {
    let s = start_with("linux-tv", Shell::Tv, Some(&owning(12, "AC")));
    s.tv_tab("Library");
    settle();
    s.click("Epic, 24 games");
    settle();
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Amber 00"), "{:?}", s.focused());
    s.click("On this TV");
    settle();
    assert!(s.tv_on("On this TV"), "{:?}", s.focused());
    s.press(Key::DownArrow);
    assert!(s.focused().is_some() && !s.tv_on("On this TV"), "{:?}", s.focused());
}
