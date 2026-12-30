//! What an app needs first is put in by one press, and the app follows by itself.

use super::*;
use std::os::unix::fs::PermissionsExt;

const GAME: &str = "launcher:battle-net/copper-tides";
const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];

/// What asks for the password and runs the package manager: it notes what it was asked,
/// then does `then`.
fn when_a_package_is_installed(s: &Session, then: &str) {
    let log = s.dirs.elevate.with_extension("log");
    std::fs::write(&s.dirs.elevate, format!("#!/bin/sh\necho \"$@\" >> '{}'\n{then}\n", log.display())).unwrap();
    std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn asked_of_the_system(s: &Session) -> String {
    std::fs::read_to_string(s.dirs.elevate.with_extension("log")).unwrap_or_default()
}

/// The words that put a launcher where Proton keeps its programs. Started, it notes it.
fn sets_up_the_launcher(s: &Session) -> String {
    let own = s.dirs.applications.join("Windows").join("somewhere-setup");
    let here = own.join("prefix/drive_c/Program Files (x86)/Battle.net");
    format!(
        "mkdir -p '{0}' && echo MZ > '{0}/Battle.net.exe'\n\
         printf '#!/bin/sh\\ntouch {1}\\n' > '{2}/run'\nchmod 755 '{2}/run'",
        here.display(),
        started(s).display(),
        own.display()
    )
}

fn started(s: &Session) -> PathBuf {
    s.dirs.cache.join("the-launcher-was-started")
}

fn is_started(s: &Session) -> bool {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !started(s).exists() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    started(s).exists()
}

fn known_of(s: &Session) -> Vec<(String, String)> {
    s.store().get_glance_all().iter().map(|c| (c.title.to_string(), c.note.to_string())).collect()
}

/// A game played through its maker's launcher, which is not here: one press puts the
/// launcher in and opens the game in it. Nothing is left to the person.
#[test]
fn one_press_installs_the_launcher_and_then_the_game() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+windows", shell);
        s.app.stand_in("Marlin Launcher", "apt:pinecone");
        when_a_package_is_installed(&s, &sets_up_the_launcher(&s));
        s.app.open(&s.ui, GAME);
        assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "Install with Marlin Launcher", "{shell:?}");
        let known = known_of(&s);
        assert!(known.contains(&("Needs Marlin Launcher".into(), "This installs it first".into())), "{known:?}");

        s.store().invoke_install(0);
        assert!(asked_of_the_system(&s).contains("pinecone"), "{shell:?}: the launcher goes in");
        assert!(is_started(&s), "{shell:?}: and is opened on the game");
        let store = s.store();
        assert_eq!(store.get_app().id, GAME, "{shell:?}: the page stays");
        assert_eq!(store.get_install_problem().summary, "", "{shell:?}");
        assert!(store.get_install_message().starts_with("Marlin Launcher is opening."), "{shell:?}");
        assert!(!store.get_helper_going(), "{shell:?}: nothing is on its way any more");
        // It is here now: the page says so when it is opened next.
        s.app.open(&s.ui, GAME);
        assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "Open in Marlin Launcher", "{shell:?}");
    }
}

/// Where the launcher cannot be put in, the game's page says so, with the reason, and
/// "Try again" starts the whole of it over. Never with something to go and install.
#[test]
fn a_launcher_that_cannot_be_installed_is_said_on_the_games_page() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+windows", shell);
        s.app.stand_in("Marlin Launcher", "apt:pinecone");
        when_a_package_is_installed(&s, "echo 'E: no space left' >&2\nexit 1");
        s.app.open(&s.ui, GAME);
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 3, "{shell:?}");
        let problem = s.store().get_install_problem();
        assert_eq!(problem.summary, "Marlin Launcher could not be installed.", "{shell:?}");
        assert!(!problem.detail.is_empty() && !problem.detail.contains("Install "), "{shell:?}: {}", problem.detail);
        assert!(s.has("Try again"), "{shell:?}");

        when_a_package_is_installed(&s, &sets_up_the_launcher(&s));
        s.store().invoke_install(0);
        assert!(is_started(&s), "{shell:?}: the second press did both");
        assert_eq!(s.store().get_install_problem().summary, "", "{shell:?}");
    }
}

/// A thing is put in once for an install. Where the game still misses it afterwards, that
/// is said, and nothing goes round in circles.
#[test]
fn what_is_still_missing_after_it_was_installed_is_not_installed_again() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    s.app.stand_in("Marlin Launcher", "apt:pinecone");
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    assert_eq!(asked_of_the_system(&s).matches("pinecone").count(), 1);
    assert_eq!(s.store().get_install_problem().summary, "Copper Tides needs Marlin Launcher.");
}

/// No source has it: said as that.
#[test]
fn a_launcher_no_source_has_is_said_to_be_missing() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 3);
    assert_eq!(s.store().get_install_problem().summary, "Marlin Launcher could not be installed.");
}

/// Which of the open page's files is the one that Steam installs.
fn with_steam(s: &Session) -> i32 {
    let verbs: Vec<String> = s.store().get_options().iter().map(|option| option.verb.to_string()).collect();
    let at = verbs.iter().position(|verb| verb == "Install with Steam");
    at.unwrap_or_else(|| panic!("{verbs:?}")) as i32
}

/// A Steam game on a device without Steam.
#[test]
fn one_press_installs_steam_for_a_steam_game() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        s.app.stand_in("Steam", "apt:pinecone");
        s.app.open(&s.ui, "steam:4100020");
        assert!(!s.has("Install Steam"), "{shell:?}: its own button does both");
        // It costs money: its page comes first, on the web, and that needs no Steam.
        s.store().invoke_install(0);
        assert_eq!(asked_of_the_system(&s), "", "{shell:?}");
        s.store().invoke_install(with_steam(&s));
        assert!(asked_of_the_system(&s).contains("pinecone"), "{shell:?}");
        assert_eq!(s.store().get_app().id, "steam:4100020", "{shell:?}: the page stays");
    }
}

/// While another app is being installed, all of it waits its turn; and the PIN is asked
/// once for the whole.
#[test]
fn it_waits_its_turn_behind_another_download() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    s.app.stand_in("Marlin Launcher", "apt:pinecone");
    when_a_package_is_installed(&s, &sets_up_the_launcher(&s));
    s.app.open(&s.ui, GAME);
    s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
    s.store().invoke_install(0);
    assert!(s.store().get_queued());
    assert_eq!(asked_of_the_system(&s), "");
    s.app.hold_download(&s.ui, None);
    assert!(asked_of_the_system(&s).contains("pinecone") && is_started(&s));
}

/// An app that only Flatpak can bring here: its button is Install, which sets Flatpak up
/// and then installs the app.
#[test]
fn one_press_sets_up_flatpak_and_then_installs_the_app() {
    for shell in SHELLS {
        let s = start("linux-x64-arch+no-flatpak", shell);
        std::fs::create_dir_all(s.dirs.flatpak.parent().unwrap()).unwrap();
        let calls = s.dirs.cache.join("flatpak-calls.txt");
        std::fs::create_dir_all(&s.dirs.cache).unwrap();
        std::fs::write(&s.dirs.flatpak, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", calls.display())).unwrap();
        std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
        when_a_package_is_installed(&s, "");
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        assert_eq!(s.store().get_helper_label(), "Install", "{shell:?}: the main button");
        s.store().invoke_install_helper();
        assert!(asked_of_the_system(&s).contains("flatpak"), "{shell:?}: {}", s.store().get_toast());
        let said = std::fs::read_to_string(&calls).unwrap_or_default();
        assert!(said.contains("remote-add") && said.contains("install"), "{shell:?}: {said:?}");
        assert_eq!(s.store().get_app().id, "flathub:io.quillpad.Quillpad", "{shell:?}");
        assert_eq!(s.store().get_unavailable(), "", "{shell:?}");
    }
}

/// Steam comes through Flatpak on an Ubuntu, which may not have that either: one press puts
/// in both, one after the other, and the game's page stays.
#[test]
fn steam_goes_in_after_the_flatpak_it_comes_through() {
    let s = start("linux-x64-debian+no-flatpak", Shell::Desktop);
    s.app.stand_in("Steam", "flathub:io.quillpad.Quillpad");
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    let calls = s.dirs.cache.join("flatpak-calls.txt");
    std::fs::write(&s.dirs.flatpak, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", calls.display())).unwrap();
    std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
    when_a_package_is_installed(&s, "");
    s.app.open(&s.ui, "steam:4100020");
    s.store().invoke_install(with_steam(&s));
    assert!(asked_of_the_system(&s).contains("flatpak"), "{}", s.store().get_install_problem().summary);
    let said = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(said.contains("remote-add") && said.contains("Quillpad"), "{said:?}");
    assert_eq!(s.store().get_app().id, "steam:4100020");
}

/// Flatpak brings Flathub with it, a new source of apps: a PIN guards that here too, asked
/// once, and with a no nothing is put in or left waiting.
#[test]
fn flatpak_that_steam_comes_through_asks_for_the_pin() {
    let s = start("linux-x64-debian+no-flatpak", Shell::Desktop);
    s.app.stand_in("Steam", "flathub:io.quillpad.Quillpad");
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(&s.dirs.flatpak, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
    when_a_package_is_installed(&s, "");
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.app.open(&s.ui, "steam:4100020");
    s.store().invoke_install(with_steam(&s));
    assert_eq!(s.store().get_gate(), 2, "{}", s.store().get_install_problem().summary);
    assert_eq!(asked_of_the_system(&s), "");
    s.store().invoke_gate_answer(false);
    assert_eq!((s.store().get_gate(), s.store().get_install_state()), (0, 0));
    assert!(!s.store().get_helper_going() && asked_of_the_system(&s).is_empty());
    std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
    s.store().invoke_install(with_steam(&s));
    s.store().invoke_gate_pin("2468".into());
    assert_eq!(s.store().get_gate(), 0, "once is enough");
    assert!(asked_of_the_system(&s).contains("flatpak"), "{}", s.store().get_install_problem().summary);
}

/// Two pages wait for the same thing, behind another download. Cancelled on one, the other
/// still gets it, once.
#[test]
fn what_two_pages_need_is_installed_once_and_kept_for_the_one_that_still_wants_it() {
    let s = start("linux-x64-arch+no-flatpak", Shell::Desktop);
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    let calls = s.dirs.cache.join("flatpak-calls.txt");
    std::fs::write(&s.dirs.flatpak, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", calls.display())).unwrap();
    std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
    when_a_package_is_installed(&s, "");
    s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
    for page in ["flathub:io.quillpad.Quillpad", "flathub:org.sundial.Sundial"] {
        s.app.open(&s.ui, page);
        s.store().invoke_install_helper();
        assert!(s.store().get_helper_going() && s.store().get_helper_queued(), "{page}");
    }
    std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
    s.store().invoke_cancel_install();
    assert!(!s.store().get_helper_going(), "cancelled on the page that is open");
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert!(s.store().get_helper_going(), "and still on its way for the other");
    s.app.hold_download(&s.ui, None);
    assert_eq!(asked_of_the_system(&s).lines().count(), 1, "{}", asked_of_the_system(&s));
    let said = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(said.contains("Quillpad") && !said.contains("Sundial"), "{said}");
}

/// Cancelled while it waits, the rest of the queue has its turn all the same.
#[test]
fn what_is_queued_behind_a_cancelled_one_still_goes_on() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    s.app.stand_in("Marlin Launcher", "apt:pinecone");
    when_a_package_is_installed(&s, "");
    s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().invoke_install(0);
    assert!(s.store().get_queued());
    std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
                                                                // Pressed again, the game is taken out of the queue, and what it would need with it.
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    s.app.hold_download(&s.ui, None);
    assert_eq!(asked_of_the_system(&s), "", "nothing is put in for a game nobody waits for");
    assert!(s.saved().library.iter().any(|app| app.id == "github:tidewave/tidewave"));
}

/// The same while it is being installed: Cancel on one page is that page's alone.
#[test]
fn cancelling_one_page_leaves_what_another_needs_being_installed() {
    let s = start("linux-x64-arch+no-flatpak", Shell::Desktop);
    s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
    for page in ["flathub:io.quillpad.Quillpad", "flathub:org.sundial.Sundial"] {
        s.app.open(&s.ui, page);
        s.store().invoke_install_helper();
    }
    // Its turn has come.
    s.app.hold_download(&s.ui, Some(("pacman:flatpak".into(), "Flatpak".into())));
    std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
    s.store().invoke_cancel_install();
    assert_eq!(s.store().get_toast(), "Flatpak is still being installed: it is wanted elsewhere too.");
    assert!(!s.store().get_helper_going());
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert!(s.store().get_helper_going(), "the other still gets it");
}

/// What was asked for by itself is not taken out of the queue with an app that would have
/// needed it too.
#[test]
fn what_was_asked_for_by_itself_stays_when_the_app_that_needs_it_is_cancelled() {
    let s = start("linux-x64-arch+no-flatpak", Shell::Desktop);
    when_a_package_is_installed(&s, "");
    s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
    s.app.open(&s.ui, "pacman:flatpak");
    s.store().invoke_install(0);
    assert!(s.store().get_queued(), "{}", s.store().get_toast());
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.store().invoke_install_helper();
    assert!(s.store().get_helper_going());
    std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
    s.store().invoke_cancel_install();
    assert!(!s.store().get_helper_going());
    s.app.hold_download(&s.ui, None);
    assert!(asked_of_the_system(&s).contains("flatpak"), "it was asked for on its own page");
}

/// Where winget would put it in and this Windows has none, winget goes in before it, behind
/// the PIN as from Settings; with a no, nothing is left waiting.
#[test]
fn winget_goes_in_first_where_it_is_what_installs_the_launcher() {
    init_backend();
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("windows-x64"),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs_in(&temp_root())),
        winget_missing: true,
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    store.invoke_set_pin();
    store.invoke_gate_pin("2468".into());
    store.invoke_gate_pin("2468".into());
    app.stand_in("Marlin Launcher", "winget:Nobody.Nothing");
    app.open(&ui, GAME);
    store.invoke_install(0);
    assert_eq!((store.get_gate(), store.get_gate_title().as_str()), (2, "Enter the PIN to install winget"));
    store.invoke_gate_answer(false);
    assert!(store.get_can_set_up_winget() && !store.get_helper_going());
    store.invoke_install(0);
    store.invoke_gate_pin("2468".into());
    assert!(!store.get_can_set_up_winget(), "winget is here");
    assert_eq!(store.get_install_problem().summary, "Marlin Launcher could not be installed.", "and was asked for it");
}

/// "Sign in on this TV" needs Crumpet Browser. Where installing asks for the PIN, that is asked
/// there and then, and the sign-in goes on: nobody is sent to another page to install it.
#[test]
fn signing_in_on_a_tv_asks_for_the_pin_and_puts_the_browser_in() {
    let s = start("linux-tv", Shell::Tv);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_set_pin_for_installs(true);
    let browser = s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage");
    s.store().set_signin_code("ABCD-1234".into());
    s.store().set_signin_state(2);
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 2, "{}", s.store().get_toast());
    assert!(s.has("Enter the PIN to install Crumpet Browser") && !s.has("Sign-in code ABCD-1234"));
    // Not now: the codes are as they were.
    s.press(Key::Escape);
    assert!(s.store().get_gate() == 0 && s.store().get_signin_state() == 2 && !browser.exists());
    s.press(Key::Return);
    s.store().invoke_gate_pin("2468".into());
    assert!(browser.is_file(), "{}", s.store().get_toast());
    let (program, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert_eq!((program, args.as_str()), (browser, "--url=https://github.com/login/device"));
}

/// The same for the stores whose sign-in is done in Crumpet Browser and handed back: once the
/// PIN is given the browser goes in and the sign-in goes on in it, and no window opens that a
/// remote cannot drive.
#[cfg(target_os = "linux")]
#[test]
fn a_store_sign_in_on_a_tv_waits_for_the_browser_and_the_pin() {
    let at = |s: &Session, store: &str, state: i32| match store {
        "steam" => s.store().set_steam_state(state),
        "gog" => s.store().set_gog_state(state),
        "epic" => s.store().set_epic_state(state),
        _ => s.store().set_amazon_state(state),
    };
    for (store, ended) in [("steam", false), ("gog", false), ("epic", false), ("amazon", false), ("gog", true)] {
        let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true}}"#));
        s.app.stand_in("Crumpet Browser", "github:OnCrumpet/Crumpet-Browser");
        let enter = |pin: &str| s.store().invoke_gate_pin(pin.into());
        s.store().invoke_set_pin();
        enter("2580");
        enter("2580");
        s.store().invoke_set_pin_for_installs(true);
        at(&s, store, 3);
        s.store().invoke_sign_in_here();
        assert_eq!(s.store().get_gate(), 2, "{store}: {}", s.store().get_toast());
        let own_window = s.dirs.config.join(format!("{store}-session"));
        assert!(s.web_opened.lock().unwrap().is_empty() && !own_window.exists(), "{store}");
        if ended {
            at(&s, store, 0);
        }
        enter("2580");
        let asked = s.web_opened.lock().unwrap().iter().any(|(_, args)| args.starts_with("--hand-back="));
        assert_eq!((s.store().get_gate(), asked), (0, !ended), "{store}: {}", s.store().get_toast());
        assert!(!own_window.exists(), "{store}");
    }
}

/// A device where installing asks for no PIN, but new sources of apps do.
fn with_a_pin(s: &Session) {
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
}

/// What goes in first may have licences of its own. They are shown and accepted before it is
/// installed, as from its own page; with a no, nothing is installed or left waiting.
#[test]
fn the_licences_of_what_goes_in_first_are_asked_about() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+windows", shell);
        s.app.stand_in("Marlin Launcher", "github:winspect/winspect");
        s.app.open(&s.ui, GAME);
        s.store().invoke_install(0);
        assert_eq!(
            (s.store().get_gate(), s.store().get_gate_title().as_str()),
            (1, "Licences you accept"),
            "{shell:?}"
        );
        assert!(s.store().get_gate_text().contains("Marlin Launcher"), "{shell:?}: {}", s.store().get_gate_text());
        assert!(s.store().get_gate_links().row_count() > 0, "{shell:?}: there is something to read");
        s.store().invoke_gate_answer(false);
        assert_eq!((s.store().get_gate(), s.store().get_install_state()), (0, 0), "{shell:?}");
        assert!(!s.store().get_helper_going() && s.app.state().shared.accepted.is_empty(), "{shell:?}");

        s.store().invoke_install(0);
        s.store().invoke_gate_answer(true);
        assert_eq!(s.store().get_gate(), 0, "{shell:?}: once is enough");
        assert!(!s.app.state().shared.accepted.is_empty(), "{shell:?}");
        // And it is begun: with the Python that setting it up needs, which this device's
        // sources do not have.
        assert_eq!(s.store().get_install_state(), 3, "{shell:?}");
        assert_eq!(s.store().get_install_problem().summary, "Python could not be installed.", "{shell:?}");
    }
}

/// An archive with no program in it is fetched, and is no launcher: the game says that it could
/// not be installed, and nothing says that all went well.
#[test]
fn an_archive_without_a_program_is_no_launcher() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    s.app.stand_in("Marlin Launcher", "github:kestrel-sh/kestrel");
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_problem().summary, "Marlin Launcher could not be installed.");
    assert_eq!((s.store().get_install_state(), s.store().get_helper_going()), (3, false));
    assert!(!s.store().get_toast().contains("in your library"), "{}", s.store().get_toast());
}

/// It changed hands since it was last installed: said, and asked about, as from its own page.
#[test]
fn what_goes_in_first_and_changed_hands_is_asked_about() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"flathub:io.quillpad.Quillpad","name":"Quillpad",
        "version":"4.1.0","seen":{"publisher":"Somebody Else"}}]}"#;
    let s = start_with("linux-x64-debian+windows", Shell::Desktop, Some(seed));
    let log = fake_flatpak(&s);
    let installed = || std::fs::read_to_string(&log).unwrap_or_default().contains("install");
    s.app.stand_in("Marlin Launcher", "flathub:io.quillpad.Quillpad");
    s.app.open(&s.ui, GAME);
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_gate_yes().as_str()), (1, "Install anyway"));
    assert!(s.store().get_gate_text().contains("Somebody Else"), "{}", s.store().get_gate_text());
    assert_eq!(s.store().get_gate_title(), "Marlin Launcher has changed since you installed it");
    s.store().invoke_gate_answer(false);
    assert!(s.store().get_gate() == 0 && !s.store().get_helper_going() && !installed());
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_gate(), 0, "once is enough");
    assert!(installed());
}

/// GameMode's switch puts GameMode in. It is on once that is here, and off where it could not
/// be had or the PIN was not given.
#[test]
fn a_switch_puts_in_the_program_it_turns_on() {
    for (then, pin) in [("", false), ("exit 1", false), ("", true)] {
        let s = start("linux-x64-debian+windows", Shell::Desktop);
        s.app.stand_in("GameMode", "apt:pinecone");
        when_a_package_is_installed(&s, then);
        if pin {
            with_a_pin(&s);
            s.store().invoke_set_pin_for_installs(true);
        }
        assert!(!s.store().get_windows_gamemode());
        s.store().invoke_set_windows_gamemode(true);
        if pin {
            assert_eq!(s.store().get_gate_title(), "Enter the PIN to install GameMode");
            s.store().invoke_gate_cancel();
            assert!(!s.store().get_windows_gamemode() && asked_of_the_system(&s).is_empty());
            s.store().invoke_set_windows_gamemode(true);
            s.store().invoke_gate_pin("2468".into());
        }
        assert!(asked_of_the_system(&s).contains("pinecone"), "{then:?} {pin}: {}", s.store().get_toast());
        assert_eq!(s.store().get_windows_gamemode(), then.is_empty(), "{then:?} {pin}");
        if !then.is_empty() {
            let said = s.store().get_toast();
            assert!(said.starts_with("GameMode could not be installed."), "{said}");
        }
    }
}

/// A store that needs Flatpak, on a device without: Flatpak brings all of Flathub's apps, so
/// that is asked first, and the question about the store itself comes after it.
#[test]
fn a_flatpak_store_asks_before_it_sets_up_flatpak() {
    let s = start("linux-x64-arch+no-flatpak", Shell::Desktop);
    fake_flatpak(&s);
    when_a_package_is_installed(&s, "");
    let file = s.dirs.downloads.join("harbor.flatpakrepo");
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let demo = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap());
    std::fs::write(&file, demo.http().get(crumpet_fetch::demo::FLATPAK_STORE).unwrap()).unwrap();
    for from in [file.to_string_lossy().to_string(), crumpet_fetch::demo::FLATPAK_STORE.to_string()] {
        s.app.search(&s.ui, &from);
        assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Set up Flatpak?"), "{from}");
        s.store().invoke_gate_answer(false);
        assert!(s.store().get_gate() == 0 && asked_of_the_system(&s).is_empty(), "{from}");
    }
    assert!(!s.app.state().settings.adult_confirmed);
    s.app.search(&s.ui, file.to_string_lossy().as_ref());
    s.store().invoke_gate_answer(true);
    assert!(asked_of_the_system(&s).contains("flatpak"), "{}", s.store().get_toast());
    assert!(!s.app.state().settings.adult_confirmed, "a yes to Flatpak is a yes to nothing else");
    let title = s.store().get_gate_title();
    assert!(s.store().get_gate() == 1 && title.starts_with("Add "), "{title}: {}", s.store().get_toast());
}

/// The PIN was asked for on one app's page, and another page is open by the time it is given:
/// what goes on is the app it was asked for.
#[test]
fn setting_up_flatpak_goes_on_with_the_page_it_was_asked_for_from() {
    let s = start("linux-x64-arch+no-flatpak", Shell::Desktop);
    let log = fake_flatpak(&s);
    when_a_package_is_installed(&s, "");
    with_a_pin(&s);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.store().invoke_install_helper();
    assert_eq!(s.store().get_gate_title(), "Enter the PIN to install Flatpak");
    s.app.open(&s.ui, "flathub:org.sundial.Sundial");
    assert_eq!(s.store().get_gate(), 2, "the question stands");
    s.store().invoke_gate_pin("2468".into());
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(said.contains("Quillpad") && !said.contains("Sundial"), "{said}");
}

/// What the main button says and what can be pressed while something else goes in first, the
/// same in all three layouts.
#[test]
fn the_page_shows_what_goes_in_first_and_cancel_stops_it() {
    for shell in SHELLS {
        let s = start("linux-x64-arch+no-flatpak", shell);
        s.app.hold_download(&s.ui, Some(("github:relay-app/relay".into(), "Relay".into())));
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        s.store().invoke_install_helper();
        assert!(s.has("Queued  ·  waiting its turn"), "{shell:?}");
        // Its turn has come.
        s.app.hold_download(&s.ui, Some(("pacman:flatpak".into(), "Flatpak".into())));
        assert!(s.has("Installing Flatpak"), "{shell:?}");
        assert!(!s.has("Queued  ·  waiting its turn"), "{shell:?}");
        std::thread::sleep(std::time::Duration::from_millis(1600)); // (No second press of the same.)
        s.activate(if shell == Shell::Tv { "Cancel" } else { "Cancel Flatpak" });
        // Wanted for this page alone, it is stopped like any install.
        assert!(s.app.is_to_stop(), "{shell:?}: {}", s.store().get_toast());
        assert!(!s.store().get_toast().contains("wanted elsewhere"), "{shell:?}: {}", s.store().get_toast());
    }
}
