//! Settings, and that they are remembered.

use super::*;

#[test]
fn settings_apply_immediately_and_survive_a_restart() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Settings");
    assert_eq!(s.store().get_page(), 3);

    s.click("Light");
    assert_eq!(s.ui.global::<Theme>().get_mode(), 1);
    assert_eq!(s.saved().settings.theme, "light");

    assert!(!s.store().get_include_prereleases());
    s.activate("Include pre-releases");
    assert!(s.store().get_include_prereleases());
    assert!(s.saved().settings.include_prereleases);

    assert!(!s.store().get_has_token());
    s.store().invoke_save_token("  ghp_example  ".into());
    assert!(s.store().get_has_token());
    assert_eq!(s.saved().shared.sign_ins.github_token, "ghp_example");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&s.state_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the file holding the token is private");
    }
    // (The GitHub card is far down the Settings page, so it is pressed through its action.)
    s.store().invoke_save_token("".into());
    assert!(!s.store().get_has_token());
    assert_eq!(s.saved().shared.sign_ins.github_token, "");

    // A second launch on the same files comes back the same way.
    let saved = std::fs::read_to_string(&s.state_file).unwrap();
    let again = start_with("linux-x64-debian", Shell::Desktop, Some(&saved));
    assert_eq!(again.store().get_theme_mode(), 1);
    assert!(again.store().get_include_prereleases());
}

#[test]
fn clearing_the_cache_only_touches_the_cache() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let cached = s.dirs.cache.join("http").join("x.json");
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, "{}").unwrap();
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let keep = s.dirs.downloads.join("keep.bin");
    std::fs::write(&keep, "x").unwrap();
    s.store().invoke_clear_cache();
    assert!(!cached.exists());
    assert!(keep.is_file());
    assert_eq!(s.store().get_toast(), "Cached catalogue data cleared");
}

#[test]
fn a_settings_file_that_cannot_be_written_is_reported_not_fatal() {
    let s = start("linux-x64-debian", Shell::Desktop);
    // Replace the config directory with a plain file: saving must now fail.
    let config = s.state_file.parent().unwrap().to_path_buf();
    std::fs::remove_dir_all(&config).unwrap();
    std::fs::write(&config, "in the way").unwrap();
    s.store().invoke_set_prereleases(true);
    assert!(s.store().get_toast_is_error());
    assert!(s.store().get_toast().starts_with("Couldn't save your settings"));
    assert!(s.store().get_include_prereleases(), "the choice still applies for this session");
    assert!(s.has("Tidewave") || s.store().get_page() == 0, "and the app carries on");
}

#[test]
fn the_country_for_prices_can_be_chosen_and_is_remembered() {
    let s = start("linux-x64-debian", Shell::Desktop);
    // The system's own to begin with, named; then the countries on offer.
    let choices = s.store().get_countries();
    assert!(choices.row_count() > 40);
    assert!(choices.row_data(0).unwrap().on && choices.row_data(0).unwrap().id.is_empty());
    assert_eq!(s.store().get_country_name(), choices.row_data(0).unwrap().label);
    s.store().invoke_set_country("CA".into());
    assert_eq!(s.saved().settings.country, "CA");
    assert_eq!(s.store().get_country_name(), "Canada");
    let on: Vec<String> = s.store().get_countries().iter().filter(|c| c.on).map(|c| c.id.to_string()).collect();
    assert_eq!(on, ["CA"]);
    // Not a country on offer: nothing changes.
    s.store().invoke_set_country("ZZ".into());
    s.store().invoke_set_country("../x".into());
    assert_eq!(s.saved().settings.country, "CA");
    // A remote steps through them, both ways and round the ends; "" is the system's own.
    s.store().invoke_step_country(true);
    assert_eq!(s.saved().settings.country, "MX");
    s.store().invoke_step_country(false);
    s.store().invoke_step_country(false);
    assert_eq!(s.saved().settings.country, "US");
    s.store().invoke_step_country(false);
    assert_eq!(s.saved().settings.country, "");
    s.store().invoke_step_country(false);
    assert_eq!(s.saved().settings.country, "NZ");
    s.store().invoke_set_country("".into());
    assert!(s.store().get_countries().row_data(0).unwrap().on);
}

/// Android apps on Linux: Teacake, among the plugins on every layout and no longer in
/// Settings, and only on a device that could run them.
#[test]
fn android_apps_have_a_switch_where_they_can_run() {
    let title = "Use Teacake";
    // (Only what is in view can be found: a window with room for the whole page.)
    let tall = |s: &Session| {
        let width = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
        s.ui.window().set_size(slint::LogicalSize::new(width, 4000.0));
    };
    let about_android = |s: &Session| {
        let said = s.ui.root_element().query_descendants().match_predicate(|element| {
            element.accessible_label().is_some_and(|label| label.contains("sets up Android apps to run here"))
        });
        said.find_all().len()
    };
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        tall(&s);
        s.store().set_page(6);
        assert!(!s.has(title), "{shell:?}: nothing to switch on where they cannot run");
        s.store().invoke_set_android_apps(true);
        assert!(!s.saved().settings.show_android_apps && !s.store().get_android_apps());

        let s = start("linux-x64-arch+android", shell);
        tall(&s);
        s.store().set_page(3);
        s.store().set_settings_section(2);
        assert_eq!(about_android(&s), 0, "{shell:?}: not in Settings");
        s.store().set_page(6);
        s.click(title);
        assert!(!s.saved().settings.show_android_apps && !s.store().get_android_apps());
        assert!(s.has(title), "{shell:?}: and can be switched on again");
        s.click(title);
        assert!(s.saved().settings.show_android_apps && s.store().get_android_apps());
        // Its page says what it brings with it; there is nothing to remove.
        s.app.open_plugin(&s.ui, "run:teacake");
        assert_eq!((s.store().get_plugin().name.as_str(), s.store().get_plugins_view()), ("Teacake", 2));
        assert!(s.has("Open its website  ↗") && !s.has("Remove Teacake") && !s.has("How safe is it?"));
        s.click(title);
        assert!(!s.store().get_plugin().on && !s.store().get_android_apps());
    }

    // A repository's address is not said to be for another device where this will do.
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.store().invoke_set_android_apps(false);
    s.store().invoke_add_store("https://meadow.example/fdroid/repo".into());
    let refused = s.store().get_store_refused();
    assert_eq!(refused, "This store has Android apps. To add it, switch on Teacake in Plugins first.");

    let tv = start("linux-tv+android", Shell::Tv);
    tv.tv_tab("Plugins");
    let label = "Offer Android apps, set up to run here through Teacake";
    tv.tv_down_to(label);
    assert!(tv.store().get_android_apps());
    tv.press(Key::Return);
    assert!(!tv.store().get_android_apps(), "OK switches it");
    // The rows of the repositories, below it, come and go with it. The highlight stays.
    for on in [true, false] {
        assert!(tv.focused().is_some_and(|row| row.starts_with(label)), "{:?}", tv.focused());
        assert_eq!(tv.store().get_repositories_here(), !on);
        // And so does what is said of it beside the list.
        assert_eq!(about_android(&tv), 1, "{on}");
        tv.press(Key::Return);
    }
    // Rows above it come and go too (Flatpak is set up, say), and it is still the one.
    for there in [true, false] {
        tv.store().set_can_set_up_flatpak(there);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
        assert!(tv.focused().is_some_and(|row| row.starts_with(label)), "{there}: {:?}", tv.focused());
        assert_eq!(about_android(&tv), 1, "{there}: and what is said beside it");
        let was = tv.store().get_android_apps();
        tv.press(Key::Return);
        assert_ne!(tv.store().get_android_apps(), was, "{there}: OK is still for it");
    }
    // The rows on both sides of it still answer to the remote, and so do those of Settings.
    tv.press(Key::DownArrow);
    assert!(tv.focused().is_some_and(|row| !row.starts_with(label)), "{:?}", tv.focused());
    tv.press(Key::UpArrow);
    assert!(tv.focused().is_some_and(|row| row.starts_with(label)), "{:?}", tv.focused());
    for above in ["Folders with your own games", "App repositories"] {
        tv.press(Key::UpArrow);
        assert!(tv.focused().is_some_and(|row| row.starts_with(above)), "{:?}", tv.focused());
    }
    let tv = start("linux-tv+android", Shell::Tv);
    tv.tv_tab("Settings");
    let before = tv.saved().settings.include_prereleases;
    tv.tv_down_to("Also show apps that do not run on this device");
    tv.press(Key::DownArrow);
    tv.press(Key::Return);
    assert_ne!(tv.saved().settings.include_prereleases, before);
}

/// Switched off, Android apps are no longer offered; one that is here still has its page.
/// [Not tried on Windows.]
#[cfg(unix)]
#[test]
fn an_android_app_that_is_here_is_looked_after_with_the_switch_off() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"fdroid:org.example.lantern","name":"Lantern","version":"1.2","store_managed":true,
       "path":"{root}/Applications/Android/org.example.lantern/run","installed_at":1700000000}]}"#;
    let offered = |s: &Session| s.store().get_sources().iter().any(|source| source.id == "fdroid" && source.on);
    let refused = "F-Droid is not available on Arch Linux";
    let on_home = |s: &Session| s.store().get_sections().iter().any(|row| row.title.starts_with("New on F-Droid"));

    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(seed));
    assert!(offered(&s));
    let last = s.store().get_sections().iter().last().unwrap().title;
    s.store().invoke_row_seen(last);
    assert!(on_home(&s));
    s.store().invoke_set_android_apps(false);
    assert!(!offered(&s), "not a source to choose any more");
    assert!(!on_home(&s), "nor on the home page");
    s.app.open(&s.ui, "fdroid:org.example.lantern");
    assert_eq!(s.store().get_details_error(), "");
    assert_eq!(s.store().get_app().id, "fdroid:org.example.lantern");
    s.store().invoke_set_android_apps(true);
    assert!(offered(&s) && on_home(&s));

    // With none here, there is nothing left of it.
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.store().invoke_set_android_apps(false);
    assert!(!offered(&s));
    s.app.open(&s.ui, "fdroid:org.example.lantern");
    assert_eq!(s.store().get_details_error(), refused);
}

/// A project with an app for Linux and one for Android, both of this name.
const TIDEWAVE: &str = "github:tidewave/tidewave";
/// The Android one, as the library has it once it is set up here.
#[cfg(unix)]
const ITS_ANDROID_APP: &str = r#"{"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","store_managed":true,
   "label":"APK · x86_64","file":"tidewave-3.3.0-x86_64.apk",
   "path":"{root}/Applications/Android/org.example.tidewave/run","installed_at":1700000000}"#;

/// What the page that is open offers.
fn files_offered(s: &Session) -> Vec<String> {
    s.store().get_options().iter().map(|option| option.label.to_string()).collect()
}

fn is_android(label: &str) -> bool {
    label.starts_with("APK")
}

/// A project's own Android app: the version for Linux leads for everybody, one that is here
/// is updated as what it is, and with the switch off no other is offered.
#[cfg(unix)]
#[test]
fn a_projects_android_app_is_kept_up_and_never_put_before_the_linux_version() {
    let files = |s: &Session| {
        s.app.open(&s.ui, TIDEWAVE);
        assert_eq!(s.store().get_details_error(), "");
        files_offered(s)
    };
    let s = start("linux-x64-arch+android", Shell::Desktop);
    let offered = files(&s);
    assert!(!is_android(&offered[0]) && offered.iter().any(|label| is_android(label)), "{offered:?}");
    // Switched off with its page open: what the page still shows is not installed.
    s.store().invoke_set_android_apps(false);
    let at = files_offered(&s).iter().position(|label| is_android(label)).expect("the page is as it was read");
    s.store().invoke_install(at as i32);
    assert_eq!(s.store().get_toast(), "Made for Android, whose apps are switched off here");
    assert!(s.app.state().library.is_empty());
    assert!(!files(&s).iter().any(|label| is_android(label)));

    // As the store starts, with nothing pressed first.
    let seed = format!(r#"{{"settings":{{"welcomed":true}},"library":[{ITS_ANDROID_APP}]}}"#);
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(&seed));
    let only_android = |s: &Session, when: &str| {
        let offered = files(s);
        assert!(!offered.is_empty() && offered.iter().all(|label| is_android(label)), "{when}: {offered:?}");
        s.app.check_updates(&s.ui, false);
        assert_eq!(s.store().get_updates_count(), 1, "{when}");
    };
    only_android(&s, "at the start");
    for on in [true, false] {
        s.store().invoke_set_android_apps(on);
        only_android(&s, if on { "on" } else { "off" });
    }
    // And with the switch off since the last time: this one is looked after, and no other is
    // offered.
    let seed = seed.replace(r#""welcomed":true"#, r#""welcomed":true,"show_android_apps":false"#);
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(&seed));
    assert!(!s.store().get_android_apps());
    only_android(&s, "started with the switch off");
    let seed = seed.replace(TIDEWAVE, "github:example/other").replace("tidewave", "other");
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(&seed));
    let offered = files(&s);
    assert!(!offered.is_empty() && !offered.iter().any(|label| is_android(label)), "{offered:?}");
}

/// Another program of Crumpet's can install one while the store is open: from then on it is
/// that app here too, and what an open page still shows is not installed over it.
#[cfg(unix)]
#[test]
fn an_android_app_that_another_program_installed_is_not_replaced_by_the_linux_version() {
    use crumpet_fetch::library::Library;
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.app.open(&s.ui, TIDEWAVE);
    let root = s.state_file.parent().unwrap().parent().unwrap();
    let file = root.join("demo-library.json");
    let entry = ITS_ANDROID_APP.replace("{root}/Applications", &s.dirs.applications.display().to_string());
    let mut theirs = Library::open(&file).0;
    theirs.record_install(serde_json::from_str(&entry).unwrap());
    theirs.save(&file).unwrap();
    s.app.look_at_library(&s.ui);
    let at = files_offered(&s).iter().position(|label| !is_android(label)).expect("the page is as it was read");
    s.store().invoke_install(at as i32);
    assert_eq!(s.store().get_toast(), "You have the Android app. Remove that first to install this version.");
    assert_eq!(s.app.state().installed(TIDEWAVE).unwrap().version, "v3.3.0");
    s.app.open(&s.ui, TIDEWAVE);
    let offered = files_offered(&s);
    assert!(!offered.is_empty() && offered.iter().all(|label| is_android(label)), "{offered:?}");
}

/// Switched off while one is on its way: its source is still asked about it. An app that only
/// the library names, brought by a backup, is none that is here.
#[test]
fn switched_off_android_sources_are_kept_only_for_what_is_here_or_coming() {
    let answers = |s: &Session| {
        s.store().invoke_set_android_apps(false);
        s.app.open(&s.ui, "fdroid:org.example.lantern");
        s.store().get_details_error().is_empty()
    };
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.app.hold_download(&s.ui, Some(("fdroid:org.example.lantern".into(), "Lantern".into())));
    assert!(answers(&s));
    let brought = r#"{"settings":{"welcomed":true},"library":[
      {"id":"fdroid:org.example.lantern","name":"Lantern","version":"1.2","label":"APK · Universal"}]}"#;
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(brought));
    assert!(!answers(&s));
}

/// Before the first Android app from GitHub on a Linux: that Teacake keeps it apart, which is
/// not so of GitHub's other files, asked about on their own.
#[test]
fn the_word_before_a_first_android_app_is_its_own() {
    let seed = r#"{"settings":{"welcomed":true,"warned_sources":[]}}"#;
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(seed));
    s.app.open(&s.ui, TIDEWAVE);
    let first = |android: bool| files_offered(&s).iter().position(|label| is_android(label) == android).unwrap() as i32;
    s.store().invoke_install(first(true));
    assert_eq!(s.store().get_gate_title(), "Your first Android app from GitHub");
    assert!(s.store().get_gate_text().contains("Teacake keeps it apart from your files"));
    s.app.gate_answer(&s.ui, false);
    s.store().invoke_install(first(false));
    assert_eq!(s.store().get_gate_title(), "Your first install from GitHub");
    assert!(s.store().get_gate_text().contains("without a sandbox"));
}

#[test]
fn settings_come_in_sections_and_how_windows_apps_run_is_kept() {
    // On a desktop: one section at a time. General first; a setting elsewhere is in its section.
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Settings");
    assert_eq!(s.store().get_settings_section(), 0);
    assert!(!ElementHandle::find_by_accessible_label(&s.ui, "Include pre-releases").any(|_| true));
    s.click("What is shown");
    assert_eq!(s.store().get_settings_section(), 2);
    assert!(ElementHandle::find_by_accessible_label(&s.ui, "Include pre-releases").any(|_| true));
    // Going to Settings again opens it on General.
    s.click("Library");
    s.click("Settings");
    assert_eq!(s.store().get_settings_section(), 0);

    // How Windows apps run is kept where their launchers read it, and shown back. (Their
    // performance figures are MangoHud's, which is here already.)
    std::fs::create_dir_all(&s.dirs.programs[0]).unwrap();
    std::fs::write(s.dirs.programs[0].join("mangohud"), "").unwrap();
    assert_eq!((s.store().get_windows_proton(), s.store().get_windows_overlay()), (0, false));
    s.store().invoke_set_windows_proton(1);
    s.store().invoke_set_windows_overlay(true);
    assert_eq!((s.store().get_windows_proton(), s.store().get_windows_overlay()), (1, true));
    let kept = std::fs::read_to_string(crumpet_fetch_install::winrun::general_choices(&s.dirs)).unwrap();
    assert!(kept.contains("export PROTONPATH=GE-Proton") && kept.contains("export MANGOHUD=1"), "{kept}");
    s.store().invoke_set_windows_proton(0);
    s.store().invoke_set_windows_overlay(false);
    assert!(!crumpet_fetch_install::winrun::general_choices(&s.dirs).exists(), "nothing chosen leaves no file");
    // Proton-CachyOS is the third: chosen, it is kept the same way.
    s.store().invoke_set_windows_proton(2);
    assert_eq!((s.store().get_windows_proton(), s.store().get_proton_step().as_str()), (2, ""));
    assert_eq!(s.store().get_toast(), "Proton-CachyOS is ready. Windows apps you chose it for run on it.");
    assert!(crumpet_fetch_install::protons::is_chosen(&s.dirs));
    s.store().invoke_set_windows_proton(0);
    assert!(!crumpet_fetch_install::protons::is_chosen(&s.dirs));
    // An app that is not installed has no choices to change.
    s.store().invoke_set_windows_app("github:nobody/nothing".into(), 2, 1);
    assert_eq!(s.store().get_windows_installed().row_count(), 0);

    // On a TV: the sections are a list on the left. Left goes to it, Down along it,
    // Right into the section pointed at.
    let tv = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    tv.tv_tab("Settings");
    assert_eq!(tv.store().get_page(), 3);
    assert!(tv.has("What is shown") && tv.has("This TV"));
    // Left, Down to Family, Right: the first setting of that section is the one OK
    // changes.
    tv.press(Key::LeftArrow);
    for _ in 0..4 {
        tv.press(Key::DownArrow);
    }
    tv.press(Key::RightArrow);
    assert!(!tv.saved().settings.family_mode);
    tv.press(Key::Return);
    assert!(tv.saved().settings.family_mode, "Family's first setting is family mode");
    // In the list of sections, OK does not change a setting.
    tv.press(Key::LeftArrow);
    tv.press(Key::Return);
    assert!(tv.saved().settings.family_mode);
    // Above the first section is This TV, its own page, as on a desktop or a phone.
    tv.press(Key::LeftArrow);
    // (From Family: Accounts, Privacy, What is shown, General, This TV.)
    for _ in 0..5 {
        tv.press(Key::UpArrow);
    }
    tv.press(Key::Return);
    assert_eq!(tv.store().get_page(), 4);
}

/// One Windows app may run on a Proton of its own. On a TV its row goes round the choices with
/// OK, as the row for all of them does.
#[test]
#[cfg(target_os = "linux")]
fn one_windows_app_can_have_a_proton_of_its_own() {
    use crumpet_fetch_install::protons;
    const ID: &str = "github:winspect/winspect";
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true},"library":[{"id":"github:winspect/winspect","name":"Winspect",
      "author":"winspect","summary":"","version":"v0.77","label":"Installer (.exe)","file":"WinspectSetup-0.77-x64.exe",
      "path":"{root}/Applications/Windows/github.com-winspect-winspect/run","store_managed":true,"installed_at":1700000000}]}"#;
    for (preset, shell) in [("linux-x64-debian+windows", Shell::Desktop), ("linux-tv+windows", Shell::Tv)] {
        let s = start_with(preset, shell, Some(seed));
        let folder = s.dirs.applications.join("Windows/github.com-winspect-winspect");
        std::fs::create_dir_all(folder.join("prefix")).unwrap();
        std::fs::write(folder.join("run"), "#!/bin/sh\n").unwrap();
        let its = |s: &Session| s.store().get_windows_installed().row_data(0).map(|app| app.proton);
        s.store().invoke_set_windows_app(ID.into(), 3, 0);
        assert_eq!(its(&s), Some(3), "{shell:?}");
        assert_eq!(s.store().get_toast(), "Proton-CachyOS is ready. Windows apps you chose it for run on it.");
        assert_eq!(s.store().get_windows_proton(), 0, "{shell:?}: the others run as they did");
        assert!(protons::is_wanted(&s.dirs, false), "{shell:?}: for the one that is here");
        s.store().invoke_set_windows_app(ID.into(), 0, 0);
        assert!(its(&s) == Some(0) && !protons::is_chosen(&s.dirs), "{shell:?}");

        // (Proton is a plugin: its choices, and each app's, are there.)
        match shell {
            Shell::Tv => {
                s.tv_tab("Plugins");
                s.press(Key::DownArrow);
                s.tv_down_to("Winspect: Proton version for Windows apps");
                for (say, now) in [("Standard", 1), ("GE-Proton", 2), ("Proton-CachyOS", 3)] {
                    s.press(Key::Return);
                    assert_eq!(its(&s), Some(now));
                    assert!(s.has(say), "{say}");
                }
                s.tv_up_to("Proton version for Windows apps");
                s.press(Key::Return);
                assert_eq!(s.store().get_windows_proton(), 1);
            }
            _ => {
                s.open_plugin("run:proton");
                s.click("Winspect, Proton version: Proton-CachyOS");
                assert_eq!(its(&s), Some(3));
            }
        }
    }
}

/// Nothing is fetched for Windows apps the person does not want and has none of. What was
/// chosen is kept for when they do.
#[test]
#[cfg(target_os = "linux")]
fn no_proton_is_fetched_where_windows_apps_are_switched_off() {
    let seed = r#"{"settings":{"welcomed":true,"hide_windows_apps":true}}"#;
    let s = start_with("linux-x64-debian+windows", Shell::Desktop, Some(seed));
    s.store().invoke_set_windows_proton(2);
    assert_eq!((s.store().get_windows_proton(), s.store().get_toast().as_str()), (2, ""));
    assert!(crumpet_fetch_install::protons::is_chosen(&s.dirs));
    // Wanted again and under way, and then not: what is on its way is let go of.
    s.store().invoke_set_windows_apps(true);
    s.store().set_proton_step("Downloading Proton-CachyOS".into());
    s.store().invoke_set_windows_apps(false);
    assert_eq!(s.store().get_proton_step(), "");
}

#[test]
fn the_layout_chosen_in_settings_is_remembered_and_switches_at_once() {
    // A desktop computer on which the TV layout was chosen earlier starts in it.
    let seed = r#"{"settings":{"welcomed":true,"interface":"tv"}}"#;
    let (ui, app, state_file) = start_unforced("linux-x64-debian", seed, false);
    let store = ui.global::<Store>();
    assert_eq!(ui.get_effective(), Shell::Tv);
    assert_eq!((store.get_interface_mode(), store.get_device_name().as_str()), (2, "This TV"));
    assert!(ui.global::<Theme>().get_far(), "a TV is read from across a room");
    let websites = |store: &Store| store.get_tv_rows().iter().any(|row| row.title == "Web apps");
    assert!(websites(&store), "web apps are offered on a TV");

    // Back to the desktop layout: asked about first, then at once, and saved.
    app.set_interface(&ui, 1);
    assert_eq!((ui.get_effective(), store.get_gate()), (Shell::Tv, 1));
    app.gate_answer(&ui, true);
    assert_eq!(ui.get_effective(), Shell::Desktop);
    assert_eq!(store.get_device_name(), "This Linux computer");
    assert!(!ui.global::<Theme>().get_far());
    assert_eq!(
        State::load(&crumpet_market::state::Files::of(state_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings
            .interface,
        "desktop"
    );
    assert!(websites(&store), "and on a computer, to open in its own browser");

    // "Automatic" on a device that is a TV is the TV layout; "Desktop" there is honoured.
    let (tv, tv_app, _) = start_unforced("android-tv", r#"{"settings":{"welcomed":true}}"#, false);
    assert_eq!(tv.get_effective(), Shell::Tv);
    tv_app.set_interface(&tv, 1);
    tv_app.gate_answer(&tv, true);
    assert_eq!(tv.get_effective(), Shell::Desktop);
    tv_app.set_interface(&tv, 0);
    assert_eq!(tv.get_effective(), Shell::Tv);
    assert!(tv.global::<Theme>().get_far());

    // "Phone" is the phone's layout at any width, and what is offered stays what
    // suits a computer: the same rows, the same device. It is kept for next time.
    let (wide, wide_app, wide_state) = start_unforced("linux-x64-debian", r#"{"settings":{"welcomed":true}}"#, false);
    wide.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    assert_eq!(wide.get_effective(), Shell::Desktop);
    wide_app.set_interface(&wide, 3);
    assert_eq!((wide.get_effective(), wide.global::<Store>().get_interface_mode()), (Shell::Mobile, 3));
    assert_eq!(wide.global::<Store>().get_device_name(), "This Linux computer");
    assert_eq!(
        State::load(&crumpet_market::state::Files::of(wide_state.parent().unwrap().parent().unwrap(), "market", true))
            .settings
            .interface,
        "phone"
    );
    let (again, _, _) =
        start_unforced("linux-x64-debian", r#"{"settings":{"welcomed":true,"interface":"phone"}}"#, false);
    again.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    assert_eq!(again.get_effective(), Shell::Mobile);
}

/// A gaming handheld has a controller built in, and is not a TV.
#[test]
fn a_handheld_is_called_one_and_is_not_asked_whether_it_is_a_tv() {
    let seed = r#"{"settings":{"welcomed":true}}"#;
    let (ui, _app, _) = start_unforced("steam-deck-desktop", seed, true);
    let store = ui.global::<Store>();
    assert!(!store.get_ask_tv());
    assert_eq!((ui.get_effective(), store.get_device_name().as_str()), (Shell::Tv, "This handheld"));
    // The desktop layout is there for who chooses it.
    let chosen = r#"{"settings":{"welcomed":true,"interface":"desktop"}}"#;
    for preset in ["steam-deck-desktop", "steam-deck"] {
        assert_eq!(start_unforced(preset, chosen, true).0.get_effective(), Shell::Desktop, "{preset}");
    }

    // In Steam's gaming mode too: the layout driven with a controller, and what is said
    // of each app is about handhelds, never about TVs.
    let (ui, _app, _) = start_unforced("steam-deck", seed, true);
    let store = ui.global::<Store>();
    assert_eq!((ui.get_effective(), store.get_device_name().as_str()), (Shell::Tv, "This handheld"));
    let titles: Vec<String> = store.get_tv_rows().iter().map(|row| row.title.to_string()).collect();
    assert_eq!(titles[..2], ["Today’s picks", "Works on handhelds"], "{titles:?}");
    let fits: Vec<i32> =
        // (A suggestion for Crumpet Market itself has its picture there.)
        store.get_tv_rows().iter().filter(|row| row.look != 14).flat_map(|row| row.apps.iter().map(|card| card.fit).collect::<Vec<_>>()).collect();
    assert!(fits.contains(&7), "something here works on handhelds: {fits:?}");
    assert!(fits.iter().all(|fit| matches!(fit, 0 | 3 | 7 | 8)), "{fits:?}");
}

#[test]
fn a_controller_on_an_ordinary_desktop_gets_one_question() {
    let seed = r#"{"settings":{"welcomed":true}}"#;
    let (ui, _app, state_file) = start_unforced("linux-x64-arch", seed, true);
    let store = ui.global::<Store>();
    assert!(store.get_ask_tv());
    assert_eq!(ui.get_effective(), Shell::Desktop, "nothing changes until it is answered");
    store.invoke_answer_tv(false);
    assert!(!store.get_ask_tv());
    let saved =
        State::load(&crumpet_market::state::Files::of(state_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings;
    assert!(saved.asked_about_tv && saved.interface.is_empty());

    // It is not asked again, with or without the controller.
    let again = std::fs::read_to_string(&state_file).unwrap();
    let (later, _, _) = start_unforced("linux-x64-arch", &again, true);
    assert!(!later.global::<Store>().get_ask_tv());

    // Saying yes switches to the TV layout and remembers it.
    let (yes, _app, yes_file) = start_unforced("linux-x64-arch", seed, true);
    yes.global::<Store>().invoke_answer_tv(true);
    assert_eq!(yes.get_effective(), Shell::Tv);
    assert_eq!(
        State::load(&crumpet_market::state::Files::of(yes_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings
            .interface,
        "tv"
    );

    // No controller, or a device already known to be a TV: no question.
    assert!(!start_unforced("linux-x64-arch", seed, false).0.global::<Store>().get_ask_tv());
    assert!(!start_unforced("android-tv", seed, true).0.global::<Store>().get_ask_tv());
}

#[test]
fn an_appimage_adds_itself_to_the_app_menu_and_can_be_told_not_to() {
    init_backend();
    let dirs = dirs_in(&temp_root());
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-x64-debian").unwrap()),
        dirs: Some(dirs.clone()),
        self_program: Some(PathBuf::from("/home/someone/bilby.AppImage")),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    let entry = crumpet_fetch_install::install::self_entry_path(&dirs);
    assert!(std::fs::read_to_string(&entry).unwrap().contains("Exec=\"/home/someone/bilby.AppImage\""));
    let store = ui.global::<Store>();
    assert!(store.get_can_register() && store.get_in_menu());

    // Turning it off in Settings removes the entry, and it stays off.
    store.invoke_set_in_menu(false);
    assert!(!entry.exists() && !store.get_in_menu());
    let (again, _app) = build(&options).unwrap();
    assert!(!entry.exists() && !again.global::<Store>().get_in_menu(), "the next start respects the choice");
    again.global::<Store>().invoke_set_in_menu(true);
    assert!(entry.exists());

    // Started any other way (from source, a package), there is nothing to add and no setting.
    let plain = start("linux-x64-debian", Shell::Desktop);
    assert!(!plain.store().get_can_register());
    assert!(!crumpet_fetch_install::install::self_entry_path(&plain.dirs).exists());
}

#[test]
fn motion_can_be_turned_down_and_the_choice_is_kept() {
    let s = start("linux-x64-debian", Shell::Desktop);
    assert!(!s.ui.global::<Theme>().get_reduce_motion(), "things move unless asked not to");
    s.store().invoke_set_reduce_motion(true);
    assert!(s.ui.global::<Theme>().get_reduce_motion());
    assert!(s.saved().settings.reduce_motion);
    assert_eq!(s.ui.global::<Theme>().get_smooth(), 0, "with it on, nothing takes time");

    // A download shows how far along it is on the button that started it.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(s.store().get_options().row_count() > 0);
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "the demo download finishes at once");
}

#[test]
fn recommending_the_apps_everyone_knows_can_be_switched_off() {
    let s = start("linux-x64-debian", Shell::Desktop);
    assert!(s.store().get_show_essentials(), "on to begin with");
    s.store().invoke_set_essentials(false);
    assert!(!s.store().get_show_essentials() && s.saved().settings.hide_essentials);
    s.store().invoke_set_essentials(true);
    assert!(s.store().get_show_essentials() && !s.saved().settings.hide_essentials);
    // On a TV it is a row in Settings.
    let tv = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    tv.tv_tab("Settings");
    tv.tv_down_to("Recommend the most used apps, on Home and in searches");
    tv.press(Key::Return);
    assert!(tv.saved().settings.hide_essentials, "OK on the row switches it off");
}

#[test]
fn the_downloads_folder_can_be_chosen_and_each_download_can_ask() {
    init_backend();
    let root = temp_root();
    let dirs = dirs_in(&root);
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(
        dirs.config.join("market").join("demo-settings.json"),
        r#"{"settings":{"welcomed":true,"warned_sources":["github"]}}"#,
    )
    .unwrap();
    let state_file = dirs.config.join("market").join("demo-settings.json");
    // The folder chooser: answers with whatever the test last put here.
    let answer: Arc<Mutex<crumpet_market::Picked>> = Arc::new(Mutex::new(crumpet_market::Picked::Cancelled));
    let asked: Arc<Mutex<usize>> = Arc::default();
    let (reply, count) = (answer.clone(), asked.clone());
    let options = Options {
        demo: true,
        inline: true,
        // (Where an archive is only fetched. On Linux it is unpacked and installed.)
        platform: Platform::preset("windows-x64"),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs.clone()),
        opener: Some(Arc::new(|_: &std::path::Path| Ok(()))),
        picker: Some(Arc::new(move |_: &std::path::Path, _: &str| {
            *count.lock().unwrap() += 1;
            reply.lock().unwrap().clone()
        })),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    let saved = || {
        State::load(&crumpet_market::state::Files::of(state_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings
    };

    // To begin with: the usual folder, and no questions.
    assert_eq!(store.get_downloads_dir(), dirs.downloads.display().to_string().as_str());
    assert!(!store.get_downloads_custom() && !store.get_ask_where());

    // Choosing a folder: backing out changes nothing; picking one is remembered.
    store.invoke_choose_downloads();
    assert!(saved().downloads_dir.is_empty());
    let chosen = root.join("my downloads");
    std::fs::create_dir_all(&chosen).unwrap();
    *answer.lock().unwrap() = crumpet_market::Picked::Folder(chosen.clone());
    store.invoke_choose_downloads();
    assert_eq!(saved().downloads_dir, chosen.display().to_string());
    assert!(store.get_downloads_custom() && store.get_downloads_dir() == chosen.display().to_string().as_str());

    // A download goes there. (One that is kept: a package file is the package
    // manager's, fetched into Crumpet Market's own folder and gone once installed.)
    app.open(&ui, "github:kestrel-sh/kestrel");
    store.invoke_install(kept_file(&store));
    assert!(std::fs::read_dir(&chosen).unwrap().count() >= 1, "the file was saved in the chosen folder");
    assert!(!dirs.downloads.exists(), "and not in the usual one");

    // A path can be typed instead; one that cannot be used is refused.
    store.invoke_set_downloads("relative/folder".into());
    assert!(store.get_toast().contains("cannot be used"), "{}", store.get_toast());
    assert_eq!(saved().downloads_dir, chosen.display().to_string());
    store.invoke_set_downloads("".into());
    assert!(saved().downloads_dir.is_empty() && !store.get_downloads_custom());

    // Asking each time: off until switched on; then each download asks first.
    let before = *asked.lock().unwrap();
    store.invoke_set_ask_where(true);
    assert!(saved().ask_where);
    let once = root.join("just this once");
    std::fs::create_dir_all(&once).unwrap();
    *answer.lock().unwrap() = crumpet_market::Picked::Folder(once.clone());
    app.open(&ui, "github:kestrel-sh/kestrel");
    store.invoke_install(kept_file(&store));
    assert_eq!(*asked.lock().unwrap(), before + 1);
    assert!(std::fs::read_dir(&once).unwrap().count() >= 1, "saved where the person said");
    assert!(saved().downloads_dir.is_empty(), "a one-off answer does not change the setting");
    // Backing out of the question cancels the download.
    *answer.lock().unwrap() = crumpet_market::Picked::Cancelled;
    app.open(&ui, "github:kestrel-sh/kestrel");
    store.invoke_install(kept_file(&store));
    assert_eq!(store.get_install_state(), 0, "nothing was started");
    // The folder chosen once goes with that download only: the next, not asked, goes
    // to the usual folder.
    store.invoke_set_ask_where(false);
    let in_once = std::fs::read_dir(&once).unwrap().count();
    app.open(&ui, "github:kestrel-sh/kestrel");
    store.invoke_install(kept_file(&store));
    assert_eq!(std::fs::read_dir(&once).unwrap().count(), in_once, "nothing more where it was asked once");
    assert!(dirs.downloads.exists() && std::fs::read_dir(&dirs.downloads).unwrap().count() >= 1);
}

/// Which of the open page's files is fetched and kept where downloads go: one that
/// is only downloaded. (A package file is the package manager's, fetched into
/// Crumpet Market's own folder and gone once installed; an AppImage moves on to the
/// Applications folder.)
fn kept_file(store: &Store) -> i32 {
    let options: Vec<String> = store.get_options().iter().map(|row| row.label.to_string()).collect();
    let at = options.iter().position(|label| label.starts_with("Portable archive"));
    at.unwrap_or_else(|| panic!("no file kept among {options:?}")) as i32
}

#[test]
fn a_list_on_the_persons_own_server_can_be_added_and_its_apps_installed() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let address = crumpet_fetch::demo::OWN_SOURCE;
    assert_eq!(s.store().get_added_stores().row_count(), 0);

    // An address with no store behind it is refused, with the reason, and nothing is kept.
    s.store().invoke_add_store("https://workshop.example/not-a-list".into());
    assert!(s.store().get_store_refused().contains("No store was found at workshop.example"));
    s.store().invoke_add_store("ftp://workshop.example/apps.json".into());
    assert!(s.store().get_store_refused().contains("isn't an address"), "{}", s.store().get_store_refused());
    assert!(s.saved().settings.own_sources.is_empty());

    // The real one is fetched, and nothing is added before the person says so.
    s.store().invoke_add_store(address.into());
    assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Add Workshop apps?"));
    let said = s.store().get_gate_text();
    assert!(said.contains("It has 1 app.") && said.contains("It isn't signed."), "{said}");
    assert!(said.contains(address), "its name is its own to choose, where it is is not: {said}");
    s.store().invoke_gate_answer(false);
    assert!(s.saved().settings.own_sources.is_empty() && s.store().get_store_refused().is_empty());
    s.store().invoke_add_store(address.into());
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_toast(), "Added Workshop apps");
    let kept = s.saved().settings.own_sources;
    assert_eq!((kept[0].name.as_str(), kept[0].url.as_str()), ("Workshop apps", address));
    let row = s.store().get_added_stores().row_data(0).unwrap();
    assert_eq!((row.name.as_str(), row.about.contains("workshop.example")), ("Workshop apps", true));
    s.store().invoke_add_store(address.into());
    assert_eq!(s.store().get_store_refused(), "You already have Workshop apps.");
    assert_eq!(s.saved().settings.own_sources.len(), 1, "not twice");

    // Its apps are searched like any others, and it is a source like any other.
    s.app.search(&s.ui, "gauge");
    let card = s.store().get_results().iter().find(|c| c.id == "own:workshop-apps/gauge").expect("found by searching");
    assert_eq!((card.name.as_str(), card.source.as_str()), ("Gauge", "Workshop apps"));
    // It has a switch of its own, not one for every store that was added.
    assert!(!s.store().get_sources().iter().any(|source| source.id == "own"));

    // The file for this device is picked from its name, and installs.
    s.app.open(&s.ui, "own:workshop-apps/gauge");
    assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
    assert_eq!(s.option_labels()[0], "Debian package · x86_64");
    s.store().invoke_install(0);
    assert!(s.saved().shared.library.iter().any(|a| a.id == "own:workshop-apps/gauge"));

    // Removing the source takes its apps out of searches; what was installed stays.
    s.store().set_details_open(false);
    s.store().invoke_remove_store(address.into());
    assert!(s.saved().settings.own_sources.is_empty());
    s.app.search(&s.ui, "gauge");
    assert!(!s.store().get_results().iter().any(|c| c.id.starts_with("own:")));
    assert!(s.saved().shared.library.iter().any(|a| a.id == "own:workshop-apps/gauge"));
}

#[test]
fn android_app_repositories_are_switched_on_and_off_and_one_added_can_be_removed() {
    // One the person added by a link before, with the key it was signed with then.
    let seed = r#"{"settings":{"repositories":{"added":[{"name":"Example Apps",
        "address":"https://apps.example.org/fdroid/repo",
        "fingerprint":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","on":true}]}},
        "library":[{"id":"repo:izzyondroid/org.example.notes","name":"Notes","version":"1.0"}]}"#;

    // Not offered where Android apps are not installed.
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    assert!(!s.store().get_repositories_here());

    let s = start_with("android-arm64", Shell::Desktop, Some(seed));
    assert!(s.store().get_repositories_here());
    let rows: Vec<_> = s.store().get_repositories().iter().collect();
    let row = |id: &str| rows.iter().find(|row| row.id == id).cloned();
    // Each by its own name, never as F-Droid; F-Droid itself is a source of its own.
    let izzy = row("izzyondroid").expect("IzzyOnDroid is listed");
    assert_eq!((izzy.name.as_str(), izzy.on, izzy.added), ("IzzyOnDroid", true, false));
    assert!(row("f-droid").is_none(), "F-Droid is switched with the other sources");
    assert!(!row("guardian-project").unwrap().on, "off until the person chooses it");
    let added = rows.last().unwrap();
    assert_eq!(
        (added.name.as_str(), added.about.as_str(), added.on, added.added),
        ("Example Apps", "A repository you added", true, true)
    );
    // Any repository may call itself anything: where an added one is, is said beside it.
    assert_eq!((added.address.as_str(), izzy.address.as_str()), ("https://apps.example.org/fdroid/repo", ""));
    assert_eq!(s.store().get_repositories_added().row_count(), 1, "only that one can be removed");
    // A desk and a phone list those in use, and the rest on asking.
    let shown: Vec<String> = s.store().get_repositories_shown().iter().map(|row| row.name.to_string()).collect();
    assert_eq!(shown, ["IzzyOnDroid", "Example Apps"]);
    assert_eq!(s.store().get_repositories_folded() as usize, rows.len() - 2);
    s.store().invoke_unfold_repositories();
    assert_eq!(s.store().get_repositories_shown().row_count(), rows.len());
    assert_eq!(s.store().get_repositories_folded(), 0);
    // What was installed from one is said to be from it by its name.
    let card =
        s.store().get_library().iter().find(|row| row.card.id == "repo:izzyondroid/org.example.notes").unwrap().card;
    assert_eq!(card.source, "IzzyOnDroid");

    // Switched on and off, and the choice is kept.
    s.store().invoke_switch_repository("guardian-project".into(), true);
    s.store().invoke_switch_repository("izzyondroid".into(), false);
    let kept = s.saved().settings.repositories;
    assert!(kept.switched.contains(&("guardian-project".to_string(), true)));
    assert!(kept.switched.contains(&("izzyondroid".to_string(), false)));
    let on = |id: &str| s.store().get_repositories().iter().find(|row| row.id == id).unwrap().on;
    assert!(on("guardian-project") && !on("izzyondroid"));
    let id = added.id.to_string();
    s.store().invoke_switch_repository(id.clone().into(), false);
    assert!(!s.saved().settings.repositories.added[0].on);

    // A built-in one cannot be removed; the added one can, and is gone.
    s.store().invoke_remove_repository("izzyondroid".into());
    assert!(row("izzyondroid").is_some() && s.saved().settings.repositories.added.len() == 1);
    s.store().invoke_remove_repository(id.into());
    assert!(s.saved().settings.repositories.added.is_empty());
    assert_eq!(s.store().get_repositories_added().row_count(), 0);
    assert_eq!(s.store().get_toast(), "Example Apps removed");

    // The demo keeps no repositories: adding one says so, and nothing is kept.
    s.store().invoke_add_store("https://apps.example.org/fdroid/repo".into());
    assert_eq!(s.store().get_toast(), "Add repositories in Crumpet Market on your own device.");
    assert!(s.saved().settings.repositories.added.is_empty());
}

/// A store that signs what it lists: added by the name of its site, signed in to, and an
/// app bought there installed and reviewed.
#[test]
fn a_signed_store_can_be_added_signed_in_to_and_bought_from() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(6);
    s.store().invoke_show_plugins(4);
    s.store().invoke_add_store("meadow.example".into());
    assert_eq!(s.store().get_gate_title(), "Add Meadow?");
    let short = s.store().get_gate_text();
    assert!(short.contains("The key it signs with:") && short.contains("doesn't check this store"), "{short}");
    // What is known of it comes before anything it says of itself, which is in quotes.
    let place = |words: &str| short.find(words).unwrap_or_else(|| panic!("{words}: {short}"));
    assert!(place("The key it signs with:") < place("doesn't check") && place("doesn't check") < place("run by"));
    assert!(place("run by “") < place("The store says: “") && short.ends_with('”'), "{short}");
    // The rest is under "More info", which stays with the question.
    assert!(s.has("More info"));
    s.store().invoke_gate_read(0);
    let long = s.store().get_gate_text();
    assert!(long.len() > short.len() && s.store().get_gate() == 1);
    assert!(long.contains("The key it signs with:") && !long.contains("The store says:"), "{long}");
    assert!(!s.has("More info"));
    s.store().invoke_gate_answer(true);
    assert!(!s.saved().settings.own_sources[0].key.is_empty(), "its key is kept with it");
    let meadow = s.store().get_added_stores().row_data(0).unwrap().id;
    s.open_plugin(&format!("store:{meadow}"));
    assert!(s.has("Sign in to Meadow"));

    // Sold there, and not bought as far as anybody knows: no Install, but a way to it.
    let almanac = "own:meadow/almanac";
    s.app.open(&s.ui, almanac);
    assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "See it at its store");
    assert!(s.store().get_review_places().iter().all(|place| place.id != "added-store"));

    // Signing in says who by, and what was bought is installed like anything else. (The
    // page is still open: it shows the app itself as soon as the store has said so.)
    let address = s.saved().settings.own_sources[0].url.clone();
    s.store().invoke_store_signin(address.as_str().into());
    let row = s.store().get_added_stores().row_data(0).unwrap();
    assert_eq!((row.account, row.who.as_str()), (2, "Ana"));
    assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "Install");
    s.store().invoke_install(0);
    assert!(s.saved().shared.library.iter().any(|app| app.id == almanac), "{}", s.store().get_install_message());

    // A review goes to the store, under the account there.
    let place = s.store().get_review_places().iter().find(|place| place.id == "added-store").expect("it takes them");
    assert_eq!(place.name, "Meadow");
    s.app.send_review(
        &s.ui,
        crumpet_fetch::reviewing::Draft {
            stars: 5,
            title: "Knows when to sow".into(),
            text: "Clear, quiet and right about the frost.".into(),
            name: "Ana".into(),
        },
    );
    assert!(s.store().get_review_result().contains("Posted to Meadow"), "{}", s.store().get_review_problem());
    s.store().set_details_open(false);

    // Signed out, and the store taken away: what was installed stays.
    assert!(s.has("Sign out of Meadow"));
    let earlier = s.app.accounts_at_stores();
    s.store().invoke_store_signout(address.as_str().into());
    let account = || s.store().get_added_stores().row_data(0).unwrap().account;
    assert_eq!(account(), 1);
    // The store's answers from before that, arriving now, don't sign the person in again.
    let [before] = &earlier[..] else { panic!("one store has accounts") };
    s.app.keep_store_account(before.clone(), 0);
    assert!(!s.app.is_signed_in_at("meadow"));
    s.app.store_accounts_answered(&s.ui, earlier, 0);
    assert_eq!(account(), 1);
    // Taken away while signed in: the sign-in goes with it, and is not there again.
    s.store().invoke_store_signin(address.as_str().into());
    assert_eq!(s.store().get_added_stores().row_data(0).unwrap().account, 2);
    s.store().invoke_remove_store(address.as_str().into());
    assert_eq!(s.store().get_added_stores().row_count(), 0);
    s.store().invoke_add_store("meadow.example".into());
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_added_stores().row_data(0).unwrap().account, 1);
    s.store().invoke_remove_store(address.as_str().into());
    assert!(s.saved().shared.library.iter().any(|app| app.id == almanac));
}

/// The person gave up waiting, and the store said yes at that very moment: they are not
/// signed in after all.
#[test]
fn a_sign_in_that_comes_through_after_it_was_stopped_is_not_kept() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_add_store("meadow.example".into());
    s.store().invoke_gate_answer(true);
    let kept = s.saved().settings.own_sources[0].clone();
    s.store().invoke_store_signin(kept.url.as_str().into());
    let account = || s.store().get_added_stores().row_data(0).unwrap().account;
    assert_eq!(account(), 2, "the sign-in is kept");
    let mut catalog = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-debian").unwrap());
    catalog.use_own_sources(vec![kept.for_fetch()]);
    let meadow = catalog.added_stores().remove(0);
    // One that was turned down changes nothing.
    s.app.store_answered(&s.ui, Ok(false), &meadow, 0);
    assert_eq!(account(), 2);
    s.app.store_answered(&s.ui, Ok(true), &meadow, 0);
    assert_eq!(account(), 1);
}

/// Asked about twice, before either was answered: it is added once.
#[test]
fn a_store_that_waited_its_turn_is_not_added_twice() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_add_store("meadow.example".into());
    s.store().invoke_add_store("meadow.example".into());
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_gate_title(), "Add Meadow?", "the second had waited");
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_gate(), 0);
    assert_eq!(s.store().get_toast(), "You already have Meadow.");
    assert_eq!(s.saved().settings.own_sources.len(), 1);
}

/// A Flatpak store, by its address and by its file: Flatpak is told of it, and told to
/// forget it. (What Flatpak does with a real one was tried by hand, see Crumpet Fetch.)
#[cfg(target_os = "linux")]
#[test]
fn a_flatpak_store_can_be_added_and_removed() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let log = fake_flatpak(&s);
    let file = s.dirs.downloads.join("harbor.flatpakrepo");
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let demo = crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-arch").unwrap());
    let text = demo.http().get(crumpet_fetch::demo::FLATPAK_STORE).unwrap();
    std::fs::write(&file, text).unwrap();
    // As the desktop hands the file over: asked about, then put away.
    s.app.search(&s.ui, file.to_string_lossy().as_ref());
    assert_eq!(s.store().get_gate(), 1, "{}", s.store().get_toast());
    s.store().invoke_gate_cancel();
    // The same for its address, pasted where one searches.
    s.app.search(&s.ui, crumpet_fetch::demo::FLATPAK_STORE);
    assert_eq!(s.store().get_gate(), 1, "{}", s.store().get_store_refused());
    s.store().invoke_gate_cancel();
    assert!(!log.exists(), "Flatpak is told nothing before a yes");

    s.store().invoke_add_store(crumpet_fetch::demo::FLATPAK_STORE.into());
    s.store().invoke_gate_answer(true);
    let kept = s.saved().settings.flatpak_stores;
    assert_eq!(kept.len(), 1, "{}", s.store().get_store_refused());
    let told = std::fs::read_to_string(&log).unwrap();
    assert!(told.contains(&format!("remote-add --user --prio=0 --from {}", kept[0].remote)), "{told}");
    let row = s.store().get_added_stores().row_data(0).unwrap();
    assert_eq!((row.name.as_str(), row.account), (kept[0].name.as_str(), 0));

    // An app from there is that store's, not Flathub's of the same name: only its own
    // page opens it and takes it off, and that copy alone.
    let remote = kept[0].remote.as_str();
    let app = s.dirs.flatpak_roots[0].join("app/io.quillpad.Quillpad");
    let menu = app.join("current/active/export/share/applications");
    std::fs::create_dir_all(&menu).unwrap();
    std::fs::write(menu.join("io.quillpad.Quillpad.desktop"), "[Desktop Entry]\nName=Quillpad\n").unwrap();
    std::fs::write(app.join("current/active/deploy"), format!("{remote}\0abc\0")).unwrap();
    s.app.scan_installed(&s.ui);
    let own = format!("flatpak:{remote}/io.quillpad.Quillpad");
    let cards = s.store().get_also_installed();
    let card = cards.iter().find(|card| card.name == "Quillpad").expect("it is in the library");
    assert_eq!((card.id.as_str(), card.source.as_str()), (own.as_str(), kept[0].name.as_str()));
    let rows = s.store().get_everything();
    let row_of = rows.iter().find(|row| row.card.id == own.as_str()).unwrap();
    assert_eq!(row_of.removal, "This uninstalls it from this device.");
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert!(!s.store().get_can_uninstall() && !s.store().get_can_open());
    s.app.open(&s.ui, &own);
    assert!(s.store().get_can_uninstall() && s.store().get_can_open());
    s.store().invoke_launch();
    assert_eq!(s.web_opened.lock().unwrap().last().unwrap().1, "run io.quillpad.Quillpad");
    s.app.remove_from_library(&s.ui, &own);
    let told = std::fs::read_to_string(&log).unwrap();
    assert!(told.contains("uninstall --noninteractive --assumeyes --user io.quillpad.Quillpad"), "{told}");
    assert!(!s.store().get_can_uninstall(), "{}", s.store().get_toast());

    // Found in the store's own catalog, as Flatpak keeps it, and installed from there.
    let arch = s.dirs.flatpak_roots[0].join("appstream").join(remote).join("x86_64/active");
    std::fs::create_dir_all(&arch).unwrap();
    let catalog = r#"<components version="0.8" origin="flatpak"><component type="desktop-application">
<id>io.quillpad.Quillpad</id><name>Quillpad</name><summary>When the water is high</summary>
<releases><release version="2.0" date="2026-11-01"/></releases>
<bundle type="flatpak">app/io.quillpad.Quillpad/x86_64/stable</bundle></component></components>"#;
    std::fs::write(arch.join("appstream.xml"), catalog).unwrap();
    s.app.search(&s.ui, "quillpad");
    let found = s.store().get_results().iter().find(|card| card.id == own.as_str()).expect("it is found");
    assert_eq!(found.source.as_str(), kept[0].name.as_str());
    s.app.open(&s.ui, &own);
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert!(s.saved().shared.library.iter().any(|app| app.id == own));
    let told = std::fs::read_to_string(&log).unwrap();
    let asked = told.lines().rfind(|call| call.starts_with("install ")).unwrap();
    assert!(asked.contains("--user") && asked.contains(remote) && asked.contains("io.quillpad.Quillpad"), "{asked}");
    s.app.remove_from_library(&s.ui, &own);
    assert!(s.saved().shared.library.iter().all(|app| app.id != own));

    s.store().invoke_remove_store(row.id);
    assert!(s.saved().settings.flatpak_stores.is_empty());
    assert!(std::fs::read_to_string(&log).unwrap().contains("remote-delete --user"));
}

#[test]
fn moving_about_makes_quiet_sounds_that_can_be_switched_off() {
    use crumpet_market::sound::Sound;
    init_backend();
    let dirs = dirs_in(&temp_root());
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    let state_file = dirs.config.join("market").join("demo-settings.json");
    std::fs::write(&state_file, r#"{"settings":{"welcomed":true}}"#).unwrap();
    let heard: Arc<Mutex<Vec<Sound>>> = Arc::default();
    let record = heard.clone();
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-tv"),
        shell: Some(Shell::Tv),
        dirs: Some(dirs),
        heard: Some(Arc::new(move |sound| record.lock().unwrap().push(sound))),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 720.0));
    let press = |key: Key| {
        let text: SharedString = key.into();
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window().dispatch_event(WindowEvent::KeyReleased { text });
    };
    let store = ui.global::<Store>();
    assert!(store.get_sounds(), "on to begin with");

    // The remote: a tick for each move, a pop for OK, a lower note for Back.
    press(Key::RightArrow);
    press(Key::DownArrow);
    press(Key::Return);
    press(Key::Escape);
    assert_eq!(*heard.lock().unwrap(), [Sound::Move, Sound::Move, Sound::Select, Sound::Back]);

    // Switched off, there is silence, and it is remembered.
    store.invoke_set_sounds(false);
    assert!(
        State::load(&crumpet_market::state::Files::of(state_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings
            .mute_sounds
            && !store.get_sounds()
    );
    heard.lock().unwrap().clear();
    press(Key::RightArrow);
    press(Key::Return);
    press(Key::Escape);
    assert!(heard.lock().unwrap().is_empty());
    // Switching them back on is itself heard.
    store.invoke_set_sounds(true);
    assert_eq!(*heard.lock().unwrap(), [Sound::Toggle]);
}

/// Andrew's rule: on a TV the sounds are on (quietly) from the start; on a desk and a
/// phone they are off until the person switches them on, and their choice is kept.
#[test]
fn sounds_start_on_only_on_a_tv_and_a_choice_is_kept() {
    use crumpet_market::sound::Sound;
    for (preset, shell, on) in [
        ("linux-tv", Shell::Tv, true),
        ("linux-x64-arch", Shell::Desktop, false),
        ("android-arm64", Shell::Mobile, false),
    ] {
        init_backend();
        let dirs = dirs_in(&temp_root());
        std::fs::create_dir_all(dirs.config.join("market")).unwrap();
        let state_file = dirs.config.join("market").join("demo-settings.json");
        std::fs::write(&state_file, r#"{"settings":{"welcomed":true}}"#).unwrap();
        let heard: Arc<Mutex<Vec<Sound>>> = Arc::default();
        let record = heard.clone();
        let options = Options {
            demo: true,
            inline: true,
            platform: Platform::preset(preset),
            shell: Some(shell),
            dirs: Some(dirs.clone()),
            heard: Some(Arc::new(move |sound| record.lock().unwrap().push(sound))),
            ..Default::default()
        };
        let (ui, app) = build(&options).unwrap();
        let store = ui.global::<Store>();
        assert_eq!(store.get_sounds(), on, "{shell:?}");
        app.play(Sound::Move);
        assert_eq!(heard.lock().unwrap().is_empty(), !on, "{shell:?}");
        // Switched the other way, it stays so.
        store.invoke_set_sounds(!on);
        assert_eq!(store.get_sounds(), !on, "{shell:?}");
        let kept = State::load(&crumpet_market::state::Files::of(&dirs.config, "market", true)).settings.sounds;
        assert_eq!(kept, Some(!on), "{shell:?}");
    }
}

#[test]
fn the_kind_of_app_offered_first_can_be_chosen_in_settings() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let store = s.store();
    assert!(store.get_prefer_applies() && store.get_prefer_kind() == 0);
    // An app that comes more than one way on this system.
    let (id, first) = ["github:tidewave/tidewave", "github:lumen-labs/lumen", "github:kestrel-sh/kestrel"]
        .into_iter()
        .find_map(|id| {
            s.app.open(&s.ui, id);
            let labels: Vec<String> = store.get_options().iter().map(|o| o.label.to_string()).collect();
            (labels.len() > 1 && labels.iter().skip(1).any(|l| l.contains("AppImage"))).then(|| (id, labels[0].clone()))
        })
        .expect("a demo app whose AppImage is not the first choice on Arch");
    assert!(!first.contains("AppImage"));
    // Asked for, the AppImage leads; it is remembered; Automatic puts things back.
    store.invoke_set_prefer_kind(2);
    assert_eq!(
        State::load(&crumpet_market::state::Files::of(
            s.state_file.parent().unwrap().parent().unwrap(),
            "market",
            true
        ))
        .settings
        .prefer_kind,
        "appimage"
    );
    s.app.open(&s.ui, id);
    assert!(store.get_options().row_data(0).unwrap().label.contains("AppImage"));
    store.invoke_set_prefer_kind(0);
    s.app.open(&s.ui, id);
    assert_eq!(store.get_options().row_data(0).unwrap().label, first.as_str());
}

#[test]
fn settings_say_what_each_source_does_to_keep_the_person_safe() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let sources: Vec<crumpet_market::SourceChoice> = s.store().get_sources().iter().collect();
    let safety: Vec<crumpet_market::SourceSafety> = s.store().get_sources_safety().iter().collect();
    // One set of answers for each source, in the same order as the switches.
    assert_eq!(
        sources.iter().map(|source| source.id.to_string()).collect::<Vec<_>>(),
        safety.iter().map(|source| source.id.to_string()).collect::<Vec<_>>()
    );
    // (Nothing to say of the games that are on the device already.)
    let said = |id: &str| if ["retro", "elsewhere"].contains(&id) { 0 } else { 5 };
    assert!(safety.iter().all(|source| source.facts.row_count() == said(&source.id)));
    // On each one's own page.
    assert!(!s.has("A risk: The AUR has no review process. Other users can report bad packages."));
    s.open_plugin("aur");
    assert!(s.has("A risk: The AUR has no review process. Other users can report bad packages."));
}

#[test]
fn a_list_of_apps_goes_to_another_device_and_becomes_favourites_there() {
    // One device has an app installed and one marked.
    let first = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_KESTREL));
    first.app.open(&first.ui, "github:tidewave/tidewave");
    first.store().invoke_toggle_favourite();
    first.store().invoke_save_app_list();
    let saved = first.dirs.downloads.join("crumpet-market-apps.json");
    assert!(first.store().get_toast().starts_with("Your list of apps was saved to "), "{}", first.store().get_toast());
    let text = std::fs::read_to_string(&saved).unwrap();
    assert!(text.contains("github:kestrel-sh/kestrel") && !text.contains("warned_sources"), "no settings go with it");

    // Another device, of another kind, with nothing on it.
    let second = start("windows-x64", Shell::Desktop);
    second.store().invoke_bring_in_app_list();
    assert!(second.store().get_toast().starts_with("There is no list to bring in."), "{}", second.store().get_toast());
    std::fs::create_dir_all(&second.dirs.downloads).unwrap();
    // (Saved by Bilby, under the name it used: still brought in.)
    std::fs::write(second.dirs.downloads.join("bilby-apps.json"), &text).unwrap();
    second.store().invoke_bring_in_app_list();
    assert_eq!(
        second.store().get_toast(),
        "2 apps from your list are now in your favourites. Install them all from there."
    );
    let state = second.saved();
    let marked: Vec<&str> = state.favourites.iter().map(|app| app.id.as_str()).collect();
    assert!(marked.contains(&"github:kestrel-sh/kestrel") && marked.contains(&"github:tidewave/tidewave"));
    assert!(state.library.is_empty(), "nothing is called installed that is not");
    // Brought in again, nothing is doubled; and a file of something else is refused.
    second.store().invoke_bring_in_app_list();
    assert_eq!(second.store().get_toast(), "Everything on that list is already here.");
    std::fs::write(second.dirs.downloads.join("bilby-apps.json"), "{\"something\": 1}").unwrap();
    second.store().invoke_bring_in_app_list();
    assert_eq!(second.store().get_toast(), "That file is not a list of apps saved by Crumpet Market or by winget.");
}

/// A list from a Windows computer (winget's export) brought to a Linux one: each app as
/// this device has it, and those with no version here named.
#[test]
fn a_windows_list_of_apps_becomes_this_devices_versions() {
    let s = start("linux-x64-arch", Shell::Desktop);
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let export = r#"{"Sources":[{"Packages":[{"PackageIdentifier":"Mozilla.Firefox"},{"PackageIdentifier":"VideoLAN.VLC"},
        {"PackageIdentifier":"Some.WindowsOnlyTool"}]}]}"#;
    std::fs::write(s.dirs.downloads.join("bilby-apps.json"), export).unwrap();
    s.store().invoke_bring_in_app_list();
    let toast = s.store().get_toast().to_string();
    assert!(toast.starts_with("2 apps from your list are now in your favourites."), "{toast}");
    assert!(toast.ends_with("No version for this device: WindowsOnlyTool."), "{toast}");
    let marked: Vec<String> = s.saved().shared.favourites.iter().map(|app| app.id.clone()).collect();
    assert!(marked.iter().all(|id| !id.starts_with("winget:")), "this device's versions: {marked:?}");
    assert!(s.saved().shared.favourites.iter().any(|app| app.name == "VLC"));
}

/// Every favourite not here yet is installed in one go, one after another; one that
/// needs the person (an archive to unpack) is named, for its own page.
#[test]
fn favourites_are_installed_in_one_go() {
    let s = start("linux-x64-arch", Shell::Desktop);
    for id in ["github:tidewave/tidewave", "github:kestrel-sh/kestrel", "aur:lumen-bin"] {
        s.app.open(&s.ui, id);
        s.store().invoke_toggle_favourite();
    }
    assert_eq!(s.store().get_favourites_to_install(), 3);
    s.click("Library");
    s.click("Install all 3 favourites that are not here yet");
    let library: Vec<String> = s.saved().shared.library.iter().map(|app| app.id.clone()).collect();
    let both = ["github:tidewave/tidewave", "github:kestrel-sh/kestrel"];
    assert_eq!(library, both, "the AppImage and the archive, with nobody there");
    let toast = s.store().get_toast().to_string();
    assert!(toast.contains("Open these to install them: lumen"), "{toast}");
    assert_eq!(s.store().get_favourites_to_install(), 1);
}

#[test]
fn settings_say_what_takes_room_and_clear_spent_installers_when_asked() {
    // A package was installed from a file that is still in the downloads folder.
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:harbor/harbor","name":"Harbor",
        "version":"2.1","file":"harbor_2.1_amd64.deb"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    std::fs::write(s.dirs.downloads.join("harbor_2.1_amd64.deb"), vec![0u8; 2_000_000]).unwrap();
    std::fs::write(s.dirs.downloads.join("mine.txt"), "kept").unwrap();
    assert!(!s.store().get_storage_measured());
    s.store().invoke_measure_storage();
    let rooms: Vec<String> = s.store().get_storage_rooms().iter().map(|room| room.name.to_string()).collect();
    assert!(rooms.contains(&"Downloads".to_string()), "{rooms:?}");
    assert_eq!(
        s.store().get_storage_left(),
        "Installers of apps that are already installed are still in the downloads folder: 1, taking 1.9 MB."
    );
    // Removed only when asked, and only that file.
    s.store().invoke_remove_leftovers();
    assert_eq!(s.store().get_toast(), "Installers removed: 1. Room given back: 1.9 MB.");
    assert!(!s.dirs.downloads.join("harbor_2.1_amd64.deb").exists());
    assert_eq!(std::fs::read_to_string(s.dirs.downloads.join("mine.txt")).unwrap(), "kept");
    assert_eq!((s.store().get_storage_left().as_str(), s.store().get_storage_left_count()), ("", 0));
}

#[test]
fn about_opens_bilbys_licence_and_what_it_owes_others() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.click("Licences and notices");
    let opened = s.opened.lock().unwrap().last().cloned().expect("a file was opened");
    let text = std::fs::read_to_string(&opened).unwrap();
    assert!(text.starts_with("                    GNU GENERAL PUBLIC LICENSE"), "the licence comes first");
    assert!(text.contains("# Third-party notices"), "then the notices");
    assert!(s.has("Copyright © the Crumpet Market contributors. Crumpet Market is free software: you may share and change it under the GNU General Public License, version 3. It comes with no warranty."));
}

#[test]
fn privacy_shows_the_number_a_review_service_needs_to_remove_ones_reviews() {
    // Nothing to say before a review was written.
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.store().set_settings_section(3);
    assert!(!s.has("Reviews you wrote"));
    let number = "0123456789abcdef0123456789abcdef01234567";
    let wrote = start_with(
        "linux-x64-debian",
        Shell::Desktop,
        Some(&format!(r#"{{"settings":{{"welcomed":true}},"reviewer":"{number}"}}"#)),
    );
    wrote.store().set_page(3);
    wrote.store().set_settings_section(3);
    assert!(wrote.has("Reviews you wrote"));
    assert_eq!(wrote.store().get_reviewer_number(), number);
}

/// Two devices keeping their lists in one synced folder: what one has, the other is
/// offered as a favourite, once.
#[test]
fn a_synced_folder_brings_one_devices_apps_to_another() {
    let folder = std::env::temp_dir().join(format!("bilby-ui-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let first = start("linux-x64-arch", Shell::Desktop);
    first.app.open(&first.ui, "github:tidewave/tidewave");
    first.store().invoke_toggle_favourite();
    first.store().invoke_set_sync_folder(folder.to_string_lossy().as_ref().into());
    assert_eq!(first.store().get_sync_folder(), folder.to_string_lossy().as_ref());
    assert!(
        first.has(&format!("Kept in {}", folder.to_string_lossy())) || first.store().get_toast().contains("folder")
    );

    let second = start("windows-x64", Shell::Desktop);
    second.store().invoke_set_sync_folder(folder.to_string_lossy().as_ref().into());
    assert_eq!(
        second.store().get_toast(),
        "1 app from your other devices are in your favourites. Install them all from there."
    );
    assert!(second.saved().shared.favourites.iter().any(|app| app.id == "github:tidewave/tidewave"));
    // Taken off the list here, it does not come back.
    second.app.open(&second.ui, "github:tidewave/tidewave");
    second.store().invoke_toggle_favourite();
    second.app.sync_now(&second.ui);
    assert!(!second.saved().shared.favourites.iter().any(|app| app.id == "github:tidewave/tidewave"));
    // A path that is not whole is refused; empty stops.
    second.store().invoke_set_sync_folder("relative/folder".into());
    assert_eq!(second.store().get_toast(), "Type the folder's full path.");
    second.store().invoke_set_sync_folder("".into());
    assert!(second.saved().settings.sync_folder.is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// "Install them all" never skips what an app's own Install button asks first: an app
/// from a source nobody vets is left for its page until that source's warning has been
/// read, and always when it came by a list, whose writer chose it and named it.
#[test]
fn install_them_all_leaves_what_needs_a_look_for_its_page() {
    // The warning for GitHub has not been read on this device.
    let unread = r#"{"settings":{"welcomed":true,"warned_sources":[]},
        "favourites":[{"id":"github:tidewave/tidewave","name":"Tidewave"}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(unread));
    s.store().invoke_install_favourites();
    assert!(s.saved().shared.library.is_empty(), "not installed with the warning unread");
    assert!(s.store().get_toast().contains("Tidewave"), "{}", s.store().get_toast());

    // Read, but this one came by a list, under a name the list gave it.
    let brought = r#"{"settings":{"welcomed":true},
        "favourites":[{"id":"github:tidewave/tidewave","name":"Firefox","brought":true}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(brought));
    s.store().invoke_install_favourites();
    assert!(s.saved().shared.library.is_empty(), "not installed unseen");
    // Its page has been opened: it goes by its real name, and is the person's own now.
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let favourite = s.saved().shared.favourites[0].clone();
    assert_eq!((favourite.name.as_str(), favourite.brought), ("Tidewave", false));
    s.store().invoke_close_details();
    // Pressed twice in a row, it is installed once.
    s.store().invoke_install_favourites();
    s.store().invoke_install_favourites();
    assert_eq!(s.saved().shared.library.len(), 1);
}

/// A keyring that is a list in memory.
#[derive(Default)]
struct PretendKeyring(Mutex<std::collections::BTreeMap<String, String>>);

impl crumpet_fetch_accounts::secrets::Vault for PretendKeyring {
    fn place(&self) -> crumpet_fetch_accounts::secrets::Place {
        crumpet_fetch_accounts::secrets::Place::Keyring
    }
    fn get(&self, name: &str) -> crumpet_fetch::Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }
    fn set(&self, name: &str, value: &str) -> crumpet_fetch::Result<()> {
        self.0.lock().unwrap().insert(name.to_string(), value.to_string());
        Ok(())
    }
    fn forget(&self, name: &str) -> crumpet_fetch::Result<()> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

/// With a keyring, a sign-in written in the settings file moves into it at the first
/// save and is found there at the next start; Settings says where sign-ins are kept.
#[test]
fn a_sign_in_moves_from_the_settings_file_into_the_keyring_and_settings_says_so() {
    init_backend();
    let dirs = dirs_in(&temp_root());
    let file = dirs.config.join("market").join("demo-settings.json");
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(&file, r#"{"settings":{"welcomed":true,"github_token":"token-from-before"}}"#).unwrap();
    let keyring = Arc::new(PretendKeyring::default());
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let options = Options {
            demo: true,
            inline: true,
            platform: Some(Platform::preset("linux-x64-arch").unwrap()),
            shell: Some(shell),
            dirs: Some(dirs.clone()),
            vault: Some(keyring.clone()),
            ..Default::default()
        };
        let (ui, _app) = build(&options).unwrap();
        let store = ui.global::<Store>();
        assert!(store.get_has_token(), "{shell:?}: signed in, wherever the token is kept");
        assert!(store.get_keys_in_keyring() && !store.get_keys_in_file(), "{shell:?}");
        store.set_page(3);
        store.set_settings_section(4);
        // (A TV's settings are walked with the remote; what they say there is looked
        // at in the real app.)
        let said = "Your sign-ins are kept in your system's keyring, encrypted, and not in Crumpet Market's own files.";
        assert!(shell == Shell::Tv || ElementHandle::find_by_accessible_label(&ui, said).next().is_some(), "{shell:?}");
        // By the time Settings says so it is true: the token left the file for the
        // keyring as Crumpet Market started, not at some later save.
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(!written.contains("token-from-before"), "{shell:?}, at the start: {written}");
        store.invoke_set_sounds(false);
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(!written.contains("token-from-before"), "{shell:?}: {written}");
        assert_eq!(keyring.0.lock().unwrap().get("github-token").map(String::as_str), Some("token-from-before"));
    }
}

/// Without a keyring, Settings says the sign-ins are in a private file, and offers the
/// keyrings this system can install, on every layout.
#[test]
fn without_a_keyring_settings_says_so_and_offers_the_ones_this_system_can_install() {
    init_backend();
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let dirs = dirs_in(&temp_root());
        let vault = Arc::new(crumpet_fetch_accounts::secrets::FileVault::new(dirs.config.join("secrets.json")));
        let options = Options {
            demo: true,
            inline: true,
            platform: Some(Platform::preset("linux-x64-arch").unwrap()),
            shell: Some(shell),
            dirs: Some(dirs.clone()),
            vault: Some(vault),
            ..Default::default()
        };
        let (ui, _app) = build(&options).unwrap();
        let store = ui.global::<Store>();
        assert!(store.get_keys_in_file() && !store.get_keys_in_keyring() && store.get_keyring_apps(), "{shell:?}");
        store.set_page(3);
        store.set_settings_section(4);
        let warned =
            "No keyring was found on this system, so Crumpet Market keeps your sign-ins in a private file that only \
                      you can read. A keyring keeps them encrypted and opens with your login.";
        assert!(
            shell == Shell::Tv || ElementHandle::find_by_accessible_label(&ui, warned).next().is_some(),
            "{shell:?}"
        );
        store.invoke_find_keyring();
        assert_eq!(store.get_page(), 1, "{shell:?}: the keyrings are shown as a search's results are");
        let offered: Vec<String> = match shell {
            Shell::Tv => store
                .get_tv_rows()
                .iter()
                .flat_map(|row| row.apps.iter().map(|app| app.name.to_string()).collect::<Vec<_>>())
                .collect(),
            _ => store.get_results().iter().map(|app| app.name.to_string()).collect(),
        };
        // (A TV's rows go on with the ways to sort them.)
        assert_eq!(offered[..3], ["GNOME Keyring", "KeePassXC", "KWallet"], "{shell:?}");
    }

    // The demo, or a preview of another device, says nothing: it has no keyring to ask.
    let plain = start("linux-x64-arch", Shell::Desktop);
    assert!(!plain.store().get_keys_in_file() && !plain.store().get_keys_in_keyring());
    // Nor does a phone, which keeps each app's files from the others by itself.
    let dirs = dirs_in(&temp_root());
    let vault = Arc::new(crumpet_fetch_accounts::secrets::FileVault::new(dirs.config.join("secrets.json")));
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("android-arm64").unwrap()),
        dirs: Some(dirs),
        vault: Some(vault),
        ..Default::default()
    };
    let (phone, _app) = build(&options).unwrap();
    assert!(!phone.global::<Store>().get_keys_in_file());
}

/// On Arch with a single kernel, Settings › Updates offers a second one to start
/// from, on every layout, and only opens its page: nothing is installed from here.
#[test]
fn arch_with_one_kernel_is_offered_a_second_to_start_from() {
    let platform = Platform::preset("linux-x64-arch").unwrap();
    let seed = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);
    let line = "If an update stops the usual kernel from starting, the computer can start from linux-lts instead.";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(
            crumpet_fetch_install::os::demo_host(&platform).file("/usr/lib/modules/6.11.5-demo/pkgbase", "linux\n"),
        );
        let s = start_on("linux-x64-arch", shell, seed, Some(host.clone()));
        assert_eq!(s.store().get_fallback_kernel(), "linux-lts", "{shell:?}");
        match shell {
            Shell::Tv => {
                // To Settings with the remote, as the TV's own test of its settings goes.
                s.tv_tab("Settings");
                assert_eq!(s.store().get_page(), 3);
                s.tv_down_to("Keep a second kernel");
                assert!(s.has(line));
                s.press(Key::Return);
            }
            _ => {
                s.store().set_page(3);
                s.store().set_settings_section(7);
                assert!(s.has("Keep a second kernel") && s.has(line), "{shell:?}");
                s.click("See linux-lts");
            }
        }
        assert!(s.store().get_details_open(), "{shell:?}");
        assert_eq!(s.store().get_app().id, "pacman:linux-lts", "{shell:?}: its page, to install it there");
        assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: nothing installed unasked");
    }
    // A second kernel already there: nothing offered.
    let host = Arc::new(
        crumpet_fetch_install::os::demo_host(&platform)
            .file("/usr/lib/modules/6.11.5-demo/pkgbase", "linux\n")
            .file("/usr/lib/modules/6.6.60-1-lts/pkgbase", "linux-lts\n"),
    );
    let s = start_on("linux-x64-arch", Shell::Desktop, seed, Some(host));
    assert_eq!(s.store().get_fallback_kernel(), "");
}

/// On a whole-image system with the image before this one kept, Settings › Updates
/// offers to go back to it, on every layout: asked first, then made the next to
/// start, and a restart offered.
#[test]
fn a_whole_image_system_goes_back_to_its_previous_image_from_settings() {
    let platform = Platform::preset("linux-x64-fedora").unwrap();
    let two =
        r#"{"deployments":[{"booted":true,"version":"45.20261219.0"},{"booted":false,"version":"45.20261201.0"}]}"#;
    let rolled =
        r#"{"deployments":[{"booted":false,"version":"45.20261201.0"},{"booted":true,"version":"45.20261219.0"}]}"#;
    let seed = Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#);
    let line = "If something stopped working after an update, the image before it, 45.20261201.0, can start instead.";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let host = Arc::new(
            crumpet_fetch_install::os::demo_host(&platform)
                .file("/run/ostree-booted", "")
                .program("rpm-ostree")
                .command("rpm-ostree upgrade --check", 77, "No updates available.\n")
                .command("rpm-ostree status --json", 0, two)
                .then("rpm-ostree status --json", 0, rolled),
        );
        let s = start_on("linux-x64-fedora", shell, seed, Some(host.clone()));
        s.app.check_system(&s.ui, false);
        assert_eq!(s.store().get_system_rollback(), "45.20261201.0", "{shell:?}");
        match shell {
            Shell::Tv => {
                s.tv_tab("Settings");
                assert_eq!(s.store().get_page(), 3);
                s.tv_down_to("Go back to the previous system");
                assert!(s.has(line));
                s.press(Key::Return);
            }
            _ => {
                s.store().set_page(3);
                s.store().set_settings_section(7);
                assert!(s.has(line), "{shell:?}");
                s.click("Go back");
            }
        }
        assert!(host.streamed.lock().unwrap().is_empty(), "{shell:?}: asked first");
        assert_eq!(s.store().get_gate_title(), "Go back to the previous system?");
        s.store().invoke_gate_answer(true);
        assert_eq!(host.streamed.lock().unwrap()[0], "rpm-ostree rollback", "{shell:?}");
        assert_eq!(s.store().get_gate_title(), "Restart to go back", "{shell:?}: a restart is offered, as going back");
        assert_eq!(s.store().get_gate_text(), "The system starts 45.20261201.0 again from the next restart.");
        assert_eq!(s.store().get_system_rollback(), "", "{shell:?}: nothing more to go back to");
    }
}

/// On a Windows whose winget is missing or too old (Windows 10's own), Settings ›
/// Sources offers to set it up, on every layout, and does it. Where winget is fine,
/// nothing is offered.
#[test]
fn a_windows_without_a_usable_winget_is_offered_to_set_it_up() {
    init_backend();
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let opened: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let seen = opened.clone();
        let options = Options {
            demo: true,
            inline: true,
            platform: Some(Platform::preset("windows-x64").unwrap()),
            shell: Some(shell),
            dirs: Some(dirs_in(&temp_root())),
            opener: Some(Arc::new(move |path: &std::path::Path| {
                seen.lock().unwrap().push(path.to_path_buf());
                Ok(())
            })),
            winget_missing: true,
            ..Default::default()
        };
        let (ui, _app) = build(&options).unwrap();
        let store = ui.global::<Store>();
        assert!(store.get_can_set_up_winget(), "{shell:?}");
        store.invoke_set_up("winget".into());
        assert_eq!(store.get_toast(), "winget is set up. Its apps are searched now.", "{shell:?}");
        assert!(!store.get_can_set_up_winget(), "{shell:?}: and is no longer offered");
        assert!(opened.lock().unwrap().is_empty(), "{shell:?}: nobody is sent anywhere for it");
    }
    let s = start("windows-x64", Shell::Desktop);
    assert!(!s.store().get_can_set_up_winget(), "a played Windows has a winget");
}

/// A list from another device waits in the downloads folder under the name Crumpet
/// Market saves its own by: saving puts it aside, and does not write over it.
#[test]
fn saving_the_list_keeps_one_from_another_device_that_waits_there() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_KESTREL));
    let file = s.dirs.downloads.join("crumpet-market-apps.json");
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let theirs =
        r#"{"crumpet_backup":1,"library":[{"id":"github:tidewave/tidewave","name":"Tidewave","version":"1"}]}"#;
    std::fs::write(&file, theirs).unwrap();
    s.store().invoke_save_app_list();
    let lists = || -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> =
            std::fs::read_dir(&s.dirs.downloads).unwrap().map(|entry| entry.unwrap().path()).collect();
        all.sort();
        all
    };
    let kept = lists().into_iter().find(|path| *path != file).expect("the other list is gone");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), theirs);
    assert!(s.store().get_toast().contains(&kept.display().to_string()), "{}", s.store().get_toast());
    assert!(std::fs::read_to_string(&file).unwrap().contains("kestrel-sh/kestrel"));
    // Its own from before is only brought up to date.
    s.store().invoke_save_app_list();
    assert_eq!(lists().len(), 2);
    assert_eq!(s.store().get_toast(), format!("Your list of apps was saved to {}", file.display()));
}

/// Other places are asked about an app only where they are on in Plugins, and never about
/// one from a list the person added.
#[test]
fn other_places_are_not_asked_about_an_app_where_that_is_off_or_the_list_is_the_persons() {
    // (The record of an app names each place it was asked of, whatever came of it.)
    let asked = |s: &Session, app: &str| {
        s.app.open(&s.ui, app);
        let records = std::fs::read_dir(s.dirs.cache.join("meta")).into_iter().flatten().flatten();
        let read = |file: std::fs::DirEntry| serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
        let records: Vec<serde_json::Value> = records.map(read).collect();
        let count = |of: &serde_json::Value| of.as_object().map_or(0, |places| places.len());
        records.iter().map(|record| count(&record["checked"]) + count(&record["failed"])).sum::<usize>()
    };
    let old = r#"{"settings":{"welcomed":true,"no_look_ups":true}}"#;
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start("linux-x64-debian", shell);
        s.store().invoke_add_store(crumpet_fetch::demo::OWN_SOURCE.into());
        s.store().invoke_gate_answer(true);
        assert_eq!(asked(&s, "own:workshop-apps/gauge"), 0, "{shell:?}: a list of the person's own");
        assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
        assert!(asked(&s, "github:relay-app/relay") > 0, "{shell:?}: on to begin with");
        // Whoever had them all off as one has each of them off.
        let s = start_with("linux-x64-debian", shell, Some(old));
        assert_eq!(asked(&s, "github:relay-app/relay"), 0, "{shell:?}: switched off");
        s.store().invoke_switch_plugin("info:osv".into(), true);
        let kept = s.saved().settings;
        // (The old switch stays off with any of them, for whoever goes back to an older one.)
        assert!(kept.no_look_ups && kept.not_asked.iter().any(|id| id == "wikidata"), "{:?}", kept.not_asked);
        assert!(!kept.not_asked.iter().any(|id| id == "osv"));
    }
}
