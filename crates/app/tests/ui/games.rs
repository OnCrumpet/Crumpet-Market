//! The person's whole library of games, the page of one that no store has, and the folders
//! with their own console games: on a desk, a phone and a TV.

use super::*;

const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];

fn names(cards: slint::ModelRc<crumpet_market::AppCard>) -> Vec<String> {
    cards.iter().map(|card| card.name.to_string()).collect()
}

/// The buttons of the open game's page: their words, and whether each can be pressed.
fn buttons(s: &Session) -> Vec<(String, bool)> {
    s.store().get_game_buttons().iter().map(|button| (button.text.to_string(), button.enabled)).collect()
}

fn can_press(s: &Session, words: &str) -> Option<bool> {
    buttons(s).into_iter().find(|(text, _)| text == words).map(|(_, enabled)| enabled)
}

fn started(s: &Session) -> Vec<String> {
    s.web_opened.lock().unwrap().iter().map(|(program, _)| program.display().to_string()).collect()
}

fn later() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
}

/// To the Library, as each layout goes there.
fn library(s: &Session, shell: Shell) {
    match shell {
        Shell::Tv => s.tv_tab("Library"),
        _ => s.store().set_page(2),
    }
    later();
}

/// Open a game of the Library's: pressed on a desk and a phone, gone to with the remote on a TV.
fn open_game(s: &Session, shell: Shell, name: &str) {
    library(s, shell);
    if shell == Shell::Tv {
        let rows: Vec<_> = s.store().get_tv_library_rows().iter().collect();
        let row = rows.iter().position(|row| row.apps.iter().any(|card| card.name == name)).expect(name);
        let at = rows[row].apps.iter().position(|card| card.name == name).unwrap();
        for _ in 0..row {
            s.press(Key::DownArrow);
            later();
        }
        for _ in 0..at {
            s.press(Key::RightArrow);
            later();
        }
        s.press(Key::Return);
    } else {
        s.click_further_down(name);
    }
    later();
    assert!(s.store().get_game_open() && s.store().get_details_open(), "{shell:?}: {name} has no page");
    assert_eq!(s.store().get_app().name, name);
}

/// Press a button of the open page, or a row of the open list, as each layout does.
fn press(s: &Session, shell: Shell, words: &str) {
    if shell != Shell::Tv {
        s.click(words);
        return later();
    }
    for _ in 0..12 {
        if s.tv_on(words) {
            s.press(Key::Return);
            return later();
        }
        s.press(Key::DownArrow);
        later();
    }
    panic!("the remote never came to {words:?}: on {:?}", s.focused());
}

#[test]
fn every_game_is_in_the_library_once_and_can_be_narrowed_by_where_it_is() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian", shell);
        s.app.gog_signin(&s.ui);
        library(&s, shell);
        assert!(s.has("Your games"), "{shell:?}");
        let all = names(s.store().get_your_games());
        // What is here leads, what was played last first; what is only owned follows.
        assert_eq!(all[..2], ["Windmill Line", "Night Post"], "{shell:?}");
        assert_eq!(all[all.len() - 2..], ["Lanternlight", "Starfall Tactics"], "{shell:?}: {all:?}");
        let mut once = all.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), all.len(), "{all:?}");
        let places: Vec<String> = s.store().get_your_games_places().iter().map(String::from).collect();
        assert_eq!(places, ["All", "Installed", "GOG", "Console games", "Other launchers"]);
        s.click("Console games");
        let own = names(s.store().get_your_games());
        assert_eq!(own, ["Brass Meridian", "Cellar of Clocks", "Lantern Reach", "Saltglass Harbour", "Tin Orchard"]);
        s.click("GOG");
        assert_eq!(names(s.store().get_your_games()), ["Lanternlight", "Starfall Tactics"]);
        s.click("Installed");
        assert_eq!(s.store().get_your_games().row_count(), all.len() - 2);
        // The place that was chosen goes with its account.
        s.click("GOG");
        s.store().invoke_gog_signout();
        assert_eq!(s.store().get_your_games_place(), 0);
        assert_eq!(s.store().get_your_games_total() as usize, all.len() - 2);
    }
}

#[test]
fn a_tvs_library_has_a_row_for_each_place_games_are_in() {
    let s = start("linux-x64-debian", Shell::Tv);
    s.app.gog_signin(&s.ui);
    let titles: Vec<String> = s.store().get_tv_library_rows().iter().map(|row| row.title.to_string()).collect();
    let place = |title: &str| titles.iter().position(|one| one == title).unwrap_or_else(|| panic!("{titles:?}"));
    assert!(place("Your console games") < place("From other launchers"));
    assert!(place("From other launchers") < place("Yours on GOG"));
    let own: Vec<String> = s.shelf("Your console games").iter().map(|card| card.name.to_string()).collect();
    assert_eq!(own.len(), 6);
    assert_eq!(own[5], "Folders and programs");
    let theirs: Vec<String> = s.shelf("From other launchers").iter().map(|card| card.name.to_string()).collect();
    assert_eq!(theirs, ["Windmill Line", "Night Post", "Copperfin"]);
}

#[test]
fn a_long_list_shows_a_few_and_all_when_asked() {
    // Fourteen games installed from a store, beside the demo's eight.
    let one = |n: u32| {
        let id = 880_000 + n;
        format!(r#"{{"id":"gog:{id}","name":"Quarry {n:02}","version":"1","path":"{{root}}"}}"#)
    };
    let many: Vec<String> = (1..=14).map(one).collect();
    let seed = format!(r#"{{"settings":{{"welcomed":true}},"library":[{}]}}"#, many.join(","));
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-debian", shell, Some(&seed));
        library(&s, shell);
        let total = s.store().get_your_games_total();
        assert!(total > 12, "{total}");
        assert_eq!(s.store().get_your_games().row_count(), 12);
        s.click_further_down("Show all of your games");
        assert_eq!(s.store().get_your_games().row_count() as i32, total);
        s.click_further_down("Show fewer of your games");
        assert_eq!(s.store().get_your_games().row_count(), 12);
    }
}

#[test]
fn a_console_game_has_a_page_with_what_is_known_of_it_and_is_played_from_there() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        open_game(&s, shell, "Lantern Reach");
        let facts: Vec<(String, String)> =
            s.store().get_game_facts().iter().map(|fact| (fact.name.to_string(), fact.value.to_string())).collect();
        let has = |name: &str, value: &str| facts.iter().any(|(n, v)| n == name && v == value);
        assert!(has("Kind of game", "Role-playing") && has("Year", "1994"), "{facts:?}");
        assert!(has("Made by", "Marlow Works") && has("Starts with", "RetroArch"), "{facts:?}");
        assert!(s.has("Facts from libretro-database, CC BY-SA 4.0"), "{shell:?}: whom they are from is not said");
        assert!(started(&s).is_empty(), "opening its page starts nothing");
        press(&s, shell, "Play now");
        assert_eq!(started(&s), ["true"], "{shell:?}");
        // Back is the way to the Library.
        s.press(Key::Escape);
        assert!(!s.store().get_details_open() && !s.store().get_game_open());
        assert_eq!(s.store().get_page(), 2);
    }
}

#[test]
fn a_game_of_another_launcher_is_played_there_and_looked_after_there() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        open_game(&s, shell, "Windmill Line");
        assert_eq!(s.store().get_game().from, "Heroic");
        assert_eq!(s.store().get_game().kept_by, "Updated and removed in Heroic.");
        assert!(s.has("Updated and removed in Heroic."), "{shell:?}");
        assert!(s.store().get_game().played.contains("6 h"), "{}", s.store().get_game().played);
        assert!(!s.has("Uninstall") && !s.has("Update"), "{shell:?}: that is the launcher's to do");
        let words = buttons(&s);
        assert_eq!(words.len(), 1, "{words:?}");
    }
}

#[cfg(unix)]
#[test]
fn what_a_console_game_misses_is_installed_and_then_the_game_starts() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        fake_flatpak(&s);
        open_game(&s, shell, "Saltglass Harbour");
        let why = "Glassbox plays GameCube games, and is not on this device yet.";
        assert_eq!(s.store().get_game().trouble, why);
        assert!(s.has(why), "{shell:?}");
        assert_eq!(can_press(&s, "Play now"), Some(false));
        assert_eq!(buttons(&s)[0].0, "Install Glassbox", "what puts it right comes first");
        press(&s, shell, "Install Glassbox");
        assert!(s.saved().shared.installed("flathub:org.example.Glassbox").is_some(), "{}", s.store().get_toast());
        assert!(started(&s).iter().any(|program| program == "true"), "{shell:?}: it did not start: {:?}", started(&s));
        assert_eq!(s.store().get_game().trouble, "");
        assert_eq!(can_press(&s, "Play now"), Some(true));
    }
}

#[test]
fn a_pin_for_installs_stands_before_what_a_game_misses_too() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    for _ in 0..2 {
        s.store().invoke_gate_pin("1234".into());
    }
    s.store().invoke_set_pin_for_installs(true);
    open_game(&s, Shell::Desktop, "Saltglass Harbour");
    s.click("Install Glassbox");
    assert_eq!(s.store().get_gate(), 2, "{}", s.store().get_gate_title());
    assert!(s.saved().shared.installed("flathub:org.example.Glassbox").is_none());
}

#[test]
fn a_file_that_is_missing_is_named_and_nothing_is_offered_for_it() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        open_game(&s, shell, "Brass Meridian");
        assert!(s.store().get_game().trouble.contains("Brass Meridian (Track 2).bin"));
        assert_eq!(buttons(&s), [("Play now".to_string(), false)]);
        s.app.press_game(&s.ui, 0);
        assert!(started(&s).is_empty());
    }
}

#[test]
fn several_files_that_could_start_a_game_are_a_list_to_choose_from() {
    for shell in SHELLS {
        let s = start("linux-x64-debian", shell);
        open_game(&s, shell, "Cellar of Clocks");
        press(&s, shell, "Choose what starts it");
        assert!(s.store().get_list_open());
        assert!(s.has("Which one starts the game?"), "{shell:?}");
        // Back puts the list away, and the page stays.
        s.press(Key::Escape);
        assert!(!s.store().get_list_open() && s.store().get_game_open(), "{shell:?}");
        press(&s, shell, "Choose what starts it");
        // (Its first row has the keyboard, or the remote: the second is one step further.)
        later();
        s.press(if shell == Shell::Tv { Key::DownArrow } else { Key::Tab });
        s.press(Key::Return);
        assert!(!s.store().get_list_open());
        let file = s.dirs.config.join("demo-own-games.json");
        let kept = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert!(kept.contains("CELLAR.EXE"), "{kept}");
    }
}

#[test]
fn the_folders_are_on_their_plugins_page_and_one_is_added_and_removed_there() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian", shell);
        s.open_plugin("retro");
        assert!(s.has("Folders with your own games"), "{shell:?}");
        let folders = || -> Vec<(String, String, bool)> {
            let all = s.store().get_game_folders();
            all.iter().map(|one| (one.path.to_string(), one.note.to_string(), one.gone)).collect()
        };
        assert_eq!(folders()[0], ("/home/ada/Games".into(), "5 games".into(), false));
        // One on a drive that is not plugged in stays in the list, and is said to be away.
        assert!(folders()[1].2 && folders()[1].1.contains("drive"), "{:?}", folders());
        assert!(s.store().get_game_folders_note().starts_with("1 file "), "{}", s.store().get_game_folders_note());
        // (Chosen here, a folder at a time: the demo opens no dialog of the system's.)
        s.app.show_folders_to_choose(&s.ui);
        press(&s, shell, "Home folder, /home/ada");
        press(&s, shell, "Music");
        press(&s, shell, "Use this folder");
        assert!(!s.store().get_list_open());
        assert_eq!(folders().len(), 3);
        assert_eq!(folders()[2].0, "/home/ada/Music");
        s.click("Remove the folder /home/ada/Music. Its files stay");
        assert_eq!(folders().len(), 3, "one press only asks");
        later();
        s.click("Confirm removing the folder /home/ada/Music. Its files stay");
        assert_eq!(folders().len(), 2);
        assert!(s.store().get_toast().contains("still there"), "{}", s.store().get_toast());
    }
}

#[test]
fn on_a_tv_the_folders_are_a_list_the_remote_goes_through() {
    let s = start("linux-x64-debian", Shell::Tv);
    s.tv_tab("Plugins");
    s.tv_down_to("Folders with your own games");
    s.press(Key::Return);
    later();
    assert!(s.store().get_list_open());
    press(&s, Shell::Tv, "Add a folder");
    press(&s, Shell::Tv, "Home folder");
    press(&s, Shell::Tv, "Documents");
    // Back goes up a folder, and then out to the list of them.
    s.press(Key::Escape);
    later();
    assert_eq!(s.store().get_list_title(), "ada");
    press(&s, Shell::Tv, "Documents");
    press(&s, Shell::Tv, "Use this folder");
    assert_eq!(s.store().get_game_folders().row_count(), 3);
    assert_eq!(s.store().get_list_title(), "Folders with your own games");
    press(&s, Shell::Tv, "/home/ada/Documents");
    press(&s, Shell::Tv, "Remove from the list");
    assert_eq!(s.store().get_game_folders().row_count(), 2);
    for _ in 0..3 {
        s.press(Key::Escape);
        later();
    }
    assert!(!s.store().get_list_open());
}

#[test]
fn a_new_folder_is_asked_the_pin_for_and_removing_one_is_not() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    for _ in 0..2 {
        s.store().invoke_gate_pin("1234".into());
    }
    s.open_plugin("retro");
    s.app.show_folders_to_choose(&s.ui);
    press(&s, Shell::Desktop, "Home folder, /home/ada");
    press(&s, Shell::Desktop, "Use this folder");
    assert_eq!(s.store().get_gate(), 2, "a folder brings games in");
    assert_eq!(s.store().get_game_folders().row_count(), 2);
    s.store().invoke_gate_pin("1234".into());
    assert_eq!(s.store().get_game_folders().row_count(), 3);
    s.store().invoke_remove_game_folder("/home/ada".into());
    assert_eq!((s.store().get_gate(), s.store().get_game_folders().row_count()), (0, 2));
}

#[test]
fn switched_off_the_persons_own_games_and_other_launchers_are_not_listed() {
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["retro","elsewhere"]}}"#;
    for shell in SHELLS {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        library(&s, shell);
        assert_eq!(s.store().get_your_games_total(), 0, "{:?}", names(s.store().get_your_games()));
        assert!(s.shelf("Your console games").is_empty() && s.shelf("From other launchers").is_empty());
        // The line that is there instead leads to somewhere.
        if shell != Shell::Tv {
            assert_eq!(s.store().get_your_games_offer(), 2);
            s.store().invoke_start_your_games();
            assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 4));
        }
    }
}

#[test]
fn a_game_of_a_store_says_which_free_engine_plays_it() {
    for shell in SHELLS {
        let seed =
            r#"{"settings":{"welcomed":true},"library":[{"id":"steam:22320","name":"Morrowind","version":"1"}]}"#;
        let s = start_with("linux-x64-debian", shell, Some(seed));
        s.app.open(&s.ui, "steam:22320");
        let engines: Vec<String> = s.store().get_engines().iter().map(|engine| engine.name.to_string()).collect();
        assert_eq!(engines, ["OpenMW"], "{shell:?}");
        s.store().invoke_open_engine(0);
        assert_eq!(s.store().get_app().id, "flathub:org.openmw.OpenMW");
        assert_eq!(s.store().get_engines().row_count(), 0);
        // Another page of a store's says nothing of one.
        s.app.open(&s.ui, "steam:990001");
        assert_eq!(s.store().get_engines().row_count(), 0);
    }
}

#[test]
fn a_phone_and_an_android_tv_offer_no_folder() {
    for (preset, shell) in [("android-arm64", Shell::Mobile), ("android-tv", Shell::Tv)] {
        let s = start(preset, shell);
        library(&s, shell);
        assert!(!s.store().get_own_games_here(), "{preset}");
        assert!(s.shelf("Your console games").is_empty());
    }
}
