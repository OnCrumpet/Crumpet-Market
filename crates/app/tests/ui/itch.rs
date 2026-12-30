//! Games of itch.io's and FreeToGame's, and the account at itch.io.

use super::*;
use crate::remote::settle;
use std::cell::{Cell, RefCell};
use std::io::{Read, Write};

/// What the person does at itch.io in the next session of this test.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Person {
    /// Says yes, or no, on the page that opens in the browser.
    Yes,
    No,
    /// Scans the TV's code and pastes itch.io's on the page it leads to.
    OnThePhone,
    /// Leaves the code be and picks "Sign in on this TV".
    OnTheTv,
}

thread_local! {
    /// (Nobody: itch.io knows no such app, and nothing offers to sign in.)
    static PERSON: Cell<Option<Person>> = const { Cell::new(None) };
    static ON_SCREEN: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
}

pub(super) fn client() -> Option<String> {
    PERSON.get().map(|_| "app-1".to_string())
}

pub(super) fn shown(ui: &AppWindow) {
    ON_SCREEN.with(|on| *on.borrow_mut() = Some(ui.as_weak()));
}

/// One request to an address of this device's own, and the answer.
fn send(address: &str, how: &str, body: &str) -> String {
    let (host, path) = address.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    write!(stream, "{how} /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn part(address: &str, name: &str) -> String {
    let query = address.split_once('?').unwrap().1;
    let value = query.split('&').find_map(|part| part.strip_prefix(name)?.strip_prefix('=')).unwrap();
    // (Of what is written with a percent sign, an address has only these.)
    value.replace("%3A", ":").replace("%2F", "/").replace("%20", " ")
}

/// itch.io's own page in a browser: the person says yes or no, and it sends the browser back.
pub(super) fn answer(url: &str) {
    if !url.starts_with("https://itch.io/user/oauth?") {
        return;
    }
    assert_eq!(part(url, "client_id"), "app-1");
    let said = match PERSON.get() {
        Some(Person::No) => "error=access_denied",
        _ => "code=right-code",
    };
    let page = send(&format!("{}?{said}&state={}", part(url, "redirect_uri"), part(url, "state")), "GET", "");
    assert!(page.contains("You can close this page"), "{page}");
}

#[allow(clippy::type_complexity)]
pub(super) fn scanned() -> Option<Arc<dyn Fn(&str) + Send + Sync>> {
    match PERSON.get()? {
        Person::OnThePhone => Some(Arc::new(|address: &str| {
            assert!(send(address, "GET", "").contains(">Open itch.io</a>"));
            assert!(send(address, "POST", "text=not+a+code").contains("That is not the code."));
            assert!(send(address, "POST", "text=right-code").contains("Sent. Look at your TV."));
        })),
        Person::OnTheTv => Some(Arc::new(|_: &str| {
            let ui = ON_SCREEN.with(|ui| ui.borrow().as_ref().and_then(slint::Weak::upgrade)).unwrap();
            assert_eq!(ui.global::<Store>().get_itch_state(), 3, "the codes are on the screen");
            ui.global::<Store>().invoke_itch_signin();
        })),
        _ => None,
    }
}

fn with(person: Option<Person>, preset: &str, shell: Shell) -> Session {
    PERSON.set(person);
    start_with(preset, shell, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#))
}

const LAYOUTS: [(Shell, &str); 3] =
    [(Shell::Desktop, "linux-x64-debian"), (Shell::Mobile, "linux-x64-debian"), (Shell::Tv, "linux-tv")];
const KITEBOUND: &str = "freetogame:91002";
const OWNED: &str = "itch:hollowreed/the-ninth-ferry";

fn names(cards: slint::ModelRc<crumpet_market::AppCard>) -> Vec<String> {
    cards.iter().map(|card| card.name.to_string()).collect()
}

/// Is this machine on a network where a phone could reach a TV?
fn on_a_home_network() -> bool {
    let here = crumpet_fetch_accounts::handoff::own_address();
    let private = here.is_some_and(|ip| matches!(ip, std::net::IpAddr::V4(v4) if v4.is_private()));
    if !private {
        eprintln!("not tried: this machine is on no home network");
    }
    private
}

#[test]
fn itch_is_signed_in_to_in_the_browser_and_out_again() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = with(Some(Person::Yes), "linux-x64-debian", shell);
        s.click("Plugins");
        s.click_further_down("Sign in to itch.io");
        assert!(s.store().get_itch_signed_in(), "{shell:?}: {}", s.store().get_toast());
        assert_eq!(s.store().get_itch_state(), 0);
        assert_eq!(s.store().get_toast(), "Signed in to itch.io as Ada. 1 game is in your library.");
        // What is owned is kept with the library, the key only where sign-ins are.
        assert!(!std::fs::read_to_string(&s.state_file).unwrap().contains("right-code"));
        assert_eq!(s.saved().shared.itch.unwrap().owned.len(), 1);
        let vault = s.dirs.config.join("secrets.json");
        assert!(std::fs::read_to_string(&vault).unwrap().contains("right-code"));
        assert_eq!(
            s.shelf("Yours on itch.io").iter().map(|card| card.name.to_string()).collect::<Vec<_>>(),
            ["The Ninth Ferry"]
        );
        // Its page and Settings have the way out.
        assert_eq!(s.store().get_plugin().id, "itch");
        assert!(s.has("Sign out of itch.io"), "{shell:?}");
        s.store().set_settings_section(4);
        s.store().set_page(3);
        settle();
        if shell == Shell::Desktop {
            assert!(s.has("Sign out of itch.io"), "in Settings");
        }
        s.store().invoke_itch_signout();
        assert!(!s.store().get_itch_signed_in() && s.saved().shared.itch.is_none());
        assert!(!vault.exists(), "and so does the key");
        assert_eq!(s.shelf("Yours on itch.io").len(), 0);
    }
}

#[test]
fn saying_no_at_itch_signs_nobody_in() {
    let s = with(Some(Person::No), "linux-x64-debian", Shell::Desktop);
    s.store().set_settings_section(4);
    s.store().set_page(3);
    settle();
    s.click("Sign in to itch.io");
    assert!(!s.store().get_itch_signed_in() && s.store().get_itch_state() == 0);
    assert_eq!(s.store().get_toast(), "", "nothing went wrong");
    assert!(s.has("Sign in to itch.io"));
}

/// Until itch.io knows this app by a name, nobody can sign in, and nothing offers it.
#[test]
fn without_a_name_at_itch_nothing_offers_to_sign_in() {
    for (shell, preset) in LAYOUTS {
        for (person, offered) in [(None, false), (Some(Person::Yes), true)] {
            let s = with(person, preset, shell);
            // Settings, Plugins and the page of a game, on every layout.
            s.store().set_settings_section(4);
            s.store().set_page(3);
            settle();
            if shell == Shell::Tv {
                s.press(Key::DownArrow);
                match offered {
                    true => s.tv_down_to("itch.io"),
                    false => assert!(!s.has("itch.io")),
                }
            } else if shell == Shell::Desktop {
                assert_eq!(s.has("Sign in to itch.io"), offered, "Settings, {shell:?}");
            }
            s.app.open(&s.ui, "itch:tarnlight/marrowmere");
            settle();
            assert_eq!(s.store().get_itch_unsigned(), offered, "{shell:?}");
            assert_eq!(s.has("Sign in to itch.io"), offered, "its page, {shell:?}");
        }
    }
}

/// Whoever plays games of itch.io's is told that they can sign in, where that can be done.
#[test]
fn signing_in_to_itch_is_suggested_to_whoever_plays_its_games() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true},
        "favourites":[{"id":"itch:tarnlight/marrowmere","name":"Marrowmere"}]}"#;
    for (person, offered) in [(None, false), (Some(Person::Yes), true)] {
        PERSON.set(person);
        let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
        let ids = || s.store().get_tips().iter().map(|tip| tip.id.to_string()).collect::<Vec<_>>();
        // (Before what helps everybody.)
        assert_eq!(ids().first().map(String::as_str) == Some("itch"), offered, "{:?}", ids());
        assert_eq!(ids().contains(&"itch".to_string()), offered);
        if offered {
            s.store().set_page(5);
            settle();
            s.click("Sign in: Sign in to itch.io");
            assert!(s.store().get_itch_signed_in(), "{}", s.store().get_toast());
            assert!(!ids().contains(&"itch".to_string()));
        }
    }
}

#[test]
fn a_tv_signs_in_to_itch_from_a_phone_and_by_itself() {
    if !on_a_home_network() {
        return;
    }
    for person in [Person::OnThePhone, Person::OnTheTv] {
        let s = with(Some(person), "linux-tv", Shell::Tv);
        s.tv_tab("Plugins");
        s.tv_down_to("Sign in to itch.io");
        s.press(Key::Return);
        assert!(s.store().get_itch_signed_in(), "{person:?}: {}", s.store().get_toast());
        assert_eq!(s.store().get_itch_state(), 0, "and the codes are gone from the screen");
        assert_eq!(s.web_opened.lock().unwrap().len(), usize::from(person == Person::OnTheTv), "{person:?}");
        let shelves = s.store().get_tv_library_rows();
        assert!(shelves.iter().any(|shelf| shelf.title == "Yours on itch.io"), "no shelf");
        // Out: asked for twice.
        assert!(s.tv_on("Signed in to itch.io"), "on {:?}", s.focused());
        s.press(Key::Return);
        assert!(s.store().get_itch_signed_in(), "one press only asks");
        s.press(Key::Return);
        assert!(!s.store().get_itch_signed_in());
        assert!(!s.dirs.config.join("secrets.json").exists(), "nothing of the sign-in is left");
    }
}

/// A game that is owned is installed with the sign-in, which is lent for just that long.
/// (The made-up itch.io has no file to give: that it is asked for one says that the sign-in
/// was there, for without it the install says that one is missing, and asks nobody.)
#[cfg(target_os = "linux")]
#[test]
fn a_game_of_itchs_is_installed_with_the_sign_in() {
    use crumpet_fetch_accounts::itch_account::lent;
    for (shell, preset) in LAYOUTS {
        let person = if shell == Shell::Tv { Person::OnTheTv } else { Person::Yes };
        if shell == Shell::Tv && !on_a_home_network() {
            continue;
        }
        let s = with(Some(person), preset, shell);
        s.app.open(&s.ui, OWNED);
        assert!(s.store().get_itch_unsigned(), "{shell:?}");
        match shell {
            Shell::Tv => s.store().invoke_itch_signin_phone(),
            _ => s.store().invoke_itch_signin(),
        }
        // The page that is open says so by itself.
        assert!(!s.store().get_itch_unsigned(), "{shell:?}: {}", s.store().get_toast());
        assert!(s.app.owns(&AppId::parse(OWNED).unwrap()));
        s.store().invoke_install(0);
        // Nobody checks what is put there: said once, before the first.
        assert_eq!(s.store().get_gate_title(), "Your first install from itch.io", "{shell:?}");
        s.store().invoke_gate_answer(true);
        let problem = s.store().get_install_problem().summary;
        assert!(problem.contains("api.itch.io"), "{shell:?}: {problem}");
        assert_eq!(lent(), None, "the key was taken back");
    }
}

/// One that is here is not among those that are not, and stays when its account goes.
#[test]
fn an_installed_game_of_itchs_stays_when_its_account_goes() {
    PERSON.set(Some(Person::Yes));
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"itch:hollowreed/the-ninth-ferry",
        "name":"The Ninth Ferry","version":"1.0","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    s.store().invoke_itch_signin();
    assert!(s.store().get_itch_signed_in(), "{}", s.store().get_toast());
    assert_eq!(s.shelf("Yours on itch.io").len(), 0, "it is here already");
    s.store().invoke_itch_signout();
    assert!(!s.store().get_itch_signed_in() && s.saved().shared.installed(OWNED).is_some());
}

/// While another Crumpet app installs or updates the game nothing of it is removed, and its
/// entry stays: nothing else would lead to it.
#[cfg(target_os = "linux")]
#[test]
fn a_game_that_is_being_updated_is_not_forgotten() {
    PERSON.set(None);
    let id = "itch:tarnlight/marrowmere";
    let of_windows = |s: &Session| crumpet_fetch_install::winrun::folder_for_app(&s.dirs, id, None);
    let name = of_windows(&start("linux-x64-debian", Shell::Desktop)).file_name().unwrap().to_os_string();
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"itch:tarnlight/marrowmere","name":"Marrowmere",
        "version":"1.0","path":"{root}/Applications/itch/NAME/start.sh","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&seed.replace("NAME", name.to_str().unwrap())));
    let folder = s.dirs.applications.join("itch").join(&name);
    std::fs::create_dir_all(folder.join("game")).unwrap();
    std::fs::write(folder.join("start.sh"), "#!/bin/sh\n").unwrap();
    let theirs = crumpet_fetch::turn::Turn::now(&folder).unwrap();
    assert!(theirs.is_held());
    s.app.remove_from_library(&s.ui, id);
    assert!(folder.is_dir() && s.saved().shared.installed(id).is_some(), "it is still there, and in the library");
    assert_eq!(s.store().get_toast(), "Marrowmere could not be uninstalled.");
    drop(theirs);
    s.app.remove_from_library(&s.ui, id);
    assert!(!folder.exists() && s.saved().shared.installed(id).is_none(), "{}", s.store().get_toast());
}

/// What a page and a card say about money: today's price, what it is in a sale, and whether
/// it is owned already.
#[test]
fn a_game_of_itchs_says_its_price_its_sale_and_whether_it_is_owned() {
    for (shell, preset) in LAYOUTS {
        let s = with(None, preset, shell);
        s.app.open(&s.ui, "itch:quincewood/paper-lighthouse");
        settle();
        let page = s.store().get_app();
        assert_eq!((page.price.as_str(), page.was.as_str(), page.discount.as_str()), ("$3.00", "$5.00", "\u{2212}40%"));
        // (And said by the button, not only on the tab with the prices.)
        let from = if shell == Shell::Tv { "From itch.io" } else { "Comes from itch.io" };
        assert!(s.has(&format!("{from}. $3.00, Usually $5.00")), "{shell:?}");
        s.app.open(&s.ui, "itch:tarnlight/marrowmere");
        assert_eq!(s.store().get_app().was, "", "{shell:?}: nothing is struck through that is free");
    }
}

/// FreeToGame only leads to its games: its page says so on its one button.
/// (They want a keyboard and a mouse: a TV is offered none.)
#[test]
fn a_game_on_freetogame_is_seen_there() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = with(None, "linux-x64-debian", shell);
        s.app.open(&s.ui, KITEBOUND);
        settle();
        assert!(s.has("See it on FreeToGame"), "{shell:?}");
        s.click("See it on FreeToGame");
        let opened = format!("{:?} {:?}", s.opened.lock().unwrap(), s.web_opened.lock().unwrap());
        assert!(opened.contains("https://www.freetogame.com/kitebound"), "{shell:?}: {opened}");
    }
}

/// itch.io lets nobody search: browsing it and a search among games say so in one line.
#[test]
fn a_search_says_that_itch_cannot_be_searched() {
    let s = with(None, "linux-x64-debian", Shell::Desktop);
    s.app.browse_source(&s.ui, "itch");
    settle();
    let note = s.store().get_search_note().to_string();
    assert!(note.contains("itch.io lets no other app search its games"), "{note}");
    assert!(names(s.store().get_results()).contains(&"Marrowmere".to_string()));
    // Signed in, a search finds what is owned there.
    let s = with(Some(Person::Yes), "linux-x64-debian", Shell::Desktop);
    s.store().invoke_itch_signin();
    s.app.browse_source(&s.ui, "itch");
    let note = s.store().get_search_note().to_string();
    assert!(note.contains("A search finds only what you own at itch.io."), "{note}");
}

/// The four sources of games have a switch each, on every layout, and it is the one all
/// Crumpet apps go by.
#[test]
fn every_source_of_games_has_its_switch() {
    for (shell, preset) in LAYOUTS {
        let s = with(None, preset, shell);
        s.store().set_page(6);
        settle();
        // (FreeToGame's want a keyboard and a mouse: a TV is offered none.)
        let there = crate::plugin_pages::all(&s).iter().any(|row| row.id == "freetogame");
        assert_eq!(there, shell != Shell::Tv, "{shell:?}");
        for (id, name) in [
            ("itch", "itch.io"),
            ("freetogame", "FreeToGame"),
            ("elsewhere", "Games from other launchers"),
            ("retro", "Your own console games"),
        ] {
            if id == "freetogame" && !there {
                continue;
            }
            let row = || crate::plugin_pages::row(&s, id);
            assert_eq!((row().name.as_str(), row().on), (name, true), "{shell:?}");
            assert!(!row().about.is_empty(), "{id}");
            s.store().invoke_switch_plugin(id.into(), false);
            assert!(!row().on, "{shell:?} {id}");
            let kept = std::fs::read_to_string(s.dirs.config.join("demo-switches.json")).unwrap();
            assert!(kept.contains(id), "{id}: {kept}");
            s.store().invoke_switch_plugin(id.into(), true);
            assert!(row().on, "{shell:?} {id}");
        }
    }
    // What the person has already is told to nobody, and is not said to be.
    let s = with(None, "linux-x64-debian", Shell::Desktop);
    for id in ["retro", "elsewhere"] {
        s.open_plugin(id);
        settle();
        let words = s.ui.global::<crumpet_market::SettingsWords>();
        assert!(s.has(&words.get_own_games()) && !s.has(&words.get_source_sent()), "{id}");
        assert!(!s.has("How safe is it?"), "{id}: a card with nothing on it");
    }
    // A phone starts no other launcher's games.
    let phone = with(None, "android-arm64", Shell::Mobile);
    phone.store().set_page(6);
    let ids: Vec<String> = crate::plugin_pages::all(&phone).iter().map(|row| row.id.to_string()).collect();
    assert!(!ids.contains(&"elsewhere".to_string()) && ids.contains(&"retro".to_string()), "{ids:?}");
}
