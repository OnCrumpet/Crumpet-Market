//! A project that publishes several apps, each with releases of its own: one that was
//! installed under the project's own address stays that app when it is opened and
//! updated, and goes by its own address from then on. The demo catalog is wrapped in a
//! transport that has one such project, which is made up.

use crumpet_fetch::demo::{self, DemoHttp};
use crumpet_fetch::http::{Http, Quota};
use crumpet_fetch::{Catalog, Platform, Result};
use crumpet_fetch_install::install::{menu_entry_path, Dirs};
use crumpet_market::{build, App, AppWindow, CatalogFactory, Options, Shell, Store};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const PROJECT: &str = "https://api.github.com/repos/ann/lamps";

/// The project's own address, and that of the app of it that is offered first here.
const PLAIN: &str = "github:ann/lamps";
const DESK: &str = "github:ann/lamps#desk";

static STARTED: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static BACKEND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct Lamps;

fn release(tag: &str, date: &str, file: &str) -> Value {
    json!({
        "tag_name": tag, "draft": false, "prerelease": false, "published_at": format!("{date}T12:00:00Z"),
        "body": format!("- What is new in {tag}"),
        "assets": [{
            "name": file, "size": 5_000_000, "download_count": 9,
            "browser_download_url": format!("https://github.com/ann/lamps/releases/download/{tag}/{file}"),
        }],
    })
}

impl Http for Lamps {
    fn get(&self, url: &str) -> Result<String> {
        match url.split('?').next().and_then(|url| url.strip_prefix(PROJECT)) {
            Some("") => Ok(json!({
                "name": "lamps", "full_name": "ann/lamps", "owner": { "login": "ann" },
                "description": "Lights for every room", "html_url": "https://github.com/ann/lamps",
                "stargazers_count": 1200, "license": { "spdx_id": "MIT" },
            })
            .to_string()),
            Some("/releases") => Ok(json!([
                release("cli-v2.0", "2026-11-20", "lamps-cli-2.0-linux-amd64.tar.gz"),
                release("desk-v1.2", "2026-11-10", "lamps-desk-1.2-x86_64.AppImage"),
                release("cli-v1.3", "2026-10-20", "lamps-cli-1.3-linux-amd64.tar.gz"),
                release("desk-v1.1", "2026-10-10", "lamps-desk-1.1-x86_64.AppImage"),
            ])
            .to_string()),
            _ => DemoHttp.get(url),
        }
    }
    fn post_json(&self, url: &str, body: &str) -> Result<String> {
        DemoHttp.post_json(url, body)
    }
    fn download(&self, url: &str, dest: &Path, progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
        DemoHttp.download(url, dest, progress)
    }
    fn fresh(&self, url: &str) -> bool {
        DemoHttp.fresh(url)
    }
    fn quota(&self) -> Option<Quota> {
        None
    }
}

/// Crumpet Market with `version` of an app of that project in its library, kept under
/// the project's address as it was before its apps had pages of their own.
fn start(version: &str) -> (AppWindow, Arc<App>) {
    start_with(json!([{ "id": PLAIN, "name": "Lamps", "version": version }]), json!([])).0
}

/// The same with this library and these favourites. Also where its files are.
fn start_with(library: Value, favourites: Value) -> ((AppWindow, Arc<App>), Dirs) {
    // (Set up once on each thread, and only once.)
    if !BACKEND.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "crumpet-shared-project-{}-{}",
        std::process::id(),
        STARTED.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = Dirs {
        downloads: root.join("downloads"),
        applications: root.join("Applications"),
        menu: root.join("menu"),
        flatpak: root.join("flatpak-program"),
        elevate: root.join("elevate-program"),
        terminal: None,
        flatpak_roots: vec![root.join("flatpak")],
        programs: Vec::new(),
        cache: root.join("cache"),
        config: root.join("config"),
        desktop: None,
    };
    let seed = json!({
        "settings": { "welcomed": true, "warned_sources": ["github"] },
        "library": library, "favourites": favourites,
    });
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(dirs.config.join("market").join("demo-settings.json"), seed.to_string()).unwrap();
    let factory: CatalogFactory = Arc::new(|platform, _settings, _token, _dirs| {
        Arc::new(Catalog::new(platform.clone(), Arc::new(Lamps), demo::index()))
    });
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-x64-debian"),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs.clone()),
        opener: Some(Arc::new(|_| Ok(()))),
        catalog_factory: Some(factory),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    ui.show().unwrap();
    ((ui, app), dirs)
}

/// What is installed, what its newest is, and the address and name it then goes by.
/// Whichever of the two the project's own page would offer first, one of these is the
/// other.
const APPS: [(&str, &str, &str, &str); 2] =
    [("desk-v1.1", "desk-v1.2", DESK, "Lamps Desk"), ("cli-v1.3", "cli-v2.0", "github:ann/lamps#cli", "Lamps CLI")];

#[test]
fn an_app_of_a_shared_project_is_updated_to_itself() {
    for (installed, newest, id, name) in APPS {
        let (ui, app) = start(installed);
        let store = ui.global::<Store>();
        app.check_updates(&ui, false);
        assert_eq!(store.get_library().row_data(0).unwrap().status_text, format!("Update available: {newest}"));

        let listed = store.get_library().row_data(0).unwrap().card.id;
        app.update_app(&ui, &listed);
        assert_eq!(store.get_library().row_count(), 1, "the same app, not a second one");
        let row = store.get_library().row_data(0).unwrap();
        assert_eq!((row.card.id.as_str(), row.card.name.as_str()), (id, name), "{}", store.get_toast());
        assert_eq!(row.status, 2, "up to date: {}", row.status_text);

        app.open(&ui, id);
        assert_eq!(store.get_installed_version(), newest);
    }
}

#[test]
fn the_page_of_an_app_of_a_shared_project_is_of_the_one_that_is_here() {
    for (installed, newest, id, name) in APPS {
        let (ui, app) = start(installed);
        let store = ui.global::<Store>();
        app.open(&ui, PLAIN);
        assert_eq!(store.get_details_error(), "");
        assert_eq!(store.get_app().name, name);
        assert_eq!(store.get_app().version, newest);
        assert_eq!((store.get_app().id.as_str(), store.get_app().installed), (id, true));
        assert_eq!(store.get_installed_version(), installed);
        assert_eq!(store.get_library().row_data(0).unwrap().card.id, id);
    }
}

/// The app that is here, in the library by one of its two addresses and opened by the
/// other: its page says that it is here, and what was chosen for it still holds.
#[test]
fn an_app_that_is_here_is_not_offered_again_at_its_other_address() {
    for (listed, opened) in [(PLAIN, DESK), (DESK, PLAIN), (DESK, DESK)] {
        let library = json!([{ "id": listed, "name": "Lamps", "version": "desk-v1.1", "held": true }]);
        let ((ui, app), dirs) = start_with(library, json!([]));
        let store = ui.global::<Store>();
        let entry = menu_entry_path(&dirs, listed);
        std::fs::create_dir_all(&dirs.menu).unwrap();
        std::fs::write(&entry, format!("[Desktop Entry]\nName=Lamps\nX-Crumpet-App={listed}\n")).unwrap();

        app.open(&ui, opened);
        let told = format!("{listed} opened as {opened}");
        assert_eq!(store.get_details_error(), "", "{told}");
        assert_eq!((store.get_app().id.as_str(), store.get_app().name.as_str()), (DESK, "Lamps Desk"), "{told}");
        assert_eq!(store.get_installed_version(), "desk-v1.1", "{told}");
        assert!(store.get_in_library() && store.get_held() && store.get_app().installed, "{told}");
        assert_eq!(store.get_library().row_count(), 1, "{told}");
        assert_eq!(store.get_library().row_data(0).unwrap().card.id, DESK, "{told}");
        // So does its entry in the app menu.
        let text = std::fs::read_to_string(menu_entry_path(&dirs, DESK)).unwrap();
        assert!(text.contains(&format!("X-Crumpet-App={DESK}\n")), "{told}: {text}");
        assert_eq!(std::fs::read_dir(&dirs.menu).unwrap().count(), 1, "{told}");
    }
}

/// Another app of the project is not the one that is here.
#[test]
fn the_other_app_of_the_project_is_still_one_to_install() {
    let (ui, app) = start("cli-v1.3");
    let store = ui.global::<Store>();
    app.open(&ui, DESK);
    assert_eq!((store.get_app().id.as_str(), store.get_installed_version().as_str()), (DESK, ""));
    assert!(!store.get_in_library() && !store.get_app().installed);
    assert_eq!(store.get_library().row_data(0).unwrap().card.id, PLAIN);
}

/// "Install them all" goes by what is here too, whichever address a favourite has.
#[test]
fn a_favourite_that_is_here_by_another_address_is_not_installed_again() {
    for (listed, liked) in [(PLAIN, DESK), (DESK, PLAIN)] {
        let library = json!([{ "id": listed, "name": "Lamps", "version": "desk-v1.1" }]);
        let (ui, app) = start_with(library, json!([{ "id": liked, "name": "Lamps" }])).0;
        app.install_favourites(&ui);
        let store = ui.global::<Store>();
        assert_eq!(store.get_library().row_count(), 1, "{listed}, liked as {liked}");
        assert_eq!(store.get_toast(), "Every one of your favourites is already here.");
    }
}

/// Liked by both of its addresses, it is still one app.
#[test]
fn an_app_liked_by_both_of_its_addresses_is_installed_once() {
    let liked = json!([{ "id": PLAIN, "name": "Lamps" }, { "id": DESK, "name": "Lamps Desk" }]);
    let (ui, app) = start_with(json!([]), liked).0;
    app.install_favourites(&ui);
    let store = ui.global::<Store>();
    assert_eq!(store.get_toast(), "Installing 1 app, one after another.");
    assert_eq!(store.get_library().row_count(), 1);
}

/// Its page is opened while its update waits for another download: the update still
/// comes, though the app has gone by its own address since.
#[test]
fn an_update_that_waits_is_made_after_the_app_got_its_own_address() {
    let (ui, app) = start("desk-v1.1");
    let store = ui.global::<Store>();
    app.check_updates(&ui, false);
    app.hold_download(&ui, Some(("github:tidewave/tidewave".into(), "Tidewave".into())));
    app.update_app(&ui, PLAIN);
    assert_eq!(store.get_library().row_data(0).unwrap().card.id, PLAIN, "it waits its turn");
    app.open(&ui, PLAIN);
    assert_eq!(store.get_library().row_data(0).unwrap().card.id, DESK);
    app.hold_download(&ui, None);
    assert_eq!(store.get_installed_version(), "desk-v1.2");
    assert_eq!(store.get_library().row_data(0).unwrap().status, 2, "up to date");
}

/// The banner of a big new version tells of the app that is here, not of the one the
/// project would offer first.
#[test]
fn a_big_new_version_is_told_of_with_its_own_notes() {
    let (ui, app) = start("cli-v1.3");
    app.check_updates(&ui, false);
    let store = ui.global::<Store>();
    assert!(store.get_sections().iter().any(|row| row.look == 2), "the banner is there");
    assert!(store.get_update_brief().contains("cli-v2.0"), "{}", store.get_update_brief());
}
