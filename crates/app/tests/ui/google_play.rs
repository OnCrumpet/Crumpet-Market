//! Apps from Google Play on a Linux, and microG, with a stand-in for Teacake.

use super::*;
use crumpet_fetch_install::teacake::MicroG;
use std::os::unix::fs::PermissionsExt;

const ID: &str = "play:com.duolingo";
const PACKAGE: &str = "com.duolingo";

/// As `start`, with a Teacake whose Google Play is in `state` and installs what it opens.
fn on(preset: &str, state: &str, shell: Shell) -> Session {
    let s = start(preset, shell);
    let programs = s.dirs.programs[0].clone();
    std::fs::create_dir_all(&programs).unwrap();
    let at = programs.display();
    std::fs::write(programs.join("state"), state).unwrap();
    std::fs::write(
        programs.join("teacake"),
        format!(
            r#"#!/bin/sh
echo "$*" >> '{at}/asked'
here='{{"ok":true,"data":[{{"package":"{PACKAGE}","label":"Duolingo","engine":"droidloom"}}]}}'
case "$*" in
"--json google-play") echo "{{\"ok\":true,\"data\":$(cat '{at}/state')}}" ;;
"--json google-play "*) [ -e '{at}/slow' ] || : > '{at}/came'; echo '{{"ok":true,"data":{{}}}}' ;;
"--json list --no-start") if [ -e '{at}/came' ]; then echo "$here"; else echo '{{"ok":true,"data":[]}}'; fi ;;
"--json launch "*) [ -e '{at}/came' ] && echo '{{"ok":true,"data":{{}}}}' || {{ echo '{{"ok":false,"error":{{"code":"not_installed","message":"gone"}}}}'; exit 9; }} ;;
"--json setup "*) [ -e '{at}/refused' ] && {{ echo '{{"ok":false,"error":{{"code":"cancelled","message":""}}}}'; exit 15; }}
    echo '{{"ok":true,"data":{{"engine":"droidloom","restart":'$([ -e '{at}/restart' ] && echo true || echo false)'}}}}' ;;
*) echo usage >&2; exit 2 ;;
esac
"#
        ),
    )
    .unwrap();
    std::fs::set_permissions(programs.join("teacake"), std::fs::Permissions::from_mode(0o755)).unwrap();
    s
}

const ABSENT: &str = r#"{"state":"no_droidloom","problem":null,"running":false,"start_over":false}"#;
const WITHOUT: &str = r#"{"state":"not_added","problem":null,"running":false,"start_over":false}"#;
const READY: &str = r#"{"state":"ready","problem":null,"running":false,"start_over":false}"#;
const FULL: &str = r#"{"state":"needs_new_storage","problem":null,"running":false,"start_over":true}"#;

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(450));
}

fn asked(s: &Session) -> String {
    std::fs::read_to_string(s.dirs.programs[0].join("asked")).unwrap_or_default()
}

fn is(s: &Session, what: &str) {
    std::fs::write(s.dirs.programs[0].join(what), "").unwrap();
}

/// Its button says what every other one says, and the app is in the library once it has come.
#[test]
fn an_app_from_google_play_installs_as_any_other() {
    for (preset, shell) in [
        ("linux-x64-arch+android+play", Shell::Desktop),
        ("linux-x64-arch+android+play", Shell::Mobile),
        ("linux-tv+android+play", Shell::Tv),
    ] {
        let s = on(preset, READY, shell);
        s.store().invoke_open(ID.into());
        assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "Install", "{preset}");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_gate(), 0, "nothing to ask");
        assert!(asked(&s).contains(&format!("google-play {PACKAGE}")));
        let entry = s.app.state().installed(ID).cloned().unwrap();
        assert_eq!(entry.name, "Duolingo");
        assert!(!s.store().get_installed_version().is_empty(), "its page offers Open now");
        assert!(!asked(&s).contains("setup"));
    }
}

/// Setting it up is one question, with No first. Without a yes nothing is done, and it is
/// asked again after a setup that did not go through.
#[test]
fn google_play_is_set_up_after_one_question() {
    let s = on("linux-x64-arch+android+noplay", ABSENT, Shell::Desktop);
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Set up Google Play?"));
    let said = s.store().get_gate_text();
    for part in ["1.3 GB", "password", "waiting system updates", "never sees your account"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert_eq!(s.store().get_gate_links().row_count(), 1, "Google's terms, to read");
    s.store().invoke_gate_answer(false);
    assert!(!asked(&s).contains("setup") && s.app.state().shared.accepted.is_empty());

    is(&s, "refused");
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    assert!(asked(&s).contains("setup droidloom --with google-play --agreed"));
    assert!(s.app.state().installed(ID).is_none());
    std::fs::remove_file(s.dirs.programs[0].join("refused")).unwrap();
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate(), 1, "asked again");
    s.store().invoke_gate_answer(true);
    assert!(s.app.state().installed(ID).is_some());
    assert!(!asked(&s).contains("start-over"));
    assert_eq!(s.app.state().shared.accepted.len(), 1, "listed in Settings, once");
}

/// Android with apps in it is emptied only after a second question of its own.
#[test]
fn android_starts_empty_only_after_a_question_of_its_own() {
    let s = on("linux-x64-arch+android+oldandroid", FULL, Shell::Desktop);
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert!(!s.store().get_gate_careful());
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_gate_title(), "Start with an empty Android?");
    assert!(s.store().get_gate_careful() && s.store().get_gate_text().contains("will no longer be there"));
    s.store().invoke_gate_answer(false);
    assert!(!asked(&s).contains("setup"));
    // Nothing of the first yes is left.
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate_title(), "Set up Google Play?");
    s.store().invoke_gate_answer(true);
    s.store().invoke_gate_answer(true);
    assert!(asked(&s).contains("setup droidloom --with google-play --agreed --start-over"));
}

#[test]
fn a_restart_that_is_needed_first_is_said_with_its_button() {
    let s = on("linux-x64-arch+android+noplay", ABSENT, Shell::Desktop);
    is(&s, "restart");
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    let problem = s.store().get_install_problem();
    assert_eq!(problem.summary, "Restart this computer, then install Duolingo.");
    assert_eq!(problem.action_label, "Restart now");
}

/// One that came after Crumpet Market had stopped waiting is found, and one that the person
/// removed inside Android is gone from the library when it is started.
#[test]
fn what_comes_later_is_found_and_what_is_gone_is_taken_out() {
    let s = on("linux-x64-arch+android+play", READY, Shell::Desktop);
    let awaited = s.dirs.applications.join("Android/.runner/from-play");
    std::fs::create_dir_all(&awaited).unwrap();
    std::fs::write(awaited.join(PACKAGE), ID).unwrap();
    is(&s, "came");
    s.app.look_at_library(&s.ui);
    assert_eq!(s.app.state().installed(ID).unwrap().name, "Duolingo");
    assert_eq!(s.store().get_toast(), "Duolingo is in your library");

    s.store().invoke_open(ID.into());
    s.store().invoke_launch();
    assert!(s.app.state().installed(ID).is_some());
    std::fs::remove_file(s.dirs.programs[0].join("came")).unwrap();
    s.store().invoke_launch();
    assert!(s.app.state().installed(ID).is_none());
    assert!(s.store().get_installed_version().is_empty(), "Install again");
    assert!(s.store().get_toast().contains("isn't in Android any more"));
}

/// microG is on Teacake's own page; on a TV, in its row in Plugins.
#[test]
fn microg_is_added_from_teacakes_page() {
    let s = on("linux-x64-arch+android+play", ABSENT, Shell::Desktop);
    s.open_plugin("run:teacake");
    assert!(!s.has("Add microG"), "not where it cannot be had");
    s.app.pretend_microg(&s.ui, MicroG::CanBeAdded);
    assert!(s.has("Add microG"));
    s.app.pretend_microg(&s.ui, MicroG::Here);
    assert!(!s.has("Add microG"));
    // With Android apps switched off there is nothing it would be for.
    s.app.pretend_microg(&s.ui, MicroG::CanBeAdded);
    s.store().invoke_set_android_apps(false);
    assert_eq!(s.store().get_microg(), 0);
}

/// Added by a press, on a desk and with a remote, as an install that is let finish: what waits
/// goes on after it.
#[test]
fn adding_microg_is_one_press_and_waits_for_nothing_else_to_finish() {
    for (preset, shell) in [("linux-x64-arch+android+play", Shell::Desktop), ("linux-tv+android+play", Shell::Tv)] {
        let s = on(preset, WITHOUT, shell);
        for program in ["droidloomctl", "adb"] {
            std::fs::copy("/bin/true", s.dirs.programs[0].join(program)).unwrap();
        }
        let other = || Some(("github:marquee-tv/marquee".to_string(), "Marquee".to_string()));
        s.app.pretend_microg(&s.ui, MicroG::CanBeAdded);
        if shell == Shell::Tv {
            s.tv_tab("Plugins");
            s.tv_down_to("Add microG");
        } else {
            s.open_plugin("run:teacake");
        }
        let press = || if shell == Shell::Tv { s.press(Key::Return) } else { s.click("Add microG") };
        press();
        // (The system is changed for it: that is said first.)
        assert_eq!(s.store().get_gate_title(), "Add microG?");
        s.app.hold_download(&s.ui, other());
        s.store().invoke_gate_answer(true);
        assert!(!asked(&s).contains("setup"), "not beside another install");
        assert!(s.store().get_toast().contains("still being installed"));
        s.app.hold_download(&s.ui, None);
        press();
        s.store().invoke_gate_answer(true);
        assert!(asked(&s).contains("--with microg"), "{}", asked(&s));
        assert_eq!(s.store().get_toast(), "microG is added.");
        assert!(!s.store().get_activity_install(), "nothing is under way any more");
    }
}

/// While it is added, what is pressed waits its turn and it cannot be stopped half way.
#[test]
fn microg_being_added_is_an_install_under_way() {
    let s = on("linux-x64-arch+android+play", READY, Shell::Desktop);
    s.app.pretend_microg(&s.ui, MicroG::CanBeAdded);
    s.app.microg_begins(&s.ui);
    let row = s.store().get_activity().row_data(0).unwrap();
    assert_eq!((row.name.as_str(), row.status.as_str()), ("microG", "Adding microG…"));
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert!(s.store().get_queued() && s.app.state().installed(ID).is_none());
    s.store().invoke_cancel_install();
    assert_eq!(s.store().get_microg(), 2);
    // Opened from the list, it is Teacake's page.
    s.store().invoke_open(row.id);
    assert!(!s.store().get_details_open() && s.store().get_plugin().id == "run:teacake");
    s.app.microg_ended(&s.ui, Ok(false));
    assert!(s.app.state().installed(ID).is_some(), "what waited goes on");
    assert!(!s.store().get_activity_install());
}

/// The remote stays on the row it was on as microG's comes and goes above it, and an OK that
/// was meant for that one presses nothing else.
#[test]
fn the_remote_stays_on_its_row_as_microgs_comes_and_goes() {
    // (Windows programs have rows between microG's and the accounts'.)
    for device in ["linux-tv+android+play", "linux-tv+windows+android+play"] {
        let s = on(device, ABSENT, Shell::Tv);
        s.tv_tab("Plugins");
        s.tv_down_to("Offer Android apps, set up to run here through Teacake");
        s.press(Key::DownArrow);
        settle();
        let below = s.focused().unwrap();
        for is in [MicroG::CanBeAdded, MicroG::NotOffered] {
            s.app.pretend_microg(&s.ui, is);
            settle();
            assert_eq!(s.focused().as_deref(), Some(below.as_str()), "{device} {is:?}");
        }
        s.app.pretend_microg(&s.ui, MicroG::CanBeAdded);
        settle();
        s.press(Key::UpArrow);
        settle();
        assert!(s.tv_on("Add microG"), "{:?}", s.focused());
    }
}

/// An app from Google Play that is installed again, where Google Play is not here any more,
/// is asked about like the first one.
#[test]
fn installing_again_asks_before_google_play_is_set_up_again() {
    let seed = format!(
        r#"{{"settings":{{"welcomed":true}},"library":[{{"id":"{ID}","name":"Duolingo","version":"","file":"Google Play",
           "path":"{{root}}/Applications/Android/{PACKAGE}/run","store_managed":true,"installed_at":1700000000}}]}}"#
    );
    let s = start_with("linux-x64-arch+android+noplay", Shell::Desktop, Some(&seed));
    let folder = s.dirs.applications.join("Android").join(PACKAGE);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("run"), "").unwrap();
    assert_eq!(s.app.state().installed(ID).unwrap().path.as_deref(), folder.join("run").to_str());
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate_title(), "Set up Google Play?");
}

/// One that came with a copy of the library, from another computer, is not here yet: it is
/// installed like any other, and not taken for a version made for Linux.
#[test]
fn an_app_of_a_library_from_another_computer_can_be_installed() {
    let seed = format!(
        r#"{{"settings":{{"welcomed":true}},"library":[{{"id":"{ID}","name":"Duolingo","version":"latest","file":"Google Play",
           "label":"Installed by its store","store_managed":true,"installed_at":1700000000}}]}}"#
    );
    let s = start_with("linux-x64-arch+android+noplay", Shell::Desktop, Some(&seed));
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate_title(), "Set up Google Play?");
}

/// An app that is here from elsewhere is not set up for, only to be refused.
#[test]
fn an_app_that_is_here_from_elsewhere_is_told_of_before_any_question() {
    let s = on("linux-x64-arch+android+noplay", ABSENT, Shell::Desktop);
    let folder = s.dirs.applications.join("Android").join(PACKAGE);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("run"), "").unwrap();
    s.store().invoke_open(ID.into());
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate(), 0);
    assert_eq!(s.store().get_install_problem().summary, "You have another version of this app.");
    assert!(!asked(&s).contains("setup"));
}
