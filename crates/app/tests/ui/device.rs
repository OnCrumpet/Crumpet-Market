//! The page about this device and the operating system's own updates.

use super::*;

#[test]
fn the_system_s_updates_are_in_the_library_and_on_their_own_page() {
    let s = start("linux-x64-arch", Shell::Desktop);
    assert!(s.store().get_system_supported());
    assert_eq!(s.store().get_system_name(), "Arch Linux");
    assert_eq!((s.store().get_system_state(), s.store().get_system_headline().as_str()), (0, "Not checked yet"));

    s.app.check_system(&s.ui, false);
    assert_eq!((s.store().get_system_state(), s.store().get_system_headline().as_str()), (3, "7 updates available"));
    let first = s.store().get_system_updates().row_data(0).unwrap();
    assert_eq!((first.name.as_str(), first.change.as_str()), ("linux", "6.11.5.arch1-1 → 6.11.6.arch1-1"));

    // The library leads with the system, even with no apps in it yet.
    s.store().set_page(2);
    assert!(s.has("Update system") && s.has("7 updates available"));
    s.click("System details");
    assert_eq!(s.store().get_page(), 4);
    assert!(s.has("linux: 6.11.5.arch1-1 → 6.11.6.arch1-1"), "what is waiting is listed");
    assert!(s.has("Version: Rolling release: always the newest") && s.has("Memory: 16 GB"));

    // Installing them: the made-up machine has none left afterwards.
    s.click("Update system");
    assert_eq!((s.store().get_system_state(), s.store().get_system_headline().as_str()), (2, "Up to date"));
    assert_eq!(s.store().get_system_updates().row_count(), 0);
    assert_eq!(s.store().get_toast(), "The system is up to date.");
    assert!(s.store().get_system_log().contains("Updating through pacman"));
    assert!(!s.has("Update system"), "nothing left to press");
    // All of what the updater said is in a file of its own, which a button opens.
    let file = std::path::PathBuf::from(s.store().get_system_log_file().to_string());
    let logs = s.dirs.config.join("market").join("logs");
    assert!(file.starts_with(&logs), "with the settings, where clearing caches leaves it: {file:?}");
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.starts_with("Updating the system. ") && written.contains("Updating through pacman"), "{written}");
    assert!(written.trim_end().ends_with("[finished]"), "{written}");
    s.click("Open the file with everything the updater said");
    assert_eq!(s.opened.lock().unwrap().last(), Some(&file));
    s.click("Open the folder of update logs");
    assert_eq!(s.opened.lock().unwrap().last(), Some(&logs));
    s.store().set_page(2);
    assert!(!s.has("Update system") && s.has("Up to date"));
}

/// "Fedora Linux 45.20261229.0 (Kinoite)" was one long title, cut short on a TV. Its name
/// stands alone now, with version and edition beside it, and nothing says "Installed" of
/// what the device runs on. The same on a desk, a phone and a TV.
#[test]
fn the_systems_name_stands_apart_from_its_version() {
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let release = "NAME=\"Fedora Linux\"\nID=fedora\nVERSION=\"45.20261229.0 (Kinoite)\"\nPRETTY_NAME=\"Fedora Linux 45.20261229.0 (Kinoite)\"\n";
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = crumpet_fetch_install::os::demo_host(&platform).file("/etc/os-release", release);
        let s = start_on("linux-x64-fedora", shell, seed, Some(Arc::new(host)));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_name(), "Fedora Linux", "{shell:?}");
        s.store().set_page(4);
        if shell == Shell::Mobile {
            // (Only what is on the screen is found: one tall enough for all of the page.)
            s.ui.window().set_size(slint::LogicalSize::new(412.0, 3000.0));
        }
        for said in ["Fedora Linux", "Version 45", "Kinoite"] {
            assert!(s.has(said), "{shell:?}: {said}");
        }
        assert!(!s.has("Fedora Linux 45.20261229.0 (Kinoite)"), "{shell:?}: not in one line again");
        // All of it is still there for whoever has to tell somebody.
        assert!(s.has("Version: 45.20261229.0 (Kinoite)"), "{shell:?}");
        let facts = s.store().get_system_facts();
        assert!(facts.iter().any(|fact| fact.name == "Version" && fact.value == "45.20261229.0 (Kinoite)"));
        if shell == Shell::Tv {
            s.store().set_page(2);
            // (The top of the page follows the highlight a moment later.)
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
            let chips: Vec<String> = s.store().get_preview_chips().iter().map(|chip| chip.text.to_string()).collect();
            let headline = s.store().get_system_headline().to_string();
            assert_eq!(chips, [headline.as_str(), "Version 45", "Kinoite"], "what it is and how it is, once each");
            // Other apps' pictures arriving leave the system's own sign on its card: every
            // picture that came took it off again, and two letters stood there.
            // (Opening an app's page is what brings them here.)
            s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
            let card = s.store().get_tv_library_rows().row_data(0).unwrap().apps.row_data(0).unwrap();
            assert_eq!((card.name.as_str(), card.author.as_str()), ("Fedora Linux", "Version 45 · Kinoite"));
            assert!(card.icon.size().width > 0 && !card.installed, "a sign of its own, and no word of \"Installed\"");
        }
    }
}

/// With the remote on the system's card in a TV's Library, what it says there and at the
/// top of the page is what the last check found, with nothing else having to be drawn anew.
#[test]
fn the_systems_card_says_how_it_is_doing_now() {
    let s = start("linux-x64-fedora", Shell::Tv);
    s.store().set_page(2);
    let card = || {
        let rows = s.store().get_tv_library_rows();
        rows.iter().find_map(|row| row.apps.row_data(0).filter(|card| card.id == "crumpet:this-device")).unwrap()
    };
    assert!(card().summary.starts_with(s.store().get_system_headline().as_str()) && !card().has_update);
    s.app.check_system(&s.ui, false);
    let found = s.store().get_system_headline();
    assert!(found.ends_with("updates available"), "{found}");
    assert!(card().summary.starts_with(found.as_str()) && card().has_update, "{}", card().summary);
    // (At the top: `head-app` changed, and asked anew.)
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    assert_eq!(s.store().get_preview_for(), "crumpet:this-device");
    assert_eq!(s.store().get_preview_chips().row_data(0).unwrap().text, found);
}

/// Where words are drawn large, what there is to say of a TV runs on below its edge: Down
/// brings up the last of what is waiting, then the last of what is known, and Up goes back.
/// With a sentence over the buttons too, which pushes them down. (In German: `german.rs`.)
#[test]
fn all_there_is_to_say_of_a_tv_can_be_read_with_large_words() {
    let s = start("linux-x64-fedora", Shell::Tv);
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    // (The largest there is to choose.)
    s.store().set_text_size(1.3);
    s.store().set_system_detail("The list of updates was fetched within the last hour. ".repeat(3).into());
    let height = s.ui.window().size().height as f32 / s.ui.window().scale_factor();
    let facts: Vec<String> = s.store().get_system_facts().iter().map(|f| format!("{}: {}", f.name, f.value)).collect();
    let updates: Vec<_> = s.store().get_system_updates().iter().collect();
    assert!(updates.len() > 6, "a long list");
    let last_update = updates.last().map(|update| format!("{}   {}", update.name, update.change)).unwrap();
    let last_fact = facts.last().unwrap();
    // Where it ends, if any of it is on the screen, and whether all of it is.
    let bottom = |label: &str| {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        s.labelled(label).first().map(|shown| shown.absolute_position().y + shown.size().height)
    };
    let whole = |label: &str| bottom(label).is_some_and(|bottom| bottom <= height);
    let start = bottom(&facts[1]);
    assert!(whole(&facts[1]) && !whole(last_fact), "there is more than fits");
    // (More presses than there are lines: it stops at the end.)
    let presses = updates.len() + facts.len();
    for _ in 0..presses {
        s.press(Key::DownArrow);
    }
    assert!(whole(&last_update), "the last of what is waiting");
    assert!(whole(last_fact), "the last of what is known");
    for _ in 0..presses {
        if bottom(&facts[1]) != start {
            s.press(Key::UpArrow);
        }
    }
    assert_eq!(bottom(&facts[1]), start);
}

/// Long sentences over the buttons push them down: the one that is lit is on the screen
/// all the same, the last as well as the first. It was lit below the edge.
#[test]
fn the_lit_button_of_a_tvs_system_is_on_the_screen_with_large_words() {
    let s = start("linux-x64-fedora", Shell::Tv);
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    s.store().set_text_size(1.3);
    let height = s.ui.window().size().height as f32 / s.ui.window().scale_factor();
    let whole = |label: &str| {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        let shown = s.labelled(label);
        shown.first().is_some_and(|shown| shown.absolute_position().y + shown.size().height <= height)
    };
    // (As many as it takes: on a Mac, whose letters are narrower, eight still fitted.)
    let sentence = "The list of updates was fetched within the last hour. ";
    let more_than_fits = (1..=40).any(|times| {
        s.store().set_system_detail(sentence.repeat(times).into());
        !whole("Desktop layout")
    });
    assert!(more_than_fits, "more than fits");
    assert!(whole("Update system"), "the first button");
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    assert!(whole("Desktop layout"), "the last button");
    for _ in 0..3 {
        s.press(Key::LeftArrow);
    }
    assert!(whole("Update system"), "the first again");
}

/// A fact too long for even a whole line moves along; where nothing may move, its box has
/// a second line for it, and what is under it makes room.
#[test]
fn a_long_fact_has_a_second_line_where_nothing_may_move() {
    let s = start("linux-x64-fedora", Shell::Tv);
    s.store().set_page(4);
    let fact = |name: &str, value: String| crumpet_market::Fact { name: name.into(), value: value.into() };
    let long = "Processor with a long name ".repeat(4);
    let facts = vec![fact("Processor", long.clone()), fact("Memory", "16 GB".into())];
    s.store().set_system_facts(slint::ModelRc::new(slint::VecModel::from(facts)));
    let place = |label: &str| {
        let found = s.labelled(label);
        let shown = found.first().unwrap();
        (shown.absolute_position().y, shown.size().height)
    };
    let labels = [format!("Processor: {long}"), "Memory: 16 GB".to_string()];
    let (still, under) = (place(&labels[0]), place(&labels[1]));
    s.ui.global::<Theme>().set_reduce_motion(true);
    let (tall, moved) = (place(&labels[0]), place(&labels[1]));
    assert!(tall.1 > still.1 * 1.2, "a line more: {} and {}", still.1, tall.1);
    assert!((moved.0 - under.0 - (tall.1 - still.1)).abs() < 0.5 && moved.1 == under.1, "the next makes room");
}

/// A system update that fails opens its log by itself, with what went wrong over it,
/// on a desk, a phone and a TV. All of it is kept in a file with the settings, less a
/// password an address carried; the log can be shown again from the Library and
/// closed, with Back on a TV.
#[test]
fn a_failed_system_update_opens_its_log_and_keeps_all_of_it_in_a_file() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let machine = || {
        let mut host = crumpet_fetch_install::os::demo_host(&platform);
        // (Not the demo's own transcript of a run that went well.)
        host.tool_lines.clear();
        host.install_lines = vec![
            ":: Synchronizing package databases...".to_string(),
            ":: Retrieving packages from https://maintainer:hunter2@mirror.example.org/core ...".to_string(),
            "(3/7) upgrading linux".to_string(),
            "error: failed to commit transaction (conflicting files)".to_string(),
            "Errors occurred, no packages were upgraded.".to_string(),
        ];
        host.install_code = 1;
        Arc::new(host)
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_on("linux-x64-arch", shell, seed, Some(machine()));
        s.app.check_system(&s.ui, false);
        s.app.update_system(&s.ui);
        assert!(s.store().get_system_log_open(), "{shell:?}: open by itself");
        // Its heading says how it ended, not that it is still going.
        assert_eq!(s.store().get_system_log_title(), "The update stopped");
        let error = s.store().get_system_log_error();
        assert!(error.contains("pacman"), "{shell:?}: says what failed: {error}");
        let log = s.store().get_system_log();
        assert!(log.contains("conflicting files"), "{log}");
        assert!(log.contains("https://…@mirror.example.org/core") && !log.contains("hunter2"), "{log}");
        let file = std::path::PathBuf::from(s.store().get_system_log_file().to_string());
        assert!(file.starts_with(s.dirs.config.join("market").join("logs")), "{file:?}");
        assert!(file.file_name().unwrap().to_string_lossy().starts_with("system-update-"), "{file:?}");
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.contains("conflicting files") && !written.contains("hunter2"), "{written}");
        assert!(written.trim_end().lines().last().unwrap().starts_with("[stopped]"), "{written}");
        // Closed, and shown again from the Library.
        if shell == Shell::Tv {
            assert!(s.has("The update stopped"), "the whole screen");
            s.press(Key::Escape);
            assert!(!s.store().get_system_log_open(), "Back closes it");
            s.store().set_page(2);
            assert!(s.has("Show log"), "on the Library's line for the system");
            s.click("Show log");
        } else {
            s.click("Close");
            assert!(!s.store().get_system_log_open());
            s.store().set_page(2);
            s.click("Show the update log");
        }
        assert!(s.store().get_system_log_open(), "{shell:?}: again from the Library");
    }
}

/// A new image of the whole system (Kinoite) comes in steps, with how much has come in
/// and how fast, and no percentage: how much there is in all is not known. The same on
/// a desk, a phone and a TV, and in the log.
#[test]
fn a_whole_image_update_shows_its_steps_and_no_percentage() {
    use crumpet_fetch_install::os::Heard;
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let status = r#"{"deployments":[{"booted":true,"version":"45.20261216.0","requested-packages":["vlc"]}]}"#;
    let available = "AvailableUpdate:\n        Version: 45.20261222.0 (2026-12-22T00:38:34Z)\n           Diff: 78 upgraded, 1 added\n";
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let mut host = crumpet_fetch_install::os::demo_host(&platform)
            .file("/run/ostree-booted", "")
            .program("rpm-ostree")
            .command("rpm-ostree upgrade --check", 0, available)
            .command("rpm-ostree status --json", 0, status);
        host.heard = vec![
            Heard::Download { bytes: 325 << 20, speed: 20 << 20 },
            Heard::Begins("Staging deployment".to_string()),
        ];
        let s = start_on("linux-x64-fedora", shell, seed, Some(Arc::new(host)));
        s.app.check_system(&s.ui, false);
        s.app.update_system(&s.ui);
        let log = s.store().get_system_log();
        let at = |words: &str| log.find(words).unwrap_or_else(|| panic!("{shell:?}: {words} in {log}"));
        assert!(at("Updating through rpm-ostree") < at("Step 1 of 4: Downloading, 325 MB, 20.0 MB/s"));
        assert!(at("Step 1 of 4") < at("Step 4 of 4: Getting it ready for the next start"));
        // While it goes, as it stands on the system's page.
        s.store().set_system_state(4);
        s.store().set_system_progress(0.3);
        s.store().set_system_by_steps(true);
        s.store().set_system_step("Step 1 of 4: Downloading  ·  325 MB".into());
        s.store().set_page(4);
        assert!(s.has("Step 1 of 4: Downloading  ·  325 MB"), "{shell:?}");
        assert!(!s.has("30%  ·  Step 1 of 4: Downloading  ·  325 MB"), "{shell:?}");
        // An app after it is counted again.
        s.store().set_system_by_steps(false);
        s.store().set_system_step("harbor".into());
        assert!(s.has("30%  ·  harbor"), "{shell:?}");
    }
}

/// Firmware has logs of its own, named for it, and a run's old logs go: ten of each
/// kind are kept.
#[test]
fn firmware_has_its_own_logs_and_ten_of_each_are_kept() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    let logs = s.dirs.config.join("market").join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    for day in 1..=12 {
        std::fs::write(logs.join(format!("system-update-2026-11-{day:02}-120000.log")), "old").unwrap();
    }
    // Where 0.10 kept them: moved over.
    std::fs::create_dir_all(s.dirs.cache.join("logs")).unwrap();
    std::fs::write(s.dirs.cache.join("logs").join("system-update-2026-10-01-120000.log"), "older").unwrap();
    s.app.check_system(&s.ui, false);
    s.app.update_firmware(&s.ui);
    assert_eq!(s.store().get_system_log_title(), "Firmware updated");
    let file = std::path::PathBuf::from(s.store().get_system_log_file().to_string());
    assert!(file.file_name().unwrap().to_string_lossy().starts_with("firmware-update-"), "{file:?}");
    let named = |kind: &str| {
        std::fs::read_dir(&logs)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with(kind))
            .count()
    };
    assert_eq!((named("firmware-update-"), named("system-update-")), (1, 13), "the system's are left alone");
    s.app.update_system(&s.ui);
    assert_eq!(named("system-update-"), 10, "ten of them: the newest");
    assert!(!s.dirs.cache.join("logs").exists(), "the old folder is gone");
}

#[test]
fn an_update_still_going_from_before_is_shown_as_going() {
    // The system's updater is in the middle of a change that this Crumpet Market did not start:
    // it was closed and opened again while one was being installed.
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let busy = r#"{"transaction":["rebase","client","/run/x"],"deployments":[{"booted":true}]}"#;
    let host = crumpet_fetch_install::os::demo_host(&platform)
        .file("/run/ostree-booted", "")
        .program("rpm-ostree")
        .command("rpm-ostree status --json", 0, busy);
    let s =
        start_on("linux-x64-fedora", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#), Some(Arc::new(host)));
    s.app.check_system(&s.ui, false);
    assert_eq!((s.store().get_system_state(), s.store().get_system_headline().as_str()), (4, "Installing updates…"));
    assert_eq!(s.store().get_system_step(), "Started earlier and still going");
    s.store().set_page(4);
    assert!(!s.has("Update system"), "not offered again while it is being installed");
    s.app.update_system(&s.ui);
    assert_eq!(s.store().get_system_state(), 4);
}

#[test]
fn updates_that_wait_for_a_restart_offer_one_and_ask_first() {
    // A whole-image system with the new image in place: nothing is waiting but a restart.
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let staged = r#"{"deployments":[{"booted":false,"staged":true},{"booted":true}]}"#;
    let machine = || {
        crumpet_fetch_install::os::demo_host(&platform)
            .file("/run/ostree-booted", "")
            .program("rpm-ostree")
            .command("rpm-ostree status --json", 0, staged)
            .command("flatpak update --user", 0, "Nothing to do.\n")
            .command("flatpak update --system", 0, "Nothing to do.\n")
            // (And no firmware waiting: the made-up Fedora has some otherwise.)
            .command("fwupdmgr get-updates --json --no-unreported-check", 2, "")
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start_on("linux-x64-fedora", shell, seed, Some(Arc::new(machine())));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_headline(), "Restart to finish updating");
        s.store().set_page(4);
        assert!(s.has("Restart now") && !s.has("Update system"), "{shell:?}");
        // It asks before it does it; "later" changes nothing.
        match shell {
            Shell::Tv => s.press(Key::Return),
            _ => s.click("Restart now"),
        }
        assert_eq!(s.store().get_gate(), 1, "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Restart to finish updating");
        assert_eq!(
            (s.store().get_gate_yes().as_str(), s.store().get_gate_no().as_str()),
            ("Restart now", "Restart later")
        );
        s.store().invoke_gate_answer(false);
        assert_eq!(s.store().get_gate(), 0);
        assert!(s.has("Restart now"), "still offered");
    }
}

#[test]
fn systems_that_update_themselves_get_a_way_to_their_own_updater_instead() {
    let s = start("windows-x64", Shell::Desktop);
    assert!(!s.store().get_system_supported());
    s.app.check_system(&s.ui, false);
    assert_eq!(s.store().get_system_state(), 0, "nothing is checked where nothing can be");
    s.store().set_page(2);
    assert!(!s.has("System details"), "no system card in the library");
    // Still reachable from Settings, with the details and a button to Windows Update.
    s.store().set_page(3);
    s.click(&format!("This device: {}", s.store().get_device_name()));
    assert_eq!(s.store().get_page(), 4);
    assert!(s.has("Version: 10.0.26100.2314") && !s.has("Check again"));
    s.click("Open Windows Update");
    assert_eq!(s.opened.lock().unwrap().last().unwrap().to_str(), Some("ms-settings:windowsupdate"));

    let phone = start("android-arm64", Shell::Mobile);
    assert!(!phone.store().get_system_supported() && phone.store().get_system_handoff().is_empty());
    assert!(phone.store().get_system_note().contains("Settings"));
}

#[test]
fn the_device_page_has_one_home_listed_above_the_settings() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let device = format!("This device: {}", s.store().get_device_name());
    // From the library's system card: it opens in Settings, and Escape goes to Settings.
    s.store().set_page(2);
    s.click("System details");
    assert_eq!((s.store().get_page(), s.store().get_system_from()), (4, 3));
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 3);
    // In Settings it is listed above General; a section beside it leads back.
    s.store().set_settings_section(4);
    s.click(&device);
    assert_eq!(s.store().get_page(), 4);
    assert!(s.has("What the store goes by"), "what the store goes by is on the device page");
    s.click("General");
    assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 0));
    // The card at the foot of the sidebar opens it too.
    s.click(&format!("{}. Everything shown works here.", s.store().get_device_name()));
    assert_eq!(s.store().get_page(), 4);
    // An app's page still closes with its arrow.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.click("Back");
    assert!(!s.store().get_details_open());

    // On a phone it is the first chip of Settings.
    let phone = start("linux-x64-arch", Shell::Mobile);
    phone.store().set_page(3);
    phone.click(&device);
    assert_eq!(phone.store().get_page(), 4);
    phone.click("What is shown");
    assert_eq!((phone.store().get_page(), phone.store().get_settings_section()), (3, 2));
}

/// The system's own updates and firmware each have their button: one leaves the other
/// waiting. "Update all" in the Library is everything, firmware too; "Update apps" is
/// the apps alone.
#[test]
fn the_system_firmware_and_apps_each_have_their_own_update_button() {
    const OLD_TIDEWAVE: &str = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","label":"AppImage · x86_64","file":"Tidewave-3.3.0-x86_64.AppImage","installed_at":1700000000}]}"#;
    let firmware = |s: &Session| s.store().get_system_firmware();
    let packages = |s: &Session| s.store().get_system_packages();
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-fedora", shell, Some(OLD_TIDEWAVE));
        s.app.check_updates(&s.ui, false);
        s.app.check_system(&s.ui, false);
        assert_eq!((packages(&s), firmware(&s)), (6, 1), "{shell:?}: five packages and a Flatpak, and a keyboard");
        s.store().set_page(4);
        assert!(s.has("Update system") && s.has("Update firmware"), "{shell:?}");
        // The system alone: the firmware still waits.
        s.click("Update system");
        assert_eq!((packages(&s), firmware(&s)), (0, 1), "{shell:?}");
        assert_eq!(s.store().get_toast(), "Updates installed.", "not an error, and not \"up to date\"");
        assert!(!s.has("Update system") && s.has("Update firmware"), "{shell:?}");
        assert_eq!(s.store().get_system_headline(), "1 update available");
        // Then the firmware alone.
        s.click("Update firmware");
        assert_eq!((packages(&s), firmware(&s)), (0, 0), "{shell:?}");
        assert_eq!(s.store().get_toast(), "The system is up to date.");
        assert!(s.store().get_system_log().contains("Updating through fwupd"));
        assert!(!s.has("Update firmware"));
    }

    // In the Library: the apps alone, the system and its firmware untouched.
    let s = start_with("linux-x64-fedora", Shell::Desktop, Some(OLD_TIDEWAVE));
    s.app.check_updates(&s.ui, false);
    s.app.check_system(&s.ui, false);
    s.store().set_page(2);
    assert!(s.has("Update all") && s.has("Update apps"));
    s.click("Update apps");
    assert_ne!(s.saved().shared.library[0].version, "v3.3.0", "the app is updated");
    assert_eq!((packages(&s), firmware(&s)), (6, 1), "and nothing else");
    // And everything, firmware too.
    let s = start_with("linux-x64-fedora", Shell::Desktop, Some(OLD_TIDEWAVE));
    s.app.check_updates(&s.ui, false);
    s.app.check_system(&s.ui, false);
    s.store().set_page(2);
    s.click("Update all");
    assert_ne!(s.saved().shared.library[0].version, "v3.3.0");
    assert_eq!((packages(&s), firmware(&s)), (0, 0));
}

/// The TV's Library has all three of its buttons on the screen, the last one whole,
/// and an app's long name runs into none of them.
#[test]
fn the_tv_librarys_update_buttons_all_fit_on_the_screen() {
    const NAME: &str = "Tidewave, with a name that goes on for a good deal longer than most";
    // (Without the demo's own console games: a row longer than the screen goes on past its edge.)
    let state = format!(
        r#"{{"settings":{{"welcomed":true,"disabled_sources":["retro"]}},"library":[{{"id":"github:tidewave/tidewave","name":"{NAME}",
      "version":"v3.3.0","label":"AppImage · x86_64","file":"Tidewave-3.3.0-x86_64.AppImage","installed_at":1700000000}}]}}"#
    );
    let s = start_with("linux-x64-fedora", Shell::Tv, Some(&state));
    s.app.check_updates(&s.ui, false);
    s.app.check_system(&s.ui, false);
    s.store().set_page(2);
    s.press(Key::DownArrow);
    assert!(s.has("Update all") && s.has("Update apps") && s.has("Check again"));
    assert_fits(&s, "the TV's library");
    let root = s.ui.root_element();
    // The name is on the app's tile too, which is a button: the large text at the top
    // is the tallest of the texts. (Measuring the tallest of everything named so took
    // the tile, once the name was set smaller under the Library's own line: then
    // whether the check held depended on the typeface.)
    let names = root.query_descendants().match_accessible_label(NAME).find_all();
    let large = names
        .iter()
        .filter(|e| e.accessible_role() == Some(slint::private_unstable_api::re_exports::AccessibleRole::Text))
        .max_by(|a, b| a.size().height.total_cmp(&b.size().height))
        .expect("the app's name");
    let (at, size) = (large.absolute_position(), large.size());
    assert!(size.width > 0.0, "the name has room to be read");
    // The buttons are on the line above it: the name runs into none of them, however
    // wide the typeface makes their words.
    for label in ["Update all", "Update apps", "Check again"] {
        for button in root.query_descendants().match_accessible_label(label).find_all() {
            let (b, bs) = (button.absolute_position(), button.size());
            let apart = at.x + size.width <= b.x
                || b.x + bs.width <= at.x
                || at.y + size.height <= b.y
                || b.y + bs.height <= at.y;
            assert!(apart, "the name ({at:?}, {size:?}) runs into \"{label}\" ({b:?}, {bs:?})");
        }
    }
}

/// On a TV the same buttons are side by side, and the remote reaches each.
#[test]
fn a_tv_remote_reaches_update_system_and_update_firmware() {
    let s = start("linux-x64-fedora", Shell::Tv);
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    assert!(s.has("Update system") && s.has("Update firmware") && s.has("Check again"));
    // Right once from the first button is the firmware's; OK installs it alone.
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!((s.store().get_system_packages(), s.store().get_system_firmware()), (6, 0));
    // The system's is now the only one that leads: OK on the first button.
    s.press(Key::LeftArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_system_packages(), 0);
    assert!(!s.has("Update system") && !s.has("Update firmware"));
}

/// One part installed and waiting for a restart, the other still to do: the restart is
/// offered beside the update, on every layout, and the TV's remote reaches both.
#[test]
fn a_restart_is_offered_while_the_other_part_still_waits() {
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let machine = || crumpet_fetch_install::os::demo_host(&platform).file("/run/reboot-required", "");
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_on("linux-x64-fedora", shell, seed, Some(Arc::new(machine())));
        s.app.check_system(&s.ui, false);
        s.store().set_page(4);
        assert!(s.has("Update system") && s.has("Update firmware") && s.has("Restart now"), "{shell:?}");
    }
    // On the TV: system, firmware, restart, in that order; the third asks before restarting.
    let s = start_on("linux-x64-fedora", Shell::Tv, seed, Some(Arc::new(machine())));
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_ne!(s.store().get_gate(), 0, "the restart asks first");
    assert_eq!((s.store().get_system_packages(), s.store().get_system_firmware()), (6, 1), "nothing was installed");
}

/// An update that was cut off (the power went) left the system's packages half set
/// up: said on every layout, with a button that puts it right.
#[test]
fn what_a_cut_off_update_left_is_said_and_repaired() {
    let platform = Platform::preset("linux-x64-debian").unwrap();
    let machine = || {
        crumpet_fetch_install::os::demo_host(&platform)
            .command("dpkg --audit", 0, "The following packages are only half configured:\n libc6\n")
            .then("dpkg --audit", 0, "")
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(machine());
        let s = start_on("linux-x64-debian", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_headline(), "An earlier update did not finish", "{shell:?}");
        assert!(
            s.store().get_system_detail().starts_with("An earlier update was cut off before it finished."),
            "{}",
            s.store().get_system_detail()
        );
        s.store().set_page(4);
        // (As the last run left it: its final line, which must not carry over.)
        s.store().set_system_step("pkexec failed with exit status 100.".into());
        // Repair comes first: updating is offered again once it is done.
        assert!(s.has("Repair") && !s.has("Update system"), "{shell:?}");
        match shell {
            Shell::Tv => s.press(Key::Return),
            _ => s.click("Repair"),
        }
        let ran = host.streamed.lock().unwrap().clone();
        assert_eq!(ran.len(), 1, "{shell:?}: {ran:?}");
        assert!(ran[0].starts_with("pkexec sh -c ") && ran[0].contains("dpkg --configure -a"), "{ran:?}");
        assert_eq!(s.store().get_toast(), "Repaired. Updates can be installed again.");
        assert!(!s.has("Repair") && s.has("Update system"), "{shell:?}");
        assert_eq!(s.store().get_system_step(), "", "nothing a run said is left once it has ended");
        assert!(!s.has("pkexec failed"), "{shell:?}");
        assert_ne!(s.store().get_system_headline(), "An earlier update did not finish");
    }
}

/// A repair that wants a restart is not called an update, and until it is done the card
/// that opens the device's page says what is wrong, not that everything works.
#[test]
fn a_restart_after_a_repair_is_said_to_finish_the_repair() {
    let platform = Platform::preset("linux-x64-debian").unwrap();
    let seed = Some(r#"{"settings":{"welcomed":true,"auto_update":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = crumpet_fetch_install::os::demo_host(&platform)
            .command("dpkg --audit", 0, "The following packages are only half configured:\n libc6\n")
            .then("dpkg --audit", 0, "")
            .file("/run/reboot-required", "");
        let s = start_on("linux-x64-debian", shell, seed, Some(Arc::new(host)));
        let device = s.store().get_device_name();
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_device_trouble(), "An earlier update did not finish", "{shell:?}");
        if shell == Shell::Desktop {
            s.click(&format!("{device}. An earlier update did not finish."));
        } else {
            // The phone's heading and the TV's top bar say it too.
            assert!(
                s.has(
                    match shell {
                        Shell::Tv => format!("{device}  ·  An earlier update did not finish"),
                        _ => "An earlier update did not finish".to_string(),
                    }
                    .as_str()
                ),
                "{shell:?}"
            );
        }
        s.store().set_page(4);
        match shell {
            Shell::Tv => s.press(Key::Return),
            _ => s.click("Repair"),
        }
        assert_eq!(s.store().get_device_trouble(), "", "{shell:?}");
        if shell == Shell::Desktop {
            assert!(s.has(&format!("{device}. Everything shown works here.")));
        }
        assert_eq!(s.store().get_restart_title(), "Restart to finish the repair", "{shell:?}");
        s.app.ask_restart_for_updates(&s.ui);
        assert_eq!(
            (s.store().get_gate_title().as_str(), s.store().get_gate_text().as_str()),
            ("Restart to finish the repair", "The repair is done. Restart this device to finish."),
            "{shell:?}"
        );
        assert!(!s.has("Restart to finish updating"), "{shell:?}");
    }
}

/// Arch with a kernel's files missing, and Repair refused on a full disk: what stopped
/// it is said with the warning that the computer may not start, as the log's panel
/// covers the page that says so (retest 4, Arch: it said only "The disk is full").
#[test]
fn a_repair_refused_with_the_kernel_missing_still_says_the_computer_may_not_start() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let machine = || {
        let mut host = crumpet_fetch_install::os::demo_host(&platform)
            .file("/usr/lib/modules/6.18.2-arch1-1/pkgbase", "linux\n")
            .file(
                "/etc/mkinitcpio.d/linux.preset",
                "ALL_kver=\"/boot/vmlinuz-linux\"\ndefault_image=\"/boot/initramfs-linux.img\"\n",
            )
            .file("/boot/initramfs-linux.img", "x");
        host.install_code = 75; // (Fetch's ROOM_DROPPED: stopped before anything on a full disk.)
        host
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(machine());
        let s = start_on("linux-x64-arch", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        assert!(s.store().get_system_detail().starts_with("Your computer may not start"), "{shell:?}");
        s.store().set_page(4);
        match shell {
            Shell::Tv => s.press(Key::Return),
            _ => s.click("Repair"),
        }
        assert_eq!(host.streamed.lock().unwrap().len(), 1, "{shell:?}");
        let said = s.store().get_system_log_error().to_string();
        assert!(said.starts_with("Your computer may not start"), "{shell:?}: {said}");
        assert!(said.contains("The disk is full. Free some room, then Repair."), "{shell:?}: {said}");
        assert_eq!(said.matches("may not start").count(), 1, "said once: {said}");
    }
}

/// A whole-image system that came back from its restart on the old image: another
/// restart is not asked for, what happened is said, and nothing is tried again by
/// itself.
#[test]
fn a_restart_that_did_not_take_the_update_in_is_said() {
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let old = r#"{"deployments":[{"booted":true,"checksum":"old"}]}"#;
    let available = "AvailableUpdate:\n        Version: 44.2 (2026-12-10T01:02:03Z)\n           Diff: 3 upgraded\n";
    let machine = || {
        crumpet_fetch_install::os::demo_host(&platform)
            .file("/run/ostree-booted", "")
            .file("/proc/sys/kernel/random/boot_id", "this-run\n")
            .program("rpm-ostree")
            .command("rpm-ostree status --json", 0, old)
            .command("rpm-ostree upgrade --check", 0, available)
            .command(
                "journalctl -b -1 -u ostree-finalize-staged.service -p err -o cat --no-pager -n 5",
                0,
                "error: Installing kernel: No space left on device\n",
            )
            .command("flatpak update --user", 0, "Nothing to do.\n")
            .command("flatpak update --system", 0, "Nothing to do.\n")
            .command("fwupdmgr get-updates --json --no-unreported-check", 2, "")
    };
    let seed = Some(r#"{"settings":{"welcomed":true,"auto_update":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(machine());
        let s = start_on("linux-x64-fedora", shell, seed, Some(host.clone()));
        // Before the restart, the new image was waiting.
        std::fs::create_dir_all(&s.dirs.cache).unwrap();
        std::fs::write(s.dirs.cache.join("restart-waiting"), "the-run-before\nnew\nold\nwaiting\n").unwrap();
        s.app.check_system(&s.ui, false);
        let detail = s.store().get_system_detail().to_string();
        assert!(
            detail.starts_with("The last update was not applied when this device restarted. error: Installing kernel: No space left on device Updating again has another try."),
            "{shell:?}: {detail}"
        );
        assert!(host.streamed.lock().unwrap().is_empty(), "not put in place again with nobody there");
        s.store().set_page(4);
        assert!(s.has("Update system") && !s.has("Restart now"), "{shell:?}");
    }
    // With the same image still in place and not running, a restart is not offered
    // again: the headline says what happened.
    let stuck = r#"{"deployments":[{"booted":false,"checksum":"new"},{"booted":true,"checksum":"old"}]}"#;
    let host = Arc::new(machine().command("rpm-ostree status --json", 0, stuck));
    let s = start_on("linux-x64-fedora", Shell::Desktop, seed, Some(host));
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(s.dirs.cache.join("restart-waiting"), "the-run-before\nnew\nold\nwaiting\n").unwrap();
    s.app.check_system(&s.ui, false);
    assert_eq!(s.store().get_system_headline(), "The update was not applied when this device restarted");
    s.store().set_page(4);
    assert!(!s.has("Restart now"));
}

/// "Update automatically" installs what needs no password with nobody there. Not on
/// the battery, and never a move to a whole new release; asked for, an update goes
/// ahead on a battery with enough in it, and not on one nearly empty.
#[test]
fn nothing_is_updated_by_itself_on_the_battery_or_to_a_new_release() {
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let running = r#"{"deployments":[{"booted":true,"checksum":"old","origin":"fedora:fedora/44/x86_64/kinoite"}]}"#;
    let available = "AvailableUpdate:\n        Version: 44.2 (2026-12-10T01:02:03Z)\n           Diff: 3 upgraded\n";
    let machine = |percent: &str| {
        crumpet_fetch_install::os::demo_host(&platform)
            .file("/run/ostree-booted", "")
            .program("rpm-ostree")
            .command("rpm-ostree status --json", 0, running)
            .command("rpm-ostree upgrade --check", 0, available)
            .command("flatpak update --user", 0, "Nothing to do.\n")
            .command("flatpak update --system", 0, "Nothing to do.\n")
            .command("fwupdmgr get-updates --json --no-unreported-check", 2, "")
            .file("/sys/class/power_supply/BAT0/type", "Battery\n")
            .file("/sys/class/power_supply/BAT0/status", if percent.is_empty() { "Full\n" } else { "Discharging\n" })
            .file("/sys/class/power_supply/BAT0/capacity", if percent.is_empty() { "100" } else { percent })
    };
    let seed = Some(r#"{"settings":{"welcomed":true,"auto_update":true}}"#);
    let ran = |host: &Arc<crumpet_fetch_install::os::FakeHost>| host.streamed.lock().unwrap().clone();
    // Plugged in: installed with nobody asking.
    let host = Arc::new(machine(""));
    let s = start_on("linux-x64-fedora", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    assert_eq!(ran(&host), ["rpm-ostree upgrade"]);
    // On the battery: left alone, and nothing is said about it. Asked for, it goes
    // ahead, and says to keep the device on.
    let host = Arc::new(machine("64"));
    let s = start_on("linux-x64-fedora", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    assert!(ran(&host).is_empty());
    assert_eq!(s.store().get_toast(), "");
    s.app.update_system(&s.ui);
    assert_eq!(ran(&host), ["rpm-ostree upgrade"]);
    assert!(s.store().get_system_log().contains("running on its battery (64%)"), "{}", s.store().get_system_log());
    // Nearly empty: not even when asked.
    let host = Arc::new(machine("12"));
    let s = start_on("linux-x64-fedora", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    s.app.update_system(&s.ui);
    assert!(ran(&host).is_empty());
    assert_eq!(s.store().get_toast(), "Plug this device in before updating.");
    let why = s.store().get_system_log_error();
    assert!(why.contains("The battery is at 12%"), "the figure is with the log: {why}");
    assert_eq!(s.store().get_system_headline(), "1 update available", "still waiting");

    // A whole new release: offered, never begun by itself.
    let about = "NAME=\"Fedora Linux\"\nID=fedora\nVERSION_ID=44\nVARIANT=\"Kinoite\"\nVARIANT_ID=kinoite\n";
    let list = r#"[{"version":"44","variant":"Kinoite"},{"version":"45","variant":"Kinoite"}]"#;
    let mut host = machine("")
        .file("/etc/os-release", about)
        .program("curl")
        .program("ostree")
        .command("rpm-ostree upgrade --check", 77, "No updates available.\n")
        .command("ostree remote refs fedora", 0, "fedora:fedora/45/x86_64/kinoite\n");
    let curl: Vec<String> = host.commands.keys().filter(|line| line.starts_with("curl ")).cloned().collect();
    assert!(curl.is_empty(), "the made-up machine has no answer for the release list yet");
    host = host.command("curl -fsSL --max-time 20 https://fedoraproject.org/releases.json", 0, list);
    let host = Arc::new(host);
    let s = start_on("linux-x64-fedora", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    assert_eq!(s.store().get_system_headline(), "Fedora Kinoite 45 is available");
    assert!(ran(&host).is_empty(), "a new release is the person's to begin");
}

/// The system is asked to stay on (no shutting down, no sleep, no closed lid) for as
/// long as something is being installed, and let go when it is done: once each, for
/// an update of the system and for an app.
#[test]
fn the_device_is_kept_on_while_something_is_installed() {
    let s = start("linux-x64-debian", Shell::Desktop);
    assert!(s.awake.lock().unwrap().is_empty(), "nothing to stay on for");
    s.app.check_system(&s.ui, false);
    assert!(s.awake.lock().unwrap().is_empty(), "looking is not installing");
    s.app.update_system(&s.ui);
    assert_eq!(*s.awake.lock().unwrap(), [true, false]);
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.click("Install Debian package · x86_64");
    assert_eq!(s.store().get_install_state(), 2);
    assert_eq!(*s.awake.lock().unwrap(), [true, false]);
}

/// Arch's news since the last update names a package in this one: it is put in
/// front of the person before anything is run, on every layout. "Read it" opens it
/// and the update waits; "Update anyway" goes on. Nothing named, nothing asked.
#[test]
fn arch_news_about_a_package_in_the_update_is_shown_first() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let machine = |waiting: &str| {
        Arc::new(
            crumpet_fetch_install::os::demo_host(&platform)
                .command("checkupdates", 0, waiting)
                .file(
                    "/var/log/pacman.log",
                    // (A full upgrade that went through: one that stopped does not count.)
                    "[2026-11-20T08:00:00+0000] [PACMAN] starting full system upgrade\n[2026-11-20T08:00:09+0000] [ALPM] transaction started\n[2026-11-20T08:05:00+0000] [ALPM] transaction completed\n",
                ),
        )
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    let item = "lantern-server 2.0 needs its settings moved by hand";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = machine("lantern-server 1.4-1 -> 2.0-1\nmesa 1:24.2.5-1 -> 1:24.2.6-1\n");
        let s = start_on("linux-x64-arch", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        s.store().set_page(4);
        s.click("Update system");
        assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: nothing runs before the news is seen");
        assert_ne!(s.store().get_gate(), 0, "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Read this before updating");
        assert!(s.store().get_gate_text().starts_with("Arch Linux posted news about a package in this update."));
        assert!(s.has(&format!("Read {item}")) || s.has(item), "{shell:?}: the item is on screen, as a link");
        assert_eq!((s.store().get_gate_no().as_str(), s.store().get_gate_yes().as_str()), ("Read it", "Update anyway"));

        // Read it: opened, and the update waits.
        s.store().invoke_gate_answer(false);
        assert_eq!(
            s.opened.lock().unwrap().last(),
            Some(&std::path::PathBuf::from("https://archlinux.org/news/lantern-server-2-settings/"))
        );
        assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}");
        // Asked again on the next press, and "Update anyway" goes on.
        s.click("Update system");
        assert_eq!(s.store().get_gate_title(), "Read this before updating");
        s.store().invoke_gate_answer(true);
        let ran = host.streamed.lock().unwrap().clone();
        assert!(ran.first().is_some_and(|line| line.contains("pacman -Syuw")), "{shell:?}: {ran:?}");
    }

    // News older than the last update, or naming nothing in it, asks nothing.
    let host = machine("mesa 1:24.2.5-1 -> 1:24.2.6-1\n");
    let s = start_on("linux-x64-arch", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    s.click("Update system");
    assert_eq!(s.store().get_gate(), 0);
    assert!(!host.streamed.lock().unwrap().is_empty());
    let host = Arc::new(
        crumpet_fetch_install::os::demo_host(&platform)
            .command("checkupdates", 0, "lantern-server 1.4-1 -> 2.0-1\n")
            .file(
                "/var/log/pacman.log",
                "[2026-12-02T08:00:00+0000] [PACMAN] starting full system upgrade\n[2026-12-02T08:09:00+0000] [ALPM] transaction completed\n",
            ),
    );
    let s = start_on("linux-x64-arch", Shell::Desktop, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    s.store().set_page(4);
    s.click("Update system");
    assert_eq!(s.store().get_gate(), 0, "the news came before the last update");
}

/// Settings files an Arch update left to merge (`.pacnew`) are named on the system's
/// page, on every layout, with how to merge them.
#[test]
fn settings_files_left_to_merge_after_an_arch_update_are_named() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(crumpet_fetch_install::os::demo_host(&platform).command(
            "find /etc -xdev -name *.pacnew",
            0,
            "/etc/pacman.d/mirrorlist.pacnew\n",
        ));
        let s = start_on("linux-x64-arch", shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(host));
        s.app.check_system(&s.ui, false);
        let detail = s.store().get_system_detail().to_string();
        assert!(detail.contains("An update left 1 settings file to merge by hand."), "{shell:?}: {detail}");
        assert!(detail.contains("pacdiff") && detail.contains("/etc/pacman.d/mirrorlist.pacnew"), "{detail}");
        s.store().set_page(4);
        assert!(s.has(&detail), "{shell:?}: on the page");
    }
}

/// Updates apt keeps back are said on the system's page, on every layout: never a
/// plain "Up to date" over them.
#[test]
fn updates_apt_keeps_back_are_said_not_hidden_behind_up_to_date() {
    let platform = Platform::preset("linux-x64-debian").unwrap();
    let said = "Reading package lists...\nThe following packages have been kept back:\n  firefox-esr\n";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let mut host = crumpet_fetch_install::os::demo_host(&platform).command(
            "apt-get -s -o Debug::NoLocking=true --with-new-pkgs upgrade",
            0,
            said,
        );
        host.programs.retain(|p| p != "flatpak");
        let s = start_on("linux-x64-debian", shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(Arc::new(host)));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_headline(), "Up to date, with updates held back", "{shell:?}");
        let detail = s.store().get_system_detail().to_string();
        assert!(detail.contains("1 update is held back and is not installed.") && detail.contains("firefox-esr"));
        s.store().set_page(4);
        assert!(s.has(&detail), "{shell:?}");
    }
}

/// postmarketOS and Alpine: the system's own packages are checked and updated through
/// apk, on every layout. A Linux whose package manager Crumpet Market does not know
/// never says "Up to date" in green over what it never looked at: it points to the
/// system's own updater.
#[test]
fn postmarketos_updates_through_apk_and_an_unknown_linux_points_to_its_own_updater() {
    let platform = Platform::preset("linux-x64-alpine").unwrap();
    let said =
        "Installed:                                Available:\nhtop-3.4.0-r0                           <  3.4.1-r1\n";
    let machine = |apk: bool| {
        let host = crumpet_fetch_install::os::demo_host(&platform)
            .file("/etc/os-release", "NAME=\"postmarketOS\"\nID=postmarketos\nID_LIKE=alpine\n")
            .program("flatpak")
            .command("apk version -l <", 0, said);
        if apk {
            host.program("apk")
        } else {
            host
        }
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(machine(true));
        let s = start_on("linux-x64-alpine", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_headline(), "1 update available", "{shell:?}");
        s.app.update_system(&s.ui);
        let ran = host.streamed.lock().unwrap().clone();
        assert!(
            ran.iter()
                .any(|line| line.contains("apk update && ") && line.ends_with("exec apk upgrade --no-interactive")),
            "{ran:?}"
        );

        let s = start_on("linux-x64-alpine", shell, seed, Some(Arc::new(machine(false))));
        s.app.check_system(&s.ui, false);
        assert_eq!(
            (s.store().get_system_state(), s.store().get_system_headline().as_str()),
            (0, "Use this system's own updater"),
            "{shell:?}"
        );
        assert!(s.store().get_system_note().contains("does not know how to update this kind of Linux"));
    }
}

/// Arch with a second kernel: while updates wait, the system's page says which kernel
/// to choose in the start menu if the computer does not start, on every layout; with
/// Limine's snapshots too where limine-snapper-sync puts them there.
#[test]
fn arch_names_the_second_kernel_to_start_from_while_updates_wait() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let machine = |snapshots: bool| {
        let host = crumpet_fetch_install::os::demo_host(&platform)
            .file("/usr/lib/modules/6.18.2-arch1-1/pkgbase", "linux\n")
            .file("/usr/lib/modules/6.12.60-1-lts/pkgbase", "linux-lts\n");
        if snapshots {
            host.program("limine-snapper-sync")
        } else {
            host
        }
    };
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_on("linux-x64-arch", shell, seed, Some(Arc::new(machine(false))));
        s.app.check_system(&s.ui, false);
        assert!(
            s.store()
                .get_system_detail()
                .contains("If your computer doesn't start, choose linux-lts in the start menu."),
            "{shell:?}: {}",
            s.store().get_system_detail()
        );
    }
    let s = start_on("linux-x64-arch", Shell::Desktop, seed, Some(Arc::new(machine(true))));
    s.app.check_system(&s.ui, false);
    assert!(s.store().get_system_detail().contains("choose linux-lts or a snapshot in the start menu."));
}

/// A fresh Arch has multilib switched off: its packages are still shown, with "Turn on
/// multilib" as the main button and in Settings, on every layout. Turning it on edits
/// pacman.conf with one password, and the page then offers the app itself.
#[test]
fn a_switched_off_multilib_is_offered_to_be_turned_on() {
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(crumpet_fetch_install::os::demo_host(&Platform::preset("linux-x64-arch").unwrap()));
        let s = start_on("linux-x64-arch+multilib-off", shell, seed, Some(host.clone()));
        assert!(s.store().get_can_turn_on_multilib(), "{shell:?}: offered in Settings");
        s.app.open(&s.ui, "pacman:lanternplay");
        assert_eq!(s.store().get_unavailable(), "Turn on multilib to get this.", "{shell:?}");
        assert_eq!(s.store().get_helper_label(), "Turn on multilib", "{shell:?}: the main button");
        s.store().invoke_install_helper();
        let ran = host.streamed.lock().unwrap().clone();
        assert!(ran.iter().any(|line| line.starts_with("pkexec sh -c ") && line.contains("[multilib]")), "{ran:?}");
        assert_eq!(s.store().get_toast(), "Multilib is on. Its apps can be installed now.");
        assert!(!s.store().get_can_turn_on_multilib(), "{shell:?}: no longer offered");
        assert_eq!(s.store().get_unavailable(), "", "{shell:?}: the page offers the app now");
    }
}

/// Where to start from if the computer does not start is said before the list of
/// settings files to merge: the list ends without a full stop, so a sentence after it
/// read as part of it ("...resolv.conf.pacnew If your computer doesn't start", seen on
/// CachyOS, 2026-12-21).
#[test]
fn the_second_kernel_is_named_before_the_files_to_merge() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = crumpet_fetch_install::os::demo_host(&platform)
            .file("/usr/lib/modules/6.18.2-arch1-1/pkgbase", "linux\n")
            .file("/usr/lib/modules/6.12.60-1-lts/pkgbase", "linux-lts\n")
            .command("find /etc -xdev -name *.pacnew", 0, "/etc/resolv.conf.pacnew\n");
        let s = start_on("linux-x64-arch", shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(Arc::new(host)));
        s.app.check_system(&s.ui, false);
        let detail = s.store().get_system_detail().to_string();
        let (advice, list) = (detail.find("If your computer doesn't start"), detail.find("/etc/resolv.conf.pacnew"));
        assert!(advice.is_some() && list.is_some() && advice < list, "{shell:?}: {detail}");
    }
}

/// Crumpet OS, on each of its layouts: its update is offered, installed through its
/// own command and never pacman, and a restart is asked for. Crumpet Market, built
/// into it, looks for no newer version of its own.
#[test]
fn crumpet_os_is_updated_whole_and_crumpet_market_with_it() {
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for (preset, shell) in
        [("crumpet-os-desk", Shell::Desktop), ("crumpet-os-phone", Shell::Mobile), ("crumpet-os-tv", Shell::Tv)]
    {
        let platform = Platform::preset(preset).unwrap();
        let host = Arc::new(
            crumpet_fetch_install::os::demo_host(&platform)
                .command("flatpak update --user", 0, "Nothing to do.\n")
                .command("flatpak update --system", 0, "Nothing to do.\n"),
        );
        let s = start_on(preset, shell, seed, Some(host.clone()));
        assert!(s.store().get_store_kept_by() == 1);
        assert!(s.store().get_system_no_password(), "{shell:?}");
        s.app.check_store_update_now(&s.ui);
        assert_eq!(s.store().get_page(), 4, "{shell:?}: the system's updates are its own");
        assert_eq!(s.store().get_system_headline(), "1 update available", "{shell:?}");
        assert_eq!(s.store().get_system_detail(), "", "{shell:?}: nothing about missing Arch tools");
        let row = s.store().get_system_updates().row_data(0).unwrap();
        assert_eq!((row.name.as_str(), row.change.as_str()), ("Crumpet OS", "1 → 2"));
        assert!(s.has("Update system"), "{shell:?}");
        s.app.update_system(&s.ui);
        assert_eq!(*host.streamed.lock().unwrap(), ["crumpet-os-update install"], "{shell:?}");
        assert_eq!(s.store().get_system_headline(), "Restart to finish updating", "{shell:?}");
        assert!(s.has("Restart now"), "{shell:?}");
        to_updates_settings(&s);
        assert!(!s.has("Check for a newer Crumpet Market"), "{shell:?}");
        if shell != Shell::Tv {
            assert!(s.has("Crumpet Market is part of this system and is updated with it."), "{shell:?}");
        }
    }
    // Any other system keeps the button.
    let arch = start("linux-x64-arch", Shell::Desktop);
    assert!(arch.store().get_store_kept_by() == 0 && !arch.store().get_system_no_password());
}

/// A version of Crumpet OS that did not start is said, with no second try promised;
/// the one after it is still installed by itself where that was asked for.
#[test]
fn a_crumpet_os_that_did_not_start_is_said_and_the_next_one_still_comes() {
    let platform = Platform::preset("crumpet-os-tv").unwrap();
    let machine = |available: &str| {
        let status = format!(r#"{{"running":"2","failed":"3","available":{available}}}"#);
        let mut host = crumpet_fetch_install::os::demo_host(&platform)
            .command("crumpet-os-update status", 0, &status)
            .command("crumpet-os-update check", 0, &status)
            .command("flatpak update --user", 0, "Nothing to do.\n")
            .command("flatpak update --system", 0, "Nothing to do.\n");
        host.after_update.clear();
        Arc::new(host)
    };
    let seed = Some(r#"{"settings":{"welcomed":true,"auto_update":true}}"#);
    let host = machine("null");
    let s = start_on("crumpet-os-tv", Shell::Tv, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    assert_eq!(s.store().get_system_headline(), "The update was not applied when this device restarted");
    let said = "Version 3 did not start, so this device went back to version 2.";
    assert_eq!(s.store().get_system_detail(), said);
    assert!(host.streamed.lock().unwrap().is_empty());
    let host = machine("\"4\"");
    let s = start_on("crumpet-os-tv", Shell::Tv, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    assert_eq!(*host.streamed.lock().unwrap(), ["crumpet-os-update install"]);
}

/// Settings › Updates, on whichever layout this is.
fn to_updates_settings(s: &Session) {
    // (What has scrolled out of view is not there to be found.)
    let wide = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    s.ui.window().set_size(slint::LogicalSize::new(wide, 2400.0));
    s.store().set_page(3);
    s.store().set_settings_section(7);
}

/// The TV's settings, from the first tab, as the remote gets there.
fn open_tv_settings(s: &Session) {
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
}

/// Crumpet OS as its command tells of it, with every change of it going well.
fn changed_os(preset: &str, more: &str) -> Arc<crumpet_fetch_install::os::FakeHost> {
    let status = format!(r#"{{"running":"2.1","tested":"2",{more}}}"#);
    let mut host = crumpet_fetch_install::os::demo_host(&Platform::preset(preset).unwrap())
        .command("crumpet-os-update status", 0, &status)
        .command("crumpet-os-update check", 0, &status);
    host.after_update.clear();
    Arc::new(host)
}

const CRUMPET_OS: [(&str, Shell); 3] =
    [("crumpet-os-desk", Shell::Desktop), ("crumpet-os-phone", Shell::Mobile), ("crumpet-os-tv", Shell::Tv)];

/// On Crumpet OS, Arch's packages are found, chosen several at once and added, and one
/// is taken away again, on every layout: asked first each time, and never the running
/// system's own doing, so a restart is offered.
#[test]
fn packages_are_added_to_crumpet_os_and_removed_from_settings() {
    let seed = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);
    for (preset, shell) in CRUMPET_OS {
        let host = changed_os(preset, r#""packages":["fernshell"]"#);
        let s = start_on(preset, shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        let ran = || host.streamed.lock().unwrap().clone();
        let tv = shell == Shell::Tv;
        if tv {
            open_tv_settings(&s);
            s.tv_down_to("Search Arch Linux's packages");
            s.press(Key::Return);
            assert_eq!(s.store().get_osk_target(), 5, "OK brings up the keyboard");
            s.store().invoke_system_search("tidewatch".into());
            s.press(Key::Escape);
        } else {
            to_updates_settings(&s);
            assert!(s.has("This is the tested system, version 2. You added 1 package to it."), "{shell:?}");
            s.app.search_system_packages(&s.ui, "tidewatch");
        }
        let found: Vec<String> = s.store().get_system_found().iter().map(|row| row.name.to_string()).collect();
        assert_eq!(found, ["tidewatch", "tidewatch-plugins"], "{shell:?}");
        if tv {
            for name in ["tidewatch  3.4.1-1", "tidewatch-plugins  3.4.1-1", "Add 2 packages"] {
                s.tv_down_to(name);
                s.press(Key::Return);
            }
        } else {
            s.click("Choose the package tidewatch");
            // (Another search keeps what was chosen.)
            s.app.search_system_packages(&s.ui, "plugins");
            s.click("Choose the package tidewatch-plugins");
            s.click("Add 2 packages");
        }
        assert!(ran().is_empty(), "{shell:?}: asked first");
        assert_eq!(s.store().get_gate_title(), "Add 2 packages to the system?", "{shell:?}");
        let text = s.store().get_gate_text().to_string();
        assert!(text.contains("tidewatch, tidewatch-plugins") && text.contains("goes back by itself"), "{text}");
        s.store().invoke_gate_answer(true);
        assert_eq!(ran(), ["crumpet-os-update add tidewatch tidewatch-plugins"], "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Restart to change the system", "{shell:?}");
        s.store().invoke_gate_answer(false);
        assert_eq!((s.store().get_system_chosen(), s.store().get_system_found().row_count()), (0, 0), "{shell:?}");
        // And one is taken away.
        match tv {
            true => {
                s.tv_up_to("Remove fernshell from the system");
                s.press(Key::Return);
            }
            false => s.click("Remove fernshell from the system"),
        }
        assert_eq!(s.store().get_gate_title(), "Remove this from the system?", "{shell:?}");
        s.store().invoke_gate_answer(true);
        assert_eq!(ran()[1], "crumpet-os-update remove fernshell", "{shell:?}");
    }
}

/// Arch's newest and the way back to the tested system, on every layout; nothing of it
/// while another version waits for a restart, and none of it on another system.
#[test]
fn crumpet_os_moves_to_the_newest_and_back_to_what_was_tested() {
    let seed = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);
    for (preset, shell) in CRUMPET_OS {
        for (row, title, ran) in [
            ("Move everything to Arch's newest", "Move everything to Arch's newest?", "crumpet-os-update newest"),
            ("Back to the tested system", "Go back to the tested system?", "crumpet-os-update tested"),
        ] {
            let host = changed_os(preset, r#""newest":true"#);
            let s = start_on(preset, shell, seed, Some(host.clone()));
            s.app.check_system(&s.ui, false);
            if shell == Shell::Tv {
                open_tv_settings(&s);
                s.tv_down_to(row);
                s.press(Key::Return);
            } else {
                to_updates_settings(&s);
                s.click(row);
            }
            assert_eq!(s.store().get_gate_title(), title, "{shell:?}");
            s.store().invoke_gate_answer(false);
            assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: a no is a no");
            match row.starts_with("Back") {
                true => s.store().invoke_system_to_tested(),
                false => s.store().invoke_system_to_newest(),
            }
            s.store().invoke_gate_answer(true);
            assert_eq!(*host.streamed.lock().unwrap(), [ran], "{shell:?}");
        }
        let host = changed_os(preset, r#""waiting":"2.2""#);
        let s = start_on(preset, shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        s.store().invoke_system_to_newest();
        assert_eq!(s.store().get_gate(), 0, "{shell:?}: nothing is asked that cannot be done");
        assert!(s.store().get_system_not_now().starts_with("Restart this device first"), "{shell:?}");
        assert!(!s.store().get_system_changed(), "{shell:?}");
    }
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.check_system(&s.ui, false);
    assert!(!s.store().get_system_changeable());
}

/// A tested update that an added package holds back is said, with the package's name and
/// one button that settles it; it is not tried by itself.
#[test]
fn an_update_held_back_by_an_added_package_says_so_and_how_to_go_on() {
    let seed = Some(r#"{"settings":{"welcomed":true,"auto_update":true}}"#);
    let held = |packages: &str| {
        format!(
            r#""available":"3","packages":["fernshell","rookery"],"held_back":{{"version":"3","why":"Arch has no package called: rookery.","packages":{packages}}}"#
        )
    };
    for (preset, shell) in CRUMPET_OS {
        for (at_fault, button, runs) in [
            (r#"["rookery"]"#, "Remove and update", "crumpet-os-update install without rookery"),
            ("[]", "Update without your changes", "crumpet-os-update install tested"),
        ] {
            let host = changed_os(preset, &held(at_fault));
            let s = start_on(preset, shell, seed, Some(host.clone()));
            s.app.check_system(&s.ui, false);
            assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: not tried by itself");
            assert_eq!(s.store().get_system_headline(), "An update does not fit what you added", "{shell:?}");
            let detail = s.store().get_system_detail().to_string();
            assert_eq!(detail.contains("with what you added: rookery."), at_fault != "[]", "{detail}");
            assert!(detail.contains("no system updates"), "{detail}");
            s.store().set_page(4);
            assert!(s.has(button), "{shell:?}");
            s.store().invoke_system_repair_now();
            assert_eq!(s.store().get_gate_no(), "Keep for now", "{shell:?}");
            s.store().invoke_gate_answer(true);
            assert_eq!(*host.streamed.lock().unwrap(), [runs], "{shell:?}");
        }
    }
}

/// Where this device asks for its PIN to install or remove apps, it does so for the
/// system too, each time.
#[test]
fn changing_the_system_asks_for_the_pin_where_installing_does() {
    let host = changed_os("crumpet-os-tv", r#""packages":["fernshell"]"#);
    let s = start_on("crumpet-os-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
    s.app.check_system(&s.ui, false);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_gate_pin("2468".into());
    s.store().invoke_set_pin_for_installs(true);
    if s.store().get_gate() == 2 {
        s.store().invoke_gate_pin("2468".into());
    }
    assert!(s.store().get_pin_for_installs());
    for times in 0..2 {
        s.store().invoke_system_remove("fernshell".into());
        assert_eq!(s.store().get_gate(), 2, "the PIN first");
        s.store().invoke_gate_answer(true);
        assert_eq!(host.streamed.lock().unwrap().len(), times, "a yes is not the PIN");
        s.store().invoke_system_remove("fernshell".into());
        s.store().invoke_gate_pin("2468".into());
        assert_eq!(s.store().get_gate_title(), "Remove this from the system?", "then the question");
        s.store().invoke_gate_answer(true);
        assert_eq!(host.streamed.lock().unwrap().len(), times + 1);
        s.store().invoke_gate_answer(false);
    }
}

/// An update that ends with a kernel's files missing, where the folder the computer
/// starts from is closed to the look at the system: Repair, which it is offered with,
/// repairs.
#[test]
fn repair_works_where_only_the_update_could_see_that_the_kernel_is_not_whole() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let mut host = crumpet_fetch_install::os::demo_host(&platform);
        host.install_code = 77; // (Fetch: a kernel is not whole.)
        let host = Arc::new(host);
        let s = start_on("linux-x64-arch", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        assert!(!s.store().get_system_repair(), "{shell:?}: nothing to repair as far as could be seen");
        s.store().set_page(4);
        s.app.update_system(&s.ui);
        let ran = host.streamed.lock().unwrap().len();
        assert!(ran > 0);
        assert!(s.store().get_system_repair(), "{shell:?}: {}", s.store().get_system_detail());
        s.store().invoke_system_repair_now();
        let after = host.streamed.lock().unwrap().clone();
        assert_eq!(after.len(), ran + 1, "{shell:?}: {after:?}");
    }
}

/// Crumpet Browser comes with Crumpet OS, where no package manager knows of it: it was
/// offered for installing, and "Nobody has vetted it" stood first on its page.
#[test]
fn crumpet_browser_is_part_of_crumpet_os_and_said_to_be_crumpets_own() {
    const BROWSER: &str = "github:OnCrumpet/Crumpet-Browser";
    let known = |s: &Session| -> Vec<(i32, String, String)> {
        let row = |c: crumpet_market::Check| (c.mark, c.title.to_string(), c.note.to_string());
        s.store().get_glance_all().iter().map(row).collect()
    };
    let has = |known: &[(i32, String, String)], title: &str| known.iter().any(|(_, t, _)| t == title);
    for (preset, shell) in
        [("crumpet-os-desk", Shell::Desktop), ("crumpet-os-phone", Shell::Mobile), ("crumpet-os-tv", Shell::Tv)]
    {
        let s = start_with(preset, shell, None);
        s.app.open(&s.ui, BROWSER);
        let store = s.store();
        assert!(store.get_can_open() && !store.get_can_uninstall(), "{shell:?}");
        assert!(s.has("Open Crumpet Browser") || s.has("Open"), "{shell:?}");
        let said = known(&s);
        assert!(said.iter().any(|(_, t, n)| t == "Installed" && n == "Part of this system"), "{shell:?}: {said:?}");
        // Said for what it is: no warning, and no review either.
        let own = said.iter().find(|(_, title, _)| title == "Made by Crumpet").expect("who made it");
        assert_eq!((own.0, own.2.as_str()), (1, "Nobody else has reviewed it"), "{shell:?}");
        assert!(!has(&said, "Not reviewed"));
        // It is among what is on the device, and starts as its menu entry says.
        assert!(store.get_also_installed().iter().any(|card| card.id == BROWSER), "{shell:?}");
        // The system brings its updates, and no second copy is put beside it: not by a
        // file's own button, and not with the rest of the favourites.
        let facts: Vec<String> = store.get_safety().iter().map(|fact| fact.text.to_string()).collect();
        assert!(
            facts.iter().any(|text| text == "Updated together with the rest of your system."),
            "{shell:?}: {facts:?}"
        );
        assert!(!facts.iter().any(|text| text.starts_with("Crumpet Market updates it")), "{shell:?}: {facts:?}");
        assert_eq!(store.get_options().row_data(0).expect("a file").verb, "Part of this system", "{shell:?}");
        s.app.install(&s.ui, 0);
        assert_eq!(store.get_toast(), "Crumpet Browser is part of this system and is updated with it.", "{shell:?}");
        store.invoke_toggle_favourite();
        assert!(store.get_is_favourite() && store.get_favourites_to_install() == 0, "{shell:?}");
        assert!(store.get_favourites().iter().all(|card| card.installed), "{shell:?}");
        s.app.install_favourites(&s.ui);
        assert_eq!(store.get_toast(), "Every one of your favourites is already here.", "{shell:?}");
        assert!(s.app.state().installed(BROWSER).is_none(), "{shell:?}");
        s.app.launch(&s.ui);
        assert_eq!(s.web_opened.lock().unwrap().last().unwrap().0, PathBuf::from("crumpet-browser"), "{shell:?}");
    }
    // Anywhere else it is an app to install, and still nobody else's to vouch for.
    let s = start_with("linux-tv", Shell::Tv, None);
    s.app.open(&s.ui, BROWSER);
    let said = known(&s);
    assert!(has(&said, "Made by Crumpet") && !has(&said, "Installed"), "{said:?}");
}

/// A copy the person put beside the system's own is theirs: Crumpet Market updates it and
/// can remove it, and then the page is about the system's copy again.
#[test]
fn a_second_copy_of_the_systems_own_browser_is_the_persons_until_it_is_removed() {
    const BROWSER: &str = "github:OnCrumpet/Crumpet-Browser";
    const SECOND: &str = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:OnCrumpet/Crumpet-Browser","name":"Crumpet Browser","version":"0.0.1"}]}"#;
    let s = start_with("crumpet-os-tv", Shell::Tv, Some(SECOND));
    s.app.open(&s.ui, BROWSER);
    let line = || {
        let all = s.store().get_glance_all();
        let found = all.iter().find(|check| check.title == "Installed").expect("it is installed");
        found.note.to_string()
    };
    let system_updates = || s.store().get_safety().iter().any(|fact| fact.text.starts_with("Updated together with"));
    let verb = || s.store().get_options().row_data(0).expect("a file").verb.to_string();
    assert_eq!((line().as_str(), system_updates()), ("0.0.1", false));
    assert_ne!(verb(), "Part of this system");

    s.app.remove_from_library(&s.ui, BROWSER);
    assert!(s.app.state().installed(BROWSER).is_none());
    assert_eq!((line().as_str(), system_updates()), ("Part of this system", true));
    assert_eq!(verb(), "Part of this system");
}

/// An update of that second copy that was paused, waiting or being looked up when the
/// copy was removed is let go of: it does not put the copy back, and neither its page nor
/// the updates after it are left waiting for it.
#[test]
fn an_update_of_a_removed_second_copy_is_let_go_of() {
    const BROWSER: &str = "github:OnCrumpet/Crumpet-Browser";
    const SECOND: &str = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:OnCrumpet/Crumpet-Browser","name":"Crumpet Browser","version":"0.0.1"}]}"#;
    let other = || Some(("github:kestrel-sh/kestrel".to_string(), "Kestrel".to_string()));
    let gone = |s: &Session, how: &str| {
        let store = s.store();
        assert_eq!((store.get_install_state(), store.get_queued()), (0, false), "{how}");
        assert_eq!(store.get_updating_id(), "", "{how}");
        assert!(s.app.state().installed(BROWSER).is_none(), "{how}");
    };

    let s = start_with("crumpet-os-tv", Shell::Tv, Some(SECOND));
    s.app.open(&s.ui, BROWSER);
    s.app.pause_the_next_download();
    s.app.install(&s.ui, 0);
    assert_eq!(s.store().get_install_state(), 4, "paused");
    s.app.remove_from_library(&s.ui, BROWSER);
    // (Under test a look-up is over at once: as it was while it went on.)
    s.store().set_updating_id(BROWSER.into());
    s.store().invoke_resume_install(BROWSER.into());
    gone(&s, "resumed");

    for by_hand in [true, false] {
        let s = start_with("crumpet-os-tv", Shell::Tv, Some(SECOND));
        s.app.open(&s.ui, BROWSER);
        s.app.hold_download(&s.ui, other());
        s.app.install(&s.ui, 0);
        assert!(s.store().get_queued());
        s.app.remove_from_library(&s.ui, BROWSER);
        if by_hand {
            s.app.install(&s.ui, 0);
            assert_eq!(s.store().get_toast(), "Crumpet Browser is no longer queued");
        }
        s.app.hold_download(&s.ui, None);
        gone(&s, if by_hand { "taken out" } else { "its turn came" });
    }
}

/// Looking for a package of Arch's sends the words to archlinux.org: said where that can be
/// done, on every layout, and nowhere else.
#[test]
fn what_leaves_the_device_names_where_archs_packages_are_looked_for() {
    let updates = "Updating this system: This system's own update servers, and on Arch and CachyOS their news pages";
    let looking = "Looking for one of Arch Linux's packages asks archlinux.org, which is told the words you type";
    for (preset, shell) in CRUMPET_OS {
        let said = |s: &Session, line: &str| {
            if shell == Shell::Tv {
                open_tv_settings(s);
                s.tv_down_to("What leaves this device");
                s.press(Key::RightArrow);
                return s.tv_down_to(line);
            }
            // (Tall enough for the whole of it: what is out of sight is not found.)
            let width = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
            s.ui.window().set_size(slint::LogicalSize::new(width, 4000.0));
            s.store().set_page(3);
            s.store().set_settings_section(3);
            assert!(s.has(line), "{shell:?}: {line}");
        };
        let seed = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);
        let s = start_on(preset, shell, seed, Some(changed_os(preset, r#""packages":[]"#)));
        s.app.check_system(&s.ui, false);
        said(&s, &format!("{updates}\n{looking}"));
        said(&start_with("linux-x64-fedora", shell, seed), updates);
    }
}
