//! A Linux without Python, which Windows programs need to be set up. In a program of its
//! own: what is on the device is looked for in PATH, which is one for the whole program.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use crumpet_fetch::demo::{self, DemoHttp};
use crumpet_fetch::{Catalog, Platform};
use crumpet_fetch_install::install::Dirs;
use crumpet_market::{build, App, AppWindow, CatalogFactory, Options, Shell, Store};
use slint::ComponentHandle;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const GAME: &str = "launcher:battle-net/copper-tides";

struct Session {
    ui: AppWindow,
    app: Arc<App>,
    /// Was a catalog made that offers Windows programs?
    offers_windows: Arc<AtomicBool>,
    asked: PathBuf,
}

/// A game whose launcher only winget's list has, on a device where Python is still to come.
fn start(name: &str, settings: &str) -> Session {
    demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("crumpet-python-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::env::set_var("PATH", &bin);
    let dirs = Dirs {
        downloads: root.join("downloads"),
        applications: root.join("Applications"),
        menu: root.join("menu"),
        flatpak: root.join("flatpak-program"),
        elevate: root.join("elevate-program"),
        terminal: None,
        flatpak_roots: vec![root.join("flatpak")],
        programs: vec![bin.clone()],
        cache: root.join("cache"),
        config: root.join("config"),
        desktop: None,
    };
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(dirs.config.join("market").join("demo-settings.json"), settings).unwrap();
    // The system's own packages: whatever is asked for, Python is there afterwards.
    let asked = root.join("asked");
    let python = bin.join("python3");
    let script =
        format!("#!/bin/sh\necho \"$@\" >> '{}'\n: > '{1}'\n/bin/chmod 755 '{1}'\n", asked.display(), python.display());
    std::fs::write(&dirs.elevate, script).unwrap();
    std::fs::set_permissions(&dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
    let offers_windows = Arc::new(AtomicBool::new(false));
    let offered = offers_windows.clone();
    let factory: CatalogFactory = Arc::new(move |platform, _settings, _token, _dirs| {
        offered.fetch_or(platform.runs_windows(), Ordering::SeqCst);
        Arc::new(Catalog::new(platform.clone(), Arc::new(DemoHttp), demo::index()))
    });
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-x64-debian"),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs),
        opener: Some(Arc::new(|_| Ok(()))),
        catalog_factory: Some(factory),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    app.stand_in("Marlin Launcher", "winget:Marlin.Launcher");
    app.stand_in("Python", "apt:pinecone");
    Session { ui, app, offers_windows, asked }
}

impl Session {
    fn install(&self) -> String {
        self.app.open(&self.ui, GAME);
        let store = self.ui.global::<Store>();
        eprintln!(
            "options {} helper {:?} {:?} unavailable {:?} toast {:?}",
            slint::Model::row_count(&store.get_options()),
            store.get_helper_id(),
            store.get_helper_label(),
            store.get_unavailable(),
            store.get_toast()
        );
        store.invoke_install(0);
        eprintln!("{:?} {:?} {:?}", store.get_install_problem(), store.get_toast(), store.get_install_state());
        std::fs::read_to_string(&self.asked).unwrap_or_default()
    }
}

/// (One test after the other: PATH is the program's.)
#[test]
fn python_goes_in_first_and_then_windows_programs_are_looked_for() {
    i_slint_backend_testing::init_no_event_loop();
    let s = start("wanted", r#"{"settings":{"welcomed":true}}"#);
    let asked = s.install();
    assert_eq!(asked.matches("pinecone").count(), 1, "{asked}");
    assert!(s.offers_windows.load(Ordering::SeqCst), "the launcher is looked for among Windows programs");
    let problem = s.ui.global::<Store>().get_install_problem();
    assert!(!format!("{} {}", problem.summary, problem.detail).contains("Python"), "{problem:?}");

    // Nobody is asked for a password for what they have switched off.
    let s = start("unwanted", r#"{"settings":{"welcomed":true,"hide_windows_apps":true}}"#);
    assert_eq!(s.install(), "");
    assert!(!s.offers_windows.load(Ordering::SeqCst));
    let problem = s.ui.global::<Store>().get_install_problem();
    assert_eq!(problem.summary, "Marlin Launcher could not be installed.");
    assert_eq!(problem.detail, "Windows apps are switched off in Settings.");

    // Nor are they offered once Python has come for something else, unless they are wanted.
    for (name, hidden) in [("for-another", true), ("for-another-and-wanted", false)] {
        let seed = format!(r#"{{"settings":{{"welcomed":true,"hide_windows_apps":{hidden}}}}}"#);
        let s = start(name, &seed);
        s.app.stand_in("GameMode", "apt:pinecone");
        s.ui.global::<Store>().invoke_set_windows_gamemode(true);
        assert!(std::fs::read_to_string(&s.asked).unwrap_or_default().contains("pinecone"), "{name}");
        assert_eq!(s.offers_windows.load(Ordering::SeqCst), !hidden, "{name}");
    }
}
