//! Movies and TV: Home's tab for them, a title's page, the services as plugins, the
//! person's own key and their own servers. (The demo's titles, people and prices do not
//! exist; its Jellyfin is at `demo::watch::SERVER`.)

use super::remote::settle;
use super::*;
use crumpet_fetch::demo::watch as made;
use crumpet_market::{Watch, WatchCard};

const HERE: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

impl Session {
    pub(super) fn watch(&self) -> Watch<'_> {
        self.ui.global::<Watch>()
    }

    /// The titles of the front page's rows (or of what a search found) that have something.
    pub(super) fn watch_rows(&self) -> Vec<String> {
        self.watch()
            .get_rows()
            .iter()
            .filter(|row| row.cards.row_count() > 0)
            .map(|row| row.title.to_string())
            .collect()
    }

    pub(super) fn watch_cards(&self) -> Vec<WatchCard> {
        self.watch().get_rows().iter().flat_map(|row| row.cards.iter().collect::<Vec<_>>()).collect()
    }

    pub(super) fn ways(&self) -> Vec<String> {
        self.watch().get_ways().iter().map(|way| way.name.to_string()).collect()
    }

    /// Open a title by its name, from wherever it is listed.
    pub(super) fn open_title(&self, name: &str) {
        let card = self.watch_cards().into_iter().find(|card| card.name == name);
        self.watch().invoke_open(card.unwrap_or_else(|| panic!("{name} is listed")).key);
        settle();
        assert_eq!((self.watch().get_view(), self.watch().get_title().name.as_str()), (3, name));
    }

    pub(super) fn plugin(&self, id: &str) -> crumpet_market::PluginRow {
        let groups = self.store().get_plugin_groups();
        let rows = groups.iter().flat_map(|group| group.rows.iter().collect::<Vec<_>>());
        rows.into_iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} is among the plugins"))
    }

    pub(super) fn plugin_page(&self, id: &str) {
        self.store().set_page(6);
        self.store().invoke_open_plugin(id.into());
        assert_eq!(self.store().get_plugin().id, id);
    }

    pub(super) fn sign_in_at_home(&self) {
        self.sign_in_at(made::SERVER);
    }

    pub(super) fn sign_in_at(&self, server: &str) {
        self.plugin_page("server:jellyfin");
        self.watch().invoke_sign_in_server(
            "server:jellyfin".into(),
            server.into(),
            made::SERVER_NAME.into(),
            made::SERVER_PASSWORD.into(),
        );
        assert_eq!(self.watch().get_said(), "");
        assert_eq!(self.watch().get_servers().row_count(), 1);
    }

    /// Every file the store wrote, as text.
    pub(super) fn written(&self) -> String {
        fn all(dir: &std::path::Path, into: &mut String) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                match entry.path() {
                    path if path.is_dir() => all(&path, into),
                    path => into.push_str(&String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default())),
                }
            }
        }
        let mut text = String::new();
        all(&self.dirs.config, &mut text);
        all(&self.dirs.cache, &mut text);
        text
    }
}

/// The tab, a title, and the way back, with the search on the way.
#[test]
fn movies_and_tv_has_a_tab_with_pages_that_lead_back() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-arch", shell, Some(HERE));
        s.click("Movies & TV");
        settle();
        assert_eq!((s.store().get_home_tab(), s.watch().get_view()), (3, 0), "{shell:?}");
        // The apps make way for it, and it has something without any key.
        assert!(s.store().get_sections().row_count() == 0 || !s.has("Lumen"), "{shell:?}");
        let rows = s.watch_rows();
        assert!(rows.iter().any(|row| row.contains("Netflix")), "{shell:?}: {rows:?}");
        assert!(s.watch().get_credits().row_count() > 0, "{shell:?}: who it comes from is said");

        s.open_title("A Slow Summer");
        assert!(s.has("Where to watch"), "{shell:?}");
        assert!(s.ways().iter().any(|way| way.contains("Netflix")), "{shell:?}: {:?}", s.ways());
        // OK on it opens it at the service, on the web here.
        let at = s.ways().iter().position(|way| way.contains("Netflix")).unwrap();
        s.watch().invoke_go(at as i32);
        let opened = s.opened.lock().unwrap().iter().any(|to| to.to_string_lossy().contains("netflix"))
            || s.web_opened.lock().unwrap().iter().any(|(_, with)| with.contains("netflix"));
        assert!(opened, "{shell:?}: {:?} {:?}", s.opened.lock().unwrap(), s.web_opened.lock().unwrap());

        // Back is the front page, by the button and by Escape; and then all of Home.
        s.click("Back");
        assert_eq!(s.watch().get_view(), 0, "{shell:?}");
        s.open_title("A Slow Summer");
        s.press(Key::Escape);
        assert_eq!((s.watch().get_view(), s.store().get_home_tab()), (0, 3), "{shell:?}");
        // The words in the search bar are looked for here.
        s.watch().invoke_search("lantern".into());
        settle();
        assert_eq!(s.watch().get_view(), 2, "{shell:?}");
        assert!(s.watch_cards().iter().any(|card| card.name == "The Lantern Keeper"), "{shell:?}");
        s.open_title("The Lantern Keeper");
        s.press(Key::Escape);
        assert_eq!(s.watch().get_view(), 2, "{shell:?}: back to what was found");
        // The tab again, from a page further in, is its front page.
        s.click("Movies & TV");
        assert_eq!((s.watch().get_view(), s.store().get_home_tab()), (0, 3), "{shell:?}");
        s.click("Movies & TV");
        assert_eq!(s.store().get_home_tab(), 0, "{shell:?}");
    }
}

/// What the person means to watch is a row of its own, kept until they say otherwise.
#[test]
fn a_title_to_watch_is_kept_and_has_a_row() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    s.open_title("A Slow Summer");
    s.click("To watch");
    assert!(s.watch().get_title().marked);
    s.press(Key::Escape);
    settle();
    let first = s.watch().get_rows().row_data(0).unwrap();
    assert_eq!(first.cards.iter().map(|card| card.name.to_string()).collect::<Vec<_>>(), ["A Slow Summer"]);
    s.open_title("A Slow Summer");
    s.click("Take off “To watch”");
    s.press(Key::Escape);
    settle();
    assert_ne!(s.watch().get_rows().row_data(0).unwrap().title, first.title);
}

/// Each service is a plugin with a switch: off, nothing of it is on the front page.
#[test]
fn a_service_is_switched_off_among_the_plugins() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Plugins");
    let titles: Vec<String> = s.store().get_plugin_groups().iter().map(|group| group.title.to_string()).collect();
    assert!(
        titles.contains(&"Movies and TV".into()) && titles.contains(&"Your own movies and TV".into()),
        "{titles:?}"
    );
    assert!(s.plugin("watch:netflix").on);
    s.click_further_down("Use Netflix");
    assert!(!s.plugin("watch:netflix").on);
    s.click("Discover");
    s.click("Movies & TV");
    settle();
    let rows = s.watch_rows();
    assert!(!rows.is_empty() && !rows.iter().any(|row| row.contains("Netflix")), "{rows:?}");
    // On again, and shown by itself.
    s.store().invoke_switch_plugin("watch:netflix".into(), true);
    s.plugin_page("watch:netflix");
    assert!(s.store().get_plugin().on && s.store().get_plugin().browse);
    s.store().invoke_browse_source("watch:netflix".into());
    settle();
    assert_eq!((s.store().get_page(), s.store().get_home_tab(), s.watch().get_view()), (0, 3, 1));
    assert_eq!(s.watch().get_list_name(), "Netflix");
    assert!(s.watch().get_list().iter().any(|card| card.name == "A Slow Summer"));
}

/// Signed in to their own Jellyfin, a title they have is offered from there first.
#[test]
fn what_is_on_the_persons_own_server_comes_first() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    s.open_title("The Lantern Keeper");
    assert!(!s.watch().get_ways().iter().any(|way| way.best), "{:?}", s.ways());

    // A wrong password signs in to nothing, and says so.
    s.plugin_page("server:jellyfin");
    let at = |password: &str| {
        s.watch().invoke_sign_in_server(
            "server:jellyfin".into(),
            made::SERVER.into(),
            made::SERVER_NAME.into(),
            password.into(),
        );
    };
    at("not it");
    assert!(s.watch().get_said() != "" && s.watch().get_servers().row_count() == 0);
    s.sign_in_at_home();
    assert_eq!(s.watch().get_servers().row_data(0).unwrap().who, "Ana");
    assert!(!s.written().contains(&format!("\"{}\"", made::SERVER_PASSWORD)), "the password is kept nowhere");

    s.click("Discover");
    s.store().invoke_show_home_tab(3);
    settle();
    if s.watch().get_view() == 0 {
        s.open_title("The Lantern Keeper");
    }
    let first = s.watch().get_ways().row_data(0).unwrap();
    assert!(first.best && !first.name.contains("Netflix"), "{:?}", s.ways());
    assert!(s.ways().iter().any(|way| way.contains("Netflix")), "the others follow: {:?}", s.ways());

    // Signed out, it is as it was.
    s.plugin_page("server:jellyfin");
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    s.watch().invoke_sign_out_server(id);
    assert_eq!(s.watch().get_servers().row_count(), 0);
}

/// Jellyfin's own code: only the address is typed, and the person enters it elsewhere.
#[test]
fn an_address_alone_gives_a_code_to_enter() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.plugin_page("server:jellyfin");
    s.watch().invoke_sign_in_server("server:jellyfin".into(), "192.168.1.20:8096".into(), "".into(), "".into());
    assert_eq!(s.watch().get_said(), "");
    // (The demo's server says yes as soon as it is asked, and here that is at once.)
    assert_eq!(s.watch().get_servers().row_count(), 1);
    assert_eq!(s.store().get_store_signin_state(), 0);
}

/// The key is tried before it is kept, and with it a title's page says what it costs.
#[test]
fn a_key_is_tried_before_it_is_kept() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.plugin_page("watch:key");
    s.watch().invoke_save_key("a-key-that-is-not-theirs-0123456789".into());
    assert!(s.watch().get_said() != "");
    assert_eq!(s.plugin("watch:key").mark, 0);
    s.watch().invoke_save_key(made::KEY.into());
    assert_eq!((s.watch().get_said().as_str(), s.plugin("watch:key").mark), ("", 1));
    // (Here there is no keyring, and the sign-ins have a file of their own.)
    let written = s.written();
    let sign_ins = std::fs::read_to_string(s.dirs.config.join("secrets.json")).unwrap_or_default();
    let elsewhere = written.replace(&sign_ins, "");
    assert!(sign_ins.contains(made::KEY) && !elsewhere.contains(made::KEY), "it is with the sign-ins and nowhere else");
    s.store().invoke_show_home_tab(3);
    settle();
    s.watch().invoke_search("Night Train".into());
    settle();
    s.open_title("Night Train to Varda");
    let ways: Vec<String> = s.watch().get_ways().iter().map(|way| way.how.to_string()).collect();
    assert!(ways.iter().any(|how| how.contains("3.99")), "{ways:?}");
    // Forgotten, it is gone.
    s.plugin_page("watch:key");
    s.watch().invoke_save_key("".into());
    assert_eq!(s.plugin("watch:key").mark, 0);
}

/// On a TV: from the bar to a title and back, with nothing but a remote.
#[test]
fn a_remote_reaches_a_title_and_comes_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Movies & TV");
    settle();
    let rows = s.watch_rows();
    assert!(!rows.is_empty(), "there is something on it");
    // Down from the bar: the search, the choices, and the first row of covers.
    let on_a_cover = |s: &Session| {
        let on = s.focused().unwrap_or_default();
        s.watch_cards().into_iter().find(|card| on.starts_with(card.name.as_str()))
    };
    let mut card = None;
    for _ in 0..8 {
        s.press(Key::DownArrow);
        settle();
        card = on_a_cover(&s);
        if card.is_some() {
            break;
        }
    }
    let card = card.unwrap_or_else(|| panic!("no cover was reached: on {:?}", s.focused()));
    s.press(Key::Return);
    settle();
    assert_eq!((s.watch().get_view(), s.watch().get_title().name), (3, card.name.clone()));
    assert!(s.focused().is_some(), "the remote is on something of the page");
    s.press(Key::Escape);
    settle();
    assert_eq!(s.watch().get_view(), 0);
    assert_eq!(on_a_cover(&s).map(|on| on.key), Some(card.key), "back on the cover it was opened from");
}

/// "Movies & TV" of a TV's bar leads there each time: it is where the person wants to go, not
/// a tab that a second press lets go of.
#[test]
fn a_tvs_bar_leads_to_the_tab_each_time() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    for time in ["first", "second", "third"] {
        s.tv_tab("Movies & TV");
        settle();
        assert_eq!((s.store().get_home_tab(), s.watch().get_view()), (3, 0), "the {time} time");
    }
}

fn names(cards: slint::ModelRc<WatchCard>) -> Vec<String> {
    cards.iter().map(|card| card.name.to_string()).collect()
}

/// In Family mode what is rated for older ones is nowhere: not among the rows, not found, not
/// opened; also where it was on the screen when Family mode went on.
#[test]
fn family_mode_leaves_out_what_is_for_older_ones() {
    const OLDER: [&str; 2] = ["Night Train to Varda", "Cold Harvest"];
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.plugin_page("watch:key");
    s.watch().invoke_save_key(made::KEY.into());
    s.click("Discover");
    s.click("Movies & TV");
    settle();
    let listed = |s: &Session| -> Vec<String> {
        // (Those further down are read as they come into view.)
        s.watch().get_rows().iter().for_each(|row| s.watch().invoke_row_seen(row.key));
        s.watch_cards().iter().map(|card| card.name.to_string()).collect()
    };
    let before = listed(&s);
    assert!(OLDER.iter().all(|name| before.iter().any(|card| card == name)), "{before:?}");
    let keys: Vec<_> = s.watch_cards().into_iter().filter(|card| OLDER.contains(&card.name.as_str())).collect();
    s.open_title(OLDER[0]);

    s.store().invoke_set_family_mode(true);
    s.store().invoke_set_family_age(12);
    s.click("Settings");
    s.click("Discover");
    s.store().invoke_show_home_tab(3);
    settle();
    assert_eq!(s.watch().get_view(), 0, "the page that was open is not there any more");
    let after = listed(&s);
    // (What nobody has rated is left out with them: "Paper Comets".)
    assert!(after.iter().any(|name| name == "A Slow Summer"), "{after:?}");
    assert!(!after.iter().any(|name| OLDER.contains(&name.as_str())), "{after:?}");
    for words in ["night train", "cold harvest"] {
        s.watch().invoke_search(words.into());
        settle();
        assert!(s.watch_cards().is_empty(), "{words}: {:?}", listed(&s));
    }
    // By an address kept from before: nothing of it is told.
    for card in keys {
        s.watch().invoke_open(card.key.clone());
        settle();
        assert_eq!((s.watch().get_title().name.as_str(), s.watch().get_ways().row_count()), ("", 0), "{}", card.name);
        assert!(!s.watch().get_title_failed(), "and there is no use in trying again");
    }
}

/// The second search finds what its own words say.
#[test]
fn a_second_search_is_not_answered_with_the_first() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    for (words, name) in
        [("lantern", "The Lantern Keeper"), ("comets", "Paper Comets"), ("lantern", "The Lantern Keeper")]
    {
        s.watch().invoke_search(words.into());
        settle();
        let found: Vec<String> = s.watch_cards().iter().map(|card| card.name.to_string()).collect();
        assert!(!found.is_empty() && found.iter().all(|card| card == name), "{words}: {found:?}");
        assert_eq!(s.watch().get_searched(), words);
    }
}

/// Signed out, or switched off, nothing is said to be on their server any more; and the page
/// that was open is still there to come back to.
#[test]
fn a_server_that_is_gone_offers_nothing() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.sign_in_at_home();
    s.click("Discover");
    s.click("Movies & TV");
    settle();
    let own = |s: &Session| s.watch().get_ways().iter().any(|way| way.best);
    let has_own_row = |s: &Session| s.watch().get_rows().iter().any(|row| row.key.starts_with("own"));
    assert!(has_own_row(&s));
    // Wherever else it is listed, its cover says so.
    let said_to_be_theirs = |s: &Session| {
        let rows = s.watch().get_rows();
        let others =
            rows.iter().filter(|row| !row.key.starts_with("own")).flat_map(|row| row.cards.iter().collect::<Vec<_>>());
        others.filter(|card| card.badge == "Yours").map(|card| card.name.to_string()).collect::<Vec<_>>()
    };
    s.watch().get_rows().iter().for_each(|row| s.watch().invoke_row_seen(row.key));
    settle();
    assert!(said_to_be_theirs(&s).contains(&"The Lantern Keeper".into()), "{:?}", said_to_be_theirs(&s));
    let pictures = || {
        let kept = std::fs::read_dir(s.dirs.cache.join("watch-pictures")).into_iter().flatten().flatten();
        kept.filter(|entry| entry.file_name().to_string_lossy().starts_with("own-")).count()
    };
    s.watch_cards().iter().for_each(|card| s.watch().invoke_card_seen(card.key.clone()));
    settle();
    assert!(pictures() > 0, "its pictures are kept in a folder of its own");
    s.open_title("The Lantern Keeper");
    assert!(own(&s));

    for (id, there) in [("server:jellyfin", false), ("server:jellyfin", true)] {
        s.store().invoke_switch_plugin(id.into(), there);
        settle();
        assert_eq!((own(&s), s.watch().get_title().name.as_str()), (there, "The Lantern Keeper"));
        assert_eq!(said_to_be_theirs(&s).is_empty(), !there, "{:?}", said_to_be_theirs(&s));
    }
    s.plugin_page("server:jellyfin");
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    s.watch().invoke_sign_out_server(id);
    assert_eq!(pictures(), 0, "none of its pictures stay behind, whether the tab is opened again or not");
    settle();
    s.store().set_page(0);
    settle();
    assert_eq!((own(&s), s.watch().get_view()), (false, 3), "{:?}", s.ways());
    s.watch().invoke_back();
    settle();
    assert!(!has_own_row(&s));
    assert!(!s.watch_cards().iter().any(|card| card.badge == "Yours"), "no cover says it is theirs");
    assert!(!s.written().contains("192.168.1.20"), "nor where it was");
}

/// A switch that lets something in asks for the PIN, as a source's does.
#[test]
fn switching_a_service_on_asks_for_the_pin() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    let enter = |pin: &str| s.store().invoke_gate_pin(pin.into());
    s.store().invoke_set_pin();
    enter("2580");
    enter("2580");
    assert!(s.store().get_has_pin());
    s.click("Plugins");
    s.store().invoke_switch_plugin("watch:netflix".into(), false);
    assert!(s.store().get_gate() == 0 && !s.plugin("watch:netflix").on, "stricter needs none");
    s.store().invoke_switch_plugin("watch:netflix".into(), true);
    assert!(s.store().get_gate() == 2 && !s.plugin("watch:netflix").on);
    enter("2580");
    assert!(s.store().get_gate() == 0 && s.plugin("watch:netflix").on);
}

/// With nothing of a kind on what is switched on, the choices stay: they are the way out.
#[test]
fn a_kind_nobody_has_can_be_left_again() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let preset = if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" };
        let s = start_with(preset, shell, Some(HERE));
        settle();
        let groups = s.store().get_plugin_groups();
        let services = groups.iter().flat_map(|group| group.rows.iter().collect::<Vec<_>>());
        for id in services.map(|row| row.id).filter(|id| id.starts_with("watch:")) {
            if id != "watch:wikimedia-commons" && id != "watch:key" {
                s.store().invoke_switch_plugin(id, false);
            }
        }
        match shell {
            Shell::Tv => s.tv_tab("Movies & TV"),
            _ => s.click("Movies & TV"),
        }
        settle();
        let free = s.watch_rows();
        assert!(!free.is_empty(), "{shell:?}");
        s.watch().invoke_show_only(2);
        settle();
        assert_eq!((s.watch_rows(), s.watch().get_only()), (Vec::new(), 2), "{shell:?}");
        assert!(s.watch().get_empty_title() != "" && s.watch().get_empty_act() == "", "{shell:?}: it says so");
        if shell == Shell::Tv {
            // What would show more is not drawn without covers: the remote cannot go to it.
            for _ in 0..8 {
                s.press(Key::DownArrow);
                settle();
                assert!(s.focused().is_some(), "the remote is on something that is there");
            }
            let on = s.focused().unwrap();
            assert!(!s.watch().get_hints().iter().any(|hint| hint.action == on), "{on}");
            assert!(on.starts_with("TV shows") || on.starts_with("All"), "{on}");
            // Down to the choices, and along to the first.
            for _ in 0..5 {
                if s.focused().is_some_and(|on| on.starts_with("TV shows") || on.starts_with("All")) {
                    break;
                }
                s.press(Key::DownArrow);
                settle();
            }
            for _ in 0..3 {
                s.press(Key::LeftArrow);
            }
            s.press(Key::Return);
        } else {
            s.click("All");
        }
        settle();
        assert_eq!((s.watch_rows(), s.watch().get_only()), (free, 0), "{shell:?}");
    }
}

/// A title the person has, as the first they open: the remote is on their own server, not
/// on what would show more, which stands where the page before had it.
#[test]
fn a_remote_begins_on_the_persons_own_server() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.sign_in_at_home();
    s.store().set_page(0);
    settle();
    s.tv_tab("Movies & TV");
    settle();
    assert!(s.watch().get_hints().row_count() > 0, "without a key there is a hint");
    s.press(Key::DownArrow);
    settle();
    for name in ["The Lantern Keeper", "Harbour Lights", "The Lantern Keeper"] {
        s.open_title(name);
        let ways = s.ways();
        let on = s.focused().unwrap_or_default();
        assert!(on.contains(&ways[0]), "{name}: on {on:?} of {ways:?}");
        s.press(Key::Escape);
        settle();
    }
}

/// A search begins on its first cover, wherever the remote was in the last one; and where
/// nothing was found, OK does nothing.
#[test]
fn a_remote_begins_each_search_anew() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Movies & TV");
    settle();
    s.press(Key::DownArrow);
    settle();
    let search = |words: &str| {
        s.watch().invoke_search(words.into());
        settle();
        s.watch_cards().iter().map(|card| card.name.to_string()).collect::<Vec<_>>()
    };
    let found = search("the");
    assert!(found.len() > 1, "{found:?}");
    s.press(Key::RightArrow);
    settle();
    assert!(s.focused().unwrap().starts_with(&found[1]), "{:?} of {found:?}", s.focused());
    s.press(Key::Escape);
    settle();
    let found = search("the");
    assert!(s.focused().unwrap().starts_with(&found[0]), "{:?} of {found:?}", s.focused());

    let keyboard = s.store().get_osk_target();
    assert!(search("zzzz").is_empty());
    s.press(Key::Return);
    settle();
    let (watch, store) = (s.watch(), s.store());
    assert_eq!((watch.get_view(), store.get_page(), watch.get_signing().as_str()), (2, 0, ""));
    assert_eq!(store.get_osk_target(), keyboard, "nor is a key asked for");
}

/// From a plugin's page straight to its list, without having been on the tab before.
#[test]
fn a_service_is_browsed_from_its_plugins_page() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.plugin_page("watch:netflix");
    s.store().invoke_browse_source("watch:netflix".into());
    settle();
    assert_eq!((s.watch().get_view(), s.watch().get_list_name().as_str()), (1, "Netflix"));
    assert!(names(s.watch().get_list()).contains(&"A Slow Summer".to_string()));
}

/// What was opened from "New episodes today" goes by another number than the title itself has;
/// marked and unmarked, its page says so all the same.
#[test]
fn a_title_opened_from_todays_episodes_can_be_marked() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    let today = s.watch().get_rows().iter().find(|row| row.key.starts_with("today")).expect("the row is there");
    let card = today.cards.row_data(0).unwrap();
    s.watch().invoke_open(card.key.clone());
    settle();
    assert_eq!(s.watch().get_title().name, card.name);
    for marked in [true, false] {
        s.watch().invoke_mark();
        settle();
        assert_eq!(s.watch().get_title().marked, marked);
        // (The row is read when it comes into view.)
        s.watch().invoke_back();
        settle();
        let row = s.watch().get_rows().row_data(0).unwrap();
        assert_eq!(names(row.cards).contains(&card.name.to_string()) && row.key.starts_with("marked"), marked);
        s.watch().invoke_open(card.key.clone());
        settle();
    }
}

/// A key that was refused is written down nowhere, nor one that was forgotten.
#[test]
fn a_refused_or_forgotten_key_is_kept_nowhere() {
    const WRONG: &str = "a-key-that-is-not-theirs-0123456789";
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.plugin_page("watch:key");
    s.watch().invoke_save_key(WRONG.into());
    assert!(s.watch().get_said() != "" && !s.written().contains(WRONG));
    s.watch().invoke_save_key(made::KEY.into());
    assert!(s.written().contains(made::KEY));
    s.watch().invoke_save_key("".into());
    assert!(!s.written().contains(made::KEY));
}

/// On a TV: rows come above the one the remote is on (what they marked, what they have), and
/// it stays on the cover it was on.
#[test]
fn a_remote_stays_on_its_cover_when_rows_come_above_it() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Movies & TV");
    settle();
    let on = |s: &Session| {
        let said = s.focused().unwrap_or_default();
        s.watch_cards().into_iter().find(|card| said.starts_with(card.name.as_str()))
    };
    for _ in 0..8 {
        s.press(Key::DownArrow);
        settle();
        if on(&s).is_some() {
            break;
        }
    }
    s.press(Key::RightArrow);
    settle();
    assert_eq!(on(&s).map(|card| card.name.to_string()).as_deref(), Some("Harbour Lights"));
    let rows = s.watch().get_rows().row_count();
    s.press(Key::Return);
    settle();
    s.watch().invoke_mark();
    settle();
    s.press(Key::Escape);
    settle();
    assert!(s.watch().get_rows().row_count() > rows, "a row came above");
    // (By its neighbours: the same show is in the new row as well, by itself.)
    assert_eq!(s.focused().as_deref(), Some("Harbour Lights"));
    s.press(Key::LeftArrow);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Second Moon"), "it stayed in its row");
}

/// What is marked under "Movies" alone is there under "All" as well, and on its other covers.
#[test]
fn what_is_marked_under_movies_is_among_everything() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    // (A row of theirs for everything is there before: it is the one to become out of date.)
    s.open_title("Harbour Lights");
    s.click("To watch");
    s.press(Key::Escape);
    settle();
    let marked = |s: &Session| {
        let row = s.watch().get_rows().row_data(0).unwrap();
        (row.key.starts_with("marked"), names(row.cards))
    };
    assert_eq!(marked(&s), (true, vec!["Harbour Lights".to_string()]));
    s.click("Movies");
    settle();
    let badges = |s: &Session| {
        // (Not in the row of what is marked, where it would say nothing new.)
        let rows = s.watch().get_rows();
        let rows = rows.iter().filter(|row| !row.key.starts_with("marked"));
        let cards: Vec<_> = rows.flat_map(|row| row.cards.iter().collect::<Vec<_>>()).collect();
        let slow = cards.iter().filter(|card| card.name == "A Slow Summer");
        slow.map(|card| card.badge.to_string()).collect::<Vec<_>>()
    };
    assert!(!badges(&s).is_empty() && badges(&s).iter().all(|badge| badge.is_empty()), "{:?}", badges(&s));
    s.open_title("A Slow Summer");
    s.click("To watch");
    s.press(Key::Escape);
    settle();
    assert_eq!(marked(&s), (true, vec!["A Slow Summer".to_string()]));
    s.click("All");
    settle();
    let (is, mut all) = marked(&s);
    all.sort();
    assert!(is && all == ["A Slow Summer", "Harbour Lights"], "{all:?}");
    assert!(!badges(&s).is_empty() && badges(&s).iter().all(|badge| badge == "To watch"), "{:?}", badges(&s));
}

/// Family mode switched on in another Crumpet app, with a page open that is not for them.
#[test]
fn family_mode_from_another_app_closes_what_is_open() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.click("Movies & TV");
    settle();
    // (Rated for nobody: in Family mode that is not shown.)
    s.watch().invoke_search("comets".into());
    settle();
    s.open_title("Paper Comets");
    super::plugins::another_app_sets_family_mode(&s, true);
    settle();
    assert!(s.store().get_family_mode());
    assert!(!s.has("Where to watch") && !s.has("Paper Comets"), "nothing of it is on the screen");
    assert!(!s.watch_cards().iter().any(|card| card.name == "Paper Comets"));
    assert!(
        s.watch().get_view() == 0 && !s.watch_rows().is_empty(),
        "and what is for them is there: {:?}",
        s.watch_rows()
    );
}

/// A service that is switched off is not browsed, from wherever it is asked for.
#[test]
fn a_service_that_is_off_is_not_browsed() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.store().invoke_switch_plugin("watch:netflix".into(), false);
    s.plugin_page("watch:netflix");
    assert!(!s.store().get_plugin().browse);
    s.store().invoke_browse_source("watch:netflix".into());
    settle();
    assert_eq!((s.store().get_page(), s.watch().get_view(), s.watch().get_list().row_count()), (6, 0, 0));
}

/// On a TV, on a cover, a server's row comes above it (its list was read meanwhile) and goes.
#[test]
fn a_remote_stays_on_its_cover_when_a_server_comes_and_goes() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.sign_in_at_home();
    s.store().invoke_switch_plugin("server:jellyfin".into(), false);
    s.store().set_page(0);
    settle();
    s.tv_tab("Movies & TV");
    settle();
    // (One that is not on their server: it is in one row only, before and after.)
    for _ in 0..12 {
        if s.focused().is_some_and(|on| on.starts_with("Second Moon")) {
            break;
        }
        s.press(Key::DownArrow);
        settle();
    }
    s.press(Key::RightArrow);
    settle();
    let (on, rows) = (s.focused().unwrap(), s.watch().get_rows().row_count());
    assert!(s.watch_cards().iter().any(|card| on.starts_with(card.name.as_str())), "{on}");
    for there in [true, false, true] {
        s.store().invoke_switch_plugin("server:jellyfin".into(), there);
        settle();
        assert_eq!(s.watch().get_rows().row_count() > rows, there, "a row more, or not");
        // (Its cover may say "Yours" now.)
        let name = |said: &str| said.split([',', '.']).next().unwrap_or_default().to_string();
        assert_eq!(s.focused().map(|now| name(&now)), Some(name(&on)), "{there}");
        s.press(Key::LeftArrow);
        settle();
        assert!(s.focused().is_some_and(|on| on.starts_with("Second Moon")), "{there}: {:?}", s.focused());
        s.press(Key::RightArrow);
        settle();
    }
}

/// On a TV, the ways to watch may come late: the remote stays on what it was on below them.
#[test]
fn a_remote_stays_on_its_hint_when_ways_come_above_it() {
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    settle();
    s.tv_tab("Movies & TV");
    settle();
    s.open_title("Harbour Lights");
    let ways = s.watch().get_ways();
    let hint = s.watch().get_hints().row_data(0).expect("without a key there is a hint").action;
    for _ in 0..12 {
        if s.focused().as_deref() == Some(hint.as_str()) {
            break;
        }
        s.press(Key::DownArrow);
        settle();
    }
    assert_eq!(s.focused().as_deref(), Some(hint.as_str()));
    let twice: Vec<_> = ways.iter().chain(ways.iter()).collect();
    for ways in [slint::ModelRc::default(), slint::VecModel::from_slice(&twice), ways] {
        s.watch().set_ways(ways);
        settle();
        assert_eq!(s.focused().as_deref(), Some(hint.as_str()));
    }
}

/// Where a server at home gives a code, its page is opened as it is, without encryption: its
/// page alone, on the desk and on a TV. An added store's page is not.
#[test]
fn a_code_page_at_home_is_opened_on_the_desk_and_on_a_tv() {
    const PAGE: &str = "http://192.168.1.20:8096/web/#/quickconnect";
    for shell in [Shell::Desktop, Shell::Tv] {
        let preset = if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" };
        for (id, opens) in [("server:jellyfin", true), ("shop", false)] {
            let s = start_with(preset, shell, Some(HERE));
            settle();
            let store = s.store();
            store.set_store_signin_id(id.into());
            store.set_store_signin_page(PAGE.into());
            store.set_store_signin_whole(PAGE.into());
            store.set_store_signin_state(2);
            match shell {
                Shell::Tv => store.invoke_sign_in_here(),
                _ => s.watch().invoke_open_code_page(),
            }
            let at_home = |opened: &str| opened.contains(PAGE);
            let opened = s.opened.lock().unwrap().iter().any(|to| at_home(&to.to_string_lossy()))
                || s.web_opened.lock().unwrap().iter().any(|(_, with)| at_home(with));
            assert_eq!(opened, opens, "{shell:?} {id}");
        }
    }
}

/// Plex lets its logo be shown where it says whose it is, and that Crumpet Market only works
/// with it: on every layout.
#[test]
fn beside_plexs_logo_stands_whose_it_is() {
    let whose = "Plex and the Plex logo are trademarks of Plex and used under a license.";
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start_with(preset, shell, Some(HERE));
        s.plugin_page("server:plex");
        assert!(s.store().get_plugin().drawing == 6 && s.store().get_plugin().about.starts_with("Works with Plex"));
        assert!(s.has(whose), "{shell:?}");
        s.plugin_page("server:emby");
        assert!(!s.has(whose), "{shell:?}");
    }
    let s = start_with("linux-tv", Shell::Tv, Some(HERE));
    s.tv_tab("Plugins");
    for _ in 0..80 {
        if s.focused().is_some_and(|on| on.starts_with("Plex")) {
            break;
        }
        s.press(Key::DownArrow);
    }
    // (In what is said of the row, which a screen reader reads out with it. The words on
    // the row and beside it have the same name, and nothing said of them.)
    let on = s.focused().unwrap_or_default();
    let said = s.labelled(&on).iter().filter_map(|e| e.accessible_description()).collect::<Vec<_>>();
    assert!(on == "Plex" && said.iter().any(|said| said.contains(whose)), "{on}: {said:?}");
}
