//! Music: Home's tab for it, an artist's and an album's page, the services as plugins, and what
//! the person has on their own servers. (The demo's artists and albums do not exist; its
//! Jellyfin is at `demo::watch::SERVER`, and a music server at `demo::music::SERVER`.)

use super::remote::settle;
use super::*;
use crumpet_fetch::demo::{music as heard, watch as made};
use crumpet_market::{AlbumCard, Albums, Watch};

const HERE: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

impl Session {
    fn albums(&self) -> Albums<'_> {
        self.ui.global::<Albums>()
    }

    fn album_rows(&self) -> Vec<String> {
        self.albums().get_rows().iter().map(|row| row.title.to_string()).collect()
    }

    fn album_cards(&self) -> Vec<AlbumCard> {
        self.albums().get_rows().iter().flat_map(|row| row.cards.iter().collect::<Vec<_>>()).collect()
    }

    /// Where it can be heard: the name of each place, and what its button says.
    fn places(&self) -> Vec<(String, String)> {
        self.albums().get_ways().iter().map(|way| (way.name.to_string(), way.action.to_string())).collect()
    }

    fn songs_shown(&self) -> Vec<String> {
        self.albums().get_songs().iter().map(|song| song.name.to_string()).collect()
    }

    /// Open an artist or an album by its name, from wherever it is listed.
    fn open_music(&self, name: &str) {
        let card = self.album_cards().into_iter().find(|card| card.name == name);
        self.albums().invoke_open(card.unwrap_or_else(|| panic!("{name} is listed")).key);
        settle();
        assert_eq!((self.albums().get_view(), self.albums().get_page().name.as_str()), (3, name));
    }

    fn was_opened(&self, part: &str) -> bool {
        self.opened.lock().unwrap().iter().any(|to| to.to_string_lossy().contains(part))
            || self.web_opened.lock().unwrap().iter().any(|(_, with)| with.contains(part))
    }

    fn sign_out_of(&self, kind: &str) {
        self.open_plugin(kind);
        let watch = self.ui.global::<Watch>();
        watch.invoke_sign_out_server(watch.get_servers().row_data(0).expect("signed in").id);
        assert_eq!(watch.get_servers().row_count(), 0);
    }

    fn sign_in_to(&self, kind: &str, address: &str, name: &str, password: &str) {
        self.open_plugin(kind);
        let watch = self.ui.global::<Watch>();
        watch.invoke_sign_in_server(kind.into(), address.into(), name.into(), password.into());
    }
}

/// The tab, an album, who made it, and the way back, with the search on the way.
#[test]
fn music_has_a_tab_with_pages_that_lead_back() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-arch", shell, Some(HERE));
        assert_eq!(s.albums().get_rows().row_count(), 0, "nothing is asked for before the tab is opened");
        s.click("Music");
        settle();
        assert_eq!((s.store().get_home_tab(), s.albums().get_view()), (4, 0), "{shell:?}");
        let rows = s.album_rows();
        assert_eq!(rows, ["New albums", "Popular now", "Artists", "Most listened to"], "{shell:?}");
        for label in ["New albums", "Ferry Songs", "Night Bus Hymns"] {
            assert!(s.has(label), "{shell:?}: {label} is on the screen");
        }
        assert_eq!(s.albums().get_credits().row_count(), 4, "{shell:?}: who it comes from is said");

        s.open_music("Paper Boats");
        assert!(s.has("Where to listen") && s.has("1. Low Tide"), "{shell:?}");
        assert_eq!((s.songs_shown().len(), s.albums().get_page().by.as_str()), (10, "The Lantern Choir"), "{shell:?}");
        // Who made it, whose songs open the album they are on.
        s.click("More by The Lantern Choir");
        settle();
        let page = s.albums().get_page();
        assert_eq!((page.name.as_str(), page.person), ("The Lantern Choir", true), "{shell:?}");
        // (Of the four on the page one is shorter than an album.)
        assert!(page.facts.contains("3 albums"), "{shell:?}: {}", page.facts);
        assert!(
            !page.genres.is_empty() && !page.about.is_empty() && page.photo_credit.contains("CC"),
            "{shell:?}: {page:?}"
        );
        let made: Vec<String> = s.albums().get_made().iter().map(|card| card.name.to_string()).collect();
        assert_eq!((made.first().unwrap().as_str(), made.last().unwrap().as_str()), ("Ferry Songs", "Paper Boats"));
        s.albums().invoke_open(s.albums().get_songs().row_data(0).unwrap().key);
        settle();
        assert_eq!(s.albums().get_page().name, "Paper Boats", "{shell:?}");

        // Back goes through the same pages, by the button and by Escape.
        s.press(Key::Escape);
        assert_eq!(s.albums().get_page().name, "The Lantern Choir", "{shell:?}");
        s.click("Back");
        assert_eq!(s.albums().get_page().name, "Paper Boats", "{shell:?}");
        s.click("Back");
        assert_eq!((s.albums().get_view(), s.store().get_home_tab()), (0, 4), "{shell:?}");

        // The words in the search bar are looked for here.
        s.albums().invoke_search("paper".into());
        settle();
        assert_eq!((s.albums().get_view(), s.album_rows()), (2, vec!["Artists".to_string(), "Albums".into()]));
        s.open_music("Paper Comets");
        s.press(Key::Escape);
        assert_eq!(s.albums().get_view(), 2, "{shell:?}: back to what was found");
        s.albums().invoke_search("zzzz qqqq".into());
        settle();
        assert!(s.has("Nothing found for “zzzz qqqq”"), "{shell:?}");
        // The tab again, from a page further in, is its front page; and once more, all of Home.
        s.click("Music");
        assert_eq!((s.albums().get_view(), s.store().get_home_tab()), (0, 4), "{shell:?}");
        s.click("Music");
        assert_eq!(s.store().get_home_tab(), 0, "{shell:?}");
    }
}

/// A button opens the album itself, or a search at the service: it says which.
#[test]
fn a_place_to_listen_says_whether_it_opens_or_searches() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Music");
    settle();
    s.open_music("Paper Boats");
    let places = s.places();
    let says = |name: &str| places.iter().find(|(place, _)| place == name).unwrap().1.as_str();
    assert_eq!(
        (says("Spotify"), says("YouTube Music"), says("Qobuz")),
        ("Open the album", "Search there", "Open its website"),
        "{places:?}"
    );
    // Those known to have it stand first.
    let sure = places.iter().take_while(|(_, action)| action == "Open the album").count();
    assert!(places[sure..].iter().all(|(_, action)| action != "Open the album"), "{places:?}");
    assert_eq!(s.albums().get_sure_ways(), sure as i32);
    assert!(s.albums().get_ways().iter().take(sure).all(|way| way.unsure.is_empty() && way.how.is_empty()));
    let at = |name: &str| places.iter().position(|(place, _)| place == name).unwrap() as i32;
    s.albums().invoke_go(at("Spotify"));
    assert!(s.was_opened("open.spotify.com/album/"), "{:?}", s.opened.lock().unwrap());
    s.albums().invoke_go(at("YouTube Music"));
    assert!(s.was_opened("music.youtube.com/search"), "{:?}", s.opened.lock().unwrap());
}

/// Each place is a plugin with a switch: off, no page offers it. With all of them off an album
/// still has its songs.
#[test]
fn a_music_service_is_switched_off_among_the_plugins() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Music");
    settle();
    s.open_music("Paper Boats");
    s.click("Plugins");
    let group = s.store().get_plugin_groups().iter().find(|group| group.title == "Music").unwrap();
    let ids: Vec<SharedString> = group.rows.iter().map(|row| row.id).collect();
    assert!(ids.len() == crumpet_fetch::music::services::ALL.len() && ids.iter().any(|id| id == "music:spotify"));
    s.click_further_down("Use Spotify");
    s.click("Discover");
    s.click("Music");
    settle();
    if s.albums().get_view() == 0 {
        s.open_music("Paper Boats");
    }
    let names: Vec<String> = s.places().into_iter().map(|(name, _)| name).collect();
    assert!(!names.contains(&"Spotify".to_string()) && names.contains(&"Deezer".to_string()), "{names:?}");
    // Its own page says so, and has the switch as well.
    s.open_plugin("music:spotify");
    assert!(!s.store().get_plugin().on && s.has("What it is sent"));
    for id in ids {
        s.store().invoke_switch_plugin(id, false);
    }
    s.store().set_page(0);
    settle();
    if s.albums().get_view() == 0 {
        s.open_music("Paper Boats");
    }
    assert!(s.places().is_empty() && s.has("1. Low Tide") && !s.has("Where to listen"), "{:?}", s.places());
}

/// Signed in to their own Jellyfin, their albums are a row of their own, with their covers, and
/// an album they have is offered from there first. Signed out, all of that is gone.
#[test]
fn the_persons_own_music_comes_first() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Music");
    settle();
    assert!(s.has("Your own music"), "it says how they get more of it");
    s.sign_in_to("server:jellyfin", made::SERVER, made::SERVER_NAME, made::SERVER_PASSWORD);
    s.click("Discover");
    s.store().invoke_show_home_tab(4);
    settle();
    let first = s.albums().get_rows().row_data(0).unwrap();
    assert!(first.cards.row_count() >= 3 && first.title != "New albums", "{:?}", s.album_rows());
    assert!(!s.has("Your own music"), "that has been done");
    settle();
    let first = s.albums().get_rows().row_data(0).unwrap();
    assert!(first.cards.iter().all(|card| card.picture.size().width > 0), "covers come from their own server");
    let theirs = first.cards.iter().map(|card| card.name).collect::<Vec<_>>();
    for card in s.album_cards().into_iter().filter(|card| !card.round && card.picture.size().width > 0) {
        assert!(theirs.contains(&card.name), "a cover of {}, which they do not have", card.name);
    }
    let known = s.album_cards().into_iter().skip(theirs.len()).find(|card| theirs.contains(&card.name)).unwrap();
    s.albums().invoke_open(known.key);
    settle();
    let way = s.albums().get_ways().row_data(0).unwrap();
    assert!(way.best && way.how.starts_with("In your own library"), "{way:?}");
    s.albums().invoke_go(0);
    assert!(s.was_opened("192.168.1.20:8096"), "{:?}", s.opened.lock().unwrap());

    // (Its page is left open meanwhile, on top of its artist's.)
    s.albums().invoke_open_maker(s.albums().get_makers().row_data(0).unwrap().id);
    settle();
    let on = s.albums().get_page().name;
    s.sign_out_of("server:jellyfin");
    let covers = s.dirs.cache.join("watch-pictures");
    let folders = std::fs::read_dir(covers).unwrap().flatten().filter(|entry| entry.path().is_dir()).count();
    assert_eq!(folders, 0, "none of its covers is left on the device, nor fetched again");
    s.store().set_page(0);
    settle();
    assert_eq!((s.albums().get_view(), s.albums().get_page().name), (3, on));
    let ways = |s: &Session| s.albums().get_ways().iter().map(|way| way.best).collect::<Vec<_>>();
    let has_none = |cards: slint::ModelRc<AlbumCard>| cards.iter().all(|card| card.picture.size().width == 0);
    assert!(!ways(&s).contains(&true) && has_none(s.albums().get_made()));
    // And what Back leads to has nothing of it either.
    s.albums().invoke_back();
    let page = s.albums().get_page();
    assert!(!page.person && page.picture.size().width == 0 && !ways(&s).contains(&true), "{:?}", ways(&s));
    s.albums().invoke_back();
    settle();
    assert_eq!((s.albums().get_view(), s.album_rows()[0].as_str()), (0, "New albums"));
    assert!(s.album_cards().iter().all(|card| card.round || card.picture.size().width == 0));
}

/// One that is switched off has no row, and has it again once it is on.
#[test]
fn a_server_that_is_off_has_no_music_here() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Music");
    settle();
    s.sign_in_to("server:jellyfin", made::SERVER, made::SERVER_NAME, made::SERVER_PASSWORD);
    s.store().invoke_switch_plugin("server:jellyfin".into(), false);
    let read = |s: &Session| {
        s.store().set_page(0);
        s.albums().invoke_here();
        settle();
        s.album_rows()[0].clone()
    };
    assert_eq!(read(&s), "New albums");
    s.store().invoke_switch_plugin("server:jellyfin".into(), true);
    assert_ne!(read(&s), "New albums");
}

/// Family mode can be switched on in another Crumpet app: whatever was open here is closed, and
/// Back leads to nothing from before.
#[test]
fn family_mode_from_another_app_closes_a_page_of_music() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Music");
    settle();
    s.albums().invoke_search("paper".into());
    settle();
    s.open_music("Paper Boats");
    super::plugins::another_app_sets_family_mode(&s, true);
    settle();
    assert!(s.store().get_family_mode());
    assert!(!s.has("Where to listen") && !s.has("1. Low Tide"));
    assert_eq!((s.albums().get_view(), s.album_rows()[0].as_str()), (0, "New albums"));
    s.albums().invoke_back();
    assert_eq!(s.albums().get_view(), 0);
}

/// The TV's bar leads to the tab each time, and never out of it to Home.
#[test]
fn a_tvs_bar_leads_to_music_each_time() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    for time in ["first", "second", "third"] {
        s.tv_tab("Music");
        settle();
        assert_eq!((s.store().get_home_tab(), s.albums().get_view()), (4, 0), "the {time} time");
    }
    s.tv_tab("Library");
    settle();
    // (Back along the bar, from a page of another tab.)
    for _ in 0..3 {
        s.press(Key::UpArrow);
    }
    while s.focused().is_none_or(|on| on != "Music") {
        s.press(Key::LeftArrow);
        assert_ne!(s.focused().as_deref(), Some("Home"), "past Music");
    }
    s.press(Key::Return);
    settle();
    assert_eq!((s.store().get_page(), s.store().get_home_tab()), (0, 4));
}

/// On a TV the remote stays on its album when a row of the person's own comes in above it.
#[test]
fn a_remote_stays_on_its_album_when_a_server_comes() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Music");
    settle();
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    settle();
    let on = s.focused();
    let watch = s.ui.global::<Watch>();
    let (at, name, password) = (made::SERVER, made::SERVER_NAME, made::SERVER_PASSWORD);
    watch.invoke_sign_in_server("server:jellyfin".into(), at.into(), name.into(), password.into());
    settle();
    assert_ne!(s.album_rows()[0], "New albums");
    assert_eq!(s.focused(), on);
}

/// Navidrome and its like: its address first, then a name and password, or a key where it has
/// keys. Neither the password nor where it was is left behind, and a wrong one is told of.
#[test]
fn a_music_server_is_asked_for_by_its_address() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.open_plugin("server:subsonic");
    settle();
    assert!(s.has("Sign in to Navidrome / Subsonic") && s.has("Continue"));
    assert!(!s.has("Your password there"), "not before it has answered");
    s.sign_in_to("server:subsonic", "192.168.1.10:4533", "", "");
    settle();
    let watch = s.ui.global::<Watch>();
    let said = watch.get_said();
    assert!(said.starts_with("No music server answered there.") && said.contains("192.168.1.10:4533"), "{said}");
    assert_eq!((watch.get_servers().row_count(), watch.get_found().as_str(), watch.get_busy()), (0, "", false));
    // This one answers: what it takes is asked for, and what becomes of the password is said.
    s.sign_in_to("server:subsonic", "192.168.1.21:4533", "", "");
    settle();
    assert_eq!(
        (watch.get_said().as_str(), watch.get_found().as_str(), watch.get_found_keys()),
        ("", "Navidrome", true)
    );
    assert_eq!(watch.get_found_at(), heard::SERVER);
    let said = "The password itself is neither kept nor sent. Crumpet Market makes a proof from it and keeps that.";
    assert!(s.has(said) && s.has("Your password there") && s.has("Use an API key") && !s.has("Continue"));
    s.click("Use an API key");
    assert!(s.has("Your API key") && s.has("Use your name and password"));
    assert!(!s.has(said) && !s.has("Your password there"));

    for (name, word, wrong) in [(made::SERVER_NAME, made::SERVER_PASSWORD, "nope"), ("", heard::SERVER_KEY, "nokey")] {
        s.sign_in_to("server:subsonic", heard::SERVER, name, wrong);
        settle();
        assert!(watch.get_said().contains("doesn't know this") && watch.get_servers().row_count() == 0);
        s.sign_in_to("server:subsonic", heard::SERVER, name, word);
        settle();
        assert_eq!((watch.get_said().as_str(), watch.get_servers().row_count()), ("", 1), "{name}");
        let password = format!("\"{}\"", made::SERVER_PASSWORD);
        assert!(!s.written().contains(&password), "the password is kept nowhere");
        s.click("Discover");
        s.store().invoke_show_home_tab(4);
        settle();
        let own = s.albums().get_rows().row_data(0).unwrap();
        assert!(own.title != "New albums" && own.cards.row_count() > 3, "{:?}", s.album_rows());
        s.sign_out_of("server:subsonic");
        assert!(!s.written().contains("192.168.1.21"), "nor where it was");
        s.store().invoke_show_home_tab(0);
    }
}

/// The list can fail to come: the page says so, and does not look broken or empty.
#[test]
fn a_list_that_did_not_come_is_said_and_can_be_asked_for_again() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with(if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" }, shell, Some(HERE));
        settle();
        heard::GONE.set(true);
        if shell == Shell::Tv {
            s.tv_tab("Music")
        } else {
            s.click("Music")
        }
        settle();
        // (Nor is a search said to have found nothing, where nothing was looked through.)
        s.albums().invoke_search("paper".into());
        settle();
        assert!(s.albums().get_unread() && !s.albums().get_nothing(), "{shell:?}");
        s.albums().invoke_back();
        settle();
        heard::GONE.set(false);
        if shell == Shell::Tv {
            assert_eq!(s.focused().as_deref(), Some("Try again"));
            s.press(Key::Return);
        } else {
            assert!(s.has("The list of music could not be read"), "{shell:?}");
            s.click("Try again");
        }
        settle();
        assert!(!s.albums().get_unread() && s.album_rows().contains(&"New albums".to_string()), "{shell:?}");
    }
}

/// On a TV: from the bar to an album, to who made it, to another album of theirs, and back,
/// with nothing but a remote.
#[test]
fn a_remote_goes_through_music_and_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Music");
    settle();
    assert_eq!((s.store().get_home_tab(), s.albums().get_view()), (4, 0));
    assert_eq!(s.focused().as_deref(), Some("Ferry Songs"), "on the first of the first row");
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    settle();
    let from = s.focused();
    s.press(Key::Return);
    settle();
    let album = s.albums().get_page();
    assert_eq!((s.albums().get_view(), Some(album.name.to_string())), (3, from.clone()));
    // On the first place to listen, with the way to who made it above.
    let first = s.places()[0].0.clone();
    assert!(s.focused().is_some_and(|on| on.starts_with(&first)), "on {:?}", s.focused());
    s.press(Key::UpArrow);
    settle();
    assert_eq!(s.focused(), Some(format!("More by {}", album.by)));
    s.press(Key::Return);
    settle();
    assert!(s.albums().get_page().person);
    // The way to their albums, a row of covers under the page.
    assert_eq!(s.focused().as_deref(), Some("Albums"));
    s.press(Key::Return);
    settle();
    let newest = s.albums().get_made().row_data(0).unwrap().name;
    assert_eq!(s.focused().as_deref(), Some(newest.as_str()));
    s.press(Key::Return);
    settle();
    assert_eq!((s.albums().get_page().name, s.albums().get_page().person), (newest, false));
    for _ in 0..3 {
        s.press(Key::Escape);
        settle();
    }
    assert_eq!((s.albums().get_view(), s.focused()), (0, from), "back on the cover it was opened from");
}

/// Among the songs a search found the remote goes down one by one, and OK opens the album.
#[test]
fn a_remote_goes_down_the_songs_that_were_found() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Music");
    s.albums().invoke_search("tide".into());
    settle();
    let songs = s.albums().get_rows().iter().last().unwrap().songs;
    assert!(songs.row_count() > 1, "{:?}", s.album_rows());
    assert_eq!(s.focused().as_deref(), Some(songs.row_data(0).unwrap().name.as_str()));
    s.press(Key::DownArrow);
    settle();
    s.press(Key::Return);
    settle();
    let page = s.albums().get_page();
    assert!(!page.person && page.by == songs.row_data(1).unwrap().by, "{page:?}");
    assert!(s.songs_shown().contains(&songs.row_data(1).unwrap().name.to_string()));
}
