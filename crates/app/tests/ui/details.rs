//! An app's page, and installing from it.

use super::*;

#[test]
fn install_an_appimage_end_to_end() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    s.click("Tidewave");
    assert!(s.store().get_details_open());
    assert!(!s.store().get_details_loading());
    assert_eq!(s.option_labels(), ["RPM package · x86_64", "AppImage · x86_64", "Portable archive · x86_64"]);
    assert_eq!(s.store().get_hidden().row_count(), 13);
    assert_eq!(s.store().get_installed_version(), "");

    // The page leads with the best file; the others are one press away.
    assert!(!s.has("Install AppImage · x86_64"));
    s.click("Files and versions");
    s.click("Install AppImage · x86_64");
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert!(s.store().get_install_message().starts_with("Checksum verified."));
    let file = s.dirs.applications.join("Tidewave-3.4.0-x86_64.AppImage");
    assert!(file.is_file(), "the AppImage is in the Applications folder");
    assert!(s.opened.lock().unwrap().is_empty(), "an AppImage needs no system installer");
    assert_eq!(s.store().get_toast(), "Tidewave is in your library");
    assert_eq!(s.store().get_installed_version(), "v3.4.0");

    // It is in the library, on screen and on disk.
    let saved = s.saved();
    assert_eq!(saved.library.len(), 1);
    assert_eq!(saved.library[0].id, "github:tidewave/tidewave");
    assert_eq!(saved.library[0].name, "Tidewave");
    assert_eq!(saved.library[0].version, "v3.4.0");
    assert!(saved.library[0].store_managed);
    // And in the desktop's app menu, pointing at the file.
    let entry = s.dirs.menu.join("crumpet-github-tidewave-tidewave.desktop");
    let text = std::fs::read_to_string(&entry).expect("a menu entry was written");
    assert!(text.contains("Name=Tidewave\n") && text.contains("Tidewave-3.4.0-x86_64.AppImage"), "{text}");
    assert!(s.store().get_install_message().ends_with("It is in your app menu."));

    // The button that installed it now opens it, as in any store.
    assert!(s.store().get_can_open());
    s.click("Open Tidewave");
    assert_eq!(s.opened.lock().unwrap().last(), Some(&file), "the AppImage itself is started");
    assert_eq!(s.store().get_toast(), "Opening Tidewave…");
    // That stays until its window is there. Any other message has nothing to do with it.
    s.app.another_window_is_in_front(&s.ui);
    assert_eq!(s.store().get_toast(), "");
    s.store().set_toast("Saved".into());
    s.app.another_window_is_in_front(&s.ui);
    assert_eq!(s.store().get_toast(), "Saved");

    // Back on Discover the tile now says so.
    s.click("Back");
    assert!(!s.store().get_details_open());
    let media = s.store().get_sections().iter().find(|row| row.look != 15).unwrap();
    assert!(media.apps.row_data(0).unwrap().installed);

    // Remove it again from the library page: asks first, then deletes the file.
    s.click("Library");
    assert_eq!(s.store().get_page(), 2);
    s.click("Remove Tidewave");
    assert!(file.is_file(), "one click only asks for confirmation");
    s.click("Confirm removing Tidewave");
    assert!(!file.exists(), "the store deletes the AppImage it placed");
    assert!(!entry.exists(), "and takes it out of the app menu");
    assert!(s.saved().shared.library.is_empty());
    assert_eq!(s.store().get_toast(), "Tidewave uninstalled");
    assert!(s.has("Browse apps"), "the empty library offers a way forward");
}

#[test]
fn each_device_is_offered_its_own_file_first() {
    let cases = [
        ("windows-x64", "Installer (.msi) · x86_64"),
        ("windows-arm64", "Installer (.msi) · arm64"),
        ("macos-arm64", "Disk image (.dmg) · universal"),
        ("linux-x64-debian", "Debian package · x86_64"),
        ("linux-x64-arch", "AppImage · x86_64"),
        ("android-arm64", "APK · arm64"),
        ("ios", "iOS app (.ipa)"),
    ];
    for (preset, expected) in cases {
        let s = start(preset, Shell::Desktop);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert_eq!(s.option_labels()[0], expected, "{preset}");
    }
    let tv = start("android-tv", Shell::Tv);
    tv.app.open(&tv.ui, "github:tidewave/tidewave");
    assert_eq!(tv.option_labels()[0], "APK · arm64 · TV");
}

#[test]
fn app_without_a_build_for_this_machine_says_so() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:winspect/winspect");
    assert!(s.store().get_unavailable().contains("Linux"));
    assert_eq!(s.store().get_options().row_count(), 0);
    assert_eq!(s.store().get_hidden().row_count(), 3);
    // Nothing but these lies behind the link, so it names them, and one press lists
    // them. They can still be had: saved to the downloads folder, not installed.
    s.click("Files and versions");
    assert!(s.has("Files that won't work on this device"));
    s.activate("Download anyway: WinspectSetup-0.77-x64.exe");
    assert!(s.store().get_toast().starts_with("Checksum verified. Saved to "), "{}", s.store().get_toast());
    assert!(s.dirs.downloads.join("WinspectSetup-0.77-x64.exe").is_file());
    assert!(s.saved().shared.library.is_empty(), "a file for another device is not an installed app");
}

#[test]
fn the_app_page_warns_about_what_matters() {
    // A current, stable release: nothing to warn about.
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert_eq!(s.store().get_warning(), "");
    assert!(!s.store().get_release_age().is_empty());

    // The AUR's own "out of date" flag is passed on.
    let arch = start("linux-x64-arch", Shell::Desktop);
    arch.app.open(&arch.ui, "aur:quillfeed");
    // It is said once, in the line on whether the app is looked after.
    assert_eq!(arch.store().get_health(), "Its package is behind the app's newest version.");
    assert_eq!((arch.store().get_health_state(), arch.store().get_warning().as_str()), (2, ""));

    // An abandoned project says so; so does a pre-release.
    arch.app.open(&arch.ui, "github:oldtimer/relic");
    assert!(arch.store().get_health().starts_with("No new version in "), "{}", arch.store().get_health());
    assert_eq!(arch.store().get_health_state(), 3);
    assert!(arch.store().get_release_age().ends_with("years ago"));
    arch.app.open(&arch.ui, "github:edge-labs/nightjar");
    assert!(arch.store().get_warning().contains("pre-release"), "{}", arch.store().get_warning());
    assert_eq!(arch.store().get_app().version, "v0.9.0-beta.3");
}

#[test]
fn an_older_version_can_be_chosen_and_installed() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    let versions: Vec<String> = s.store().get_versions().iter().map(|v| v.to_string()).collect();
    assert_eq!(versions, ["v1.21.0", "v1.20.0"]);
    assert_eq!(s.store().get_selected_version(), 0);
    assert_eq!(s.store().get_app().version, "v1.21.0");
    assert_eq!(s.store().get_options().row_count(), 2);

    assert!(!s.has("Version v1.20.0"), "older versions are not in the way");
    s.click("Files and versions");
    s.click("Version v1.20.0");
    assert_eq!(s.store().get_selected_version(), 1);
    assert_eq!(s.store().get_app().version, "v1.20.0");
    assert_eq!(s.store().get_options().row_count(), 1, "the older release had one Linux x86_64 file");
    assert_eq!(s.store().get_release_date(), "2026-09-14");
    assert!(s.store().get_warning().contains("older version"), "{}", s.store().get_warning());

    s.app.install(&s.ui, 0);
    assert_eq!(s.store().get_install_state(), 2);
    assert_eq!(s.saved().shared.library[0].version, "v1.20.0");
    assert_eq!(s.store().get_installed_version(), "v1.20.0");
    // The library knows a newer one exists, without another request.
    assert_eq!(s.store().get_updates_count(), 1);
    assert_eq!(s.store().get_library().row_data(0).unwrap().status_text, "Update available: v1.21.0");

    // Back to the newest: the warning goes away.
    s.click("Version v1.21.0");
    assert_eq!(s.store().get_warning(), "");
    assert_eq!(s.store().get_options().row_count(), 2);

    // An app with a single usable release shows no picker.
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert_eq!(s.store().get_versions().row_count(), 1);
    assert!(!s.has("Version v3.4.0"));
    // Out-of-range selections are ignored.
    s.store().invoke_select_version(7);
    assert_eq!(s.store().get_selected_version(), 0);
}

#[test]
fn failed_lookups_can_be_retried() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:nobody/nothing");
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_details_error(), "GitHub has no project called “nobody/nothing”.");
    assert_eq!(s.store().get_app().source, "GitHub", "the page still says where it looked");
    assert!(s.has("Try again"));
    s.click("Try again");
    assert!(!s.store().get_details_error().is_empty(), "still failing, still explained");
    assert!(!s.store().get_details_loading());

    s.app.open(&s.ui, "not an id");
    assert!(s.store().get_details_error().contains("not an app id"));
}

// (One of the two is a package for pacman, installed through the stand-in for the
// password prompt, which the tests only have on Unix.)
#[cfg(unix)]
#[test]
fn a_download_asked_for_while_another_is_going_waits_its_turn() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let names = |s: &Session| -> Vec<String> { s.saved().shared.library.iter().map(|a| a.name.clone()).collect() };
    // Something else is downloading.
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.app.install(&s.ui, 0);
    assert!(s.store().get_queued() && s.store().get_install_state() == 0);
    assert_eq!(s.store().get_toast(), "Tidewave is queued. It starts when Kestrel has finished.");
    assert!(names(&s).is_empty(), "nothing has started");
    // Asked again, it leaves the queue.
    s.app.install(&s.ui, 0);
    assert!(!s.store().get_queued());
    assert_eq!(s.store().get_toast(), "Tidewave is no longer queued");
    // Two wait, and the person moves on to some other page; its own page remembers.
    s.app.install(&s.ui, 0);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.store().get_queued());
    s.app.install(&s.ui, 0);
    assert!(s.store().get_queued());
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(s.store().get_queued(), "still waiting when its page is opened again");
    s.app.open(&s.ui, "pacman:harbor");
    // The first finishes: the others follow, in the order they were asked for.
    s.app.hold_download(&s.ui, None);
    let mut installed = names(&s);
    installed.sort();
    assert_eq!(installed, ["Lumen", "Tidewave"]);
    assert_eq!(
        (s.store().get_queued(), s.store().get_install_state()),
        (false, 0),
        "the page that is open is left alone"
    );
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(!s.store().get_queued() && !s.store().get_installed_version().is_empty());

    // An update asked for from the Library while something downloads waits as well.
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_KESTREL));
    s.app.check_updates(&s.ui, false);
    s.app.hold_download(&s.ui, Some(("github:tidewave/tidewave".into(), "Tidewave".into())));
    s.app.update_app(&s.ui, "github:kestrel-sh/kestrel");
    assert_eq!(s.saved().shared.library[0].version, "v1.20.0");
    s.app.hold_download(&s.ui, None);
    assert_eq!(s.saved().shared.library[0].version, "v1.21.0");
}

#[test]
fn unsafe_links_are_refused() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_open_url("file:///etc/passwd".into());
    assert!(s.store().get_toast_is_error());
    assert!(s.store().get_toast().contains("not an https link"));
}

#[test]
fn an_app_page_says_what_the_project_is() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#));
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    let about = s.store().get_about().to_string();
    // Its opening line is the one already under its name: not said twice.
    let summary = s.store().get_app().summary.to_string();
    assert!(summary.starts_with("Fast, keyboard-driven text editor"), "{summary}");
    assert!(about.starts_with("Features") && !about.contains(summary.trim_end_matches('.')), "{about}");
    assert!(about.contains("•  Works offline") && !about.contains("badge") && !about.contains('<'), "{about}");
    assert!(s.has("About"));
    // A package from a repository has no README to show, and the page says nothing rather
    // than keeping the previous app's text.
    s.app.open(&s.ui, "apt:harbor");
    assert_eq!(s.store().get_about(), "");
}

#[test]
fn a_tile_opens_its_page_and_the_page_installs() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    // A card has no button of its own: pressing it only opens the page.
    s.activate("Kestrel");
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_app().id, "github:kestrel-sh/kestrel");
    assert_eq!(s.store().get_install_state(), 0, "opening a page never installs anything by itself");
    assert!(s.saved().shared.library.is_empty());

    // (Its file here is an archive, unpacked into a place of its own.)
    s.click("Install");
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(s.saved().shared.library[0].id, "github:kestrel-sh/kestrel");
}

/// An install that failed is told in its parts on every layout: one short line by
/// the button, the reason for whoever asks ("More info" on a desk and a phone, the
/// Safety card on a TV), and a log. The tool's own words are never the line.
#[test]
#[cfg(unix)]
fn a_failed_install_says_a_short_line_and_keeps_the_reason_for_whoever_asks() {
    use std::os::unix::fs::PermissionsExt;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        // pacman, through the password prompt, ends with an error and says why.
        std::fs::write(&s.dirs.elevate, "#!/bin/sh\necho 'error: target not found: swiftkernel' >&2\nexit 1\n")
            .unwrap();
        std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
        s.app.open(&s.ui, "pacman:swiftkernel");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 3, "{shell:?}");
        let problem = s.store().get_install_problem();
        assert_eq!(problem.summary, "swiftkernel could not be installed.", "{shell:?}");
        assert_eq!(problem.detail, "pacman said: error: target not found: swiftkernel", "{shell:?}");
        // "Try again" is the page's own main button: no second one beside the line.
        assert!(problem.log && problem.action_label.is_empty(), "{shell:?}");
        assert_eq!(s.store().get_install_message(), "swiftkernel could not be installed.");
        if shell != Shell::Tv {
            assert!(s.has("swiftkernel could not be installed."), "{shell:?}: the line is on the page");
            assert!(!s.has(problem.detail.as_str()), "{shell:?}: the reason waits to be asked for");
            s.click("More info");
            assert!(s.has(problem.detail.as_str()), "{shell:?}: and opens in place");
        }
        // The list of everything known of it has both, on every layout.
        let known: Vec<crumpet_market::Check> = s.store().get_glance_all().iter().collect();
        let stopped =
            known.iter().find(|check| check.title == "The install stopped").expect("said among what is known");
        assert!(stopped.more.contains("could not be installed.") && stopped.more.contains("pacman said:"), "{shell:?}");
        // Trying again clears it while the new try is under way or done.
        std::fs::write(&s.dirs.elevate, "#!/bin/sh\nexit 0\n").unwrap();
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 2, "{shell:?}");
        assert_eq!(s.store().get_install_problem().summary, "", "{shell:?}");
    }
}

/// An install that fails while its page is not open (here: "Install them all") is
/// said in a short message with "Show", which opens the page; the page then says
/// why, as it would have. On a TV the message has no button: the corner card, one
/// press right of This TV, opens it.
#[test]
#[cfg(unix)]
fn an_install_that_failed_elsewhere_is_one_press_from_its_page() {
    use std::os::unix::fs::PermissionsExt;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let wanted = r#"{"settings":{"welcomed":true},
            "favourites":[{"id":"flathub:io.quillpad.Quillpad","name":"Quillpad"}]}"#;
        let s = start_with("linux-x64-arch", shell, Some(wanted));
        // Flatpak ends with an error and says why.
        std::fs::create_dir_all(s.dirs.flatpak.parent().unwrap()).unwrap();
        std::fs::write(&s.dirs.flatpak, "#!/bin/sh\necho 'error: No space left on device' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
        s.store().invoke_install_favourites();
        // One line, with no error glued after the name.
        assert_eq!(s.store().get_toast(), "Quillpad could not be installed.", "{shell:?}");
        assert!(s.store().get_toast_is_error());
        assert_eq!(s.store().get_toast_opens(), "flathub:io.quillpad.Quillpad", "{shell:?}");
        assert!(!s.store().get_details_open());
        // And in the corner of every page (the desk's sidebar), until its page is seen:
        // the way to it on a TV, where the message has no button.
        let corner = "Quillpad could not be installed. Open its page to see why.";
        assert!(s.store().get_corner_failed() && s.has(corner), "{shell:?}");
        match shell {
            Shell::Tv => s.click(corner),
            _ => s.click("Show what happened"),
        }
        assert!(!s.has(corner) && s.store().get_corner_id().is_empty(), "{shell:?}: seen, so gone");
        assert!(s.store().get_details_open(), "{shell:?}");
        assert_eq!(s.store().get_app().id, "flathub:io.quillpad.Quillpad");
        if shell != Shell::Tv {
            assert_eq!(s.store().get_toast(), "", "{shell:?}: the message has done its work");
        }
        // The page says what the message could not.
        assert_eq!(s.store().get_install_state(), 3, "{shell:?}");
        let problem = s.store().get_install_problem();
        assert_eq!(problem.summary, "Quillpad could not be installed.");
        assert_eq!(problem.detail, "Flatpak said: error: No space left on device");
        // An ordinary message has no such button.
        s.store().invoke_close_details();
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert_eq!(s.store().get_install_state(), 0, "{shell:?}: and another app's page says nothing of it");
        assert_eq!(s.store().get_install_problem().summary, "");
    }
}

#[test]
fn a_repository_package_installs_with_one_press() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "pacman:swiftkernel");
    assert!(s.store().get_details_open());
    s.click("Install");
    assert!(s.saved().shared.library.is_empty(), "pacman keeps track of it, not the store's library");
    #[cfg(unix)]
    {
        assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
        let asked = std::fs::read_to_string(s.dirs.elevate.with_extension("log")).unwrap();
        assert_eq!(asked.trim(), "pacman -S --noconfirm --needed swiftkernel", "run through the password prompt");
        assert_eq!(s.store().get_installed_version(), "6.17.4-2");
        assert_eq!(s.store().get_toast(), "swiftkernel is installed");
    }
}

#[test]
fn an_app_page_shows_pictures_from_the_readme() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(s.store().get_screenshots().row_count(), 3, "the logo and the badge are not screenshots");
    assert!(s.has("Picture 1 of 3"));
    let first = s.store().get_screenshots().row_data(0).unwrap();
    assert_eq!((first.size().width, first.size().height), (800, 500));
    assert!(s.dirs.cache.join("screenshots").read_dir().unwrap().count() >= 3, "they are kept for next time");

    // A package has no README, and the last app's pictures do not linger.
    s.app.open(&s.ui, "apt:harbor");
    assert_eq!(s.store().get_screenshots().row_count(), 0);
}

#[test]
fn an_apps_page_says_where_it_comes_from_and_links_to_its_page_there() {
    let s = start("linux-x64-arch", Shell::Desktop);
    // From a project's releases: the repository is a press away.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(s.store().get_source_page(), "https://github.com/lumen-labs/lumen");
    assert!(s.has("Comes from GitHub") || s.has("Installing from GitHub"), "the source is named by the button");
    // Its page there is among the links under About.
    s.click("About");
    s.activate("See it on GitHub");
    assert_eq!(s.opened.lock().unwrap().last().unwrap(), &PathBuf::from("https://github.com/lumen-labs/lumen"));

    // From a store: its listing there, not the project's own website.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_source_page(), "https://flathub.org/apps/io.quillpad.Quillpad");
    s.click("About");
    assert!(s.has("See it on Flathub"));

    // A phone's page says it too.
    let phone = start("android-arm64", Shell::Mobile);
    phone.app.open(&phone.ui, "github:lumen-labs/lumen");
    // (Wide and tall enough for the last tab and what is under it to be in view:
    // on a phone a person slides the tabs along to it.)
    phone.ui.window().set_size(slint::LogicalSize::new(760.0, 4000.0));
    phone.click("About");
    assert!(phone.has("See it on GitHub"));
}

#[test]
fn apps_that_do_not_run_here_can_be_shown_and_are_marked_not_installable() {
    let s = start("android-arm64", Shell::Mobile);
    s.app.search(&s.ui, "monitor");
    let usual = s.store().get_results().row_count();
    assert!(s.store().get_search_note().contains("do not work on this device"));

    // Settings has the switch; with it on, the same search finds them too.
    s.store().invoke_set_show_everything(true);
    assert!(s.saved().settings.show_everything);
    s.app.search(&s.ui, "monitor");
    let cards: Vec<AppCard> = s.store().get_results().iter().collect();
    assert_eq!(cards.len(), usual + 2);
    assert!(!s.store().get_search_note().contains("do not work on this device"));
    let marked: Vec<&AppCard> = cards.iter().filter(|card| card.headline == "Not for this device").collect();
    assert_eq!(marked.len(), 2);
    assert_eq!(cards.last().unwrap().headline, "Not for this device", "they come last");
    assert!(marked.iter().all(|card| card.stat == "Not for this device" && card.rating.is_empty()));
    // No quick Install on those.
    let name = marked[0].name.to_string();
    assert!(!s.has(&format!("Install {name} now")));

    // Off again: as before.
    s.store().invoke_set_show_everything(false);
    s.app.search(&s.ui, "monitor");
    assert_eq!(s.store().get_results().row_count(), usual);
}

#[test]
fn a_picture_on_an_apps_page_opens_large_and_is_put_away_again() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian", shell);
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        assert_eq!(s.store().get_screenshots().row_count(), 2);
        assert_eq!(s.store().get_picture(), -1, "nothing is large until a picture is pressed");
        assert!(!s.has("Picture 1 of 2, large"));

        s.activate("Picture 1 of 2");
        assert_eq!(s.store().get_picture(), 0);
        assert!(s.has("Picture 1 of 2, large"));
        // The arrows go to the next picture and back, and stop at both ends.
        assert!(!s.has("Previous picture"));
        s.activate("Next picture");
        assert!(s.has("Picture 2 of 2, large") && !s.has("Next picture"));
        s.press(Key::RightArrow);
        assert_eq!(s.store().get_picture(), 1, "there is no third");
        s.press(Key::LeftArrow);
        assert_eq!(s.store().get_picture(), 0);

        // Escape puts the picture away and leaves the app's page open.
        s.press(Key::Escape);
        assert_eq!(s.store().get_picture(), -1);
        assert!(s.store().get_details_open());
        // And then Escape is the page's again.
        s.press(Key::Escape);
        assert!(!s.store().get_details_open());

        // The cross closes it too, and another app's page starts with nothing large.
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        s.activate("Picture 2 of 2");
        s.activate("Close");
        assert_eq!(s.store().get_picture(), -1);
        s.activate("Picture 2 of 2");
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        assert_eq!(s.store().get_picture(), -1);
    }
}

#[test]
fn an_installs_log_is_on_the_apps_page_folded_away_until_asked_for() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    s.click("Tidewave");
    assert_eq!(s.store().get_install_log(), "", "nothing has been installed yet");
    assert!(!s.has("Show the install log"));

    s.click("Install");
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    // It says what was fetched, from where, how it was checked and how it ended.
    let log = s.store().get_install_log().to_string();
    assert!(log.starts_with("Tidewave · RPM package · x86_64\ngithub:tidewave/tidewave\nCrumpet Market "), "{log}");
    assert!(log.contains("\nFetching https://") && log.contains("SHA-256") && log.contains("\nDone: "), "{log}");
    // Not shown until asked for, under Manage.
    assert!(!s.store().get_log_open());
    s.click("Manage");
    assert!(s.has("Show the install log") && !s.has("Copy the log"));
    s.activate("Show the install log");
    assert!(s.store().get_log_open());
    assert!(s.has("Hide the install log") && s.has("Copy the log"));

    // Another app's page has no log of its own, and this one's is still there on
    // coming back, folded away again.
    s.click("Back");
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(s.store().get_install_log(), "");
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(s.store().get_install_log().contains("\nDone: "));
    assert!(!s.store().get_log_open());
}

#[test]
fn the_first_install_from_a_source_nobody_checks_is_explained_once() {
    let unwarned = Some(r#"{"settings":{"welcomed":true,"warned_sources":[]}}"#);
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start_with("linux-x64-fedora", shell, unwarned);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.store().invoke_install(0);
        // Nothing starts until the person has read what is different about GitHub.
        assert_eq!(s.store().get_gate(), 1, "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Your first install from GitHub");
        assert!(s.store().get_gate_text().starts_with("GitHub has no review process."));
        assert_eq!(s.store().get_install_state(), 0);

        // Stepping back installs nothing and remembers nothing: it is said again.
        s.store().invoke_gate_answer(false);
        assert_eq!((s.store().get_gate(), s.store().get_install_state()), (0, 0));
        assert!(s.saved().settings.warned_sources.is_empty());
        s.store().invoke_install(0);
        assert_eq!(s.store().get_gate(), 1);

        // Going on installs it, and GitHub is not explained a second time.
        s.store().invoke_gate_answer(true);
        assert_eq!(s.store().get_gate(), 0);
        assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
        assert_eq!(s.saved().settings.warned_sources, ["github"]);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        s.store().invoke_install(0);
        assert_eq!(s.store().get_gate(), 0, "{shell:?}");
    }
}

#[test]
fn an_apps_page_says_what_its_source_does_to_keep_the_person_safe() {
    use crumpet_kit::ui::SafetyFact;
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let facts: Vec<SafetyFact> = s.store().get_safety().iter().collect();
    assert_eq!(facts.len(), 5);
    // Nobody checks GitHub (a risk); this file has a checksum beside it (a protection).
    assert_eq!((facts[0].mark, facts[0].text.as_str()), (2, "GitHub has no review process. Anyone can publish there."));
    assert_eq!(
        (facts[2].mark, facts[2].text.as_str()),
        (0, "Crumpet Market checks that the download is the genuine file.")
    );
    // The verdict is in view in a few words; the facts are one press below it.
    let verdict: Vec<(i32, String)> = s.store().get_verdict().iter().map(|b| (b.mark, b.text.to_string())).collect();
    assert_eq!(
        verdict,
        [(2, "Not reviewed".to_string()), (2, "Not sandboxed".to_string()), (0, "Download checked".to_string())]
    );
    s.click("Safety");
    assert!(!s.has("GitHub security details"), "folded away until asked for");
    s.click("Show the security details");
    assert!(s.has("GitHub security details"));
    assert!(!s.has("Compare with the other sources"), "there is no other source to compare with");
    s.click("Hide the security details");
    assert!(!s.has("GitHub security details"));
    // Where the facts are the point, they start open: a build script from the AUR.
    s.app.open(&s.ui, "aur:quillfeed");
    s.click("Safety");
    assert!(s.store().get_safety_open() && s.has("AUR security details"));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(!s.store().get_safety_open());

    // An app with a second source: the same questions for that one, a press away.
    s.store().invoke_search("relay".into());
    let lead = s.store().get_results().iter().find(|card| card.more_sources >= 1).expect("relay has two sources");
    s.app.open(&s.ui, &lead.id);
    let others: Vec<crumpet_market::SourceSafety> = s.store().get_other_sources().iter().collect();
    assert_eq!(others.len(), s.store().get_app_sources().row_count() - 1);
    assert_eq!(others[0].facts.row_count(), 5);
    assert!(!s.has("Use this source"));
    s.click("Safety");
    s.click("Show the security details");
    s.click("Compare with the other sources");
    assert!(s.has(&format!("Use this source: {}", others[0].label)));
    s.click(&format!("Use this source: {}", others[0].label));
    assert_eq!(s.store().get_app().id, others[0].id);
}

#[test]
fn the_safety_lines_follow_the_file_and_the_source_is_a_press_away() {
    let unwarned = Some(r#"{"settings":{"welcomed":true,"warned_sources":[]}}"#);
    let s = start_with("linux-x64-fedora", Shell::Desktop, unwarned);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert_eq!(s.option_labels(), ["RPM package · x86_64", "AppImage · x86_64", "Portable archive · x86_64"]);
    let said = |facts: slint::ModelRc<crumpet_kit::ui::SafetyFact>| {
        facts.iter().map(|f| f.text.to_string()).collect::<Vec<_>>()
    };
    // The page speaks of the file its button installs: a package for the system.
    let page = said(s.store().get_safety());
    assert!(page[3].starts_with("Not sandboxed. Installing it needs administrator rights"), "{page:?}");
    // Each other file says only what would be different for it.
    let options: Vec<crumpet_market::OptionRow> = s.store().get_options().iter().collect();
    assert!(said(options[0].safety.clone()).is_empty());
    assert_eq!(said(options[1].safety.clone()), ["Not sandboxed. It can access your files and anything else you can."]);
    // (An archive is unpacked and kept up to date here like the AppImage.)
    assert_eq!(said(options[2].safety.clone()), said(options[1].safety.clone()));

    // The word before a first install ends on the word of the button that was pressed.
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_gate_yes().as_str()), (1, "Install"));
    s.store().invoke_gate_answer(false);
    // (On Windows an archive is still only fetched.)
    let windows = start_with("windows-x64", Shell::Desktop, unwarned);
    windows.app.open(&windows.ui, "github:kestrel-sh/kestrel");
    assert!(windows.option_labels()[0].starts_with("Portable archive"), "{:?}", windows.option_labels());
    windows.store().invoke_install(0);
    assert_eq!(windows.store().get_gate_yes(), "Download");
    windows.store().invoke_gate_answer(false);

    // Its page at the source opens in the person's browser.
    s.click("Safety");
    s.click("Show the security details");
    s.click("See it on GitHub");
    assert_eq!(*s.opened.lock().unwrap(), [PathBuf::from("https://github.com/tidewave/tidewave")]);
}

#[test]
fn an_apps_page_says_whether_it_is_looked_after_and_keeps_the_fine_print_a_press_away() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    // One line on its health, and its licence in words everyone knows.
    assert!(s.store().get_health().starts_with("Actively maintained: new version "), "{}", s.store().get_health());
    assert_eq!(s.store().get_health_state(), 1);
    assert_eq!(
        (s.store().get_license_kind().as_str(), s.store().get_license().as_str()),
        ("Open source", "GPL-3.0-or-later")
    );
    // The exact licence and what the store knows it as are one press below.
    s.click("About");
    assert!(!s.has("Exact licence: GPL-3.0-or-later") && !s.has("Exact licence"));
    s.click("Technical details");
    let rows: Vec<(String, String, bool)> =
        s.store().get_technical().iter().map(|d| (d.name.to_string(), d.value.to_string(), d.copy)).collect();
    assert!(rows.contains(&("Exact licence".to_string(), "GPL-3.0-or-later".to_string(), false)), "{rows:?}");
    assert!(rows.contains(&(
        "Known to Crumpet Market as".to_string(),
        "flathub:io.quillpad.Quillpad".to_string(),
        true
    )));
    assert!(s.has("Copy Known to Crumpet Market as"));
    // A file with a published checksum shows it, to be copied.
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let checksum = s.store().get_technical().iter().find(|d| d.name == "Checksum (SHA-256)").expect("a checksum");
    assert!(checksum.copy && checksum.value.len() == 64, "{}", checksum.value);
}

#[test]
fn an_apps_page_lists_similar_apps_to_weigh_against_it() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
        let similar: Vec<String> = s.store().get_similar().iter().map(|card| card.name.to_string()).collect();
        assert_eq!(similar, ["Sundial"], "{shell:?}: what Flathub files under the same kind");
        // This app first, then the other, by the same few facts.
        let weighed: Vec<crumpet_market::Weighed> = s.store().get_weighed().iter().collect();
        assert_eq!((weighed[0].name.as_str(), weighed[1].name.as_str()), ("Quillpad", "Sundial"));
        assert_eq!((weighed[1].licence.as_str(), weighed[1].price.as_str()), ("Open source", "Free"));
        assert_eq!(weighed[1].safety, "Reviewed by Flathub, Sandboxed");
        assert!(
            weighed[1].line.contains("Open source") && weighed[1].line.contains("Sandboxed"),
            "{}",
            weighed[1].line
        );
        // Side by side, on both: the phone's table slides sideways.
        // (Pressed on the desktop layout; the phone's page is longer than the
        // test's window, and its rows are the same ones.)
        if shell == Shell::Desktop {
            s.click("Compare these apps side by side");
            assert!(s.has("Hide the comparison"));
            // Choosing one opens its page, which lists this one in turn.
            s.click("Open Sundial");
        } else {
            // (Its button is there too, below what the test's window shows: seen
            // in a picture of the real app, where the table slides sideways.)
            s.app.open(&s.ui, "flathub:org.sundial.Sundial");
        }
        assert_eq!(s.store().get_app().id, "flathub:org.sundial.Sundial");
        let back: Vec<String> = s.store().get_similar().iter().map(|card| card.name.to_string()).collect();
        assert_eq!(back, ["Quillpad"]);
    }
}

#[test]
fn another_source_of_an_app_says_what_would_be_different() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_search("relay".into());
    let lead = s.store().get_results().iter().find(|card| card.more_sources >= 1).expect("relay has two sources");
    s.app.open(&s.ui, &lead.id);
    let notes = s.store().get_source_notes().to_string();
    let other = s.store().get_app_sources().iter().find(|source| !source.on).unwrap();
    // Why this one is shown first, as it was decided; then how the other differs.
    let (why, differs) = notes.split_once('\n').expect("two lines");
    // (Relay's package leads its project: the system's packagers review it and the
    // system's updates keep it up to date.)
    assert!(why.starts_with("This source is shown first because it does more to keep you safe"), "{why}");
    assert!(differs.starts_with(&format!("{}: ", other.label)), "{notes}");
    // On the other source's page nothing is claimed about first place.
    s.app.open(&s.ui, &other.id);
    assert!(!s.store().get_source_notes().contains("shown first"), "{}", s.store().get_source_notes());
    // An app with one source has nothing to set it against.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_source_notes(), "");
}

#[test]
#[cfg(unix)]
fn an_app_that_changed_hands_says_so_and_asks_before_it_is_installed_again() {
    // In the library from an earlier install, when someone else published it.
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"flathub:io.quillpad.Quillpad","name":"Quillpad",
        "version":"4.1.0","seen":{"publisher":"Somebody Else"}}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
    fake_flatpak(&s);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    let change = "Its publisher is now listed as Quillpad contributors. It was Somebody Else when you installed it.";
    assert_eq!(s.store().get_warning(), format!("Changed since you installed it. {change}"));
    // The update waits for a word from the person.
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_gate_yes().as_str()), (1, "Install anyway"));
    assert!(s.store().get_gate_text().starts_with(change), "{}", s.store().get_gate_text());
    s.store().invoke_gate_answer(false);
    assert_eq!(s.store().get_install_state(), 0, "nothing is installed on a no");
    assert_eq!(s.saved().shared.library[0].version, "4.1.0");
    // Going on installs it, and who publishes it now is what is kept.
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    let kept = s.saved().shared.library[0].clone();
    assert_eq!((kept.version.as_str(), kept.seen.unwrap().publisher.as_str()), ("4.2.0", "Quillpad contributors"));
    // It is not news the next time.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_warning(), "");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate(), 0);
}

#[test]
#[cfg(unix)]
fn a_first_install_keeps_who_published_it_and_asks_nothing() {
    let s = start("linux-x64-arch", Shell::Desktop);
    fake_flatpak(&s);
    s.app.open(&s.ui, "flathub:org.sundial.Sundial");
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_install_state()), (0, 2), "{}", s.store().get_install_message());
    assert_eq!(s.saved().shared.library[0].seen.clone().unwrap().publisher, "Sundial project");
}

/// A version that differs is not always newer: the page calls it an update only when
/// the one offered is, as the update check decides.
#[test]
fn a_step_back_is_never_called_an_update() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let offered = s.store().get_app().version.to_string();
    assert_eq!(offered, "v3.4.0");
    // Ahead of what is offered (a test build, say): installed, not "update".
    s.store().set_installed_version("v3.5.0-beta.2".into());
    s.click("Manage");
    assert!(s.has("Installed  ·  v3.5.0-beta.2"), "a newer one installed is not out of date");
    // Behind it: an update.
    s.store().set_installed_version("v3.3.0".into());
    assert!(s.has("Update available  ·  you have v3.3.0, latest is v3.4.0"));
    // The same version written another way: installed.
    s.store().set_installed_version("3.4.0".into());
    assert!(s.has("Installed  ·  3.4.0"));
}

/// A game whose anti-cheat keeps it from being played here leads with that: said under
/// the button, which is no longer the one the page invites, and nothing says it "works
/// on" this device. Its tile offers no quick install.
#[test]
fn a_game_blocked_here_leads_with_the_block() {
    let s = start("linux-x64-debian", Shell::Desktop);
    // Tall enough for the whole page to be in view, the Information table included.
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 4000.0));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let best = s.store().get_options().row_data(0).unwrap().label.to_string();
    s.click("About");
    assert!(s.has(&format!("Install {best}")) && s.has("Works on"));
    // As the page is for such a game (here made so by hand: the demo has none).
    let mut card = s.store().get_app();
    card.alert = "Blocked on Linux".into();
    s.store().set_app(card.clone());
    let said = "AreWeAntiCheatYet reports that it does not work on Linux because its makers have set its anti-cheat to refuse Proton.";
    s.store().set_runs(said.into());
    s.store().set_runs_state(3);
    assert!(s.has(&format!("Install anyway {best}")), "the button says it would go against the warning");
    assert!(s.has(said), "the block is said");
    assert!(!s.has("Works on"), "and the page does not say it works here");

    // Its tile: the warning, and no button to install it from the list.
    card.name = "Blockedgame".into();
    let section = crumpet_market::Section {
        title: "Test".into(),
        apps: slint::ModelRc::new(slint::VecModel::from(vec![card])),
        ..Default::default()
    };
    s.store().set_details_open(false);
    s.store().set_sections(slint::ModelRc::new(slint::VecModel::from(vec![section])));
    assert!(s.has("Blockedgame") && !s.has("Install Blockedgame now"));
}

/// The link beside the main button says what really lies behind it. An app that comes
/// one way, in one version, with nothing left out, is not said to have other versions
/// and files: its link is "What will happen?", and one press shows the steps.
#[test]
fn an_app_that_comes_one_way_is_not_said_to_have_other_versions_and_files() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        // One package, one version, nothing left out.
        s.app.open(&s.ui, "pacman:harbor");
        assert_eq!((s.store().get_options().row_count(), s.store().get_hidden().row_count()), (1, 0));
        assert!(!s.has("Files and versions"), "{shell:?}");
        let steps: Vec<String> =
            s.store().get_options().iter().next().unwrap().steps.iter().map(|step| step.to_string()).collect();
        assert!(!steps.is_empty());
        let first = format!("1.  {}", steps[0]);
        assert!(!s.has(&first), "{shell:?}: not before it is asked for");
        // What installing it does is told under Safety.
        s.ui.window().set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 412.0 } else { 1280.0 }, 4000.0));
        s.click("Safety");
        assert!(s.has(&first), "{shell:?}: the steps, at one press");
        // Several files, two versions and files left out: those have their tab.
        s.app.open(&s.ui, "github:kestrel-sh/kestrel");
        assert!(s.has("Files and versions"), "{shell:?}");
    }
    // A TV has a tab for files and versions only where there are some to choose.
    let tv = start("linux-x64-arch", Shell::Tv);
    tv.app.open(&tv.ui, "pacman:harbor");
    assert!(!tv.has("Files and versions"));
    tv.app.open(&tv.ui, "github:kestrel-sh/kestrel");
    tv.activate("Files and versions");
    assert!(tv.has("Change version"));
}

/// Where all that lies behind it is files left out as not for this device, the link
/// says that, with how many, and opens straight onto them: it does not promise
/// versions and files and then show one more small link somewhere else.
#[test]
fn a_page_with_only_files_for_other_devices_names_them_and_opens_onto_them() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("android-arm64", shell);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        let hidden: Vec<String> = s.store().get_hidden().iter().map(|row| row.file.to_string()).collect();
        assert_eq!((s.store().get_options().row_count(), hidden.len()), (0, 12));
        assert!(!s.has(&hidden[0]), "{shell:?}: not listed before it is asked for");
        // (Tall enough for the whole list to be in view on a phone too.)
        s.ui.window().set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 412.0 } else { 1280.0 }, 4000.0));
        s.click("Files and versions");
        assert!(s.has("Files that won't work on this device"), "{shell:?}: said for what they are");
        assert!(s.has(&hidden[0]) && s.has(&hidden[11]), "{shell:?}: all of them, at once");
        s.click("Overview");
        assert!(!s.has(&hidden[0]), "{shell:?}: and put away again");
    }
}

#[test]
fn what_comes_with_a_gog_game_is_listed_to_download() {
    use crumpet_fetch_accounts::gog_account::Extra;
    let extra = |id: u64, name: &str, kind: &str, count: u32, size: u64| Extra {
        id,
        name: name.into(),
        kind: kind.into(),
        count,
        total_size: size,
        files: Vec::new(),
    };
    let list = [
        extra(11, "soundtrack (MP3)", "audio", 1, 314_572_800),
        extra(12, "wallpapers", "wallpapers", 18, 100_663_296),
    ];
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_extras().row_count(), 0, "not signed in, so owning nothing: nothing listed");
    s.app.show_extras(&s.ui, 1207658924, &list);
    let rows: Vec<_> = s.store().get_extras().iter().collect();
    assert_eq!((rows[0].name.as_str(), rows[0].about.as_str()), ("Soundtrack (MP3)", "Music  ·  300 MB"));
    assert_eq!(rows[1].about, "Wallpapers  ·  18 files  ·  96.0 MB");
    assert!(s.has("Comes with it"));
    // Asked for while not signed in to GOG: said on the row, which is free to be
    // pressed again (and is asked again).
    s.click("Download Soundtrack (MP3)");
    let row = s.store().get_extras().row_data(0).unwrap();
    assert!(row.state.starts_with("Could not download it") && !row.busy, "{}", row.state);
    s.store().set_toast("".into());
    s.click("Download Soundtrack (MP3)");
    assert!(s.store().get_toast().starts_with("Could not download it"), "asked again");
    assert!(s.saved().shared.library.is_empty(), "nothing is installed");

    // On a TV, the same, last in More: OK on a row downloads that one.
    let tv = start("linux-tv", Shell::Tv);
    tv.app.open(&tv.ui, "gog:1207658924");
    tv.app.show_extras(&tv.ui, 1207658924, &list);
    tv.activate("Files and versions");
    assert!(tv.has("Download Soundtrack (MP3)"));
    tv.activate("Download Wallpapers");
    let rows: Vec<_> = tv.store().get_extras().iter().collect();
    assert!(rows[1].state.starts_with("Could not download it") && rows[0].state.is_empty(), "{:?}", rows[1].state);
}

/// The page on a desk and on a phone: where it comes from as tabs on a band, one
/// main button, the three things worth knowing with the rest a press away, and
/// everything else under tabs, with Favourite at the end of their line.
#[test]
fn an_apps_page_has_its_sources_one_button_three_checks_and_tabs() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 760.0 } else { 1280.0 }, 2400.0));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        // One source: said, with nothing to switch to or compare.
        assert!(s.has("Comes from GitHub") && !s.has("Compare"), "{shell:?}");
        // The checks: three at most on the page, all of them under Safety.
        let glance = s.store().get_glance().row_count();
        let all = s.store().get_glance_all().row_count();
        assert!(glance <= 3 && all > glance, "{shell:?}: {glance} of {all}");
        assert!(!s.has("What is known about it"), "{shell:?}");
        s.activate(&format!("All {all} things about it"));
        assert!(s.has("What is known about it"), "{shell:?}: the rest, at one press");
        // What is under one tab is not under another.
        s.click("Overview");
        assert!(!s.has("What is known about it") && !s.has("Information"), "{shell:?}");
        s.click("About");
        assert!(s.has("Information"), "{shell:?}");
        // Favourite, at the end of the tab line.
        assert!(!s.store().get_is_favourite());
        s.activate("Add to favourites");
        assert!(s.store().get_is_favourite() && s.has("Remove from favourites"), "{shell:?}");

        // Two sources: each a tab, the open one said to be it, the other a press away.
        s.app.search(&s.ui, "relay");
        let lead = s.store().get_results().iter().find(|card| card.more_sources >= 1).expect("relay has two sources");
        s.app.open(&s.ui, &lead.id);
        let tabs: Vec<crumpet_market::SourceTab> = s.store().get_source_tabs().iter().collect();
        assert_eq!(tabs.len(), 2, "{shell:?}");
        let (on, other) = if tabs[0].on { (&tabs[0], &tabs[1]) } else { (&tabs[1], &tabs[0]) };
        assert!(s.has(&format!("Installing from {}", on.label)), "{shell:?}");
        s.activate(&format!("Switch to {}", other.label));
        assert_eq!(s.store().get_app().id, other.id, "{shell:?}");
    }
}

/// What an app is wraps once under its name on a computer and a phone; longer, it
/// is cut with "Read more", which goes to Overview, where the whole of it is.
#[test]
fn what_an_app_is_wraps_once_and_read_more_goes_to_the_whole_of_it() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 760.0 } else { 900.0 }, 2400.0));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(!s.has("Read more of what it is"), "{shell:?}: a short line is shown whole");
        let mut app = s.store().get_app();
        app.summary = "A music player for local libraries and self-hosted servers, with gapless playback, \
            replay gain, smart playlists, lyrics that follow the song, a mini player that stays on top, \
            and a remote you can use from your phone while it plays in the next room over the network."
            .into();
        s.store().set_app(app);
        assert!(s.has("Read more of what it is"), "{shell:?}: more than two lines is cut, with a way to the rest");
        // From another tab, "Read more" brings back Overview.
        s.click("About");
        assert!(s.has("Information"), "{shell:?}");
        s.activate("Read more of what it is");
        assert!(!s.has("Information"), "{shell:?}: back on Overview");
    }
}

/// An app with many words for its kind does not make a phone's page wider than its
/// screen (Calls, with six, lost the page's right margin on postmarketOS).
#[test]
fn many_words_for_its_kind_leave_a_phones_page_as_wide_as_its_screen() {
    let s = start("linux-x64-arch", Shell::Mobile);
    s.ui.window().set_size(slint::LogicalSize::new(360.0, 720.0));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let tags = ["Audio", "Audio and Video", "Telephony", "Network", "Utility", "Chat"];
    let tags: Vec<slint::SharedString> = tags.iter().map(|tag| (*tag).into()).collect();
    s.store().set_app_tags(slint::ModelRc::new(slint::VecModel::from(tags)));
    let words = s.labelled("What kind of thing it is");
    assert_eq!(words.len(), 1);
    let right = words[0].absolute_position().x + words[0].size().width;
    assert!(right <= 344.5, "it ends at {right}, past the margin of a 360 px screen");
}

/// A page the store chose the source of moves on from one that has nothing for this
/// device to one that has; the person's own choice of source stands, saying so, and
/// the source with nothing here is listed after the one that has it.
#[test]
fn a_page_opens_on_a_source_that_installs_here() {
    use crumpet_fetch::model::{AppId, AppSummary};
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        // Fern Launcher is made for Android only; known here as the same as
        // Glacier, which runs here. (Two that no other test opens: what is known to
        // be one app is known to the whole run.)
        let mut android = AppSummary::new(AppId::parse("github:openfern/fern-launcher").unwrap(), "Fern Launcher");
        android.homepage = "https://github.com/openfern/fern-launcher".into();
        let mut here = AppSummary::new(AppId::parse("github:glacier-tools/glacier").unwrap(), "Glacier");
        here.homepage = "https://github.com/glacier-tools/glacier".into();
        // (Two projects are one app only by the word of an entry that names both, here
        // one of a store this device does not use.)
        let mut entry = AppSummary::new(AppId::parse("brew:glacier").unwrap(), "Glacier");
        entry.homepage = here.homepage.clone();
        entry.links = vec![("source", android.homepage.clone())];
        crumpet_fetch::merge::remember([&android, &here, &entry]);
        s.app.open(&s.ui, "github:openfern/fern-launcher");
        assert_eq!(s.store().get_app().id, "github:glacier-tools/glacier", "{shell:?}: on to the one that installs");
        let tabs: Vec<crumpet_market::SourceTab> = s.store().get_source_tabs().iter().collect();
        let ids: Vec<&str> = tabs.iter().map(|tab| tab.id.as_str()).collect();
        assert_eq!(
            ids,
            ["github:glacier-tools/glacier", "github:openfern/fern-launcher"],
            "{shell:?}: the one with nothing last"
        );
        assert_eq!(tabs[1].why_mark, 2, "{shell:?}: {}", tabs[1].why);
        // Chosen by the person: shown, saying it has nothing here.
        s.store().invoke_switch_source("github:openfern/fern-launcher".into());
        assert_eq!(s.store().get_app().id, "github:openfern/fern-launcher", "{shell:?}: the person's choice stands");
        // Opened again from anywhere: the one that installs, straight away.
        s.app.open(&s.ui, "github:openfern/fern-launcher");
        assert_eq!(s.store().get_app().id, "github:glacier-tools/glacier", "{shell:?}");
    }
}

/// The same where Android apps run through Teacake: what is made for Linux still leads, and
/// the Android app says what it is. Switched off, nothing is called that any more.
#[test]
fn a_linux_version_leads_before_an_android_app_that_runs_here() {
    use crumpet_fetch::model::{AppId, AppSummary};
    const FERN: &str = "github:openfern/fern-launcher";
    const GLACIER: &str = "github:glacier-tools/glacier";
    let s = start("linux-x64-arch+android", Shell::Desktop);
    let app = |id: &str, name: &str| {
        let mut app = AppSummary::new(AppId::parse(id).unwrap(), name);
        app.homepage = format!("https://github.com/{}", app.id.key);
        app
    };
    let (android, here) = (app(FERN, "Fern Launcher"), app(GLACIER, "Glacier"));
    let mut entry = AppSummary::new(AppId::parse("brew:glacier").unwrap(), "Glacier");
    entry.homepage = here.homepage.clone();
    entry.links = vec![("source", android.homepage.clone())];
    crumpet_fetch::merge::remember([&android, &here, &entry]);
    let said = "Android version, through Teacake";
    let tabs = |s: &Session| -> Vec<(String, bool)> {
        let tabs = s.store().get_source_tabs();
        tabs.iter().map(|tab| (tab.id.to_string(), tab.why.contains(said))).collect()
    };
    s.app.open(&s.ui, FERN);
    s.store().invoke_switch_source(FERN.into());
    assert!(s.store().get_options().row_count() > 0, "it can be installed");
    assert_eq!(tabs(&s), [(GLACIER.to_string(), false), (FERN.to_string(), true)]);
    s.app.open(&s.ui, FERN);
    assert_eq!(s.store().get_app().id, GLACIER);
    s.store().invoke_set_android_apps(false);
    s.app.open(&s.ui, GLACIER);
    assert!(tabs(&s).iter().all(|(_, android)| !android), "{:?}", tabs(&s));
}

/// A playing video's controls go away a few seconds after the last thing the person
/// did, and come back at the next; paused, they stay.
#[test]
fn a_videos_controls_fade_while_it_plays_and_come_back_at_a_touch() {
    let s = start("linux-x64-arch", Shell::Tv);
    s.store().set_video_open(true);
    s.store().set_video_paused(false);
    s.store().invoke_video_activity();
    assert!(s.store().get_video_chrome(), "shown at first");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(2_000));
    assert!(s.store().get_video_chrome(), "still, two seconds in");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1_500));
    assert!(!s.store().get_video_chrome(), "gone after three");
    // A press brings them back, and the time starts again.
    s.press(slint::platform::Key::RightArrow);
    assert!(s.store().get_video_chrome());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(3_500));
    assert!(!s.store().get_video_chrome());
}

/// What other places say of an app is shown under About, each fact with where it is
/// from and every place once in Credits; matched only by its name, the page says so
/// and offers "Which of these is it?", on a desk, a phone and a TV.
#[test]
fn borrowed_facts_are_credited_and_a_match_by_name_can_be_undone() {
    use crumpet_fetch::meta::wikidata::{AgeRating, Identity, OtherIds, Score};
    use crumpet_fetch::meta::wikipedia::About;
    use crumpet_fetch::meta::{Credit, Matched, Meta};
    let credit = |source: &str, licence: &str, matched: Matched| Credit {
        source: source.to_string(),
        link: format!("https://example.org/{source}"),
        licence: licence.to_string(),
        licence_link: "https://example.org/licence".to_string(),
        matched,
        by: String::new(),
    };
    let found = Meta {
        identity: Some(Identity {
            item: "Q1".to_string(),
            name: "Lumen".to_string(),
            description: "image viewer".to_string(),
            developers: vec!["Lumen Labs".to_string()],
            publishers: vec!["Lumen Press".to_string()],
            released: String::new(),
            series: Vec::new(),
            website: String::new(),
            ratings: vec![AgeRating { board: "PEGI".to_string(), rating: "PEGI 3".to_string(), age: Some(3) }],
            genres: vec!["puzzle game".to_string()],
            modes: vec!["Single-player".to_string(), "Co-op".to_string()],
            score: Some(Score { score: 81, by: "OpenCritic".to_string(), reviews: Some(12) }),
            engines: Vec::new(),
            composers: Vec::new(),
            players: None,
            trailer: String::new(),
            how_long_to_beat: String::new(),
            ids: OtherIds::default(),
            wikipedia: Default::default(),
            game: false,
            channels_unsure: false,
            credit: credit("Wikidata", "CC0 1.0", Matched::NameAndDeveloper),
        }),
        about: Some(About {
            text: "Lumen is an image viewer.".to_string(),
            title: "Lumen".to_string(),
            language: "en".to_string(),
            credit: credit("Wikipedia", "CC BY-SA 4.0", Matched::Wikidata),
        }),
        ..Meta::default()
    };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &found, None);
        let facts: Vec<String> =
            s.store().get_borrowed_facts().iter().map(|f| format!("{}: {}", f.name, f.value)).collect();
        let every = [
            "Publisher: Lumen Press",
            "Genre: Puzzle game",
            "Ways to play: Single-player, Co-op",
            "Critics' score: 81/100  ·  OpenCritic  ·  12 reviews",
            "PEGI: PEGI 3",
        ];
        assert_eq!(facts, every, "{shell:?}");
        let credits: Vec<String> = s.store().get_credits().iter().map(|c| c.source.to_string()).collect();
        assert_eq!(credits, ["Wikipedia", "Wikidata"], "{shell:?}");
        assert_eq!(s.store().get_matched_by(), "By its name and developer", "{shell:?}");
        assert_eq!(s.store().get_match_choices().row_count(), 1, "{shell:?}: the one shown, to say it is not");
        if shell == Shell::Tv {
            continue;
        }
        // Under Overview only where its store says nothing of what it is, pictures or not.
        assert!(!s.has("Genre: Puzzle game"), "{shell:?}: its store's own words are there");
        let said = s.store().get_about();
        s.store().set_about(Default::default());
        assert!(s.store().get_screenshots().row_count() > 0, "{shell:?}: the made-up app has pictures");
        // (A phone's page is longer than its screen: here the screen is as long as the page.)
        let now = s.ui.window().size();
        s.ui.window().set_size(slint::PhysicalSize::new(now.width, now.height * 4));
        assert!(s.has("Genre: Puzzle game") && s.has("From Wikipedia"), "{shell:?}: in place of its store's");
        s.ui.window().set_size(now);
        s.store().set_about(said);
        // (A phone's tab row slides; About is out of sight beyond its edge.)
        if shell == Shell::Desktop {
            s.activate("About");
            assert!(s.has("Publisher: Lumen Press"), "{shell:?}");
            assert!(s.has("From Wikidata: By its name and developer. Open it there"), "{shell:?}");
            assert!(s.has("Open Wikipedia") && s.has("Read CC BY-SA 4.0"), "{shell:?}: the credits");
            s.activate("Not this one?");
        } else {
            s.store().set_picker_open(true);
        }
        assert!(s.store().get_picker_open(), "{shell:?}");
        assert!(s.has("Lumen, image viewer, shown now") && s.has("None of these"), "{shell:?}");
        s.activate("None of these");
        assert!(!s.store().get_picker_open(), "{shell:?}: said, it closes");
    }
}

/// The first page where its makers take money is the page's "Donate" button, once
/// however often what was found is shown; the others are lines in About. The lists its
/// similar apps were picked with stay credited beside whatever else is found.
#[test]
fn where_its_makers_take_money_is_a_button_and_lists_stay_credited() {
    use crumpet_fetch::meta::funding::{Funding, Way};
    use crumpet_fetch::meta::{Credit, Matched, Meta};
    let credit = |source: &str| Credit {
        source: source.to_string(),
        link: "https://example.org/".to_string(),
        licence: String::new(),
        licence_link: String::new(),
        matched: Matched::Repository,
        by: String::new(),
    };
    let way = |place: &str, link: &str| Way { place: place.to_string(), link: link.to_string() };
    let ways = vec![
        way("Liberapay", "https://liberapay.com/lumen"),
        way("Ko-fi", "https://ko-fi.com/lumen"),
        way("Patreon", "https://www.patreon.com/lumen"),
    ];
    let found = Meta { funding: Some(Funding { ways, credit: credit("its own file") }), ..Meta::default() };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        s.app.credit_similar(&s.store(), &[credit("Awesome Privacy")]);
        let beside = || -> Vec<String> { s.store().get_about_links().iter().map(|url| url.to_string()).collect() };
        let mut before = beside();
        for _ in 0..2 {
            s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &found, None);
        }
        // (Last: one put before the others would move them under a remote's highlight.)
        before.push("https://liberapay.com/lumen".to_string());
        assert!(before.len() > 1, "{shell:?}: there are others");
        assert_eq!(beside(), before, "{shell:?}");
        let donate: Vec<String> =
            s.store().get_links().iter().filter(|l| l.label == "Donate").map(|l| l.url.to_string()).collect();
        assert_eq!(donate, ["https://liberapay.com/lumen"], "{shell:?}");
        let facts: Vec<String> =
            s.store().get_borrowed_facts().iter().map(|f| format!("{}: {}", f.name, f.value)).collect();
        match shell {
            // (Nothing opens from there: the address is said, and drawn.)
            Shell::Tv => {
                assert_eq!(facts, ["Donate: Ko-fi  ·  ko-fi.com/lumen", "Donate: Patreon  ·  patreon.com/lumen"]);
                assert!(s.store().get_borrowed_facts().iter().all(|f| f.link.is_empty()), "a TV draws only those");
            }
            _ => assert_eq!(facts, ["Donate: Ko-fi", "Donate: Patreon"], "{shell:?}"),
        }
        let credits: Vec<String> = s.store().get_credits().iter().map(|c| c.source.to_string()).collect();
        // (What came first stays first: a remote may be on it.)
        assert_eq!(credits, ["Awesome Privacy", "its own file"], "{shell:?}");
        // It was another app after all: its button goes, and the right one's is there.
        let theirs = vec![way("Liberapay", "https://liberapay.com/other")];
        let right = Meta { funding: Some(Funding { ways: theirs, credit: credit("its own file") }), ..Meta::default() };
        s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &right, None);
        let donate = || -> Vec<String> {
            s.store().get_links().iter().filter(|l| l.label == "Donate").map(|l| l.url.to_string()).collect()
        };
        assert_eq!(donate(), ["https://liberapay.com/other"], "{shell:?}");
        before.pop();
        assert_eq!(beside().last().unwrap(), "https://liberapay.com/other", "{shell:?}: where a remote picks it");
        s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &Meta::default(), None);
        assert!(donate().is_empty(), "{shell:?}: none of these, so nobody's");
        assert_eq!(beside(), before, "{shell:?}: nor beside the description");
        s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &found, None);
        // Another app's page starts without them.
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(!s.store().get_links().iter().any(|l| l.url.contains("liberapay")), "{shell:?}");
        assert!(!s.store().get_credits().iter().any(|c| c.source == "Awesome Privacy"), "{shell:?}");
    }
}

/// A known vulnerability in the version on offer is said under Safety, credited, and
/// among the few things beside the main button; the verdict on the source stays.
#[test]
fn a_known_vulnerability_is_said_under_safety_and_beside_the_button() {
    use crumpet_fetch::meta::security::{Advisory, Security};
    use crumpet_fetch::meta::{Credit, Matched, Meta};
    let credit = Credit {
        source: "OSV.dev".to_string(),
        link: "https://osv.dev/".to_string(),
        licence: "CC BY 4.0".to_string(),
        licence_link: String::new(),
        matched: Matched::Repository,
        by: String::new(),
    };
    let found = Meta {
        security: Some(Security {
            version: "2.1.0".to_string(),
            asked: Vec::new(),
            advisories: vec![Advisory {
                id: "GHSA-test-0001".to_string(),
                aliases: Vec::new(),
                summary: "A crafted file can crash it.".to_string(),
                severity: "high".to_string(),
                fixed: "2.1.1".to_string(),
                credit: credit.clone(),
            }],
            credit,
        }),
        ..Meta::default()
    };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        let verdict: Vec<String> = s.store().get_verdict().iter().map(|b| b.text.to_string()).collect();
        let id = s.store().get_app().id.to_string();
        s.app.show_borrowed(&s.store(), &id, &found, None);
        assert_eq!(s.store().get_vulnerable(), "1 known vulnerability in version 2.1.0", "{shell:?}");
        assert_eq!(s.store().get_vulnerable_line(), "The worst is high. Version 2.1.1 fixes them all.", "{shell:?}");
        let glance: Vec<String> = s.store().get_glance_all().iter().map(|c| c.title.to_string()).collect();
        assert!(glance.contains(&"1 known vulnerability".to_string()), "{shell:?}: {glance:?}");
        let after: Vec<String> = s.store().get_verdict().iter().map(|b| b.text.to_string()).collect();
        assert_eq!(verdict, after, "{shell:?}: the verdict is the source's own");
        if shell == Shell::Desktop {
            s.activate("Safety");
            assert!(
                s.has("Caution: GHSA-test-0001  ·  high. A crafted file can crash it. Fixed in 2.1.1."),
                "{shell:?}"
            );
        }
    }
}

/// What is known of an app's service is shown under Safety with a heading of its own, and
/// is gone when another app's page opens.
#[test]
fn what_is_known_of_its_service_is_under_safety_until_another_page_opens() {
    use crumpet_fetch::meta::two_step::TwoStep;
    use crumpet_fetch::meta::{Credit, Matched, Meta};
    let two_step = TwoStep {
        site: "lumen.example".to_string(),
        methods: vec!["totp".to_string()],
        how: "https://example.com/how".to_string(),
        credit: Credit {
            source: "2FA Directory".to_string(),
            link: "https://2fa.directory/".to_string(),
            licence: "MIT".to_string(),
            licence_link: String::new(),
            matched: Matched::Website,
            by: String::new(),
        },
    };
    let found = Meta { two_step: Some(two_step), ..Meta::default() };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        let id = s.store().get_app().id.to_string();
        s.app.show_borrowed(&s.store(), &id, &found, None);
        assert_eq!(s.store().get_service_safety().row_count(), 1, "{shell:?}");
        assert_eq!(s.store().get_borrowed_safety().row_count(), 0, "{shell:?}: not of its file");
        if shell == Shell::Desktop {
            s.activate("Safety");
            assert!(s.has("Your account and privacy"), "{shell:?}");
            assert!(s.has("Good: Two-step sign-in at lumen.example. With a code from an app."), "{shell:?}");
        }
        s.app.open(&s.ui, "github:kestrel-sh/kestrel");
        assert_eq!(s.store().get_service_safety().row_count(), 0, "{shell:?}");
        // Nor on the page of one that cannot be read.
        let id = s.store().get_app().id.to_string();
        s.app.show_borrowed(&s.store(), &id, &found, None);
        assert_eq!(s.store().get_service_safety().row_count(), 1, "{shell:?}");
        s.app.open(&s.ui, "github:nobody/nothing");
        assert!(!s.store().get_details_error().is_empty(), "{shell:?}");
        assert_eq!(s.store().get_service_safety().row_count(), 0, "{shell:?}");
    }
}

/// What is known of the file on offer is not said of another version that is chosen; what
/// is known of the service stays.
#[test]
fn what_is_known_of_a_file_is_not_said_of_another_version() {
    use crumpet_fetch::meta::{rebuilt::Rebuilt, recommended::Recommended, Credit, Matched, Meta};
    let credit = Credit {
        source: "IzzyOnDroid".to_string(),
        link: String::new(),
        licence: String::new(),
        licence_link: String::new(),
        matched: Matched::File,
        by: String::new(),
    };
    let rebuilt = Rebuilt {
        same: true,
        version: "1".into(),
        date: String::new(),
        credit: Credit { source: "rbtlog".into(), ..credit.clone() },
    };
    let found = Meta { rebuilt: Some(rebuilt), recommended: Some(Recommended { credit }), ..Meta::default() };
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    let id = s.store().get_app().id.to_string();
    s.app.show_borrowed(&s.store(), &id, &found, None);
    let shown = || (s.store().get_borrowed_safety().row_count(), s.store().get_service_safety().row_count());
    let credited = || s.store().get_credits().iter().any(|credit| credit.source == "rbtlog");
    assert_eq!(shown(), (1, 1));
    assert!(credited());
    s.store().invoke_select_version(1);
    assert_eq!(shown(), (0, 1), "another version's file");
    assert!(!credited(), "credit for what is not shown");
    s.store().invoke_select_version(0);
    assert_eq!(shown(), (1, 1));
    assert!(credited());
}

/// A Windows game Steam runs through Proton, on Linux: ProtonDB's rating is inside
/// "Runs well here" (credited, under the ODbL), and its card in a search has a
/// small ProtonDB badge; which source is best here is not changed by it. Nothing
/// of it on Windows, nor for a game made for Linux. On a desk, a phone and a TV.
#[test]
fn protondb_says_how_a_windows_game_runs_through_proton_on_linux() {
    use crumpet_fetch::meta::{protondb::Proton, Credit, Matched, Meta, ODBL};
    let proton = Proton {
        tier: "gold".to_string(),
        trending: String::new(),
        reports: 765,
        credit: Credit {
            source: "ProtonDB".to_string(),
            link: "https://www.protondb.com/app/4100020".to_string(),
            licence: ODBL.name.to_string(),
            licence_link: ODBL.link.to_string(),
            matched: Matched::SteamId,
            by: String::new(),
        },
    };
    let found = Meta { proton: Some(proton), ..Meta::default() };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.store().invoke_search("copper road".into());
        s.app.load_pictures(&s.ui);
        let card = s.store().get_results().iter().find(|card| card.id == "steam:4100020").expect("found");
        assert!(card.proton.starts_with("ProtonDB "), "{shell:?}: {}", card.proton);
        s.app.open(&s.ui, "steam:4100020");
        let tabs: Vec<String> =
            s.store().get_source_list().iter().map(|tab| format!("{}={}", tab.id, tab.why_mark)).collect();
        s.app.show_borrowed(&s.store(), "steam:4100020", &found, None);
        let runs = s.store().get_glance_all().iter().find(|check| check.credit.source == "ProtonDB");
        let runs = runs.unwrap_or_else(|| panic!("{shell:?}: inside the line on how it runs"));
        assert!(runs.more.contains("ProtonDB: Gold  ·  765 reports"), "{shell:?}: {}", runs.more);
        assert_eq!(
            (runs.credit.licence.as_str(), runs.credit.link.as_str()),
            ("ODbL 1.0", "https://www.protondb.com/app/4100020")
        );
        let after: Vec<String> =
            s.store().get_source_list().iter().map(|tab| format!("{}={}", tab.id, tab.why_mark)).collect();
        assert_eq!(tabs, after, "{shell:?}: best here is as it was");
    }
    // Each window keeps its own: what another one opens takes nothing off this page. (Tests
    // run beside each other in one program, and one that opened a page took it off here.)
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "steam:4100020");
    s.app.show_borrowed(&s.store(), "steam:4100020", &found, None);
    let other = start("linux-x64-arch", Shell::Desktop);
    other.app.open(&other.ui, "steam:4100010");
    other.app.show_borrowed(&other.store(), "steam:4100010", &Meta::default(), None);
    s.app.show_glance(&s.store());
    assert!(s.store().get_glance_all().iter().any(|check| check.credit.source == "ProtonDB"), "still its own");
    // Not on Windows, where it runs as it is; nor for a game made for Linux.
    let s = start("windows-x64", Shell::Desktop);
    s.store().invoke_search("copper road".into());
    s.app.load_pictures(&s.ui);
    let card = s.store().get_results().iter().find(|card| card.id == "steam:4100020").expect("found");
    assert_eq!(card.proton, "");
    s.app.open(&s.ui, "steam:4100020");
    s.app.show_borrowed(&s.store(), "steam:4100020", &found, None);
    assert!(s.store().get_glance_all().iter().all(|check| check.credit.source.is_empty()));
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_search("hollow peaks".into());
    s.app.load_pictures(&s.ui);
    let card = s.store().get_results().iter().find(|card| card.id == "steam:4100010").expect("found");
    assert_eq!(card.proton, "", "made for Linux");
}

/// Whether this computer is strong enough for a game is said beside the button, with every
/// part compared: enough, too little, or that it cannot be told. What Steam marks the game
/// with is among its facts. On a desk, a phone and a TV, and only on that game's page.
#[test]
fn a_games_page_says_whether_this_computer_is_enough_for_it() {
    use crumpet_fetch::computer::{Computer, Graphics};
    use crumpet_fetch::platform::Os;
    const GB: u64 = 1 << 30;
    let list = |memory: u32| {
        format!(
            "<ul><li>Processor: Dual core at 2.0 GHz</li><li>Graphics: GTX 1060 6GB</li>\
             <li>Memory: {memory} GB RAM</li><li>Storage: 10 GB available space</li></ul>"
        )
    };
    let needs = crumpet_fetch::needs::read(Os::Linux, &list(8), &list(16)).unwrap();
    let here = crumpet_fetch::Platform::preset("linux-x64-arch").unwrap();
    let on = |memory: Option<u64>, free: Option<u64>| {
        needs.on(&Computer {
            memory,
            free,
            processor: "AMD Ryzen 7 5800X 8-Core Processor".into(),
            cores: Some(8),
            mhz: Some(4_850),
            graphics: vec![Graphics { name: "NVIDIA GeForce RTX 3070".into(), memory: Some(8 * GB) }],
            ..Computer::unknown(&here)
        })
    };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "steam:4100020");
        let id = s.store().get_app().id.to_string();
        let told = |answer| {
            s.app.show_can_run(&s.store(), &id, answer);
            let all = s.store().get_glance_all();
            let row = all.iter().find(|row| row.more.contains("its page at Steam asks for"));
            row.map(|row| (row.mark, row.title.to_string(), row.note.to_string(), row.more.to_string()))
        };
        assert!(told(None).is_none(), "{shell:?}");
        let (mark, title, _, more) = told(Some(on(Some(32 * GB), Some(100 * GB)))).expect("said");
        assert_eq!((mark, title.as_str()), (0, "Strong enough to run it well"), "{shell:?}");
        assert!(more.contains("Memory: asks for 16 GB. Here: 32 GB, enough"), "{shell:?}: {more}");
        // As much as it asks for at least, and less than is recommended: held against the least.
        let (mark, title, _, more) = told(Some(on(Some(8 * GB), Some(100 * GB)))).expect("said");
        assert_eq!((mark, title.as_str()), (0, "Strong enough to run it"), "{shell:?}");
        assert!(more.contains("Memory: asks for 8 GB. Here: 8 GB, enough"), "{shell:?}: {more}");
        assert!(!more.contains("not enough"), "{shell:?}: {more}");
        let (mark, title, note, more) = told(Some(on(Some(4 * GB), Some(100 * GB)))).expect("said");
        assert_eq!((mark, title.as_str()), (2, "This computer is not enough for it"), "{shell:?}");
        assert!(note.contains("Memory"), "{shell:?}: {note}");
        assert!(more.contains("Memory: asks for 8 GB. Here: 4 GB, not enough"), "{shell:?}: {more}");
        let (mark, title, ..) = told(Some(on(None, None))).expect("said");
        assert_eq!((mark, title.as_str()), (1, "Cannot tell if this computer is strong enough"), "{shell:?}");
        let facts: Vec<String> =
            s.store().get_borrowed_facts().iter().map(|f| format!("{}: {}", f.name, f.value)).collect();
        assert!(facts.contains(&"Sharing: Can be shared with your Steam family".to_string()), "{shell:?}: {facts:?}");

        // Beside "Will not run here", only what falls short is said.
        s.store().set_runs("Its anti-cheat does not support Proton.".into());
        s.store().set_runs_state(3);
        assert!(told(Some(on(Some(32 * GB), Some(100 * GB)))).is_none(), "{shell:?}");
        assert!(told(Some(on(Some(32 * GB), Some(GB)))).is_none(), "{shell:?}: no room to be made for it");
        assert!(told(Some(on(Some(4 * GB), Some(100 * GB)))).is_some(), "{shell:?}");

        // Nothing of it on the next page.
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        assert!(s.store().get_glance_all().iter().all(|row| !row.more.contains("its page at Steam asks for")));
        let marks = ["Sharing", "Accessibility", "Controllers"];
        assert!(s.store().get_borrowed_facts().iter().all(|fact| !marks.contains(&fact.name.as_str())), "{shell:?}");
    }
}

/// What a paid game costs elsewhere, under Compare: each store that sells it at its price,
/// never a torrent;
/// with the person's own IsThereAnyDeal key, every authorised store's price and the
/// lowest it has been, credited; without one, a word on what a key would add. The
/// keys are kept with the other sign-ins, and forgotten when emptied.
#[test]
fn a_paid_games_prices_compare_stores_only() {
    use crumpet_fetch::meta::prices::{Deal, Low, Money, Prices};
    use crumpet_fetch::meta::{Credit, Matched, Meta};
    let usd = |hundredths| Money { hundredths, currency: "USD".to_string() };
    let prices = Prices {
        deals: vec![Deal {
            store: "Made-up Shop".to_string(),
            price: usd(999),
            regular: usd(1999),
            cut: 50,
            store_low: Some(usd(799)),
            link: "https://isthereanydeal.example/deal".to_string(),
        }],
        lowest_ever: Some(Low { price: usd(599), store: String::new(), date: String::new() }),
        lowest_year: None,
        lowest_three_months: None,
        credit: Credit {
            source: "IsThereAnyDeal".to_string(),
            link: "https://isthereanydeal.com/".to_string(),
            licence: "IsThereAnyDeal's API terms".to_string(),
            licence_link: "https://docs.isthereanydeal.com/".to_string(),
            matched: Matched::SteamId,
            by: String::new(),
        },
    };
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "steam:4100020");
        s.app.show_borrowed(&s.store(), "steam:4100020", &Meta::default(), None);
        let rows: Vec<String> =
            s.store().get_price_rows().iter().map(|row| format!("{}={}", row.store, row.price)).collect();
        assert!(rows.iter().any(|row| row.starts_with("Steam=$")), "{shell:?}: {rows:?}");
        assert!(rows.iter().all(|row| !row.to_lowercase().contains("torrent")), "{shell:?}");
        assert!(s.store().get_price_ask_key(), "{shell:?}: without a key, a word on what one adds");
        let found = Meta { prices: Some(prices.clone()), ..Meta::default() };
        s.app.show_borrowed(&s.store(), "steam:4100020", &found, None);
        let rows: Vec<crumpet_market::PriceRow> = s.store().get_price_rows().iter().collect();
        let shop = rows.iter().find(|row| row.store == "Made-up Shop").expect("IsThereAnyDeal's row");
        assert_eq!((shop.price.as_str(), shop.was.as_str(), shop.off.as_str()), ("$9.99", "$19.99", "−50%"));
        assert_eq!(shop.note, "Lowest there: $7.99");
        assert_eq!(shop.link, "https://isthereanydeal.example/deal");
        assert_eq!(s.store().get_price_lowest(), "Lowest it has been: $5.99");
        assert_eq!(s.store().get_price_credit().source, "IsThereAnyDeal");
        assert!(!s.store().get_price_ask_key());
        if shell != Shell::Tv {
            // No tab of its own: beside the sources, one press from them.
            assert!(s.store().get_price_elsewhere(), "{shell:?}");
            assert!(!s.has("Also sold at"), "{shell:?}");
            s.activate(if s.store().get_source_tabs().row_count() > 1 { "Compare" } else { "Prices" });
            assert!(s.has("Also sold at") && s.has("Lowest it has been: $5.99"), "{shell:?}");
            let shop = s.ui.root_element();
            let shop = shop
                .query_descendants()
                .match_predicate(|one| one.accessible_label().is_some_and(|label| label.starts_with("Made-up Shop: ")));
            assert!(shop.find_first().is_some(), "{shell:?}: the other shop is there to press");
        }
        // The next page has none of them, not even one that cannot be read.
        s.app.open(&s.ui, "github:nobody/nothing");
        assert!(!s.store().get_details_error().is_empty(), "{shell:?}");
        assert_eq!(s.store().get_price_rows().row_count(), 0, "{shell:?}");
        assert_eq!((s.store().get_price_lowest().as_str(), s.store().get_price_more()), ("", false), "{shell:?}");
    }
    // A free app has no prices to compare.
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.app.show_borrowed(&s.store(), "github:lumen-labs/lumen", &crumpet_fetch::meta::Meta::default(), None);
    assert_eq!(s.store().get_price_rows().row_count(), 0);
    // The keys, kept and forgotten.
    s.store().invoke_save_game_key(1, " my-itad-key ".into());
    assert!(s.store().get_has_itad_key() && !s.store().get_has_steamgriddb_key());
    s.store().invoke_save_game_key(0, "grid-key".into());
    assert!(s.store().get_has_steamgriddb_key());
    s.store().invoke_save_game_key(1, "".into());
    assert!(!s.store().get_has_itad_key());
}

/// Back from a page opened from another page goes back to that one, then out of the
/// pages: on a desk with Escape, on a phone with its Back button, on a TV with Back.
#[test]
fn back_returns_to_the_page_another_was_opened_from() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-fedora", shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.app.open(&s.ui, "github:relay-app/relay");
        assert_eq!(s.store().get_app().id, "github:relay-app/relay");
        match shell {
            Shell::Mobile => s.click("Back"),
            _ => s.press(Key::Escape),
        }
        assert!(s.store().get_details_open(), "{shell:?}: still on a page");
        assert_eq!(s.store().get_app().id, "github:tidewave/tidewave", "{shell:?}: the one it was opened from");
        match shell {
            Shell::Mobile => s.click("Back"),
            _ => s.press(Key::Escape),
        }
        assert!(!s.store().get_details_open(), "{shell:?}: then out of the pages");
        // A page opened afresh (from a list) starts with no way back but out.
        s.app.open(&s.ui, "github:relay-app/relay");
        s.app.close_details(&s.ui);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.app.details_back(&s.ui);
        assert!(!s.store().get_details_open(), "{shell:?}: closing forgets the way back");
    }
}

/// An app the store installed can be uninstalled from its own page's Manage tab,
/// asked twice as in the Library; then the tab goes, with the app.
#[test]
fn an_app_the_store_installed_is_uninstalled_from_its_page() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    s.click("Tidewave");
    s.click("Files and versions");
    s.click("Install AppImage · x86_64");
    assert_eq!(s.saved().library.len(), 1);
    s.click("Manage");
    s.click("Uninstall Tidewave");
    s.click("Confirm uninstalling Tidewave");
    assert!(s.saved().library.is_empty(), "uninstalled");
    assert!(!s.dirs.applications.join("Tidewave-3.4.0-x86_64.AppImage").exists(), "its file is gone");
    assert!(!s.has("Manage"), "nothing left to manage");
}

/// What a page needs first is installed from that page, which stays open, and the page's
/// own app after it. (Here a demo app stands in for one the page needs.)
#[test]
fn what_a_page_needs_first_is_installed_without_leaving_it() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().set_helper_id("github:relay-app/relay".into());
    s.store().invoke_install_helper();
    assert_eq!(s.store().get_app().id, "github:tidewave/tidewave", "the page stays");
    assert!(s.store().get_details_open());
    assert!(!s.store().get_helper_going(), "done");
    assert!(s.saved().library.iter().any(|app| app.id == "github:relay-app/relay"), "it is installed");
    assert!(s.saved().library.iter().any(|app| app.id == "github:tidewave/tidewave"), "and then the page's own app");
}

/// Where every choice hands over to another store (a Steam game with Steam here),
/// its page there is a button beside the main one, and there is no tab of files and
/// versions: none of the choices is a file. On a desk, a phone and a TV.
#[test]
fn a_game_another_store_installs_has_its_store_page_beside_the_button_and_no_files_tab() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-fedora", shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(s.has("Files and versions"), "{shell:?}: a tab of files, as it has several");
        assert!(!s.has("Store page"), "{shell:?}");
        s.store().set_handoff_only(true);
        assert!(!s.has("Files and versions"), "{shell:?}: no tab of files for hand-overs");
        assert!(s.has("Store page"), "{shell:?}: its page at the store, beside the button");
        // Google Play installs from that very page, which the main button opens.
        s.store().set_handoff_to_page(true);
        assert!(!s.has("Store page"), "{shell:?}: the same button twice");
    }
}

/// An Arch package's page says what its install brings along before anything is
/// installed: the size of all of it on its button, and how many other packages in
/// its steps (pacman is only asked what it would do).
#[test]
fn an_arch_package_says_how_many_packages_it_brings_and_their_size() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let host = Arc::new(crumpet_fetch_install::os::demo_host(&platform).command(
        "pacman -Sp --needed --print-format %n %s -- swiftkernel",
        0,
        "swiftkernel 524288\nlibswift 1048576\nswift-data 2097152\n",
    ));
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_on("linux-x64-arch", shell, Some(r#"{"settings":{"welcomed":true}}"#), Some(host.clone()));
        s.app.open(&s.ui, "pacman:swiftkernel");
        let row = s.store().get_options().row_data(0).unwrap();
        assert_eq!(row.size, "3.5 MB", "{shell:?}: all that comes down, not the app's own file alone");
        let steps: Vec<String> = row.steps.iter().map(|step| step.to_string()).collect();
        assert!(steps.iter().any(|step| step == "It brings 2 other packages with it"), "{shell:?}: {steps:?}");
        assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: nothing installed");
    }
}

/// An app installed some other way (pacman's, from the system) opens on that copy's
/// tab, whichever of its sources the card named: what is here leads.
#[test]
fn a_page_opens_on_the_copy_that_is_installed_whoever_installed_it() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.scan_installed(&s.ui);
        let pacman = AppSummary::new(AppId::parse("pacman:harbor").unwrap(), "harbor");
        let flathub = AppSummary::new(AppId::parse("flathub:io.harbor.Harbor").unwrap(), "harbor");
        crumpet_fetch::merge::remember([&pacman, &flathub]);
        s.app.open(&s.ui, "flathub:io.harbor.Harbor");
        assert_eq!(s.store().get_app().id, "pacman:harbor", "{shell:?}");
    }
}

/// A game played through its maker's own launcher (see `crumpet_fetch::launchers`): its
/// button opens the launcher on it.
#[test]
#[cfg(target_os = "linux")]
fn a_game_is_opened_in_its_makers_launcher() {
    use std::os::unix::fs::PermissionsExt;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-debian+windows", shell);
        let id = "launcher:battle-net/copper-tides";
        s.app.search(&s.ui, "launcher");
        let card = s.store().get_results().iter().find(|card| card.id == id).expect("found by its launcher's name");
        assert_eq!((card.matched.as_str(), card.matched_what.as_str()), ("Source", "Marlin Launcher"), "{shell:?}");
        s.app.open(&s.ui, id);
        assert_eq!(s.store().get_app().name, "Copper Tides");
        assert!(s.store().get_handoff_only(), "{shell:?}: nothing to choose between");
        assert_eq!(s.store().get_options().row_data(0).unwrap().label, "Install with Marlin Launcher");
        s.app.install(&s.ui, 0);
        let problem = s.store().get_install_problem();
        // (No made-up source has the launcher: that it is put in is tested in `first`.)
        assert_eq!(problem.summary, "Marlin Launcher could not be installed.", "{shell:?}");

        // Set up through Proton: it is started, and the game is not taken for installed.
        let own = s.dirs.applications.join("Windows").join("somewhere-setup");
        let here = own.join("prefix/drive_c/Program Files (x86)/Battle.net");
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("Battle.net.exe"), "MZ").unwrap();
        std::fs::write(own.join("run"), "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(own.join("run"), std::fs::Permissions::from_mode(0o755)).unwrap();
        s.app.install(&s.ui, 0);
        assert_eq!(s.store().get_install_problem().summary, "", "{shell:?}");
        assert!(s.saved().shared.installed(id).is_none(), "{shell:?}: the launcher's to install");
    }
}

/// After "Download anyway" the Library's Stop and Cancel are about the next install
/// again, not about the file that has come.
#[test]
fn a_file_for_another_device_leaves_nothing_behind_for_the_next_install() {
    let s = start("linux-x64-fedora", Shell::Desktop);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let of_its_own = s.store().get_install_index();
    s.store().invoke_download_hidden(0);
    assert_eq!((s.store().get_install_state(), s.store().get_install_index()), (0, of_its_own));
    assert!(s.saved().shared.library.is_empty());
}
