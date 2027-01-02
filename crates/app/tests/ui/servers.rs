//! Apps for a home server: setting one up here, and its page in every layout.

use super::*;
#[cfg(unix)]
use crumpet_fetch_install::servers::others;
use crumpet_fetch_install::servers::sunshine::{self, Host};
use crumpet_fetch_install::servers::{Place, Pretend, Reach};
use crumpet_market::home_server::PretendHome;

const SEED: Option<&str> = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);

/// A store on a computer of the test's own, on the page of the made-up server.
fn on_its_page(preset: &str, shell: Shell, place: &Arc<Pretend>) -> Session {
    PLACE.with(|given| *given.borrow_mut() = Some(place.clone() as Arc<dyn Place>));
    let s = start_with(preset, shell, SEED);
    PLACE.with(|given| *given.borrow_mut() = None);
    s.app.open(&s.ui, "server:reel");
    assert!(s.store().get_details_open());
    s
}

/// Type it on the TV's keyboard, and choose done: on a phone where that may be, and a secret
/// on the TV itself.
fn type_there(s: &Session, words: &str, secret: bool) {
    assert_eq!((s.store().get_osk_target(), s.store().get_osk_secret()), (5, secret), "{words}: {:?}", s.focused());
    if secret {
        // (Its keys, one after the other.)
        words.chars().for_each(|one| s.store().invoke_osk_type(one.to_string().into()));
        s.click("done");
    } else {
        s.app.typed_on_phone(&s.ui, words);
        s.press(Key::Return);
    }
}

/// Press that key until it is so. (Never for good: a test that hangs says nothing.)
fn press_until(s: &Session, key: Key, so: impl Fn(&Session) -> bool) {
    for _ in 0..40 {
        // (What the highlight is on is said once the window has had time to draw.)
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
        if so(s) {
            // (And OK does nothing for a moment where a row came under the remote by itself.)
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
            return;
        }
        s.press(key);
    }
    panic!("never; on {:?}, with {:?}", s.focused(), keys(s));
}

fn keys(s: &Session) -> Vec<String> {
    s.store().get_server_rows().iter().map(|row| row.key.to_string()).collect()
}

fn note(s: &Session, key: &str) -> String {
    s.store().get_server_rows().iter().find(|row| row.key == key).map(|row| row.note.to_string()).unwrap_or_default()
}

/// Fill in what is asked for, and send it.
fn answer(s: &Session, given: &[&str]) {
    let fields = s.store().get_server_fields();
    assert_eq!(fields.row_count(), given.len(), "{}", s.store().get_server().form);
    for (at, words) in given.iter().enumerate() {
        let field = fields.row_data(at).unwrap();
        fields.set_row_data(at, crumpet_market::ServerField { value: (*words).into(), ..field });
    }
    s.store().invoke_server_answer();
}

fn install(s: &Session) {
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
}

// (What is installed for it goes through the tests' own script in place of the system's question.)
#[cfg(unix)]
#[test]
fn a_server_is_set_up_with_the_folders_it_found_and_what_it_needs() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let place = Arc::new(Pretend::bare());
        let s = on_its_page("linux-x64-debian", shell, &place);
        assert!(s.has("Before you install it"), "{shell:?}");
        // The person's own folders for it, found by themselves, and nothing else.
        assert_eq!(keys(&s), ["where", "folder:video", "folder:music"]);
        assert_eq!(note(&s, "where"), "This computer");
        assert_eq!(
            (note(&s, "folder:video"), note(&s, "folder:music")),
            ("/home/sam/Videos".into(), "/home/sam/Music".into())
        );
        install(&s);
        let asked = std::fs::read_to_string(s.dirs.elevate.with_extension("log")).unwrap_or_default();
        assert!(asked.contains("podman"), "what it runs in was installed for the person: {asked:?}");
        let here = place.find("reel").unwrap().expect("it runs");
        assert_eq!(here.installed.folders["video"], "/home/sam/Videos");
        assert!(!here.installed.shared, "only this computer opens it until it has an owner");
        assert!(s.has("On this computer") && s.has("Running"), "{shell:?}");
        // In the Library like any app, and opened in the browser from there and here.
        assert_eq!(s.saved().library[0].id, "server:reel");
        assert_eq!(s.saved().library[0].version, "5.2");
        assert!(s.store().get_can_open());
    }
}

/// Others at home reach it only once it has an owner: until then the first who opens it
/// could make the account.
#[test]
fn it_is_opened_to_the_home_once_it_has_an_owner() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    assert_eq!(keys(&s)[..2], ["owner", "share"]);
    s.app.press_server(&s.ui, "share");
    assert!(!place.find("reel").unwrap().unwrap().installed.shared, "not yet");
    s.click("Make it: Make your account");
    assert!(s.has("Your account in Reel Server"));
    // Too short: said why, and nothing is made.
    answer(&s, &["sam", "short"]);
    assert_eq!(s.store().get_server().tone, 3);
    assert_eq!(keys(&s)[0], "owner");
    assert!(s.has("Your account in Reel Server"), "to be mended there");
    answer(&s, &["sam", "long enough"]);
    assert!(!s.has("Your account in Reel Server"));
    assert_eq!((keys(&s)[0].as_str(), s.store().get_server().tone), ("share", 1), "{}", s.store().get_server().status);
    assert_eq!(s.store().get_server().home, "");
    s.click("Other devices at home");
    assert!(place.find("reel").unwrap().unwrap().installed.shared);
    assert_eq!(s.store().get_server().home, "http://192.168.1.20:8096");
    assert!(s.store().get_server().code.size().width > 0, "with its code to scan");
    assert!(s.has("Open it on another device at home"));
    s.click("Other devices at home");
    assert_eq!(s.store().get_server().home, "");
}

#[test]
fn a_folder_is_chosen_on_the_page_itself() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    s.click("Change: Films and series");
    assert!(s.has("Which folder? Films and series"), "{:?}", keys(&s));
    assert_eq!(keys(&s), ["here", "up", "into:Films", "into:Series", "none", "stop"]);
    s.app.press_server(&s.ui, "into:Films");
    s.app.press_server(&s.ui, "here");
    assert_eq!(note(&s, "folder:video"), "/home/sam/Videos/Films");
    // Cancel leaves it, and none is an answer too.
    s.app.press_server(&s.ui, "folder:music");
    s.app.press_server(&s.ui, "stop");
    assert_eq!(note(&s, "folder:music"), "/home/sam/Music");
    s.app.press_server(&s.ui, "folder:music");
    s.app.press_server(&s.ui, "none");
    install(&s);
    let given = || place.find("reel").unwrap().unwrap().installed.folders;
    assert_eq!(given().into_iter().collect::<Vec<_>>(), [("video".into(), "/home/sam/Videos/Films".into())]);
    // And once it runs: up to the top, where there is nothing to go up to.
    s.app.press_server(&s.ui, "folder:music");
    for _ in 0..3 {
        s.app.press_server(&s.ui, "up");
    }
    assert_eq!(keys(&s), ["into:home", "into:media", "stop"]);
    s.app.press_server(&s.ui, "into:media");
    s.app.press_server(&s.ui, "here");
    assert_eq!(given()["music"], "/media");
}

#[test]
fn it_is_stopped_started_updated_and_put_back() {
    let place = Arc::new(Pretend::default());
    // An older one is here already, from before this start.
    let mut older = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap()).servers().remove(0);
    older.version = "5.1".into();
    older.parts[0].digest = format!("sha256:{}", "51".repeat(32));
    place.install(&older, &Default::default(), &mut |_| true).unwrap();
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    let version = || place.find("reel").unwrap().unwrap().installed.app.version;
    assert_eq!(s.saved().library[0].version, "5.1", "the Library has what runs here");
    install(&s);
    assert_eq!((version(), s.saved().library[0].version.clone()), ("5.2".into(), "5.2".into()));
    // The way back asks first.
    s.app.press_server(&s.ui, "back");
    assert_eq!(s.store().get_gate_title(), "Go back to version 5.1?");
    s.store().invoke_gate_answer(false);
    assert_eq!(version(), "5.2");
    s.app.press_server(&s.ui, "back");
    s.store().invoke_gate_answer(true);
    assert_eq!((version(), s.saved().library[0].version.clone()), ("5.1".into(), "5.1".into()));
    s.app.press_server(&s.ui, "turn");
    assert!(s.has("Stopped") && place.find("reel").unwrap().unwrap().installed.off);
    s.app.press_server(&s.ui, "turn");
    assert!(s.has("Running"));
    // One that fell over says so, with the way to start it again first.
    place.fails("reel");
    s.app.open(&s.ui, "server:reel");
    assert!(s.has("It stopped by itself."));
    assert_eq!(keys(&s)[0], "again");
    s.click("Start again: Start it again");
    assert!(s.has("Running"));
}

#[test]
fn removing_it_keeps_its_data_until_that_is_deleted() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    s.click("Back");
    s.click("Library");
    s.click("Remove Reel Server");
    assert!(s.has("This takes it off the computer it runs on. What it kept stays there."));
    s.click("Confirm removing Reel Server");
    assert!(place.find("reel").unwrap().is_none());
    assert!(s.saved().library.is_empty());
    s.app.open(&s.ui, "server:reel");
    assert_eq!(keys(&s).last().map(String::as_str), Some("data"));
    s.app.press_server(&s.ui, "data");
    assert_eq!(s.store().get_gate_title(), "Delete what it kept?");
    assert!(place.kept("reel").unwrap(), "asked first");
    s.store().invoke_gate_answer(true);
    assert!(!place.kept("reel").unwrap());
    assert!(!keys(&s).contains(&"data".to_string()));
}

/// A store whose person has other computers at home, on the page of the made-up server.
fn with_a_home(preset: &str, shell: Shell, home: &Arc<PretendHome>, seed: Option<&str>) -> Session {
    REACH.with(|given| *given.borrow_mut() = Some(home.clone() as Arc<dyn Reach>));
    let s = start_with(preset, shell, seed);
    REACH.with(|given| *given.borrow_mut() = None);
    s.app.open(&s.ui, "server:reel");
    s
}

/// Run on another computer at home: added once with the password there, and everything after
/// that goes as it does here.
#[test]
fn it_runs_on_another_computer_at_home() {
    for (preset, shell) in
        [("linux-x64-arch", Shell::Desktop), ("windows-x64", Shell::Desktop), ("android-arm64", Shell::Mobile)]
    {
        let home = Arc::new(PretendHome::default());
        let s = with_a_home(preset, shell, &home, SEED);
        let own = preset.starts_with("linux");
        assert_eq!(note(&s, "where"), if own { "This computer" } else { "No computer chosen yet." }, "{preset}");
        assert_eq!(
            keys(&s).contains(&"folder:video".to_string()),
            own,
            "whose folders they are is not known: {preset}"
        );
        s.app.press_server(&s.ui, "where");
        assert_eq!(keys(&s), if own { vec!["at:", "computer", "stop"] } else { vec!["computer", "stop"] });
        s.app.press_server(&s.ui, "computer");
        // (On a phone the last of them is further down the page than the window shows.)
        let password = s.store().get_server_fields().row_data(2).unwrap();
        assert!(password.label == "Your password on that computer" && password.secret, "{preset}");
        assert!(s.has("Its name or address on your network"), "{preset}");
        // Not let in: said so, and what was typed is still there.
        answer(&s, &["cellar.local", "sam", "wrong"]);
        assert_eq!(
            (s.store().get_server().status.as_str(), s.store().get_server().tone),
            ("That name or password isn't right.", 3)
        );
        assert_eq!(s.store().get_server_fields().row_data(0).unwrap().value, "cellar.local");
        answer(&s, &["cellar.local", "sam", "let me in"]);
        assert_eq!((s.store().get_server().form.as_str(), note(&s, "where").as_str()), ("", "cellar"));
        assert_eq!(note(&s, "folder:video"), "/home/sam/Videos");
        install(&s);
        let there = home.at("cellar.local");
        assert!(there.find("reel").unwrap().is_some(), "{preset}");
        assert!(s.has("On cellar") && s.has("Running"));
        // What is kept of it says where and who, and never the password.
        let kept = std::fs::read_to_string(&s.state_file).unwrap();
        assert!(kept.contains("cellar.local") && !kept.contains("let me in"));
        assert_eq!(s.saved().library[0].id, "server:reel");
        s.app.press_server(&s.ui, "turn");
        assert!(there.find("reel").unwrap().unwrap().installed.off);
    }
}

/// A TrueNAS opens what runs on it to the whole home as soon as it has its owner: there is
/// no switch for that, and its address is there to scan.
#[test]
fn on_a_truenas_an_app_is_open_to_the_home_once_it_has_an_owner() {
    let home = Arc::new(PretendHome::default());
    let s = with_a_home("windows-x64", Shell::Desktop, &home, SEED);
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "computer");
    answer(&s, &["truenas.local", "sam", "let me in"]);
    install(&s);
    assert_eq!((keys(&s)[0].as_str(), s.store().get_server().home.as_str()), ("owner", ""));
    assert!(!keys(&s).contains(&"share".to_string()), "{:?}", keys(&s));
    s.app.press_server(&s.ui, "owner");
    answer(&s, &["sam", "long enough"]);
    assert_eq!(s.store().get_server().home, "http://192.168.1.20:8096", "{}", s.store().get_server().status);
    assert!(!keys(&s).contains(&"share".to_string()), "{:?}", keys(&s));
}

/// Found again after a restart, and the computer cannot be taken off the list while an app
/// runs on it.
#[test]
fn another_computer_is_remembered_until_it_is_taken_off_the_list() {
    let home = Arc::new(PretendHome::default());
    let app = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap()).servers().remove(0);
    home.at("cellar.local").install(&app, &Default::default(), &mut |_| true).unwrap();
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,
        "computers":[{"name":"cellar","address":"cellar.local","user":"sam","key":""}]}}"#;
    let s = with_a_home("linux-x64-arch", Shell::Desktop, &home, Some(seed));
    assert_eq!(s.saved().library[0].id, "server:reel", "what runs there is in the Library");
    assert!(s.has("On cellar") && s.has("Running"));
    s.app.press_server(&s.ui, "where");
    assert!(!keys(&s).contains(&"forget:cellar.local".to_string()), "while an app runs there");
    s.app.press_server(&s.ui, "stop");
    s.click("Back");
    s.click("Library");
    s.click("Remove Reel Server");
    s.click("Confirm removing Reel Server");
    assert!(home.at("cellar.local").find("reel").unwrap().is_none());
    s.app.open(&s.ui, "server:reel");
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "forget:cellar.local");
    assert_eq!(home.at("cellar.local").let_go_of(), 1, "this device's key is off it");
    assert!(s.saved().settings.computers.is_empty());
    s.app.press_server(&s.ui, "where");
    assert_eq!(keys(&s), ["at:", "computer", "stop"]);
    s.app.press_server(&s.ui, "at:");
    assert_eq!(note(&s, "where"), "This computer");
}

/// Nor is it taken off while an app that waits its turn is to go on it: that one would be set
/// up on this computer instead.
#[test]
fn a_computer_an_app_waits_to_go_on_stays_on_the_list() {
    let home = Arc::new(PretendHome::default());
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,
        "computers":[{"name":"cellar","address":"cellar.local","user":"sam","key":""}]}}"#;
    let s = with_a_home("linux-x64-arch", Shell::Desktop, &home, Some(seed));
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "at:cellar.local");
    s.app.press_server(&s.ui, "where");
    assert!(keys(&s).contains(&"forget:cellar.local".to_string()), "nothing is on it: {:?}", keys(&s));
    s.app.press_server(&s.ui, "stop");
    // Something else is downloading.
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.app.install(&s.ui, 0);
    assert!(s.store().get_queued());
    s.app.press_server(&s.ui, "where");
    assert!(!keys(&s).contains(&"forget:cellar.local".to_string()), "{:?}", keys(&s));
    s.app.press_server(&s.ui, "forget:cellar.local");
    assert_eq!(s.saved().settings.computers.len(), 1, "nor by a press that came too late");
    // Nor while it is paused; and carried on, it goes where it was to go.
    s.app.press_server(&s.ui, "stop");
    s.app.pause_the_next_download();
    s.app.hold_download(&s.ui, None);
    assert_eq!(s.store().get_install_state(), 4, "paused");
    s.app.press_server(&s.ui, "where");
    assert!(!keys(&s).contains(&"forget:cellar.local".to_string()), "{:?}", keys(&s));
    s.app.press_server(&s.ui, "stop");
    s.store().invoke_resume_install("server:reel".into());
    assert!(home.at("cellar.local").find("reel").unwrap().is_some());
}

/// The same with the remote: three questions, one after the other, on the keyboard.
#[test]
fn a_tv_adds_another_computer() {
    let home = Arc::new(PretendHome::default());
    let s = with_a_home("linux-tv", Shell::Tv, &home, SEED);
    s.press(Key::DownArrow);
    press_until(&s, Key::RightArrow, |s| s.has("The computer it runs on"));
    s.press(Key::DownArrow);
    s.press(Key::Return);
    s.press(Key::DownArrow);
    assert_eq!(s.focused().as_deref(), Some("Another computer at home"));
    s.press(Key::Return);
    // Put away, and asked for again.
    assert_eq!(s.store().get_osk_target(), 5);
    s.press(Key::Escape);
    assert_eq!(s.store().get_osk_target(), 0);
    s.press(Key::Return);
    for (words, secret) in [("cellar.local", false), ("sam", false), ("let me in", true)] {
        type_there(&s, words, secret);
    }
    assert_eq!(s.store().get_osk_target(), 0);
    assert_eq!(note(&s, "where"), "cellar", "{}", s.store().get_server().status);
}

/// Reel's page shows Reel Server, and the other way round, in every layout.
#[test]
fn a_server_and_the_app_for_it_show_each_other() {
    for (preset, shell) in
        [("linux-x64-arch", Shell::Desktop), ("linux-x64-arch", Shell::Mobile), ("linux-tv", Shell::Tv)]
    {
        let s = on_its_page(preset, shell, &Arc::default());
        assert_eq!(s.store().get_goes_with().name, "Reel", "{shell:?}");
        if shell == Shell::Tv {
            s.app.open(&s.ui, "flathub:org.reelstudio.Reel");
        } else {
            assert!(s.has("Its app for this device"), "{shell:?}");
            // (On a phone its card is further down than the window shows.)
            match shell {
                Shell::Desktop => s.click("Open Reel"),
                _ => s.app.open(&s.ui, "flathub:org.reelstudio.Reel"),
            }
            assert_eq!(s.store().get_app().id, "flathub:org.reelstudio.Reel");
            assert!(s.has("The server it goes with") && !s.has("Before you install it"));
        }
        assert_eq!(s.store().get_goes_with().name, "Reel Server", "{shell:?}");
        // Another app's page says nothing of either.
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert_eq!(s.store().get_goes_with().id, "");
        assert!(!s.has("The server it goes with") && s.store().get_server_rows().row_count() == 0);
    }
}

/// Next to each other in a search too, and still two apps.
#[test]
fn a_search_shows_both() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.search(&s.ui, "reel");
    let found: Vec<String> = s.store().get_results().iter().map(|card| card.name.to_string()).collect();
    let at = found.iter().position(|name| name == "Reel").unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(found.get(at + 1).map(String::as_str), Some("Reel Server"), "{found:?}");
}

/// All of it with the remote alone: the tab, a folder, the account on the keyboard, and
/// the switch.
#[test]
fn a_tv_does_all_of_it_with_the_remote() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-tv", Shell::Tv, &place);
    s.press(Key::DownArrow);
    press_until(&s, Key::RightArrow, |s| s.has("Films and series"));
    assert!(s.has("Home server"));
    s.press(Key::DownArrow);
    assert_eq!(s.focused().as_deref(), Some("The computer it runs on"));
    s.press(Key::DownArrow);
    assert_eq!(s.focused().as_deref(), Some("Films and series"));
    s.press(Key::Return);
    assert_eq!(s.focused().as_deref(), Some("Use this folder"), "the remote is on the first of the folders");
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_server().at, "/home/sam/Videos/Films");
    s.press(Key::Return);
    assert_eq!(note(&s, "folder:video"), "/home/sam/Videos/Films");
    install(&s);
    // The account: a name, then a password that is not shown.
    assert_eq!(keys(&s)[0], "owner");
    press_until(&s, Key::UpArrow, |s| s.focused().as_deref() == Some("Make your account"));
    s.press(Key::Return);
    type_there(&s, "sam", false);
    type_there(&s, "long enough", true);
    assert_eq!(s.store().get_osk_target(), 0);
    assert_eq!(keys(&s)[0], "share", "{}", s.store().get_server().status);
    press_until(&s, Key::UpArrow, |s| s.focused().as_deref() == Some("Other devices at home"));
    s.press(Key::Return);
    assert!(s.has("http://192.168.1.20:8096"));
    // Down past the last switch is the app that goes with it.
    press_until(&s, Key::DownArrow, |s| s.focused().as_deref() == Some("Reel"));
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, "flathub:org.reelstudio.Reel");
}

const SUNSHINE_ID: &str = "flathub:dev.lizardbyte.app.Sunshine";

/// A store on a computer whose Sunshine is `sun`, on Sunshine's page.
#[cfg(unix)]
fn on_sunshines_page(shell: Shell, sun: &Arc<sunshine::Pretend>) -> Session {
    SUNSHINE.with(|given| *given.borrow_mut() = Some(sun.clone() as Arc<dyn sunshine::Host>));
    let s = start_with("linux-x64-debian", shell, SEED);
    SUNSHINE.with(|given| *given.borrow_mut() = None);
    fake_flatpak(&s);
    s.app.open(&s.ui, SUNSHINE_ID);
    assert_eq!(s.store().get_app().name, "Sunshine");
    s
}

/// It is running with an account of its own as soon as it is installed, and a device is let
/// in by the digits it shows, without its page in the browser.
#[test]
#[cfg(unix)]
fn sunshine_is_ready_once_installed_and_lets_a_device_in() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let sun = Arc::new(sunshine::Pretend::default());
        let s = on_sunshines_page(shell, &sun);
        assert_eq!(s.store().get_goes_with().name, "Moonlight", "{shell:?}");
        assert!(keys(&s).is_empty() && sun.state() == sunshine::State::Off, "nothing before it is installed");
        install(&s);
        assert!(sun.state() == sunshine::State::Ready, "{}", s.store().get_server().status);
        assert_eq!(keys(&s), ["let:tv", "turn", "page"], "{shell:?}");
        assert!(s.has("Living room TV wants to play here"));

        // Not its digits: said, asked for again, and nobody is in.
        s.app.press_server(&s.ui, "let:tv");
        answer(&s, &["9999"]);
        assert_eq!(s.store().get_server().tone, 3);
        assert!(!s.store().get_server().form.is_empty(), "to be typed again there");
        answer(&s, &["04 12"]);
        assert_eq!(s.store().get_server().status, "Running. Let in so far: Living room TV");
        assert_eq!(keys(&s), ["look", "out:tv", "turn", "page"]);

        // Its own page opens in the browser, and what to sign in there with is shown.
        s.app.press_server(&s.ui, "page");
        assert!(note(&s, "page").starts_with("Sign in there as "), "{}", note(&s, "page"));
        // Left and come back to, the password is not there for whoever comes next.
        s.app.close_details(&s.ui);
        s.app.open(&s.ui, SUNSHINE_ID);
        assert!(!note(&s, "page").contains("password"), "{}", note(&s, "page"));
        s.app.press_server(&s.ui, "page");
        assert_eq!(s.opened.lock().unwrap().last().unwrap(), &PathBuf::from("https://localhost:47990"));
        assert!(note(&s, "page").starts_with("Sign in there as "), "{}", note(&s, "page"));

        // Stopped and started again.
        s.app.press_server(&s.ui, "turn");
        assert_eq!((keys(&s), s.store().get_server().status.as_str()), (vec!["set-up".to_string()], "Stopped"));
        s.app.press_server(&s.ui, "set-up");
        assert_eq!(s.store().get_server().tone, 1, "with the account it had");

        // Removed, it does not stay behind in what starts with the computer.
        s.app.remove_from_library(&s.ui, SUNSHINE_ID);
        assert!(sun.state() == sunshine::State::Off, "{shell:?}");
        assert!(s.saved().library.is_empty(), "{shell:?}");
        assert!(s.store().get_server_rows().row_count() == 0, "{shell:?}");
    }
}

/// Where someone made its account before, that one is asked for: it is never replaced.
#[test]
#[cfg(unix)]
fn sunshine_with_an_account_already_asks_for_it() {
    let owner = sunshine::Owner { name: "sam".into(), password: "mine alone".into() };
    let s = on_sunshines_page(Shell::Desktop, &Arc::new(sunshine::Pretend::owned_by(owner)));
    install(&s);
    assert_eq!(keys(&s)[0], "sign-in");
    s.app.press_server(&s.ui, "sign-in");
    answer(&s, &["sam", "a guess"]);
    assert_eq!((s.store().get_server().tone, keys(&s)[0].as_str()), (3, "sign-in"));
    answer(&s, &["sam", "mine alone"]);
    assert_eq!((s.store().get_server().tone, keys(&s)[0].as_str()), (1, "let:tv"), "{}", s.store().get_server().status);
}

/// A TV opens a server's page in Crumpet Browser. Nobody is sent to get it: it comes along
/// with the server, and where it is gone later, Open brings it back first.
#[test]
fn a_tv_gets_what_opens_it_along_with_it() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-tv", Shell::Tv, &place);
    assert!(s.store().get_warning().contains("installs it along with this"), "{}", s.store().get_warning());
    install(&s);
    let browser = s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage");
    assert!(browser.is_file(), "it was fetched with the server");
    assert!(s.store().get_can_open());
    s.app.remove_from_library(&s.ui, "github:OnCrumpet/Crumpet-Browser");
    assert!(!browser.exists());
    s.app.open(&s.ui, "server:reel");
    assert!(s.store().get_can_open(), "Open stays");
    // Installing asks for the PIN here, so this does too.
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_set_pin_for_installs(true);
    if s.store().get_gate() == 2 {
        s.store().invoke_gate_pin("2468".into());
    }
    s.app.launch(&s.ui);
    assert_eq!(s.store().get_gate(), 2, "the PIN first");
    assert!(!browser.exists());
    s.store().invoke_gate_pin("2468".into());
    assert!(browser.is_file(), "and brings back what it opens in");
    let opened = s.web_opened.lock().unwrap().last().cloned().expect("its page was opened");
    assert!(opened.1.contains("--url=http://"), "{opened:?}");
}

fn installed(place: &Pretend) -> crumpet_fetch_install::servers::Installed {
    place.find("reel").unwrap().expect("it is there").installed
}

/// The page of a server on another computer, that the person added, with its owner made.
fn on_the_cellar_s(home: &Arc<PretendHome>, shell: Shell) -> (Session, Arc<Pretend>) {
    let s = with_a_home("linux-x64-arch", shell, home, SEED);
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "computer");
    answer(&s, &["cellar.local", "sam", "let me in"]);
    install(&s);
    s.app.press_server(&s.ui, "owner");
    answer(&s, &["sam", "long enough"]);
    (s, home.at("cellar.local"))
}

/// Version 5.1 of it is here already, from before this start.
fn with_an_older_one() -> Arc<Pretend> {
    let place = Arc::new(Pretend::default());
    let mut older = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap()).servers().remove(0);
    older.version = "5.1".into();
    older.parts[0].digest = format!("sha256:{}", "51".repeat(32));
    place.install(&older, &Default::default(), &mut |_| true).unwrap();
    place
}

/// Switched off, and the password wanted for the firewall: off it stays once that is given.
#[test]
fn a_password_in_between_does_not_turn_the_switch_round() {
    let home = Arc::new(PretendHome::default());
    let (s, there) = on_the_cellar_s(&home, Shell::Desktop);
    s.app.press_server(&s.ui, "share");
    assert!(installed(&there).shared);
    there.wants_password();
    s.app.press_server(&s.ui, "share");
    assert!(!installed(&there).shared && s.has("Your password on cellar"), "{:?}", s.store().get_server());
    answer(&s, &["let me in"]);
    assert!(!installed(&there).shared, "off, as was asked");
    assert_eq!((s.store().get_server().form.as_str(), s.store().get_server().tone), ("", 1));
    // Put away and pressed again, it is asked for again.
    there.wants_password();
    s.app.press_server(&s.ui, "share");
    s.app.press_server(&s.ui, "away");
    assert!(!s.has("Your password on cellar"));
    there.wants_password();
    s.app.press_server(&s.ui, "share");
    assert!(s.has("Your password on cellar"));
}

/// A computer that is gone for good is not in the way for ever: its app leaves the Library,
/// and it leaves the list, with the word that its key is still there.
#[test]
fn a_computer_that_is_gone_can_be_let_go() {
    let home = Arc::new(PretendHome::default());
    let (s, there) = on_the_cellar_s(&home, Shell::Mobile);
    there.away(true);
    s.app.open(&s.ui, "server:reel");
    assert_eq!(keys(&s)[..2], ["look", "gone"], "{}", s.store().get_server().status);
    s.app.press_server(&s.ui, "gone");
    assert!(s.saved().library.is_empty());
    assert_eq!(keys(&s)[0], "where");
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "forget:cellar.local");
    assert!(s.saved().settings.computers.is_empty());
    let said = s.store().get_server();
    assert!(said.tone == 3 && said.status.contains("still has this device's key"), "{}", said.status);
    assert_eq!(note(&s, "where"), "This computer");
    // Nothing was done there: with its power back, the app still runs.
    there.away(false);
    assert!(installed(&there).folders.contains_key("video"));
}

/// Opened while its computer does not answer: that is what is said, and nothing is started.
#[test]
fn open_says_when_its_computer_does_not_answer() {
    let home = Arc::new(PretendHome::default());
    let (s, there) = on_the_cellar_s(&home, Shell::Desktop);
    let started = || (s.opened.lock().unwrap().len(), s.web_opened.lock().unwrap().len());
    let before = started();
    there.away(true);
    s.app.launch(&s.ui);
    assert!(s.store().get_toast().contains("doesn't answer"), "{}", s.store().get_toast());
    assert_eq!(started(), before);
    there.away(false);
    // Its address is plain http, as every address at home is: opened all the same, where there
    // is only the person's usual browser (which is given no plain http from anywhere else).
    s.app.launch(&s.ui);
    let opened = s.opened.lock().unwrap().last().cloned();
    assert_eq!(opened, Some(PathBuf::from("http://127.0.0.1:8096")), "{}", s.store().get_toast());
}

/// What went wrong while its page was not open is said when it is, until that was read.
#[test]
fn what_went_wrong_at_the_start_is_there_to_be_read() {
    let place = with_an_older_one();
    let app = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap()).servers().remove(0);
    place.update(&app, &mut |_| true).unwrap();
    place.cut_off("reel");
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    let said = "The new version didn't start, so the one before runs again.";
    assert_eq!((s.store().get_server().status.as_str(), installed(&place).app.version.as_str()), (said, "5.1"));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.app.open(&s.ui, "server:reel");
    assert_eq!(s.store().get_server().status, "Running");
}

/// A question about a server, asked while updates wait for a download that is going: they go
/// on when that is done, whatever the answer is, and before there is one.
#[test]
fn a_question_about_a_server_does_not_hold_the_updates_up() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0"},
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.0.0"}]}"#;
    for yes in [true, false] {
        PLACE.with(|given| *given.borrow_mut() = Some(with_an_older_one() as Arc<dyn Place>));
        let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
        PLACE.with(|given| *given.borrow_mut() = None);
        s.app.open(&s.ui, "server:reel");
        install(&s);
        s.app.check_updates(&s.ui, false);
        s.app.hold_download(&s.ui, Some(("github:lumen-labs/lumen".into(), "Lumen".into())));
        s.app.update_all(&s.ui);
        s.app.press_server(&s.ui, "back");
        assert_eq!(s.store().get_gate_title(), "Go back to version 5.1?");
        s.app.hold_download(&s.ui, None);
        s.store().invoke_gate_answer(yes);
        assert_ne!(s.store().get_toast(), "The other updates wait in your Library.");
        let version = |id: &str| s.saved().shared.library.iter().find(|app| app.id == id).unwrap().version.clone();
        assert_eq!(version("github:kestrel-sh/kestrel"), "v1.21.0", "{yes}");
        assert_eq!(version("github:tidewave/tidewave"), "v3.4.0", "{yes}");
        assert_eq!(version("server:reel"), if yes { "5.1" } else { "5.2" });
    }
}

/// What went wrong is said until something else is done, and not for ever.
#[test]
fn what_went_wrong_is_not_said_once_all_is_well() {
    let home = Arc::new(PretendHome::default());
    let s = with_a_home("linux-x64-arch", Shell::Desktop, &home, SEED);
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "computer");
    answer(&s, &["cellar.local", "sam", "wrong"]);
    assert_eq!(s.store().get_server().tone, 3);
    s.app.press_server(&s.ui, "stop");
    assert_eq!(s.store().get_server().tone, 0, "{}", s.store().get_server().status);
    // And with an install right after it.
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "computer");
    answer(&s, &["cellar.local", "sam", "wrong"]);
    install(&s);
    assert_eq!((s.store().get_server().status.as_str(), s.store().get_server().tone), ("Running", 1));
    s.app.press_server(&s.ui, "stop");
    assert!(s.store().get_server_rows().iter().all(|row| row.enabled || row.key == "share"), "{:?}", keys(&s));
}

/// A computer that is on the list already is not signed in to as if it was new.
#[test]
fn a_computer_is_added_once() {
    let home = Arc::new(PretendHome::default());
    let (s, _) = on_the_cellar_s(&home, Shell::Desktop);
    s.app.remove_from_library(&s.ui, "server:reel");
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "computer");
    answer(&s, &["cellar.local ", "eve", "let me in"]);
    assert!(s.store().get_server().status.contains("on your list already"), "{}", s.store().get_server().status);
    assert_eq!(s.saved().settings.computers.iter().map(|one| one.user.clone()).collect::<Vec<_>>(), ["sam"]);
}

/// Sharing asks whether the app has its owner then, and does not go by what the page knew.
#[test]
fn an_app_that_lost_its_owner_is_not_opened_to_the_home() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    s.app.press_server(&s.ui, "owner");
    answer(&s, &["sam", "long enough"]);
    place.loses_owner("reel");
    s.app.press_server(&s.ui, "share");
    assert!(!installed(&place).shared);
    assert!(s.store().get_server().status.contains("Make your account first"), "{}", s.store().get_server().status);
}

fn a_pin_for_installs(s: &Session) {
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_set_pin_for_installs(true);
    if s.store().get_gate() == 2 {
        s.store().invoke_gate_pin("2468".into());
    }
    assert!(s.store().get_pin_for_installs());
}

/// A yes to going back or to deleting is about that, and says nothing of the person's age.
/// Where installing asks for the PIN, both ask for it first, and so does the switch.
#[test]
fn going_back_and_deleting_are_asked_for_what_they_are() {
    let place = with_an_older_one();
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    s.app.press_server(&s.ui, "back");
    s.store().invoke_gate_answer(true);
    assert_eq!(installed(&place).app.version, "5.1");
    assert!(!s.saved().settings.adult_confirmed);
    install(&s);
    a_pin_for_installs(&s);
    let pin = |digits: &str| s.store().invoke_gate_pin(digits.into());
    s.app.press_server(&s.ui, "turn");
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_answer(true);
    assert!(!installed(&place).off, "a yes is not the PIN");
    s.app.press_server(&s.ui, "back");
    pin("1357");
    assert_eq!((s.store().get_gate(), installed(&place).app.version.as_str()), (2, "5.2"));
    pin("2468");
    assert_eq!(s.store().get_gate_title(), "Go back to version 5.1?", "then the question");
    s.store().invoke_gate_answer(true);
    assert_eq!(installed(&place).app.version, "5.1");
    s.app.remove_from_library(&s.ui, "server:reel");
    pin("2468");
    s.app.open(&s.ui, "server:reel");
    s.app.press_server(&s.ui, "data");
    assert!(s.store().get_gate() == 2 && place.kept("reel").unwrap());
    pin("2468");
    s.store().invoke_gate_answer(true);
    assert!(!place.kept("reel").unwrap() && !s.saved().settings.adult_confirmed);
}

/// Asked to delete what an app left here, and set up here again from elsewhere before the
/// yes: the app that runs is not what was meant.
#[test]
fn deleting_what_was_left_never_takes_an_app_that_runs() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    s.app.remove_from_library(&s.ui, "server:reel");
    s.app.press_server(&s.ui, "data");
    assert_eq!(s.store().get_gate_title(), "Delete what it kept?");
    let app = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap()).servers().remove(0);
    place.install(&app, &Default::default(), &mut |_| true).unwrap();
    s.store().invoke_gate_answer(true);
    assert!(place.find("reel").unwrap().is_some());
}

/// The question names the computer, and a yes that comes when the app is to be on another one
/// by then does nothing to either.
#[test]
fn a_yes_is_for_the_computer_the_question_was_about() {
    let home = Arc::new(PretendHome::default());
    // (What it left on this computer, from another time.)
    let here = with_an_older_one();
    here.remove("reel", false).unwrap();
    PLACE.with(|given| *given.borrow_mut() = Some(here.clone() as Arc<dyn Place>));
    let (s, there) = on_the_cellar_s(&home, Shell::Desktop);
    PLACE.with(|given| *given.borrow_mut() = None);
    s.app.remove_from_library(&s.ui, "server:reel");
    s.app.press_server(&s.ui, "data");
    assert!(s.store().get_gate_text().contains("This is on cellar."), "{}", s.store().get_gate_text());
    // (Chosen meanwhile, as finding it elsewhere does.)
    s.app.press_server(&s.ui, "where");
    s.app.press_server(&s.ui, "at:");
    s.store().invoke_gate_answer(true);
    assert!(there.kept("reel").unwrap(), "what is there was not touched");
    assert!(here.kept("reel").unwrap(), "nor what is here");
}

/// An update of an app the person stopped leaves it so, and says no more than that.
#[test]
fn an_update_of_a_stopped_app_does_not_say_that_it_runs() {
    let place = with_an_older_one();
    place.turn("reel", false, &mut |_| true).unwrap();
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    assert_eq!(s.store().get_install_message(), "Reel Server is up to date.");
    assert_eq!(s.store().get_server().status, "Stopped");
}

/// The rows are changed in their place: made anew, they would take the keyboard's focus with
/// them, every few seconds on Sunshine's page.
#[test]
fn a_look_leaves_the_rows_in_their_place() {
    let place = Arc::new(Pretend::default());
    let s = on_its_page("linux-x64-arch", Shell::Desktop, &place);
    install(&s);
    let rows = s.store().get_server_rows();
    s.app.press_server(&s.ui, "look");
    assert!(s.store().get_server_rows() == rows);
    s.app.press_server(&s.ui, "turn");
    assert!(s.store().get_server_rows() == rows, "also when one of them changes");
}

const MOONLIGHT_ID: &str = "flathub:com.moonlight_stream.Moonlight";

/// A store on a device whose other computers are `others`.
#[cfg(unix)]
fn with_others(shell: Shell, others: &Arc<others::Pretend>) -> Session {
    OTHERS.with(|given| *given.borrow_mut() = Some(others.clone() as Arc<dyn others::Others>));
    let s = start_with("linux-x64-debian", shell, SEED);
    OTHERS.with(|given| *given.borrow_mut() = None);
    s
}

/// Another computer is added, lets this device in, and its apps open here: all of it on
/// Moonlight's page, without Moonlight's own window.
#[test]
#[cfg(unix)]
fn another_computers_apps_are_opened_from_moonlights_page() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let others = Arc::new(others::Pretend::default());
        let s = with_others(shell, &others);
        s.store().invoke_open_sharing(false);
        assert_eq!(s.store().get_app().id, MOONLIGHT_ID, "{shell:?}");
        assert!(s.has("Your other computers"), "{shell:?}");
        assert_eq!(keys(&s), ["add:study-0001", "look", "type"], "{shell:?}");
        s.app.press_server(&s.ui, "add:study-0001");
        assert_eq!(
            keys(&s),
            ["pc:study-0001", "look", "type", "forget:study-0001"],
            "{}",
            s.store().get_server().status
        );
        assert_eq!(note(&s, "pc:study-0001"), "It doesn't know this device yet.");

        // Let in: its apps are shown when asked for, and hidden again.
        s.app.press_server(&s.ui, "pc:study-0001");
        assert_eq!(
            note(&s, "pc:study-0001"),
            "LibreOffice Writer, Marquee, Lumen…",
            "{}",
            s.store().get_server().status
        );
        s.app.press_server(&s.ui, "pc:study-0001");
        assert_eq!(keys(&s)[1..5], ["app:0", "app:1", "app:2", "app:3"]);
        s.app.press_server(&s.ui, "app:0");
        assert_eq!(others.played(), ["LibreOffice Writer from Study PC"], "{shell:?}");

        // Left and come back to, no list is open for whoever comes next.
        s.app.close_details(&s.ui);
        s.app.open(&s.ui, MOONLIGHT_ID);
        assert_eq!(keys(&s)[1], "look", "{shell:?}");

        // Removed with a second press.
        s.app.press_server(&s.ui, "forget:study-0001");
        assert!(keys(&s).contains(&"pc:study-0001".to_string()));
        s.app.press_server(&s.ui, "forget:study-0001");
        assert_eq!(keys(&s), ["add:study-0001", "look", "type"], "{shell:?}");

        // By its address, where it isn't found by itself.
        s.app.press_server(&s.ui, "type");
        answer(&s, &["not an address!"]);
        assert_eq!(s.store().get_server().tone, 3);
        answer(&s, &["192.168.1.9"]);
        assert_eq!(keys(&s)[0], "pc:study-0001", "{}", s.store().get_server().status);
    }
}

/// The digits to type there are on the screen for as long as the other computer waits for
/// them, and one can stop waiting.
#[test]
#[cfg(unix)]
fn the_digits_for_another_computer_stay_until_it_lets_this_device_in() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let others = Arc::new(others::Pretend::strict());
        let s = with_others(shell, &others);
        s.app.open(&s.ui, MOONLIGHT_ID);
        s.app.press_server(&s.ui, "add:study-0001");
        s.app.press_server(&s.ui, "pc:study-0001");
        let says = || s.store().get_server().status.to_string();
        let digits = others.digits().expect("asked to be let in");
        assert!(says().contains(&digits) && s.store().get_server().busy, "{shell:?}: {}", says());
        // (A TV has it behind the page's own tab.)
        assert!(shell == Shell::Tv || s.has(&says()), "{shell:?}: seen on the page");

        s.app.press_server(&s.ui, "stop");
        assert!(!says().contains(&digits) && !s.store().get_server().busy, "{shell:?}: {}", says());
        s.app.press_server(&s.ui, "pc:study-0001");
        let digits = others.digits().unwrap();
        assert!(says().contains(&digits), "{shell:?}: {}", says());
        others.type_them();
        s.app.close_details(&s.ui);
        s.app.open(&s.ui, MOONLIGHT_ID);
        assert!(!says().contains(&digits) && !s.store().get_server().busy, "{shell:?}: {}", says());
        assert_eq!(note(&s, "pc:study-0001"), "LibreOffice Writer, Marquee, Lumen…", "{shell:?}");
    }
}

/// On Android nobody here knows what a computer has, and Moonlight is opened at its list.
#[test]
#[cfg(unix)]
fn where_moonlight_cannot_be_asked_it_shows_the_apps_itself() {
    let others = Arc::new(others::Pretend::without_lists());
    let s = with_others(Shell::Mobile, &others);
    s.app.open(&s.ui, MOONLIGHT_ID);
    assert_eq!(
        note(&s, "pc:study-0001"),
        "Opens its apps in Moonlight. Choose the computer there once first, to be let in."
    );
    s.app.press_server(&s.ui, "pc:study-0001");
    assert_eq!(others.played(), [" from Study PC"]);
    s.app.open(&s.ui, "github:marquee-tv/marquee");
    assert!(keys(&s).is_empty());
}

/// An app that another computer has offers to be opened from there, here or not; one that it
/// hasn't says nothing of it.
#[test]
#[cfg(unix)]
fn an_app_of_another_computer_is_opened_from_its_own_page() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let others = Arc::new(others::Pretend::with_study());
        let s = with_others(shell, &others);
        s.app.open(&s.ui, "github:marquee-tv/marquee");
        assert_eq!(keys(&s), ["from:study-0001"], "{shell:?}");
        assert_eq!(note(&s, "from:study-0001"), "It runs on Study PC and is shown here.");
        assert!(s.has("On your other computers"), "{shell:?}");
        s.app.press_server(&s.ui, "from:study-0001");
        assert_eq!(others.played(), ["Marquee from Study PC"], "{shell:?}");
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(keys(&s).is_empty() && !s.store().get_server().shown, "{shell:?}");
    }
    // Without Moonlight here, nothing is promised.
    let s = with_others(Shell::Desktop, &Arc::new(others::Pretend::without_moonlight()));
    s.app.open(&s.ui, "github:marquee-tv/marquee");
    assert!(keys(&s).is_empty());
    s.app.open(&s.ui, MOONLIGHT_ID);
    assert!(keys(&s).is_empty() && !s.store().get_server().shown);
}

/// The ratings of another computer's apps aren't known, so Family mode asks for the PIN.
#[test]
#[cfg(unix)]
fn family_mode_asks_before_another_computers_apps_are_shown() {
    let others = Arc::new(others::Pretend::with_study());
    let s = with_others(Shell::Desktop, &others);
    s.store().invoke_set_family_mode(true);
    s.app.open(&s.ui, MOONLIGHT_ID);
    assert!(!note(&s, "pc:study-0001").contains("LibreOffice"), "{}", note(&s, "pc:study-0001"));
    s.app.press_server(&s.ui, "pc:study-0001");
    assert_eq!((s.store().get_gate(), s.store().get_server().tone), (0, 3), "no PIN to ask for");
    assert!(!keys(&s).contains(&"app:0".to_string()));
    s.app.close_details(&s.ui);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.app.open(&s.ui, MOONLIGHT_ID);
    s.app.press_server(&s.ui, "pc:study-0001");
    assert_eq!(s.store().get_gate(), 2);
    assert!(!keys(&s).contains(&"app:0".to_string()));
    s.store().invoke_gate_pin("2468".into());
    assert!(keys(&s).contains(&"app:0".to_string()), "{:?}", keys(&s));
    s.app.press_server(&s.ui, "pc:study-0001");
    assert!(s.store().get_gate() == 0 && !keys(&s).contains(&"app:0".to_string()), "hidden without asking");
}

/// A device that was let in can be sent away again, with a second press.
#[test]
#[cfg(unix)]
fn a_device_that_sunshine_let_in_is_removed() {
    let sun = Arc::new(sunshine::Pretend::default());
    let s = on_sunshines_page(Shell::Desktop, &sun);
    install(&s);
    s.app.press_server(&s.ui, "let:tv");
    answer(&s, &["0412"]);
    let out = keys(&s).into_iter().find(|key| key.starts_with("out:")).expect("a way to remove it");
    s.app.press_server(&s.ui, &out);
    assert!(keys(&s).contains(&out), "asked first");
    s.app.press_server(&s.ui, &out);
    assert!(!keys(&s).contains(&out), "{}", s.store().get_server().status);
}

/// "Your devices" in Settings leads to both pages, with a remote too.
#[test]
#[cfg(unix)]
fn settings_lead_to_both_sides() {
    // (Which of the two it is depends on the graphics card of the computer that runs this.)
    let sends = |s: &Session| ["Sunshine", "Moonshine"].contains(&s.store().get_app().name.as_str());
    let (send, open) = ("Let my other devices use this computer", "Open apps from another computer");
    for (name, other) in [(open, false), (send, true)] {
        let s = with_others(Shell::Desktop, &Arc::new(others::Pretend::default()));
        s.store().set_page(3);
        s.click(name);
        let tv = with_others(Shell::Tv, &Arc::new(others::Pretend::default()));
        tv.tv_tab("Settings");
        tv.tv_down_to(name);
        tv.press(Key::Return);
        for s in [&s, &tv] {
            let id = s.store().get_app().id;
            assert!(if other { sends(s) } else { id == MOONLIGHT_ID }, "{name}: {id}");
        }
    }
}

/// A store on a computer with Moonshine, at its page.
#[cfg(unix)]
fn on_moonshines_page(shell: Shell, moon: &Arc<sunshine::Pretend>) -> Session {
    MOONSHINE.with(|given| *given.borrow_mut() = Some(moon.clone() as Arc<dyn sunshine::Host>));
    let s = start_with("linux-x64-debian", shell, SEED);
    MOONSHINE.with(|given| *given.borrow_mut() = None);
    fake_flatpak(&s);
    s.app.open(&s.ui, "github:hgaiser/moonshine");
    s
}

/// Moonshine is set up by being installed, without an account; a device can ask to be let in
/// only after "Add a device", and not any more once one was let in or the page is left.
#[test]
#[cfg(unix)]
fn moonshine_lets_devices_ask_only_while_one_is_added() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let moon = Arc::new(sunshine::Pretend::without_owner());
        let open = || moon.is_open().unwrap();
        let s = on_moonshines_page(shell, &moon);
        assert!(keys(&s).is_empty(), "nothing before it is installed");
        install(&s);
        assert!(moon.state() == sunshine::State::Ready, "{}", s.store().get_server().status);
        assert!(!open() && keys(&s).contains(&"open".to_string()), "{:?}", keys(&s));
        s.app.press_server(&s.ui, "open");
        assert!(open(), "{shell:?}");
        s.app.close_details(&s.ui);
        assert!(!open(), "{shell:?}");

        // A guest lets themselves in meanwhile, and the person's TV is let in from here.
        s.app.open(&s.ui, "github:hgaiser/moonshine");
        s.app.press_server(&s.ui, "open");
        s.app.press_server(&s.ui, "let:tv");
        assert!(note(&s, "let:tv").ends_with("Its address is 192.168.1.8."), "{}", note(&s, "let:tv"));
        answer(&s, &["0412"]);
        assert!(!open() && keys(&s).contains(&"open".to_string()), "{:?}", keys(&s));
        s.app.press_server(&s.ui, "open");
        moon.let_itself_in();
        s.app.close_details(&s.ui);
        s.app.open(&s.ui, "github:hgaiser/moonshine");
        assert_eq!(note(&s, "out:tv"), "It can open this computer's apps.");
        assert_eq!(
            note(&s, "out:guest"),
            "It may not be one that you let in from this page. Remove it if you don't know it."
        );
    }
}

/// Whoever opened it, and whatever went wrong with closing it: the page does not say that
/// nobody can ask while they can, and it is closed as soon as that works.
#[test]
#[cfg(unix)]
fn moonshine_left_open_is_closed_or_said_to_be_open() {
    let moon = Arc::new(sunshine::Pretend::without_owner());
    let s = on_moonshines_page(Shell::Desktop, &moon);
    install(&s);
    moon.open(true).unwrap();
    s.app.press_server(&s.ui, "look");
    assert!(!moon.is_open().unwrap());
    s.app.press_server(&s.ui, "open");
    moon.jam(true);
    s.app.close_details(&s.ui);
    assert!(moon.is_open().unwrap());
    s.app.open(&s.ui, "github:hgaiser/moonshine");
    let server = s.store().get_server();
    assert!(server.tone == 3 && server.status.contains("can still ask"), "{}", server.status);
    moon.jam(false);
    s.app.press_server(&s.ui, "look");
    assert!(!moon.is_open().unwrap() && s.store().get_server().tone != 3);
}
