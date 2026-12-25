//! Flatpak apps: from Flathub, from a bundle, and ones something else installed.

use super::*;

#[test]
#[cfg(unix)]
fn a_flathub_app_is_found_installed_opened_and_removed() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let log = fake_flatpak(&s);

    // Search finds it beside the GitHub projects, with its own icon address.
    s.app.search(&s.ui, "notes");
    let hit =
        s.store().get_results().iter().find(|c| c.id == "flathub:io.quillpad.Quillpad").expect("a Flathub result");
    assert_eq!(hit.source, "Flathub");
    assert_eq!(hit.icon.size().width, 44, "Flathub's icon for the app is shown, at the size of a tile");

    // Its page has Flathub's pictures and description, and one button.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_app().name, "Quillpad");
    assert_eq!(s.store().get_screenshots().row_count(), 2);
    assert!(s.store().get_about().contains("•  Works without an account"), "{}", s.store().get_about());
    assert!(!s.store().get_can_open());

    // Install: Flatpak is asked to fetch it from Flathub.
    s.click("Install Flatpak");
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(
        installs(&std::fs::read_to_string(&log).unwrap()),
        ["install --assumeyes --or-update flathub io.quillpad.Quillpad"]
    );
    assert_eq!(s.saved().shared.library[0].id, "flathub:io.quillpad.Quillpad");

    // Now the button opens it, through Flatpak.
    assert!(s.store().get_can_open());
    s.click("Open Quillpad");
    assert_eq!(s.web_opened.lock().unwrap().last().unwrap().1, "run io.quillpad.Quillpad");

    // Removing it from the library has Flatpak uninstall it.
    s.app.remove_from_library(&s.ui, "flathub:io.quillpad.Quillpad");
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(calls.lines().any(|call| call == "uninstall --noninteractive --assumeyes io.quillpad.Quillpad"), "{calls}");
    assert_eq!(s.store().get_toast(), "Quillpad uninstalled");
    assert!(s.saved().shared.library.is_empty());
}

/// The button says what comes down in all, the runtime with it, and the steps say why it
/// is more than the app. With the runtime here already, the app's own size stands.
#[test]
#[cfg(unix)]
fn a_flathub_app_says_what_comes_down_with_it() {
    let s = start("linux-tv", Shell::Tv);
    fake_flatpak(&s);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    let own = s.store().get_options().row_data(0).unwrap().size.to_string();
    // (Asked, Flatpak said nothing of more: no "or more" is left on the button.)
    assert!(!own.is_empty() && !own.starts_with("about") && !own.contains("more"), "{own}");

    let script = "#!/bin/sh\ncase \"$*\" in\n  --default-arch) echo x86_64 ;;\n  remote-ls*) \
        printf 'app/io.quillpad.Quillpad/x86_64/stable\\t10.0 MB\\nruntime/org.example.Platform/x86_64/6\\t514.3 MB\\n' ;;\n  \
        *runtime/*) echo '[Runtime]' ;;\n  remote-info*) echo 'runtime=org.example.Platform/x86_64/6' ;;\nesac\n";
    std::fs::write(&s.dirs.flatpak, script).unwrap();
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    let row = s.store().get_options().row_data(0).unwrap();
    assert_eq!(row.size, "about 500 MB");
    let line =
        format!("The app itself is {own}. The rest is parts that other apps use too, and it comes down only once.");
    assert!(row.steps.iter().any(|step| step == line.as_str()), "{:?}", row.steps.iter().collect::<Vec<_>>());
}

/// A Flatpak bundle from a developer's own release page: Flatpak takes the app out of
/// it, so the page must offer Open afterwards, nothing may be left in the downloads
/// folder, and installing it again must go through.
#[test]
#[cfg(unix)]
fn a_flatpak_bundle_is_opened_installed_again_and_removed() {
    use std::os::unix::fs::PermissionsExt;
    let s = start("linux-x64-debian", Shell::Tv);
    // A stand-in for Flatpak that says what the real one says, and does what it does.
    let log = s.dirs.cache.join("flatpak-calls.txt");
    let apps = s.dirs.flatpak_roots[0].join("app");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}'\nif [ \"$1\" = install ]; then echo 'Installing app/org.driftnotes.Drift/x86_64/stable'; mkdir -p '{apps}/org.driftnotes.Drift'; fi\nexit 0\n",
        log = log.display(),
        apps = apps.display(),
    );
    std::fs::create_dir_all(s.dirs.flatpak.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&s.dirs.cache).unwrap();
    std::fs::write(&s.dirs.flatpak, script).unwrap();
    std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();

    s.app.open(&s.ui, "github:driftnotes/drift");
    let bundle = s.option_labels().iter().position(|l| l.contains("Flatpak")).expect("the bundle is offered") as i32;
    assert!(!s.store().get_can_open());
    for round in 0..2 {
        s.app.install(&s.ui, bundle);
        assert_eq!(s.store().get_install_state(), 2, "round {round}: {}", s.store().get_install_message());
    }
    let calls = std::fs::read_to_string(&log).unwrap();
    let calls = installs(&calls);
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|l| l.starts_with("install --user --noninteractive --reinstall ")), "{calls:?}");

    // The bundle was a parcel: it is not in the downloads folder, nor kept anywhere.
    assert!(!s.dirs.downloads.join("Drift-2.2.0.flatpak").exists());
    assert_eq!(std::fs::read_dir(s.dirs.cache.join("bundles")).unwrap().count(), 0);

    // The library knows which Flatpak it became, so the page opens it instead of
    // offering to install it again.
    assert_eq!(s.saved().shared.library[0].flatpak, "org.driftnotes.Drift");
    assert!(s.store().get_can_open());
    assert!(!s.has("Install again"));
    s.app.launch(&s.ui);
    assert_eq!(s.web_opened.lock().unwrap().last().unwrap().1, "run org.driftnotes.Drift");

    // Removed outside the store: the page goes back to offering it.
    std::fs::remove_dir_all(apps.join("org.driftnotes.Drift")).unwrap();
    s.app.open(&s.ui, "github:driftnotes/drift");
    assert!(!s.store().get_can_open());
    std::fs::create_dir_all(apps.join("org.driftnotes.Drift")).unwrap();

    // Removing it from the library has Flatpak uninstall it.
    s.app.remove_from_library(&s.ui, "github:driftnotes/drift");
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls.lines().any(|call| call == "uninstall --noninteractive --assumeyes --user org.driftnotes.Drift"),
        "{calls}"
    );
    assert!(s.saved().shared.library.is_empty());
}

/// Flatpak could not take it off (a password not given, say): that is said, and the app
/// stays in the library and can be opened, as it is still there. Then it can.
#[test]
#[cfg(unix)]
fn a_flatpak_that_could_not_be_uninstalled_stays_in_the_library() {
    use std::os::unix::fs::PermissionsExt;
    let id = "flathub:io.quillpad.Quillpad";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-fedora", shell);
        fake_flatpak(&s);
        s.app.open(&s.ui, id);
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
        let willing = std::fs::read_to_string(&s.dirs.flatpak).unwrap();
        let refusing = "#!/bin/sh\n[ \"$1\" = uninstall ] && { echo 'error: Not authorized' >&2; exit 1; }\nexit 0\n";
        std::fs::write(&s.dirs.flatpak, refusing).unwrap();
        std::fs::set_permissions(&s.dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
        s.app.remove_from_library(&s.ui, id);
        assert!(s.store().get_toast_is_error(), "{shell:?}: {}", s.store().get_toast());
        assert_eq!(s.saved().shared.library.len(), 1, "{shell:?}: still listed");
        assert!(s.store().get_can_open(), "{shell:?}: and still opened");
        std::fs::write(&s.dirs.flatpak, willing).unwrap();
        s.app.remove_from_library(&s.ui, id);
        assert_eq!(s.store().get_toast(), "Quillpad uninstalled", "{shell:?}");
        assert!(s.saved().shared.library.is_empty() && !s.store().get_can_open(), "{shell:?}");
    }
}

/// What a stand-in for Flatpak was asked to install (and not what it was only asked).
#[cfg(unix)]
fn installs(calls: &str) -> Vec<&str> {
    calls.lines().filter(|call| call.starts_with("install ")).collect()
}

/// A Flatpak the device has already, under the name the bundle of Drift goes by.
#[cfg(unix)]
fn vault_is_there(s: &Session) {
    let app = s.dirs.flatpak_roots[0].join("app/org.driftnotes.Drift/current/active/export/share/applications");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("org.driftnotes.Drift.desktop"), "[Desktop Entry]\nName=Driftwood Vault\n").unwrap();
}

/// A bundle that goes by the name of an app which came from somewhere else is asked
/// about, by that app's name, on a desk, a phone and a TV. No leaves it; yes is for
/// that install, and from then on it is this app's own to update.
#[test]
#[cfg(unix)]
fn a_flatpak_file_that_would_replace_another_app_is_asked_about() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-debian", shell);
        let log = fake_flatpak(&s);
        let asked = || installs(&std::fs::read_to_string(&log).unwrap_or_default()).len();
        vault_is_there(&s);
        s.app.open(&s.ui, "github:driftnotes/drift");
        let bundle = s.option_labels().iter().position(|l| l.contains("Flatpak")).unwrap() as i32;
        s.app.install(&s.ui, bundle);
        assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Replace Driftwood Vault?"));
        assert_eq!((s.store().get_gate_no().as_str(), s.store().get_gate_yes().as_str()), ("Cancel", "Replace it"));
        let text = s.store().get_gate_text();
        assert!(text.contains("Driftwood Vault") && text.contains("org.driftnotes.Drift"), "{text}");
        assert!(s.has("Replace Driftwood Vault?") && s.has("Replace it"));
        assert_eq!((s.store().get_install_state(), asked()), (0, 0), "nothing is installed yet");
        s.store().invoke_gate_answer(false);
        assert_eq!((s.store().get_install_state(), asked()), (0, 0));
        assert!(s.saved().shared.library.is_empty(), "no is no");

        s.app.install(&s.ui, bundle);
        assert_eq!(s.store().get_gate(), 1, "asked again");
        s.store().invoke_gate_answer(true);
        assert_eq!((s.store().get_install_state(), asked()), (2, 1), "{}", s.store().get_install_message());
        assert_eq!(s.saved().shared.library[0].flatpak, "org.driftnotes.Drift");
        s.app.install(&s.ui, bundle);
        assert_eq!((s.store().get_gate(), asked()), (0, 2), "its own now");
    }
}

/// The library's entry never held that app: its update is left, with nobody asked and
/// with "Update all", and the way to its page is given.
#[test]
#[cfg(unix)]
fn an_update_never_replaces_another_app() {
    const OLD_DRIFT: &str = r#"{"settings":{"welcomed":true,"auto_update":true,"prefer_kind":"flatpak"},"library":[{"id":"github:driftnotes/drift",
      "name":"Drift","version":"v2.1.0","label":"Flatpak","file":"Drift-2.1.0.flatpak","flatpak":"org.driftnotes.Old","installed_at":1700000000}]}"#;
    for unattended in [true, false] {
        let s = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_DRIFT));
        let log = fake_flatpak(&s);
        vault_is_there(&s);
        s.app.check_updates(&s.ui, false);
        match unattended {
            true => s.app.update_unattended(&s.ui),
            false => s.app.update_all(&s.ui),
        }
        let calls = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(calls.contains("list ") && installs(&calls).is_empty(), "{calls}");
        assert_ne!(s.store().get_gate_title(), "Replace Driftwood Vault?");
        assert_eq!(s.saved().shared.library[0].version, "v2.1.0");
        assert_eq!(s.store().get_toast_opens(), "github:driftnotes/drift");
        let said =
            "Drift was not installed, because it would take the place of the Driftwood Vault already on this device.";
        assert_eq!(s.store().get_toast(), said);
        // Not fetched again by itself.
        s.app.update_unattended(&s.ui);
        assert_eq!(std::fs::read_to_string(&log).unwrap_or_default(), calls);
    }
}

#[test]
fn a_flatpak_installed_by_something_else_is_recognised() {
    let s = start("linux-x64-debian", Shell::Desktop);
    std::fs::create_dir_all(s.dirs.flatpak_roots[0].join("app").join("org.sundial.Sundial")).unwrap();
    s.app.open(&s.ui, "flathub:org.sundial.Sundial");
    assert_eq!(s.store().get_installed_version(), "installed");
    assert!(s.store().get_can_open(), "it can be opened even though this store did not install it");
    assert!(s.has("Open Sundial"));
    assert!(s.saved().shared.library.is_empty());
}

#[test]
fn flathub_is_only_offered_where_flatpak_is() {
    let windows = start("windows-x64", Shell::Desktop);
    windows.app.search(&windows.ui, "notes");
    assert!(!windows.store().get_results().iter().any(|c| c.id.starts_with("flathub:")));
    windows.app.open(&windows.ui, "flathub:io.quillpad.Quillpad");
    assert!(!windows.store().get_details_error().is_empty());
}

/// A system without Flatpak is offered it in Settings: installed from its own
/// packages, then Flathub is added and searched, and the offer is gone.
#[test]
#[cfg(target_os = "linux")]
fn flatpak_is_set_up_from_settings_and_flathub_is_added() {
    use std::os::unix::fs::PermissionsExt;
    init_backend();
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let dirs = dirs_in(&temp_root());
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(dirs.config.join("market").join("demo-settings.json"), r#"{"settings":{"welcomed":true}}"#).unwrap();
    // A stand-in for the Flatpak that the package will have put in place.
    let calls = dirs.cache.join("flatpak-calls.txt");
    std::fs::create_dir_all(dirs.flatpak.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&dirs.cache).unwrap();
    std::fs::write(&dirs.flatpak, format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 0\n", calls.display())).unwrap();
    std::fs::set_permissions(&dirs.flatpak, std::fs::Permissions::from_mode(0o755)).unwrap();
    // And for what asks for the password and runs the package manager.
    std::fs::create_dir_all(dirs.elevate.parent().unwrap()).unwrap();
    let log = dirs.elevate.with_extension("log");
    std::fs::write(&dirs.elevate, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display())).unwrap();
    std::fs::set_permissions(&dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut platform = Platform::preset("linux-x64-arch").unwrap();
    platform.linux.as_mut().unwrap().flatpak = false;
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(platform),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs.clone()),
        opener: Some(Arc::new(|_: &std::path::Path| Ok(()))),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    assert!(store.get_can_set_up_flatpak(), "offered where Flatpak is missing");
    assert!(!store.get_can_set_up_snapd(), "snapd only on Ubuntu");
    // Flathub is searched already, its apps there to be had once Flatpak is set up.
    app.search(&ui, "notes");
    assert!(store.get_results().iter().any(|c| c.id.starts_with("flathub:")));

    store.invoke_set_up("flatpak".into());
    let ran = std::fs::read_to_string(dirs.elevate.with_extension("log")).unwrap_or_default();
    assert!(ran.contains("pacman") && ran.contains("flatpak"), "the system's own package: {ran:?}");
    let said = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(
        said.contains("remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo"),
        "Flathub was added: {said:?}"
    );
    assert!(!store.get_can_set_up_flatpak(), "and the offer is gone");
    assert_eq!(store.get_toast(), "Flatpak is set up. Apps from Flathub are searched now.");
    // Flathub's apps are searched now.
    app.search(&ui, "notes");
    assert!(store.get_results().iter().any(|c| c.id.starts_with("flathub:")), "Flathub is searched");
}

/// An app whose only build for this device is a Flatpak bundle has Set up Flatpak as
/// its button where Flatpak is missing; once set up, the page offers the app itself.
#[test]
#[cfg(target_os = "linux")]
fn a_page_with_only_a_flatpak_offers_to_set_up_flatpak() {
    init_backend();
    let dirs = dirs_in(&temp_root());
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(dirs.config.join("market").join("demo-settings.json"), r#"{"settings":{"welcomed":true}}"#).unwrap();
    let mut platform = Platform::preset("linux-arm64-debian").unwrap();
    platform.linux.as_mut().unwrap().flatpak = false;
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(platform),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    app.open(&ui, "github:marquee-tv/marquee");
    assert_eq!(store.get_unavailable(), "Install Flatpak to get this.");
    assert_eq!(store.get_helper_id(), "apt:flatpak");
    assert_eq!(store.get_helper_label(), "Set up Flatpak", "the main button");
    // What is known of it says the same: it needs Flatpak, not that it cannot be had.
    let glance: Vec<(String, String)> =
        store.get_glance_all().iter().map(|c| (c.title.to_string(), c.note.to_string())).collect();
    assert!(glance.contains(&("Needs Flatpak".to_string(), "This sets it up first".to_string())), "{glance:?}");
    assert!(!glance.iter().any(|(title, _)| title == "Not available here"), "{glance:?}");
}

/// Stock Fedora ships Flathub turned off: its apps are still found, each page has
/// "Turn on Flathub" as its button (nothing to install from a source that is off),
/// and Settings offers it too; either turns it on with the system's password, after
/// which the page offers the app itself.
#[test]
#[cfg(target_os = "linux")]
fn a_turned_off_flathub_is_offered_to_be_turned_on() {
    use std::os::unix::fs::PermissionsExt;
    init_backend();
    let dirs = dirs_in(&temp_root());
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(dirs.config.join("market").join("demo-settings.json"), r#"{"settings":{"welcomed":true}}"#).unwrap();
    std::fs::create_dir_all(dirs.elevate.parent().unwrap()).unwrap();
    let log = dirs.elevate.with_extension("log");
    std::fs::write(&dirs.elevate, format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display())).unwrap();
    std::fs::set_permissions(&dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut platform = Platform::preset("linux-x64-fedora").unwrap();
    platform.linux.as_mut().unwrap().flathub_off = true;
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(platform),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs.clone()),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    assert!(store.get_can_turn_on_flathub(), "offered in Settings");
    app.search(&ui, "notes");
    assert!(store.get_results().iter().any(|c| c.id.starts_with("flathub:")), "still found");
    app.open(&ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(store.get_unavailable(), "Turn on Flathub to get this.");
    assert_eq!(store.get_helper_label(), "Turn on Flathub", "the main button");
    store.invoke_install_helper();
    let ran = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        ran.contains("fedora-third-party enable") || ran.contains("flatpak remote-modify --enable flathub"),
        "{ran:?}"
    );
    assert_eq!(store.get_toast(), "Flathub is on. Its apps are searched now.");
    assert!(!store.get_can_turn_on_flathub(), "no longer offered");
    assert_eq!(store.get_unavailable(), "", "the page offers the app now");
    assert_eq!(store.get_helper_label(), "");
}
