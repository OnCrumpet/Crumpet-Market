//! A project that publishes several apps, each with releases of its own: one that was
//! installed under the project's own address stays that app when it is opened and
//! updated, and goes by its own address from then on. The demo catalog is wrapped in a
//! transport that has one such project, which is made up.

use crumpet_fetch::demo::{self, DemoHttp};
use crumpet_fetch::http::{Http, Quota};
use crumpet_fetch::{Catalog, Platform, Result};
use crumpet_fetch_install::install::Dirs;
use crumpet_market::{build, App, AppWindow, CatalogFactory, Options, Shell, Store};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const PROJECT: &str = "https://api.github.com/repos/ann/lamps";

thread_local! {
    static BACKEND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct Lamps;

fn release(tag: &str, date: &str, file: &str) -> Value {
    json!({
        "tag_name": tag, "draft": false, "prerelease": false, "published_at": format!("{date}T12:00:00Z"), "body": "",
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
                release("cli-v0.4", "2026-11-20", "lamps-cli-0.4-linux-amd64.tar.gz"),
                release("desk-v1.2", "2026-11-10", "lamps-desk-1.2-x86_64.AppImage"),
                release("cli-v0.3", "2026-10-20", "lamps-cli-0.3-linux-amd64.tar.gz"),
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
    fn quota(&self) -> Option<Quota> {
        None
    }
}

/// Crumpet Market with `version` of an app of that project in its library, kept under
/// the project's address as it was before its apps had pages of their own.
fn start(version: &str) -> (AppWindow, Arc<App>) {
    // (Set up once on each thread, and only once.)
    if !BACKEND.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "crumpet-shared-project-{}-{:?}-{version}",
        std::process::id(),
        std::thread::current().id()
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
        "library": [{ "id": "github:ann/lamps", "name": "Lamps", "version": version }],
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
        dirs: Some(dirs),
        opener: Some(Arc::new(|_| Ok(()))),
        catalog_factory: Some(factory),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    ui.show().unwrap();
    (ui, app)
}

/// What is installed, what its newest is, and the address and name it then goes by.
/// Whichever of the two the project's own page would offer first, one of these is the
/// other.
const APPS: [(&str, &str, &str, &str); 2] = [
    ("desk-v1.1", "desk-v1.2", "github:ann/lamps#desk", "Lamps Desk"),
    ("cli-v0.3", "cli-v0.4", "github:ann/lamps#cli", "Lamps CLI"),
];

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
    for (installed, newest, _, name) in APPS {
        let (ui, app) = start(installed);
        let store = ui.global::<Store>();
        app.open(&ui, "github:ann/lamps");
        assert_eq!(store.get_details_error(), "");
        assert_eq!(store.get_app().name, name);
        assert_eq!(store.get_app().version, newest);
        assert_eq!(store.get_installed_version(), installed);
    }
}
