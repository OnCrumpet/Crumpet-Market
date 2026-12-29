//! Questions on screen: which thing an answer is for, and what comes while one waits.

use super::*;

const UNWARNED: Option<&str> = Some(r#"{"settings":{"welcomed":true,"warned_sources":[]}}"#);

/// A link opens another app's page while a question about installing this one is up: the
/// question goes with its page, and no answer to it installs the other.
#[test]
fn a_question_about_installing_goes_with_its_page() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-arch", shell, UNWARNED);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_gate_title(), "Your first install from GitHub");
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        assert_eq!(s.store().get_app().id, "github:lumen-labs/lumen");
        assert_eq!(s.store().get_gate(), 0, "{shell:?}");
        s.store().invoke_gate_answer(true);
        assert!(s.saved().shared.library.is_empty(), "{shell:?}: nothing was agreed to for this one");
        assert_eq!(s.store().get_install_state(), 0, "{shell:?}");
    }
}

/// Put the PIN 2468 on this store, for installs too where `installs` says so.
fn with_a_pin(s: &Session, installs: bool) {
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    if installs {
        s.store().invoke_set_pin_for_installs(true);
        if s.store().get_gate() == 2 {
            s.store().invoke_gate_pin("2468".into());
        }
        assert!(s.store().get_pin_for_installs());
    }
}

/// What a page needs first is an install like any other: with a PIN on those, it is
/// asked for, and one entry is for that one alone.
#[test]
fn what_a_page_needs_first_asks_for_the_pin_too() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    with_a_pin(&s, true);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let helper = "github:relay-app/relay";
    let here = |s: &Session| s.saved().library.iter().any(|app| app.id == helper);
    s.store().set_helper_id(helper.into());
    s.store().invoke_install_helper();
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(!here(&s) && s.store().get_gate() == 0);
    s.store().invoke_install_helper();
    s.store().invoke_gate_pin("2468".into());
    assert!(here(&s), "{}", s.store().get_toast());
    let own = s.saved().library.iter().any(|app| app.id == "github:tidewave/tidewave");
    assert!(own, "one PIN is for both: they were asked for by one press");
    assert_eq!(s.store().get_gate(), 0);
}

/// winget brings a whole new source of apps: the PIN guards it as it does Flatpak.
#[test]
fn setting_up_winget_asks_for_the_pin() {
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
    let (ui, _app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    store.invoke_set_pin();
    store.invoke_gate_pin("2468".into());
    store.invoke_gate_pin("2468".into());
    store.invoke_set_up("winget".into());
    assert_eq!(store.get_gate(), 2);
    assert!(store.get_can_set_up_winget(), "nothing is done before the PIN");
    store.invoke_gate_pin("2468".into());
    assert!(!store.get_can_set_up_winget(), "{}", store.get_toast());
}

/// Turning on a place apps come from is a setting the PIN guards, whether or not
/// installs need it.
#[test]
fn turning_on_multilib_asks_for_the_pin() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let host = Arc::new(crumpet_fetch_install::os::demo_host(&platform));
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    let s = start_on("linux-x64-arch+multilib-off", Shell::Desktop, seed, Some(host.clone()));
    with_a_pin(&s, false);
    s.store().invoke_set_up("multilib".into());
    assert_eq!(s.store().get_gate(), 2);
    assert!(host.streamed.lock().unwrap().is_empty());
    s.store().invoke_gate_pin("2468".into());
    assert!(host.streamed.lock().unwrap().iter().any(|ran| ran.contains("[multilib]")));
}

/// A question that comes while another is up (Arch's news, looked up for an update that
/// was asked for before) waits its turn: the first keeps its words and what it is for,
/// and the second is put once it is answered.
#[test]
fn a_question_that_comes_late_waits_for_the_one_on_screen() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let log = "[2026-11-20T08:00:00+0000] [PACMAN] starting full system upgrade\n[2026-11-20T08:05:00+0000] [ALPM] transaction completed\n";
    let host = Arc::new(
        crumpet_fetch_install::os::demo_host(&platform)
            .command("checkupdates", 0, "lantern-server 1.4-1 -> 2.0-1\n")
            .file("/var/log/pacman.log", log),
    );
    for yes in [true, false] {
        let s = start_on("linux-x64-arch", Shell::Desktop, UNWARNED, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_gate_title(), "Your first install from GitHub");
        s.app.update_system(&s.ui);
        assert_eq!(s.store().get_gate_title(), "Your first install from GitHub", "it stands");
        s.store().invoke_gate_answer(yes);
        assert_eq!(s.store().get_install_state() == 2, yes, "{}", s.store().get_install_message());
        assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Read this before updating"));
    }
}

/// "Update all" that comes to a question: stepping back from it leaves the other updates
/// where they are listed, and nothing counts as under way any more.
#[test]
fn stepping_back_from_a_question_ends_update_all() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:kestrel-sh/kestrel","name":"Kestrel","version":"v1.20.0"},
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.0.0"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    with_a_pin(&s, true);
    s.app.check_updates(&s.ui, false);
    s.app.update_all(&s.ui);
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert_eq!(s.store().get_gate(), 0);
    assert_eq!(s.store().get_toast(), "The other updates wait in your Library.");
    let versions: Vec<String> = s.saved().shared.library.iter().map(|app| app.version.clone()).collect();
    assert!(versions.iter().all(|version| version == "v1.20.0" || version == "v3.0.0"), "{versions:?}");
    assert_eq!(s.store().get_updates_count(), 2, "both are still offered");
}

/// Setting up a place apps come from is guarded by the PIN from an app's page as it is
/// from Settings, also where installs are not.
#[test]
#[cfg(target_os = "linux")]
fn setting_up_flatpak_from_a_page_asks_for_the_pin() {
    let s = start("linux-x64-debian", Shell::Desktop);
    with_a_pin(&s, false);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().set_helper_id("apt:flatpak".into());
    s.store().invoke_install_helper();
    assert_eq!(s.store().get_gate(), 2);
    assert!(!s.store().get_helper_going());
}
