//! The home page's tab of books, audiobooks and manga, with the demo's made-up ones.

use super::*;
use crumpet_market::{BookRow, Books};

const SERVER: &str = "192.168.1.20:13378";

impl Session {
    fn books(&self) -> Books<'_> {
        self.ui.global::<Books>()
    }

    /// The names in the row with this key, of the front page or of a search.
    fn shelf(&self, key: &str) -> Vec<String> {
        let rows: Vec<BookRow> = self.books().get_rows().iter().chain(self.books().get_found().iter()).collect();
        let row = rows.iter().find(|row| row.key == key);
        row.map(|row| row.cards.iter().map(|card| card.name.to_string()).collect()).unwrap_or_default()
    }

    fn row_keys(&self) -> Vec<String> {
        self.books().get_rows().iter().map(|row| row.key.to_string()).collect()
    }

    fn found_keys(&self) -> Vec<String> {
        self.books().get_found().iter().map(|row| row.key.to_string()).collect()
    }

    /// Open the title with this name from the row with this key, as pressing its card does.
    fn open_from(&self, key: &str, name: &str) {
        let at = self.shelf(key).iter().position(|one| one == name);
        let at = at.unwrap_or_else(|| panic!("{name:?} is not in {key:?}: {:?}", self.shelf(key)));
        self.books().invoke_open(key.into(), at as i32);
    }

    fn sign_in_at_home(&self) {
        self.books().invoke_places();
        self.books().invoke_look(SERVER.into());
        self.books().invoke_sign_in(0, "ana".into(), "demo".into());
        assert_eq!(self.books().get_servers().row_count(), 1, "{}", self.books().get_server_problem());
        self.books().invoke_back();
    }

    fn addresses(&self) -> Vec<String> {
        self.opened.lock().unwrap().iter().map(|path| path.display().to_string()).collect()
    }
}

/// With its tab opened, as a person does it.
fn at_books(shell: Shell) -> Session {
    let s = start("linux-x64-arch", shell);
    if shell == Shell::Tv {
        s.tv_tab("Categories");
        s.press(Key::Return);
    } else {
        s.click("Books");
    }
    assert_eq!(s.store().get_home_tab(), 5, "{shell:?}");
    s
}

#[test]
fn the_books_tab_has_rows_of_its_own_and_none_of_the_apps() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = at_books(shell);
        assert_eq!(
            s.row_keys(),
            ["popular-comic", "popular-book", "popular-audiobook", "free-0", "free-1"],
            "{shell:?}"
        );
        assert!(s.has("Moonlit Courier"), "{shell:?}");
        assert!(!s.has("Lumen"), "{shell:?}: no app is among them");
        // Where each list is from is said on the page.
        let first = s.books().get_rows().row_data(0).unwrap();
        assert!(
            first.credit.contains("MangaUpdates") && (shell == Shell::Tv || s.has(&first.credit)),
            "{shell:?}: {}",
            first.credit
        );
    }
}

#[test]
fn a_title_opens_where_it_can_be_read_and_back_leads_to_the_rows() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = at_books(shell);
        s.click("Moonlit Courier");
        assert_eq!(s.books().get_view(), 3, "{shell:?}");
        let page = s.books().get_page();
        assert_eq!((page.name.as_str(), page.by.as_str()), ("Moonlit Courier", "Seo Haneul"));
        assert!(s.has("Seo Haneul"));
        let ways: Vec<(String, String)> =
            page.ways.iter().map(|way| (way.name.to_string(), way.note.to_string())).collect();
        assert_eq!(ways[0], ("WEBTOON".to_string(), String::new()), "{ways:?}");
        assert!(ways.iter().any(|(_, note)| note == "Deutsch"), "{ways:?}: another language is said");
        s.click("Open at WEBTOON");
        assert_eq!(
            s.addresses(),
            ["https://www.webtoons.com/en/fantasy/moonlit-courier/list?title_no=9100001"],
            "{shell:?}"
        );
        s.click("Back");
        assert_eq!(s.books().get_view(), 0, "{shell:?}");
        // Escape does the same, and leaves the tab only from its first page.
        s.click("Moonlit Courier");
        s.press(Key::Escape);
        assert_eq!((s.books().get_view(), s.store().get_home_tab()), (0, 5), "{shell:?}");
        s.press(Key::Escape);
        assert_eq!(s.store().get_home_tab(), 0, "{shell:?}");
    }
}

#[test]
fn one_kind_at_a_time() {
    let s = at_books(Shell::Desktop);
    s.click("Audiobooks");
    assert_eq!(s.row_keys(), ["popular-audiobook"]);
    s.click("Manga and webcomics");
    assert_eq!(s.row_keys(), ["popular-comic"]);
    s.click("All");
    assert_eq!(s.row_keys().len(), 5);
}

#[test]
fn a_search_on_the_tab_looks_among_books_only() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = at_books(shell);
        s.books().invoke_search(" winter  orchard ".into());
        assert_eq!(s.books().get_view(), 1, "{shell:?}");
        assert_eq!(
            s.found_keys(),
            ["found-book", "found-audiobook"],
            "{shell:?}: a row with nothing in it is left out"
        );
        assert_eq!(s.shelf("found-book"), ["The Winter Orchard"]);
        s.open_from("found-audiobook", "The Winter Orchard");
        assert_eq!(s.books().get_view(), 3);
        // Back to what was found, and from there to the rows.
        s.press(Key::Escape);
        assert_eq!(s.books().get_view(), 1, "{shell:?}");
        s.press(Key::Escape);
        assert_eq!(s.books().get_view(), 0, "{shell:?}");

        s.books().invoke_search("zzzzzz".into());
        assert_eq!(s.books().get_note(), "Nothing was found for “zzzzzz”.", "{shell:?}");
        // What was typed for books is not left standing as a search for apps.
        s.store().invoke_show_home_tab(5);
        assert_eq!((s.store().get_home_tab(), s.store().get_query().as_str()), (0, ""), "{shell:?}");
    }
}

#[test]
fn a_row_is_shown_whole() {
    let s = at_books(Shell::Desktop);
    s.books().invoke_show_row("popular-book".into());
    assert_eq!(s.books().get_view(), 2);
    let whole = s.books().get_whole();
    let names: Vec<String> = whole.cards.iter().map(|card| card.name.to_string()).collect();
    assert!(names.len() >= s.shelf("popular-book").len() && names.contains(&"Quiet Engines".to_string()), "{names:?}");
    s.click("Quiet Engines");
    assert_eq!((s.books().get_view(), s.books().get_page().name.as_str()), (3, "Quiet Engines"));
    s.click("Back");
    assert_eq!(s.books().get_view(), 2);
}

/// Only what is followed is looked at for new episodes, and what was opened is not new again.
#[test]
fn a_followed_series_has_a_row_of_its_new_episodes() {
    let s = at_books(Shell::Desktop);
    s.click("Moonlit Courier");
    assert!(s.books().get_page().can_follow);
    s.click("Follow new episodes");
    assert!(s.books().get_page().followed);
    s.click("Back");
    // (What was there when it was followed is not new.)
    assert_eq!(s.row_keys()[0], "popular-comic");
    let library = crumpet_market::state::Files::of(&s.dirs.config, "market", true).library;
    let file = crumpet_fetch::books::front::Files::beside(&library, &s.dirs.cache).following;
    let kept = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert!(kept.contains("moonlit-courier"), "{kept}");

    // One that is not at WEBTOON cannot be followed.
    s.click("Station Cat");
    assert!(!s.books().get_page().can_follow && !s.has("Follow new episodes"));
    s.click("Back");
    s.click("Moonlit Courier");
    s.click("Stop following");
    assert!(!s.books().get_page().followed);
    assert!(!std::fs::read_to_string(&file).unwrap_or_default().contains("moonlit-courier"));
}

#[test]
fn an_own_server_is_found_signed_in_to_and_signed_out_of() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = at_books(shell);
        // (On a phone the row of kinds is slid to it first.)
        let places = || match shell {
            Shell::Desktop => s.click("Your server and sources"),
            _ => s.books().invoke_places(),
        };
        places();
        assert_eq!(s.books().get_view(), 4, "{shell:?}");
        s.books().set_query_address(SERVER.into());
        s.click("Find it");
        assert_eq!(s.books().get_answered().row_count(), 1, "{shell:?}: {}", s.books().get_server_problem());
        // A wrong password is said, and nothing is kept of it.
        s.books().invoke_sign_in(0, "ana".into(), "wrong".into());
        assert_ne!(s.books().get_server_problem(), "", "{shell:?}");
        assert_eq!(s.books().get_servers().row_count(), 0);
        s.books().invoke_sign_in(0, "ana".into(), "demo".into());
        assert_eq!(s.books().get_server_problem(), "");
        assert_eq!(s.books().get_servers().row_count(), 1, "{shell:?}");
        assert!(s.has("Sign out of Audiobookshelf"), "{shell:?}");

        // What is there has a row of its own, first, and is said on a title's page.
        s.click("Back");
        assert_eq!(s.row_keys()[0], "own", "{shell:?}");
        assert!(s.shelf("own").contains(&"Letters to a Slow Comet".to_string()), "{shell:?}");
        s.open_from("popular-book", "The Lighthouse Ledger");
        assert_eq!(s.books().get_page().own.row_count(), 2, "{shell:?}: to read and to hear");
        assert!(s.has("On your own server"));
        s.click("Open at Audiobookshelf. Book");
        let opened = s.addresses();
        assert!(opened.last().is_some_and(|address| address.starts_with(&format!("http://{SERVER}/"))), "{opened:?}");
        s.click("Back");

        places();
        s.click("Sign out of Audiobookshelf");
        assert_eq!(s.books().get_servers().row_count(), 0);
        s.click("Back");
        assert!(!s.row_keys().contains(&"own".to_string()), "{shell:?}");
        assert!(!s.has("Letters to a Slow Comet") || !s.shelf("own").contains(&"Letters to a Slow Comet".to_string()));
    }
}

/// Which address a card leads to is the server's to say: none but its own pages are opened.
#[test]
fn a_book_of_ones_own_opens_there() {
    let s = at_books(Shell::Desktop);
    s.sign_in_at_home();
    s.open_from("own", "Letters to a Slow Comet");
    if s.books().get_view() == 3 {
        s.books().invoke_open_own(0);
    }
    let opened = s.addresses();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].starts_with(&format!("http://{SERVER}/")), "{opened:?}");
}

#[test]
fn a_source_is_switched_off_and_with_a_pin_not_back_on_without_it() {
    let s = at_books(Shell::Desktop);
    s.books().invoke_places();
    let id = s.books().get_sources().iter().find(|source| source.name.contains("MangaUpdates")).expect("listed").id;
    s.click("Use MangaUpdates");
    let on = |s: &Session| s.books().get_sources().iter().any(|source| source.id == id && source.on);
    assert!(!on(&s));
    s.click("Back");
    assert!(!s.row_keys().contains(&"popular-comic".to_string()));

    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.books().invoke_switch_source(id.clone(), true);
    assert_eq!(s.store().get_gate(), 2, "on asks for the PIN");
    assert!(!on(&s));
    s.store().invoke_gate_cancel();
    assert!(!on(&s) && !s.row_keys().contains(&"popular-comic".to_string()));
    s.books().invoke_switch_source(id.clone(), true);
    s.store().invoke_gate_pin("2580".into());
    assert!(on(&s) && s.row_keys().contains(&"popular-comic".to_string()));
}

/// Marked for adults: only a search finds it, covered, and it opens once the person has said
/// that they are of age. In Family mode it is not there.
#[test]
fn what_is_for_adults_is_covered_and_asked_about() {
    let s = at_books(Shell::Desktop);
    let name = "After the Last Tram";
    assert!(!s.has(name));
    s.books().invoke_search("last tram".into());
    let row = s.books().get_found().row_data(0).expect("found");
    assert!(row.cards.row_data(0).is_some_and(|card| card.name == name && card.adult));
    s.click(name);
    assert_eq!((s.store().get_gate(), s.books().get_view()), (1, 1), "asked first");
    s.store().invoke_gate_cancel();
    assert_eq!(s.books().get_view(), 1);
    s.click(name);
    s.store().invoke_gate_answer(true);
    assert_eq!((s.store().get_gate(), s.books().get_view()), (0, 3));
    assert_eq!(s.books().get_page().name, name);

    s.store().invoke_set_family_mode(true);
    s.store().set_page(0);
    s.store().set_home_tab(0);
    s.store().invoke_show_home_tab(5);
    assert_eq!(s.books().get_view(), 0, "what was open is not left open");
    s.books().invoke_search("last tram".into());
    assert_eq!(s.found_keys(), Vec::<String>::new());
}

/// What this device's TV layout does with the remote alone.
#[test]
fn a_tv_has_the_books_with_the_remote() {
    let s = at_books(Shell::Tv);
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    let go = |keys: &[Key]| {
        for key in keys {
            s.press(*key);
            settle();
        }
    };
    settle();
    // Down to the first row and its first card.
    for _ in 0..6 {
        if s.tv_on("Moonlit Courier") {
            break;
        }
        go(&[Key::DownArrow]);
    }
    assert!(s.tv_on("Moonlit Courier"), "{:?}", s.focused());
    go(&[Key::RightArrow]);
    assert!(s.tv_on("Clockwork Blossom"), "{:?}", s.focused());
    go(&[Key::Return]);
    assert_eq!((s.books().get_view(), s.books().get_page().name.as_str()), (3, "Clockwork Blossom"));
    // The page opens on the first thing to press.
    assert!(s.tv_on("MANGA Plus"), "{:?}", s.focused());
    go(&[Key::Return]);
    assert_eq!(s.addresses().len() + s.web_opened.lock().unwrap().len(), 1);
    go(&[Key::Escape]);
    assert_eq!(s.books().get_view(), 0);
    assert!(s.tv_on("Clockwork Blossom"), "Back returns to its card: {:?}", s.focused());
    // Back from the first page leaves the tab, to the tile it was opened with.
    go(&[Key::Escape]);
    assert_eq!(s.store().get_home_tab(), 0);
    assert!(s.tv_on("Books, audiobooks and manga"), "{:?}", s.focused());
}

/// The whole sign-in with the remote: the address may come from a phone, the password not.
#[test]
fn a_tv_signs_in_to_an_own_server_with_the_remote() {
    let s = at_books(Shell::Tv);
    s.books().invoke_places();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    s.tv_down_to("Address of your server");
    s.press(Key::Return);
    assert!(s.app.phone_may_type(&s.ui));
    s.app.typed_on_phone(&s.ui, SERVER);
    // (Start on a controller: what was typed is all of it.)
    s.press(Key::Menu);
    assert_eq!(s.books().get_answered().row_count(), 1, "{}", s.books().get_server_problem());
    s.tv_down_to("Your name there");
    s.press(Key::Return);
    s.app.typed_on_phone(&s.ui, "ana");
    s.press(Key::Menu);
    s.tv_down_to("Your password there");
    s.press(Key::Return);
    assert!(s.store().get_osk_secret() && !s.app.phone_may_type(&s.ui));
    for letter in ["w", "r", "o", "n", "g"] {
        s.store().invoke_osk_type(letter.into());
    }
    assert_eq!(s.store().get_tv_typed(), "wrong");
    s.press(Key::Escape);
    // Put away, it is not there for whoever opens it next.
    s.press(Key::Return);
    assert_eq!(s.store().get_tv_typed(), "");
    for letter in ["d", "e", "m", "o"] {
        s.store().invoke_osk_type(letter.into());
    }
    s.press(Key::Menu);
    s.tv_down_to("Sign in");
    s.press(Key::Return);
    assert_eq!(s.books().get_server_problem(), "");
    assert_eq!(s.books().get_servers().row_count(), 1);
    s.press(Key::Escape);
    assert_eq!(s.row_keys()[0], "own");
}

/// As `assert_fits`, but for what slides sideways: a row's cards, and the kinds above them.
fn fits(s: &Session, what: &str) {
    use slint::private_unstable_api::re_exports::AccessibleRole;
    let width = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    let rows = s.books().get_rows();
    let cards: Vec<String> =
        rows.iter().flat_map(|row| row.cards.iter().map(|card| card.name.to_string()).collect::<Vec<_>>()).collect();
    let root = s.ui.root_element();
    let sideways = ["All", "Books", "Audiobooks", "Manga and webcomics", "Your server and sources"];
    for element in root.query_descendants().match_accessible_role(AccessibleRole::Button).find_all() {
        let label = element.accessible_label().unwrap_or_default().to_string();
        let (from, to) = (element.absolute_position().x, element.absolute_position().x + element.size().width);
        if cards.contains(&label) || sideways.contains(&label.as_str()) {
            continue;
        }
        assert!(from >= -0.5 && to <= width + 0.5, "{what}: {label:?} from {from} to {to} in a window of {width}");
    }
}

#[test]
fn the_books_fit_their_windows() {
    for (shell, sizes) in [
        (Shell::Desktop, &[(1280.0, 800.0), (720.0, 800.0)][..]),
        (Shell::Mobile, &[(360.0, 720.0), (412.0, 915.0)][..]),
        (Shell::Tv, &[(1280.0, 720.0), (1280.0, 800.0)][..]),
    ] {
        let s = at_books(shell);
        s.sign_in_at_home();
        for (width, height) in sizes {
            s.ui.window().set_size(slint::LogicalSize::new(*width, *height));
            fits(&s, &format!("{shell:?} {width}: the rows"));
            s.open_from("popular-book", "The Lighthouse Ledger");
            fits(&s, &format!("{shell:?} {width}: a title"));
            s.books().invoke_back();
            s.books().invoke_places();
            s.books().invoke_look(SERVER.into());
            fits(&s, &format!("{shell:?} {width}: where they come from"));
            s.books().invoke_back();
        }
    }
}
