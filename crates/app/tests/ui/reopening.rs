//! Apps that were open while they were updated: whether to restart them.

use super::*;
use crumpet_fetch_install::os::FakeHost;

const LISTING: &str = "Looking for updates…\n\n 1.\t   \tio.quillpad.Quillpad\tstable\tu\tflathub\t< 2.1 MB\n 2.\t   \tio.inkwell.Inkwell\tstable\tu\tflathub\t< 1.1 MB\n\nProceed with these changes to the user installation? [Y/n]: n\n";
const PS: &str = "flatpak ps --columns=application,arch,branch,commit,child-pid";

/// A TV or a computer where two Flatpaks are open and both have an update waiting. A
/// Flatpak goes on in the build it was started in (`aaaa…`), and the update puts another
/// in its place (`bbbb…`).
fn with_two_open(shell: Shell, change: impl FnOnce(FakeHost) -> FakeHost) -> (Session, Arc<FakeHost>) {
    let preset = if shell == Shell::Tv { "linux-tv" } else { "linux-x64-debian" };
    let host = crumpet_fetch_install::os::demo_host(&Platform::preset(preset).unwrap())
        .program("flatpak")
        .command("flatpak update --user", 1, LISTING)
        .command(
            PS,
            0,
            "io.quillpad.Quillpad\tx86_64\tstable\taaaa1111\t201\nio.inkwell.Inkwell\tx86_64\tstable\taaaa2222\t301\n",
        )
        .running(201, 1, 5, "/usr/bin/bwrap")
        .running(202, 201, 5, "/app/bin/quillpad")
        .running(301, 1, 5, "/usr/bin/bwrap")
        .running(302, 301, 5, "/app/bin/inkwell");
    let host = Arc::new(change(host));
    let s = start_on(preset, shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    for (id, name) in [("io.quillpad.Quillpad", "Quillpad"), ("io.inkwell.Inkwell", "Inkwell")] {
        let app = s.dirs.flatpak_roots[0].join("app").join(id);
        let entries = app.join("current/active/export/share/applications");
        std::fs::create_dir_all(&entries).unwrap();
        std::fs::write(entries.join(format!("{id}.desktop")), format!("[Desktop Entry]\nName={name}\n")).unwrap();
        let active = app.join("x86_64").join("stable").join("active");
        host.links.lock().unwrap().insert(active.display().to_string(), "bbbb3333".to_string());
    }
    s.app.scan_installed(&s.ui);
    s.app.check_system(&s.ui, false);
    s.app.refresh(&s.ui);
    (s, host)
}

fn started(s: &Session) -> Vec<String> {
    s.web_opened.lock().unwrap().iter().map(|(_, args)| args.clone()).collect()
}

#[test]
fn an_app_updated_while_it_was_open_is_restarted_if_the_person_says_so() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let (s, host) = with_two_open(shell, |host| host);
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        s.app.update_app(&s.ui, "flathub:io.quillpad.Quillpad");
        assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Restart Quillpad?"), "{shell:?}");
        assert!(s.store().get_gate_text().contains("Save your work"), "{}", s.store().get_gate_text());
        assert!(host.closed.lock().unwrap().is_empty(), "nothing is closed before the answer");
        // Both answers are there to be pressed, with a finger or a remote.
        assert!(s.has("Later") && s.has("Restart app"), "{shell:?}");
        s.click("Restart app");
        assert_eq!(*host.closed.lock().unwrap(), [202], "the app is asked, not its sandbox");
        assert_eq!(started(&s), ["run io.quillpad.Quillpad"]);
        assert_eq!(s.store().get_gate(), 0);
    }
}

#[test]
fn later_leaves_the_app_open_and_is_not_asked_again() {
    let (s, host) = with_two_open(Shell::Desktop, |host| host);
    s.app.update_app(&s.ui, "flathub:io.quillpad.Quillpad");
    s.click("Later");
    assert_eq!(s.store().get_toast(), "The new version starts the next time you open the app.");
    s.app.check_system(&s.ui, false);
    s.app.window_opened(&s.ui);
    assert_eq!(s.store().get_gate(), 0);
    assert!(host.closed.lock().unwrap().is_empty() && started(&s).is_empty());
}

#[test]
fn updating_everything_asks_once_about_every_app() {
    // One of them does not close when asked: it is left open, and said.
    let (s, host) = with_two_open(Shell::Desktop, |mut host| {
        host.stubborn = vec![302];
        host.install_lines = vec!["Updating…".to_string()];
        host
    });
    s.app.update_system(&s.ui);
    assert_eq!(s.store().get_gate_title(), "Restart the updated apps?", "{}", s.store().get_toast());
    let text = s.store().get_gate_text();
    assert!(text.contains("Quillpad") && text.contains("Inkwell"), "{text}");
    s.click("Restart apps");
    let mut asked = host.closed.lock().unwrap().clone();
    asked.sort();
    assert_eq!(asked, [202, 302]);
    assert_eq!(started(&s), ["run io.quillpad.Quillpad"], "only the one that closed is opened again");
    assert_eq!(s.store().get_toast(), "Still open: Inkwell. Close it yourself, then open it again.");
}

#[test]
fn an_app_that_is_not_open_or_already_new_is_not_asked_about() {
    let new = "io.quillpad.Quillpad\tx86_64\tstable\tbbbb3333\t201\n";
    let (s, _) = with_two_open(Shell::Desktop, |host| host.command(PS, 0, new));
    s.app.update_app(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!((s.store().get_gate(), s.store().get_toast().as_str()), (0, "Quillpad updated"));
}

#[test]
fn with_the_window_away_a_notification_tells_and_the_question_waits() {
    let (s, _) = with_two_open(Shell::Desktop, |host| host);
    s.app.window_closed_to_tray();
    s.app.update_app(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_gate(), 0);
    let told = "Updated while open: Quillpad. Restart to use the new version.";
    assert_eq!(s.notified.lock().unwrap().iter().filter(|said| *said == told).count(), 1);
    s.app.check_system(&s.ui, false);
    assert_eq!(s.notified.lock().unwrap().iter().filter(|said| *said == told).count(), 1, "told once");
    s.app.window_opened(&s.ui);
    assert_eq!(s.store().get_gate_title(), "Restart Quillpad?");
}
