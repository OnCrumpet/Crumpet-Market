//! Movies and TV: Home's tab for them, a title's page, the services as plugins, the
//! person's own key and their own servers. (The demo's titles, people and prices do not
//! exist; its Jellyfin is at `demo::watch::SERVER`.)

use super::remote::settle;
use super::*;
use crumpet_fetch::demo::watch as made;
use crumpet_market::{Watch, WatchCard};

const HERE: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

impl Session {
    fn watch(&self) -> Watch<'_> {
        self.ui.global::<Watch>()
    }

    /// The titles of the front page's rows (or of what a search found) that have something.
    fn watch_rows(&self) -> Vec<String> {
        self.watch()
            .get_rows()
            .iter()
            .filter(|row| row.cards.row_count() > 0)
            .map(|row| row.title.to_string())
            .collect()
    }

    fn watch_cards(&self) -> Vec<WatchCard> {
        self.watch().get_rows().iter().flat_map(|row| row.cards.iter().collect::<Vec<_>>()).collect()
    }

    fn ways(&self) -> Vec<String> {
        self.watch().get_ways().iter().map(|way| way.name.to_string()).collect()
    }

    /// Open a title by its name, from wherever it is listed.
    fn open_title(&self, name: &str) {
        let card = self.watch_cards().into_iter().find(|card| card.name == name);
        self.watch().invoke_open(card.unwrap_or_else(|| panic!("{name} is listed")).key);
        settle();
        assert_eq!((self.watch().get_view(), self.watch().get_title().name.as_str()), (3, name));
    }

    fn plugin(&self, id: &str) -> crumpet_market::PluginRow {
        let groups = self.store().get_plugin_groups();
        let rows = groups.iter().flat_map(|group| group.rows.iter().collect::<Vec<_>>());
        rows.into_iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} is among the plugins"))
    }

    fn sign_in_at_home(&self) {
        self.open_plugin("server:jellyfin");
        self.watch().invoke_sign_in_server(
            "server:jellyfin".into(),
            made::SERVER.into(),
            made::SERVER_NAME.into(),
            made::SERVER_PASSWORD.into(),
        );
        assert_eq!(self.watch().get_said(), "");
        assert_eq!(self.watch().get_servers().row_count(), 1);
    }

    /// Every file the store wrote, as text.
    fn written(&self) -> String {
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
        titles.contains(&"Movies and TV".into()) && titles.contains(&"Your own movies, TV and music".into()),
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
    s.open_plugin("watch:netflix");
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
    s.open_plugin("server:jellyfin");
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
    assert_eq!(s.watch().get_servers().row_data(0).unwrap().who.to_lowercase(), made::SERVER_NAME);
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
    s.open_plugin("server:jellyfin");
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    s.watch().invoke_sign_out_server(id);
    assert_eq!(s.watch().get_servers().row_count(), 0);
}

/// Jellyfin's own code: only the address is typed, and the person enters it elsewhere.
#[test]
fn an_address_alone_gives_a_code_to_enter() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(HERE));
    s.open_plugin("server:jellyfin");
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
    s.open_plugin("watch:key");
    s.watch().invoke_save_key("a-key-that-is-not-theirs-0123456789".into());
    assert!(s.watch().get_said() != "");
    assert_eq!(s.plugin("watch:key").mark, 0);
    s.watch().invoke_save_key(made::KEY.into());
    assert_eq!((s.watch().get_said().as_str(), s.plugin("watch:key").mark), ("", 1));
    let settings = std::fs::read_to_string(&s.state_file).unwrap();
    assert!(!settings.contains(made::KEY), "it is with the sign-ins, and not among the settings");
    s.store().invoke_show_home_tab(3);
    settle();
    s.watch().invoke_search("Night Train".into());
    settle();
    s.open_title("Night Train to Varda");
    let ways: Vec<String> = s.watch().get_ways().iter().map(|way| way.how.to_string()).collect();
    assert!(ways.iter().any(|how| how.contains("3.99")), "{ways:?}");
    // Forgotten, it is gone.
    s.open_plugin("watch:key");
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
