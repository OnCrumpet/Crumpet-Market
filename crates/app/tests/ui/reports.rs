//! Reports of crashes and problems: asked about in every layout, sent only after a yes, and
//! all of each one shown first. (What a report may hold is tried in Crumpet Fetch.)

use super::*;
use crumpet_fetch::http::Http;

const CRASH_LAST_TIME: &str = r#"{"form":1,"kind":"crash","app":"market","version":"0.12.0","system":"Fedora Linux 43",
    "page":"library","error":"index out of bounds","place":"crates/app/src/library.rs:214"}"#;
const LAYOUTS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];

/// An inbox that takes everything, and what it was sent.
#[derive(Default)]
struct Inbox(Mutex<Vec<(String, serde_json::Value)>>);

impl Http for Inbox {
    fn get(&self, url: &str) -> crumpet_fetch::Result<String> {
        panic!("a report asks for nothing: {url}")
    }
    fn download(
        &self,
        url: &str,
        _: &std::path::Path,
        _: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<String> {
        panic!("a report downloads nothing: {url}")
    }
    fn submit_json(&self, url: &str, body: &str) -> crumpet_fetch::Result<String> {
        self.0.lock().unwrap().push((url.to_string(), serde_json::from_str(body).unwrap()));
        Ok(r#"{"ok":true}"#.to_string())
    }
}

impl Inbox {
    fn got(&self) -> Vec<(String, serde_json::Value)> {
        self.0.lock().unwrap().clone()
    }
}

/// A store with an inbox, which ended with this crash the last time.
fn start_after(crash: Option<&str>, shell: Shell, settings: &str) -> (Session, Arc<Inbox>) {
    start_finding(crash.map(|crash| ("crash.json", crash.to_string())), shell, settings)
}

fn start_finding(file: Option<(&'static str, String)>, shell: Shell, settings: &str) -> (Session, Arc<Inbox>) {
    let inbox = Arc::new(Inbox::default());
    INBOX.with(|set| *set.borrow_mut() = Some(inbox.clone()));
    REPORTS.with(|set| *set.borrow_mut() = file.into_iter().collect());
    let seed = format!(r#"{{"settings":{{"welcomed":true{settings}}}}}"#);
    let s = start_with("linux-x64-fedora", shell, Some(&seed));
    INBOX.with(|set| *set.borrow_mut() = None);
    REPORTS.with(|set| set.borrow_mut().clear());
    (s, inbox)
}

/// Settings with the PIN 2468.
fn with_a_pin() -> String {
    format!(r#","pin_hash":"{}","pin_salt":"00""#, crumpet_fetch::parental::hash_pin("00", "2468"))
}

/// The report as it is on screen, and not only as it was handed over to be.
fn on_screen(s: &Session) -> String {
    let found = s.labelled("The whole report");
    let text = found.first().expect("the report is on screen");
    text.accessible_value().or_else(|| text.accessible_description()).unwrap_or_default().to_string()
}

fn ticks(s: &Session) -> Vec<String> {
    s.store().get_gate_ticks().iter().map(|tick| tick.label.to_string()).collect()
}

fn waits(s: &Session) -> bool {
    s.dirs.config.join("market/reports/crash.json").exists()
}

#[test]
fn a_crash_is_asked_about_and_nothing_is_sent_before_the_yes() {
    for shell in LAYOUTS {
        let (s, inbox) = start_after(Some(CRASH_LAST_TIME), shell, "");
        assert_eq!(s.store().get_gate_title(), "Crumpet Market closed unexpectedly last time", "{shell:?}");
        assert!(inbox.got().is_empty(), "{shell:?}");
        // All of it is there to be read.
        if shell == Shell::Tv {
            s.store().invoke_gate_read(0);
        }
        let shown = on_screen(&s);
        for fact in ["0.12.0", "Fedora Linux 43", "library", "index out of bounds", "crates/app/src/library.rs:214"] {
            assert!(shown.contains(fact), "{shell:?}: {fact} in {shown}");
        }
        assert!(!s.store().get_gate_ticks().row_data(0).unwrap().on, "{shell:?}: \"always\" is never ticked already");
        s.click("Send report");
        let got = inbox.got();
        assert_eq!(got.len(), 1, "{shell:?}");
        assert_eq!(got[0].0, "https://reports.example/v1/report");
        assert_eq!(
            got[0].1["report"],
            serde_json::from_str::<serde_json::Value>(CRASH_LAST_TIME).unwrap(),
            "{shell:?}"
        );
        assert_eq!(s.store().get_toast(), "The report was sent. Thank you.", "{shell:?}");
        assert!(!waits(&s) && s.store().get_gate() == 0, "{shell:?}");
        assert_eq!(s.store().get_reports_choice(), 0, "{shell:?}: the next one is asked about too");
    }
}

/// The first press of Return or OK, and Back, all say no: a report is never sent by someone
/// pressing on.
#[test]
fn pressing_on_or_stepping_back_sends_nothing() {
    for shell in LAYOUTS {
        for key in [Key::Return, Key::Escape] {
            let (s, inbox) = start_after(Some(CRASH_LAST_TIME), shell, "");
            s.press(key);
            assert_eq!(s.store().get_gate(), 0, "{shell:?}");
            assert!(inbox.got().is_empty() && !waits(&s), "{shell:?}");
        }
    }
}

#[test]
fn a_tv_shows_all_of_it_with_arrows_and_ok_alone() {
    let (s, inbox) = start_after(Some(CRASH_LAST_TIME), Shell::Tv, "");
    let whole = |s: &Session| s.has("The whole report");
    assert!(!whole(&s));
    // Up from "Don't send": the tick, then what there is to read.
    s.press(Key::UpArrow);
    assert!(s.tv_on("Always send crash reports, without asking"));
    s.press(Key::UpArrow);
    assert!(s.tv_on("See what is in it"));
    s.press(Key::Return);
    assert!(whole(&s) && s.store().get_gate() == 1);
    // Down past the tick, which OK sets, to the answers.
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_gate_ticks().row_data(0).unwrap().on);
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(inbox.got().len(), 1);
    assert_eq!(s.store().get_reports_choice(), 1, "the tick was set");
}

#[test]
fn always_sends_without_asking_and_never_does_neither() {
    for shell in LAYOUTS {
        let (s, inbox) = start_after(Some(CRASH_LAST_TIME), shell, r#","reports":"always""#);
        assert_eq!((s.store().get_gate(), inbox.got().len()), (0, 1), "{shell:?}");
        assert!(!waits(&s));
        let (s, inbox) = start_after(Some(CRASH_LAST_TIME), shell, r#","reports":"never""#);
        assert_eq!((s.store().get_gate(), inbox.got().len()), (0, 0), "{shell:?}");
        assert!(!waits(&s));
    }
}

#[test]
fn a_copy_with_no_inbox_says_nothing_of_reports() {
    for shell in LAYOUTS {
        REPORTS.with(|set| *set.borrow_mut() = vec![("crash.json", CRASH_LAST_TIME.to_string())]);
        let s = start("linux-x64-fedora", shell);
        REPORTS.with(|set| set.borrow_mut().clear());
        assert_eq!(s.store().get_gate(), 0);
        assert!(!s.store().get_reports_here());
        s.store().invoke_report_problem("It is slow.".into());
        assert_eq!(s.store().get_gate(), 0, "{shell:?}");
    }
}

/// With a PIN, sending without asking is for whoever knows it. Asking, or never, is anyone's.
#[test]
fn always_send_is_behind_the_pin() {
    let (s, _) = start_after(None, Shell::Desktop, "");
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_set_reports(1);
    assert_eq!((s.store().get_gate(), s.store().get_reports_choice()), (2, 0));
    s.store().invoke_gate_cancel();
    s.store().invoke_set_reports(2);
    assert_eq!((s.store().get_gate(), s.store().get_reports_choice()), (0, 2));
    s.store().invoke_set_reports(1);
    s.store().invoke_gate_pin("2468".into());
    assert_eq!(s.store().get_reports_choice(), 1);
}

/// Nor is there a tick for it under the question, for whoever answers that.
#[test]
fn with_a_pin_the_question_has_no_tick_for_always() {
    for shell in LAYOUTS {
        let (s, inbox) = start_after(Some(CRASH_LAST_TIME), shell, &with_a_pin());
        assert_eq!((s.store().get_gate(), ticks(&s).len()), (1, 0), "{shell:?}: {:?}", ticks(&s));
        s.store().invoke_gate_tick(0);
        s.click("Send report");
        assert_eq!((inbox.got().len(), s.store().get_reports_choice()), (1, 0), "{shell:?}");
    }
}

/// OK on a TV's row goes round the three, and comes to "never" before "always". Without the
/// PIN, "always" is passed over, and no choice is a dead end.
#[test]
fn a_tv_goes_round_the_choices_with_a_pin_and_without() {
    let on_the_row = |settings: &str| {
        let (s, _) = start_after(None, Shell::Tv, settings);
        s.store().set_page(3);
        s.store().set_tv_settings_at(3);
        s.tv_down_to("Crash and problem reports");
        s
    };
    let press = |s: &Session| {
        s.press(Key::Return);
        (s.store().get_reports_choice(), s.store().get_gate())
    };
    let s = on_the_row("");
    assert_eq!([press(&s), press(&s), press(&s)], [(2, 0), (1, 0), (0, 0)]);
    let s = on_the_row(&with_a_pin());
    assert_eq!([press(&s), press(&s)], [(2, 0), (0, 2)], "the PIN is asked for");
    s.press(Key::Escape);
    assert_eq!((s.store().get_reports_choice(), s.store().get_gate()), (0, 0));
    assert_eq!([press(&s), press(&s)], [(2, 0), (0, 2)]);
    s.store().invoke_gate_pin("2468".into());
    assert_eq!(s.store().get_reports_choice(), 1);
}

/// What did not get through the last time goes at the next start, where the person said yes
/// to it, and is deleted where they deleted it since.
#[test]
fn what_was_left_over_is_finished_at_the_next_start() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let left = |agreed: bool, deleted: bool| {
        let sent = format!(
            r#"[{{"key":"ab","at":{now},"report":{CRASH_LAST_TIME},"arrived":false,"agreed":{agreed},"deleted":{deleted}}}]"#
        );
        Some(("sent.json", sent))
    };
    let asked = |inbox: &Inbox| -> Vec<String> {
        inbox.got().iter().map(|(url, _)| url.rsplit('/').next().unwrap().to_string()).collect()
    };
    let never = r#","reports":"never""#;
    let (s, inbox) = start_finding(left(true, false), Shell::Desktop, never);
    assert_eq!(asked(&inbox), ["report"]);
    assert_eq!(s.store().get_reports_sent().row_data(0).unwrap().when, "Today");
    let (s, inbox) = start_finding(left(true, true), Shell::Desktop, never);
    assert_eq!((asked(&inbox), s.store().get_reports_sent().row_count()), (vec!["delete".to_string()], 0));
    for settings in ["", never] {
        let (s, inbox) = start_finding(left(false, false), Shell::Desktop, settings);
        assert!(inbox.got().is_empty(), "nobody said yes to this one");
        s.store().invoke_open_sent_report("ab".into());
        assert!(s.store().get_gate_text().starts_with("It may not have arrived."));
    }
}

#[test]
fn a_problem_is_told_from_settings_and_deleted_there() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let (s, inbox) = start_after(None, shell, "");
        s.store().set_page(3);
        s.store().set_settings_section(3);
        s.click_further_down("Report a problem");
        assert_eq!(s.store().get_gate(), 1, "{shell:?}");
        // Nothing written: nothing to send, and it says so.
        s.click("Send report");
        assert!(inbox.got().is_empty() && s.store().get_gate() == 1, "{shell:?}");
        assert_eq!(s.store().get_gate_error(), "Write what went wrong first.");
        s.click("What went wrong?");
        for letter in ["S", "l", "o", "w"] {
            s.press(letter);
        }
        s.click("Add the version and your system");
        assert!(!s.store().get_gate_report().contains("Fedora"), "{shell:?}");
        s.click("Send report");
        let sent = inbox.got()[0].1["report"].clone();
        assert_eq!(
            sent,
            serde_json::json!({"form": 1, "kind": "problem", "app": "market", "words": "Slow"}),
            "{shell:?}"
        );

        s.click_further_down("See the report: Slow, Today");
        assert!(s.store().get_gate_report().contains("Slow"), "{shell:?}");
        s.click("Delete it");
        assert_eq!(inbox.got()[1].0, "https://reports.example/v1/delete", "{shell:?}");
        assert_eq!(s.store().get_reports_sent().row_count(), 0, "{shell:?}");
    }
}

/// On a TV the words are typed first, and then all of it is there to be looked at.
#[test]
fn a_problem_is_told_from_a_tv_with_the_remote() {
    let (s, inbox) = start_after(None, Shell::Tv, "");
    s.store().set_page(3);
    s.store().set_tv_settings_at(3);
    s.tv_down_to("Report a problem");
    s.press(Key::Return);
    assert!(s.has("What went wrong?"));
    s.press("h");
    s.press("i");
    // OK on the key that finishes.
    let done = s.store().get_osk_keys().iter().position(|key| key.go).unwrap();
    s.store().set_osk_at(done as i32);
    s.press(Key::Return);
    assert_eq!((s.store().get_gate(), inbox.got().len()), (1, 0), "shown first");
    assert!(s.store().get_gate_report().contains("hi"));
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Send report"), "{:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(inbox.got()[0].1["report"]["words"], "hi");
}

/// An app's page after its install failed, in a store with these settings.
#[cfg(unix)]
fn failed(s: &Session) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(s.dirs.flatpak.parent().unwrap()).unwrap();
    std::fs::write(&s.dirs.flatpak, "#!/bin/sh\necho 'error: io.quillpad.Quillpad is odd' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 3, "{}", s.store().get_install_message());
}

#[test]
#[cfg(unix)]
fn a_failed_install_is_asked_about_once_its_page_is_left() {
    for shell in LAYOUTS {
        let (s, inbox) = start_after(None, shell, "");
        failed(&s);
        assert_eq!(s.store().get_gate(), 0, "{shell:?}: not over what went wrong");
        s.press(Key::Escape);
        assert!(!s.store().get_details_open(), "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Report that an app did not install?", "{shell:?}");
        assert!(!s.store().get_gate_report().to_lowercase().contains("quillpad"), "{}", s.store().get_gate_report());
        // Its name goes along only if the person says so, and is then seen to.
        s.store().invoke_gate_tick(0);
        assert!(s.store().get_gate_report().contains("Quillpad"), "{shell:?}");
        s.store().invoke_gate_tick(0);
        s.click("Send report");
        let sent = inbox.got()[0].1["report"].to_string();
        assert!(sent.contains("flathub") && !sent.to_lowercase().contains("quillpad"), "{shell:?}: {sent}");
    }
}

/// Every way off the page that is a press of its own. Not a search: a question would stand in
/// its way, and asked later nobody would know what it is about.
#[test]
#[cfg(unix)]
fn a_failed_install_is_asked_about_by_a_tab_and_by_home_and_not_by_a_search() {
    let (s, _) = start_after(None, Shell::Desktop, "");
    failed(&s);
    s.store().invoke_close_details();
    assert_eq!(s.store().get_gate(), 1, "a tab");
    let (s, _) = start_after(None, Shell::Desktop, "");
    failed(&s);
    s.store().invoke_leave_search();
    assert_eq!(s.store().get_gate(), 1, "Home");
    let (s, _) = start_after(None, Shell::Desktop, "");
    failed(&s);
    s.store().invoke_search("relay".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    assert_eq!((s.store().get_details_open(), s.store().get_gate()), (false, 0), "a search");
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.store().invoke_details_back();
    assert_eq!(s.store().get_gate(), 0, "nor later");
}

#[test]
#[cfg(unix)]
fn the_name_of_an_app_goes_along_when_it_is_ticked() {
    let (s, inbox) = start_after(None, Shell::Desktop, "");
    failed(&s);
    s.store().invoke_details_back();
    s.click(&ticks(&s)[0]);
    s.click("Send report");
    assert_eq!(inbox.got()[0].1["report"]["about"], "Quillpad");
}

#[test]
#[cfg(unix)]
fn the_same_failed_install_is_asked_about_once() {
    let (s, inbox) = start_after(None, Shell::Desktop, "");
    failed(&s);
    s.store().invoke_details_back();
    s.click("Don't send");
    failed(&s);
    s.store().invoke_details_back();
    assert_eq!((s.store().get_gate(), inbox.got().len()), (0, 0));
}

/// Without asking, and never with the app's name: there was nobody to tick it.
#[test]
#[cfg(unix)]
fn a_failed_install_goes_without_its_name_where_all_are_sent() {
    let (s, inbox) = start_after(None, Shell::Desktop, r#","reports":"always""#);
    failed(&s);
    let sent = inbox.got()[0].1["report"].to_string();
    assert!(sent.contains(" (Told)"), "in one of our sentences: {sent}");
    assert!(sent.contains("\"install\"") && !sent.to_lowercase().contains("quillpad"), "{sent}");
    s.store().invoke_details_back();
    assert_eq!((s.store().get_gate(), inbox.got().len()), (0, 1));
    let (s, inbox) = start_after(None, Shell::Desktop, r#","reports":"never""#);
    failed(&s);
    s.store().invoke_details_back();
    assert_eq!((s.store().get_gate(), inbox.got().len()), (0, 0));
}
