//! An add-on that other people made, from its page into a game and out again, through the
//! real store: its sources, its questions, its library. The game is a made-up folder in a
//! home of this test's own, which is why it is a program by itself: `HOME` is one for all
//! that runs in it.
#![cfg(target_os = "linux")]

use crumpet_fetch::demo::{self, DemoHttp};
use crumpet_fetch::error::Result;
use crumpet_fetch::http::Http;
use crumpet_fetch::platform::Platform;
use crumpet_fetch::source::{addons::AddOns, steam::Steam, Source};
use crumpet_fetch::Catalog;
use crumpet_fetch_install::install::Dirs;
use crumpet_market::{build, App, AppWindow, CatalogFactory, Options, Shell, Store};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const MOD: &str = "addon:balatro-mod-index/balatro/Steamodded/smods";
/// `winmm.dll`, two bytes long.
const LOADER: &str = "504b030414000000000000001d5d5d9bb08f02000000020000000900000077696e6d6d2e646c6c4d5a504b0102140314000000000000001d5d5d9bb08f020000000200000009000000000000000000000080010000000077696e6d6d2e646c6c504b0506000000000100010037000000290000000000";
/// `smods-1/src/core.lua` and `smods-1/lovely/a.toml`, a letter each.
const LIBRARY: &str = "504b030414000000000000001d5d43beb7e8010000000100000014000000736d6f64732d312f7372632f636f72652e6c756161504b030414000000000000001d5df9efbe71010000000100000015000000736d6f64732d312f6c6f76656c792f612e746f6d6c62504b0102140314000000000000001d5d43beb7e80100000001000000140000000000000000000000800100000000736d6f64732d312f7372632f636f72652e6c7561504b0102140314000000000000001d5df9efbe710100000001000000150000000000000000000000800133000000736d6f64732d312f6c6f76656c792f612e746f6d6c504b0506000000000200020085000000670000000000";

/// GitHub as far as a mod's page asks it, and its files.
struct GitHub;

impl Http for GitHub {
    fn get(&self, url: &str) -> Result<String> {
        // (Its game's page is that of a made-up game.)
        let theirs = DemoHttp.get(&url.replace("2379780", "4100040"))?;
        Ok(theirs.replace("4100040", "2379780").replace("Small Orchard", "Balatro"))
    }
    fn lands_at(&self, url: &str) -> Result<String> {
        Ok(url.replace("/releases/latest", "/releases/tag/v1"))
    }
    fn download(&self, url: &str, dest: &Path, progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
        if !url.starts_with("https://github.com/") {
            return DemoHttp.download(url, dest, progress);
        }
        let hex = if url.contains("lovely") { LOADER } else { LIBRARY };
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(byte).collect();
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(dest, &bytes)?;
        progress(bytes.len() as u64, Some(bytes.len() as u64));
        Ok(String::new())
    }
}

struct Session {
    ui: AppWindow,
    app: Arc<App>,
}

impl Session {
    fn store(&self) -> Store<'_> {
        self.ui.global::<Store>()
    }
    /// Press Install on its page, and yes to whatever is asked before.
    fn install(&self) -> Vec<String> {
        self.app.open(&self.ui, MOD);
        assert_eq!(self.store().get_details_error(), "");
        self.store().invoke_install(0);
        let mut asked = Vec::new();
        while self.store().get_gate() == 1 {
            asked.push(self.store().get_gate_title().to_string());
            assert!(asked.len() < 5, "it goes on asking: {asked:?}");
            self.store().invoke_gate_answer(true);
        }
        asked
    }
    fn problem(&self) -> (String, String) {
        let problem = self.store().get_install_problem();
        (problem.summary.to_string(), problem.action_label.to_string())
    }
}

fn start(root: &Path, shell: Shell) -> Session {
    demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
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
    let kept = dirs.config.join("market").join("demo-settings.json");
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, r#"{"settings":{"welcomed":true}}"#).unwrap();
    let factory: CatalogFactory = Arc::new(|platform, _settings, _token, _dirs| {
        let http: Arc<dyn Http> = Arc::new(GitHub);
        let sources: Vec<Arc<dyn Source>> =
            vec![Arc::new(AddOns::new(http.clone())), Arc::new(Steam::new(http.clone(), platform))];
        Arc::new(Catalog::with_sources(platform.clone(), http, sources, demo::index()))
    });
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-x64-arch"),
        shell: Some(shell),
        dirs: Some(dirs),
        opener: Some(Arc::new(|_| Ok(()))),
        catalog_factory: Some(factory),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 1600.0));
    ui.show().unwrap();
    Session { ui, app }
}

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn an_add_on_goes_into_its_game_and_comes_out_again() {
    i_slint_backend_testing::init_no_event_loop();
    let root = std::env::temp_dir().join(format!("crumpet-add-ons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::env::set_var("HOME", root.join("home"));
    let s = start(&root, Shell::Desktop);

    // The game is not here: said, with the way to its page.
    let asked = s.install();
    assert_eq!(asked, ["Your first game add-on"], "what to know of such add-ons, once");
    assert!(!s.store().get_add_on_to().installed);
    assert_eq!(s.problem(), ("Balatro wasn't found on this device.".to_string(), "Open its page".to_string()));
    s.store().invoke_problem_action();
    assert_eq!(s.store().get_app().id, "steam:2379780");
    assert_eq!(s.store().get_details_error(), "");
    // And the game's page lists what other players made, as many as it has room for.
    let made: Vec<String> = s.store().get_made_for_it().iter().map(|card| card.id.to_string()).collect();
    let of_the_game = |id: &String| id.starts_with("addon:balatro-mod-index/balatro/");
    assert!(made.len() > 10 && made.iter().all(of_the_game), "{made:?}");
    assert!(s.store().get_made_for_it_more().starts_with("There are more."));

    // It is: the add-on goes in, and what it needs before it.
    let steam = root.join("home/.local/share/Steam/steamapps");
    let manifest = "\"AppState\"\n{\n\"name\" \"Balatro\"\n\"StateFlags\" \"4\"\n\"installdir\" \"Balatro\"\n}";
    write(steam.join("appmanifest_2379780.acf"), manifest);
    let game = steam.join("common/Balatro");
    write(game.join("Balatro.exe"), "MZ");
    let saves = steam.join("compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro");
    write(saves.join("1/profile.jkr"), "mine");
    assert_eq!(s.install(), Vec::<String>::new());
    assert!(s.store().get_add_on_to().installed, "its page knows that the game is here");
    let says =
        |label: &str| i_slint_backend_testing::ElementHandle::find_by_accessible_label(&s.ui, label).next().is_some();
    assert!(says("Reinstall Game add-on") && !says("Add to the game Game add-on"), "its button, now that it is in");
    assert_eq!(s.problem(), (String::new(), String::new()));
    let library = saves.join("Mods/smods/src/core.lua");
    assert!(library.is_file() && game.join("winmm.dll").is_file(), "{}", s.store().get_install_message());
    let said = s.store().get_install_message();
    assert!(said.contains("Steamodded is in Balatro.") && said.contains("Lovely"), "{said}");
    assert!(said.contains("WINEDLLOVERRIDES"), "the one step that is left: {said}");
    let in_library = || s.store().get_library().iter().any(|row| row.card.id == MOD);
    assert!(in_library());

    // Out again, with what only came along for it. The person's own is as it was.
    s.store().invoke_remove_from_library(MOD.into());
    assert!(!library.exists() && !game.join("winmm.dll").exists());
    assert!(game.join("Balatro.exe").is_file() && saves.join("1/profile.jkr").is_file());
    assert!(!in_library());

    // Something of its name that the person put there is only replaced once they say so.
    write(library.clone(), "the person's");
    s.app.open(&s.ui, MOD);
    s.store().invoke_install(0);
    assert!(s.store().get_gate_title().starts_with("Replace "), "{}", s.store().get_gate_title());
    s.store().invoke_gate_answer(false);
    assert_eq!(std::fs::read_to_string(&library).unwrap(), "the person's");
    assert_eq!(s.install().len(), 1);
    assert_eq!(std::fs::read_to_string(&library).unwrap(), "a", "{:?}", s.problem());

    // With a PIN on installs, it is asked for on the way in and on the way out.
    let pin = || s.store().invoke_gate_pin("2468".into());
    s.store().invoke_remove_from_library(MOD.into());
    assert!(!library.exists());
    s.store().invoke_set_pin();
    pin();
    pin();
    s.store().invoke_set_pin_for_installs(true);
    if s.store().get_gate() == 2 {
        pin();
    }
    assert!(s.store().get_pin_for_installs());
    s.app.open(&s.ui, MOD);
    s.store().invoke_install(0);
    assert!(s.store().get_gate() == 2 && !library.exists());
    pin();
    assert!(library.is_file(), "{:?}", s.problem());
    s.store().invoke_remove_from_library(MOD.into());
    assert!(s.store().get_gate() == 2 && library.is_file());
    pin();
    assert!(!library.exists());
    let _ = std::fs::remove_dir_all(&root);
}
