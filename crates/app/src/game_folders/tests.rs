//! What takes a program that plays console games, or a folder that is slow to answer: neither
//! can be had in the tests of the whole interface. And a page that comes late.

use super::*;
use crate::{build, Options};
use crumpet_fetch::catalog::Catalog;
use crumpet_fetch::demo::{self, DemoHttp};
use crumpet_fetch::http::Http;
use crumpet_fetch::platform::Platform;

thread_local! {
    /// What the person opens while an app of a code host is asked about.
    static MEANWHILE: std::cell::RefCell<Option<(slint::Weak<AppWindow>, String)>> = const { std::cell::RefCell::new(None) };
}

/// The demo's network, slow enough to open something else meanwhile.
struct Slow;

impl Http for Slow {
    fn get(&self, url: &str) -> crumpet_fetch::Result<String> {
        if url.contains("kestrel-sh/kestrel") {
            if let Some((ui, game)) = MEANWHILE.take() {
                ui.unwrap().global::<Store>().invoke_open(game.into());
            }
        }
        DemoHttp.get(url)
    }
    fn download(
        &self,
        url: &str,
        to: &Path,
        on: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<String> {
        DemoHttp.download(url, to, on)
    }
}

/// The app on a made-up device with one console game in a real folder.
fn with_a_game(name: &str) -> (AppWindow, Arc<App>, PathBuf) {
    i_slint_backend_testing::init_no_event_loop();
    let root = std::env::temp_dir().join(format!("crumpet-folders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("games/gb")).unwrap();
    std::fs::write(root.join("games/gb/Tin Orchard.gb"), [0; 64]).unwrap();
    let dirs = crumpet_fetch_install::install::Dirs {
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
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-x64-debian"),
        shell: Some(Shell::Tv),
        dirs: Some(dirs),
        catalog_factory: Some(Arc::new(|platform: &Platform, _: &_, _: &str, _: &_| {
            Arc::new(Catalog::new(platform.clone(), Arc::new(Slow), demo::index()))
        })),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    app.take_game_folder(&ui, &root.join("games"));
    assert_eq!(app.games.all.read().unwrap().own.games.len(), 1);
    (ui, app, root)
}

/// The program chosen for a console is written down and shown at once, and the sheets that ask
/// for it and show it read no disk.
#[cfg(target_os = "linux")]
#[test]
fn the_program_chosen_for_a_console_is_kept_and_shown() {
    let (ui, app, root) = with_a_game("program");
    for one in ["io.mgba.mGBA", "dev.ares.ares"] {
        std::fs::create_dir_all(root.join("flatpak/app").join(one)).unwrap();
    }
    *app.games.here.write().unwrap() = Arc::new(Here::look(&app.dirs));
    app.look_at_players(false);
    let shown = || ui.global::<Store>().get_game_consoles().iter().next().map(|one| one.program.to_string());
    assert_eq!(shown().as_deref(), Some("mGBA"));
    // The drive the games are on is gone, or does not answer: what was worked out stands.
    let away = root.join("away");
    std::fs::rename(root.join("games"), &away).unwrap();
    app.choose_console_program(&ui, "gb");
    let rows: Vec<String> = app.games.list.lock().unwrap().rows.iter().map(|(row, _)| row.name.to_string()).collect();
    assert_eq!(rows[0], "mGBA");
    let ares = rows.iter().position(|name| name == "ares").unwrap_or_else(|| panic!("{rows:?}"));
    app.show_game_folders(&ui);
    assert_eq!(shown().as_deref(), Some("mGBA"));
    std::fs::rename(&away, root.join("games")).unwrap();

    app.pick_from_list(&ui, ares as i32);
    assert_eq!(shown().as_deref(), Some("ares"));
    assert_eq!(app.games.kept.lock().unwrap().0.programs.get("gb").map(String::as_str), Some("ares"));
    assert_eq!(Kept::open(&app.games.file).0.programs.get("gb").map(String::as_str), Some("ares"), "written down");
    // On a TV the list of the folders is back, and says it.
    let said: Vec<String> = app.games.list.lock().unwrap().rows.iter().map(|(row, _)| row.note.to_string()).collect();
    assert!(ui.global::<Store>().get_list_open() && said.contains(&"ares".to_string()), "{said:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// What a slow folder holds is not shown once the sheet was put away, or another one or
/// another page is up.
#[test]
fn a_slow_folder_does_not_bring_back_a_sheet_that_was_put_away() {
    let (ui, app, root) = with_a_game("slow");
    let store = ui.global::<Store>();
    let looked = || (Some(root.clone()), vec![root.join("games")], vec![root.clone()]);
    app.show_folders_to_choose(&ui);
    let asked = app.where_the_list_is(&ui);
    app.show_what_is_in_it(&ui, asked, looked());
    assert!(store.get_list_open() && store.get_list_text() == root.display().to_string().as_str());

    let asked = app.where_the_list_is(&ui);
    app.close_list(&ui);
    app.show_what_is_in_it(&ui, asked, looked());
    assert!(!store.get_list_open(), "it was put away");
    let asked = app.where_the_list_is(&ui);
    app.list_game_folders(&ui);
    app.show_what_is_in_it(&ui, asked, looked());
    assert_eq!(store.get_list_title(), "Folders with your own games", "another sheet is up");
    app.close_list(&ui);
    let asked = app.where_the_list_is(&ui);
    store.set_page(0);
    app.show_what_is_in_it(&ui, (asked.0, 2, asked.2), looked());
    assert!(!store.get_list_open(), "asked on the Library, answered on Home");
    let _ = std::fs::remove_dir_all(&root);
}

/// An app's page that comes after a game's was opened does not take its place.
#[test]
fn a_late_page_does_not_come_over_the_page_of_a_game() {
    let (ui, app, root) = with_a_game("late");
    let game = format!("{}retro:{}", crate::games::GAME_CARD, root.join("games/gb/Tin Orchard.gb").display());
    MEANWHILE.set(Some((ui.as_weak(), game.clone())));
    app.open(&ui, "github:kestrel-sh/kestrel");
    assert!(MEANWHILE.take().is_none(), "the app was asked about");
    let store = ui.global::<Store>();
    assert!(store.get_game_open() && store.get_details_open());
    assert_eq!((store.get_app().id, store.get_app().name), (game.into(), "Tin Orchard".into()));
    let _ = std::fs::remove_dir_all(&root);
}
