//! The Library: what is installed, favourites, and taking things off.

use super::*;

/// A `.deb` from a release goes to apt, which keeps it from then on: nothing of it
/// is left in Downloads or handed to a desktop's installer, the library knows which
/// package it became, and Uninstall says beforehand that it takes the package's
/// system settings with it.
#[test]
fn a_package_file_is_installed_by_its_package_manager_and_kept_as_that_package() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.click("Install Debian package · x86_64");
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    let saved = s.saved();
    assert_eq!(saved.library[0].package, "apt:lumen");
    assert!(!saved.library[0].store_managed && saved.library[0].path.is_none());
    assert!(s.opened.lock().unwrap().is_empty(), "no desktop installer is asked to open it");
    assert!(!s.dirs.downloads.join("lumen_0.19.2_amd64.deb").exists(), "nothing is left in Downloads");
    s.click("Manage");
    assert!(s.has("This also removes its system settings."));
    let why = "Crumpet Market installed it from a package file, so apt removes it together with the settings it keeps on the system, such as a software source it set up. Your own files stay.";
    assert!(!s.has(why), "the reason waits behind More info");
    s.click("More info");
    assert!(s.has(why));
    // Uninstalled by apt, and only then out of the library.
    s.app.remove_from_library(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(s.store().get_toast(), "Lumen uninstalled");
    assert!(s.saved().shared.library.is_empty());
}

/// Installing a maker's package that sets up the maker's own software source is
/// asked about first, before anything is fetched; no installs it, yes installs it,
/// and the next install asks again.
#[test]
fn a_package_that_sets_up_its_makers_software_source_is_asked_about_first() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "recipe:larkspur");
    assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
    s.store().invoke_install(0);
    assert_eq!(
        (s.store().get_gate(), s.store().get_gate_title().as_str()),
        (1, "Add apt.larkspur.example as a software source?")
    );
    assert_eq!((s.store().get_gate_no().as_str(), s.store().get_gate_yes().as_str()), ("Cancel", "Install"));
    s.store().invoke_gate_answer(false);
    assert_eq!(s.store().get_install_state(), 0);
    assert!(s.saved().shared.library.is_empty(), "no is no");
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(s.saved().shared.library[0].package, "apt:larkspur");
    // Its maker's source brings its updates with the system's: said, with nothing
    // to choose about it here.
    s.click("Manage");
    assert!(s.has("Updates with your system, from apt.larkspur.example."));
    assert!(!s.has("Updates by itself"));
    // A yes is for that install only.
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate(), 1, "asked again");
}

/// The same, where the maker's recipe does not say so (a shared list from before
/// recipes said it): the package's own files say which source, the person is asked
/// about it by name, and yes installs the package already downloaded.
#[test]
fn a_package_whose_recipe_does_not_name_its_source_is_asked_about_by_what_it_sets_up() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "recipe:bramble");
    assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
    s.store().invoke_install(0);
    assert_eq!(
        (s.store().get_gate(), s.store().get_gate_title().as_str()),
        (1, "Add apt.bramble.example as a software source?"),
        "{:?}",
        s.store().get_install_message()
    );
    assert_ne!(s.store().get_install_state(), 3, "not a failure");
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(s.saved().shared.library[0].package, "apt:bramble");
}

#[test]
fn how_long_something_was_used_is_said_in_the_library_and_on_its_page() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.click("Install Debian package · x86_64");
    let id = "github:lumen-labs/lumen";
    // Never started from here: nothing is said.
    assert_eq!(s.store().get_played(), "");
    // Started, and it has run for a while since: told as it goes, a minute at a time.
    s.app.note_played(&s.ui, id, 0);
    assert_eq!(s.store().get_played(), "Last opened today");
    for _ in 0..80 {
        s.app.note_played(&s.ui, id, 60);
    }
    s.app.note_played(&s.ui, id, 15);
    assert_eq!(s.store().get_played(), "1 h 20 min used  ·  Last opened today");
    s.click("Manage");
    assert!(s.has("1 h 20 min used  ·  Last opened today"));
    let saved = s.saved();
    assert_eq!(saved.library[0].played, 80 * 60 + 15);
    assert!(saved.library[0].last_played > 0);
    // In the Library its row says so too.
    s.store().set_details_open(false);
    s.store().set_page(2);
    s.app.note_played(&s.ui, id, 0);
    let row = s.store().get_library().row_data(0).unwrap();
    assert!(row.detail.ends_with("  ·  1 h 20 min used  ·  Last opened today"), "{}", row.detail);
    // Something that is not in the library is not kept track of, and another page
    // does not show this one's time.
    s.app.note_played(&s.ui, "github:nobody/nothing", 600);
    assert_eq!(s.saved().shared.library.len(), 1);
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    assert_eq!(s.store().get_played(), "");
}

#[test]
fn the_tv_says_how_long_something_was_used() {
    let s = start("linux-x64-debian", Shell::Tv);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.store().invoke_install(0);
    s.app.note_played(&s.ui, "github:lumen-labs/lumen", 25 * 60);
    assert_eq!(s.store().get_played(), "25 min used  ·  Last opened today");
}

#[test]
fn a_favourite_on_sale_shows_its_cut_and_the_person_is_told() {
    use crumpet_fetch::model::Discount;
    use crumpet_fetch_accounts::price_watch::Price;
    let seed = r#"{"settings":{"welcomed":true},"favourites":[
        {"id":"steam:620","name":"Portal 2"},{"id":"gog:7","name":"Messiah"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let price = |id: &str, name: &str, percent: u8| Price {
        id: id.into(),
        name: name.into(),
        price: "$4.99".into(),
        discount: (percent > 0).then(|| Discount { percent, was: "$9.99".into() }),
    };
    let new = vec![price("steam:620", "Portal 2", 50)];
    s.app.show_prices(&s.ui, vec![new[0].clone(), price("gog:7", "Messiah", 0)], new);
    assert_eq!(s.store().get_toast(), "Portal 2 is on sale: −50%, now $4.99 instead of $9.99.");
    let cards: Vec<_> = s.store().get_favourites().iter().collect();
    let portal = cards.iter().find(|card| card.id == "steam:620").unwrap();
    assert_eq!((portal.discount.as_str(), portal.was.as_str(), portal.price.as_str()), ("−50%", "$9.99", "$4.99"));
    let messiah = cards.iter().find(|card| card.id == "gog:7").unwrap();
    assert_eq!((messiah.discount.as_str(), messiah.price.as_str()), ("", "$4.99"));
    // Several at once: one notice for them all.
    s.app.show_prices(&s.ui, Vec::new(), vec![price("steam:620", "Portal 2", 50), price("gog:7", "Messiah", 20)]);
    assert_eq!(s.store().get_toast(), "2 of your favourites are on sale.");
}

#[test]
fn the_games_played_last_are_first_on_home() {
    // Two games played, one game never played, and an app (not a game) used today.
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"gog:1207658924","name":"Starfall Tactics","version":"1.0","played":5400,"last_played":1700000000},
        {"id":"gog:1495134320","name":"Lanternlight","version":"1.0","played":600,"last_played":1700500000},
        {"id":"gog:7","name":"Never Played","version":"1.0"},
        {"id":"github:lumen-labs/lumen","name":"Lumen","version":"1.0","played":60,"last_played":1700900000}]}"#;
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        // (On a TV, under today's picks and the device's own first row: across a room
        // the shop window comes first, and what was being played next.)
        let under = if shell == Shell::Tv { 2 } else { 0 };
        let rows = if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() };
        let first = rows.row_data(under).expect("no rows");
        assert_eq!(first.title, "Continue playing", "{shell:?}");
        let games: Vec<String> = first.apps.iter().map(|card| card.id.to_string()).collect();
        assert_eq!(games, ["gog:1495134320", "gog:1207658924"], "newest first, games only, played only");
        // On its tile in a few words; above the rows, the whole of it.
        let second = first.apps.row_data(1).unwrap();
        assert!(second.summary.starts_with("1 h 30 min  ·  "), "{}", second.summary);
        assert!(second.whole.starts_with("1 h 30 min played"), "{}", second.whole);
        // Played again: first.
        s.app.note_played(&s.ui, "gog:1207658924", 0);
        let rows = if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() };
        assert_eq!(rows.row_data(under).unwrap().apps.row_data(0).unwrap().id, "gog:1207658924");
    }
    // A game for adults is kept off it, as off the rest of the home page; with ten
    // and more games, "Show all" shows them all.
    let mut many = String::from(r#"{"settings":{"welcomed":true},"library":["#);
    many.push_str(r#"{"id":"gog:3","name":"For Adults","version":"1","adult":true,"last_played":1800000000}"#);
    for n in 0..12 {
        many.push_str(&format!(
            r#",{{"id":"gog:{}","name":"Game {n}","version":"1","last_played":{}}}"#,
            100 + n,
            1_700_000_000 + n
        ));
    }
    many.push_str("]}");
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&many));
    let row = s.store().get_sections().row_data(0).unwrap();
    assert!(row.apps.iter().all(|card| card.id != "gog:3"), "adult game on Home");
    assert_eq!(row.apps.row_count(), 10);
    s.store().set_category("Continue playing".into());
    s.store().invoke_browse_category("Continue playing".into());
    assert_eq!(s.store().get_category(), "Continue playing", "Show all leads somewhere");
    // Nothing played: no such row.
    let s = start("linux-x64-debian", Shell::Desktop);
    assert!(s.store().get_sections().iter().all(|row| row.title != "Continue playing"));
}

/// "Continue playing" says what players think of a game, once its store has said so.
#[test]
fn a_game_to_go_on_with_says_what_players_think_of_it() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"gog:77001","name":"Rated","version":"1.0","played":5400,"last_played":1700500000},
        {"id":"gog:77002","name":"Unrated","version":"1.0","played":600,"last_played":1700000000}]}"#;
    let s = start_with("linux-x64-debian", Shell::Tv, Some(seed));
    let games = || {
        let rows = s.store().get_tv_rows();
        rows.iter().find(|row| row.title == "Continue playing").expect("the row").apps
    };
    assert_eq!(games().row_data(0).unwrap().rating_mark, "", "nobody has said yet");
    let id = crumpet_fetch::model::AppId::parse("gog:77001").unwrap();
    let rating = crumpet_fetch::model::Rating { stars: 4.8, count: 16_189, spread: [0; 5] };
    crumpet_fetch::merge::note_rating(&id, &rating);
    s.app.refresh(&s.ui);
    let rated = games().row_data(0).unwrap();
    assert_eq!((rated.rating_mark.as_str(), rated.rating_said.as_str()), ("★ 4.8", "★ 4.8 · 16k ratings"));
    assert_eq!(games().row_data(1).unwrap().rating_mark, "");
}

#[test]
fn what_the_person_saved_and_has_not_installed_is_near_the_top_of_home() {
    // Saved: one not installed, one installed, one only a Windows computer has, and
    // Crumpet Market itself, which is on every device that shows this.
    let seed = r#"{"settings":{"welcomed":true},"favourites":[
        {"id":"github:lumen-labs/lumen","name":"Lumen"},
        {"id":"github:quill-editor/quill","name":"Quill"},
        {"id":"winget:Notepad++.Notepad++","name":"Notepad++"},
        {"id":"github:andrewgbest/bilby","name":"Crumpet Market"}],
        "library":[{"id":"github:quill-editor/quill","name":"Quill","version":"1.0"}]}"#;
    // A TV recommends only what belongs on a TV, even of the person's own: Lumen is a
    // tool for a computer.
    let tv = start_with("linux-x64-debian", Shell::Tv, Some(seed));
    assert!(tv.store().get_tv_rows().iter().all(|row| row.title != "Yours, not on this device"));
    {
        let shell = Shell::Desktop;
        let s = start_with("linux-x64-debian", shell, Some(seed));
        let rows = s.store().get_sections();
        let row = rows.iter().find(|row| row.title == "Yours, not on this device").expect("no row of them");
        let ids: Vec<String> = row.apps.iter().map(|card| card.id.to_string()).collect();
        assert_eq!(ids, ["github:lumen-labs/lumen"], "{shell:?}");
        // A card like any other row's: its own words, and what its source says of it
        // (who makes it, what it costs), though a favourite keeps only its name.
        let card = row.apps.row_data(0).unwrap();
        assert!(!card.summary.is_empty(), "{shell:?}: no words on the card");
        assert!(!card.author.is_empty(), "{shell:?}: the source was not asked");
        assert!(!card.stat.is_empty(), "{shell:?}: nothing said of what it costs or what people think");
        assert_eq!(row.note, "Bought or saved, and not installed here yet");
    }
    // In family mode, whoever is using the device did not choose them.
    let family = seed.replace(r#""welcomed":true"#, r#""welcomed":true,"family_mode":true"#);
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&family));
    assert!(s.store().get_sections().iter().all(|row| row.title != "Yours, not on this device"));
}

#[test]
fn home_sets_apps_that_do_the_same_job_beside_one_the_person_has() {
    let seed = r#"{"settings":{"welcomed":true},
        "library":[{"id":"flathub:org.mozilla.firefox","name":"Firefox","version":"1.0"}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        let rows = s.store().get_sections();
        let row = rows.iter().find(|row| row.title == "Like Firefox, side by side").expect("no table");
        assert_eq!(row.look, 5);
        assert_eq!(row.note, "Apps that do the same job as one you have");
        // The one the person has first, then at least two to weigh against it.
        let cards: Vec<crumpet_market::AppCard> = row.apps.iter().collect();
        assert!(cards.len() >= 3, "{shell:?}: {}", cards.len());
        assert_eq!(cards[0].name, "Firefox");
        assert!(cards[0].installed, "{shell:?}");
        assert!(cards[1..].iter().all(|card| card.id != cards[0].id), "{shell:?}: listed against itself");
    }
    // What is alike by a list that asks to be credited is left to the app's own page, where
    // there is room for its licence.
    let chrome = seed.replace("org.mozilla.firefox", "com.google.Chrome").replace("Firefox", "Google Chrome");
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&chrome));
    assert!(s.store().get_sections().iter().all(|row| row.look != 5));
    // On a TV only something to watch or play is set beside others: not a browser.
    let s = start_with("linux-x64-debian", Shell::Tv, Some(seed));
    assert!(s.store().get_tv_rows().iter().all(|row| row.look != 5));
    // In family mode, Home shows none of what is worked out from the person's apps.
    let family = seed.replace(r#""welcomed":true"#, r#""welcomed":true,"family_mode":true"#);
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&family));
    assert!(s.store().get_sections().iter().all(|row| row.look != 5));
}

#[test]
fn favourites_are_kept_in_the_library_without_installing() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(r#"{"settings":{"welcomed":true}}"#));
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.store().get_is_favourite());
    s.click("Add to favourites");
    assert!(s.store().get_is_favourite());
    assert_eq!(s.saved().shared.favourites[0].id, "github:lumen-labs/lumen");
    assert_eq!(s.saved().shared.favourites[0].name, "Lumen");
    assert!(s.saved().shared.library.is_empty(), "a favourite is not an install");

    // The library page lists it even though nothing is installed, and it opens from there.
    s.store().set_details_open(false);
    s.store().set_page(2);
    assert!(s.has("Favourites"));
    assert!(!s.has("Your library is empty"));
    s.activate("Lumen");
    assert!(s.store().get_details_open());
    assert!(s.store().get_is_favourite(), "the page remembers");
    s.click("Remove from favourites");
    assert!(s.saved().shared.favourites.is_empty());
    assert!(!s.store().get_is_favourite());
}

#[test]
fn the_desktop_library_lists_apps_the_store_did_not_install_and_opens_their_pages() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let flatpak = s.dirs.flatpak_roots[0].join("app/org.example.Paint/current/active/export/share/applications");
    std::fs::create_dir_all(&flatpak).unwrap();
    std::fs::write(flatpak.join("org.example.Paint.desktop"), "[Desktop Entry]\nName=Paint Box\n").unwrap();
    s.app.scan_installed(&s.ui);
    s.store().set_page(2);
    let listed: Vec<(String, String)> =
        s.store().get_also_installed().iter().map(|card| (card.id.to_string(), card.source.to_string())).collect();
    assert!(listed.contains(&("flathub:org.example.Paint".to_string(), "Flathub".to_string())), "{listed:?}");
    assert!(listed.iter().any(|(id, _)| id.starts_with("pacman:")), "the system's own packages too: {listed:?}");
    assert!(s.has("Paint Box"), "in the one list of apps");

    // Its page is where it is started, updated or removed, like any other app's.
    s.activate("Details of Paint Box");
    assert_eq!(s.store().get_app().id, "flathub:org.example.Paint");
    assert!(s.store().get_can_uninstall() && !s.store().get_in_library());

    // Something the store installed itself is in its own list, not in this one.
    let package = s.store().get_also_installed().iter().find(|card| card.id.starts_with("pacman:")).unwrap();
    s.app.open(&s.ui, package.id.as_str());
    assert!(s.store().get_can_uninstall(), "a system package is removed with the system's own tools");
}

#[test]
#[cfg(unix)]
fn apps_the_store_did_not_install_can_be_uninstalled() {
    // A package pacman installed: the page offers to uninstall it, asked twice.
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, "pacman:harbor");
    let name = s.store().get_app().name.to_string();
    assert!(s.store().get_can_uninstall() && !s.store().get_in_library());
    let log = s.dirs.elevate.with_extension("log");
    s.click("Manage");
    s.click(&format!("Uninstall {name}"));
    assert!(!log.exists(), "nothing happens until it is confirmed");
    // Left alone, it stops asking: a press much later does not uninstall.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(6));
    assert!(s.has(&format!("Uninstall {name}")) && !s.has(&format!("Confirm uninstalling {name}")));
    // Nor does one on another app's page.
    s.click(&format!("Uninstall {name}"));
    // (Each page drawn before the next is opened, as a person sees it.)
    let a_moment = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    a_moment();
    s.app.open(&s.ui, "pacman:harbor");
    a_moment();
    assert!(!s.has(&format!("Confirm uninstalling {name}")), "asked about one app, not the next");
    s.click(&format!("Uninstall {name}"));
    s.click(&format!("Confirm uninstalling {name}"));
    let asked = std::fs::read_to_string(&log).unwrap();
    assert_eq!(
        asked.trim(),
        "pacman -Rns --noconfirm harbor",
        "pacman, with what came along for it, and the system's password"
    );
    assert_eq!(s.store().get_toast(), format!("{name} uninstalled"));
    assert_eq!(s.store().get_installed_version(), "");
    // What is not on the device, and what no tool here looks after, has no such button.
    s.app.open(&s.ui, "pacman:swiftkernel");
    assert!(!s.store().get_can_uninstall());
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.store().get_can_uninstall());

    // A Flatpak from somewhere else, on a TV: its page has Uninstall, and Flatpak is asked.
    let s = start("linux-tv", Shell::Tv);
    #[cfg(unix)]
    let log = fake_flatpak(&s);
    let flatpak = s.dirs.flatpak_roots[0].join("app/org.example.Paint/current/active/export/share/applications");
    std::fs::create_dir_all(&flatpak).unwrap();
    std::fs::write(flatpak.join("org.example.Paint.desktop"), "[Desktop Entry]\nName=Paint Box\n").unwrap();
    s.app.scan_installed(&s.ui);
    s.app.open(&s.ui, "flathub:org.example.Paint");
    assert!(s.store().get_can_uninstall() && !s.store().get_in_library());
    s.app.remove_from_library(&s.ui, "flathub:org.example.Paint");
    #[cfg(unix)]
    {
        let ran = std::fs::read_to_string(log).unwrap();
        assert!(ran.lines().any(|call| call == "uninstall --noninteractive --assumeyes org.example.Paint"), "{ran}");
        assert!(s.store().get_toast().ends_with(" uninstalled"), "{}", s.store().get_toast());
        assert!(!s.store().get_can_uninstall());
        let left: Vec<String> = s.store().get_also_installed().iter().map(|card| card.name.to_string()).collect();
        assert!(!left.contains(&"Paint Box".to_string()), "and it leaves the library's list: {left:?}");
    }
}

#[test]
fn the_library_shows_the_device_the_store_and_what_was_installed_some_other_way() {
    let s = start("linux-tv", Shell::Tv);
    // A Flatpak and a Steam game that Crumpet Market had no part in.
    let flatpak = s.dirs.flatpak_roots[0].join("app/org.example.Paint/current/active/export/share/applications");
    std::fs::create_dir_all(&flatpak).unwrap();
    std::fs::write(flatpak.join("org.example.Paint.desktop"), "[Desktop Entry]\nName=Paint Box\n").unwrap();
    s.app.scan_installed(&s.ui);
    let rows: Vec<(String, Vec<String>)> = s
        .store()
        .get_tv_library_rows()
        .iter()
        .map(|row| (row.title.to_string(), row.apps.iter().map(|c| c.name.to_string()).collect()))
        .collect();
    let also = rows.iter().find(|(title, _)| title == "Installed").expect("a row for what came from elsewhere");
    // With it, what the system's own package manager installed.
    assert_eq!(also.1, ["Paint Box", "harbor"]);
    // Each names where it is from, and the device's own tile says which version it is.
    let cards: Vec<_> =
        s.store().get_tv_library_rows().iter().flat_map(|row| row.apps.iter().collect::<Vec<_>>()).collect();
    let paint = cards.iter().find(|card| card.name == "Paint Box").unwrap();
    assert!(paint.source == "Flathub" && paint.source_hue > 0, "{} {}", paint.source, paint.source_hue);
    let device = cards.iter().find(|card| card.id == "crumpet:this-device").unwrap();
    let version: Vec<_> = s.store().get_system_chips().iter().map(|chip| chip.text.to_string()).collect();
    assert_eq!(device.byline, version.join(" · "));
    assert!(!device.byline.is_empty());
    // The same app is marked installed wherever the store shows it.
    assert!(s.app.card(&AppSummary::new(AppId::parse("flathub:org.example.Paint").unwrap(), "Paint Box")).installed);

    // The device's card opens its page; the store's own card opens the store's.
    s.store().set_page(2);
    s.store().invoke_open("crumpet:this-device".into());
    assert_eq!(s.store().get_page(), 4);
    assert!(!s.store().get_details_open());

    // The store is in its own library, and asking for a newer one always answers.
    let own = start_as_store("linux-x64-debian", "github:kestrel-sh/kestrel");
    let own_id = "github:kestrel-sh/kestrel";
    let running = format!("v{}", env!("CARGO_PKG_VERSION"));
    let noted =
        own.saved().shared.library.into_iter().find(|a| a.id == own_id).expect("the store is in its own library");
    assert_eq!((noted.name.as_str(), noted.version.as_str()), ("Crumpet Market", running.as_str()));
    assert!(own.store().get_library().iter().any(|row| row.card.id == own_id), "listed on the Library page");
    assert!(own.store().get_tv_library_rows().iter().any(|row| row.apps.iter().any(|c| c.id == own_id)));
    // It is marked installed wherever it is shown, and cannot be removed from its own library.
    own.app.open(&own.ui, own_id);
    assert!(own.store().get_in_library());
    own.store().invoke_remove_from_library(own_id.into());
    assert!(own.saved().shared.library.iter().any(|a| a.id == own_id));
    assert!(own.store().get_toast().contains("Crumpet Market itself"), "{}", own.store().get_toast());
    own.store().invoke_check_store_update();
    assert!(own.store().get_toast().contains("Crumpet Market"), "{}", own.store().get_toast());
}

#[cfg(target_os = "linux")]
#[test]
fn an_appimage_found_on_the_computer_joins_the_library_and_is_updated_where_it_is() {
    let s = start("linux-x64-debian", Shell::Desktop);
    // An old Tidewave in Downloads, which says where its updates are; and one that
    // says nothing, which is left alone.
    let appimage = |name: &str, said: &str| {
        let mut bytes = b"\x7fELF\x02\x01\x01\x00AI\x02".to_vec();
        bytes.extend(vec![0u8; 2000]);
        bytes.extend(said.as_bytes());
        bytes.extend(vec![0u8; 64]);
        std::fs::create_dir_all(&s.dirs.downloads).unwrap();
        let path = s.dirs.downloads.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let old = appimage(
        "Tidewave-3.0.0-x86_64.AppImage",
        "gh-releases-zsync|tidewave|tidewave|latest|Tidewave-*.AppImage.zsync",
    );
    let silent = appimage("Mystery.AppImage", "");
    let before = std::fs::read(&old).unwrap();

    s.store().set_page(3);
    s.store().set_settings_section(5);
    s.click("Find apps already on this computer");
    assert_eq!(s.store().get_toast(), "1 app added to your library from this computer.");
    let entry = s.saved().shared.library.into_iter().find(|a| a.id == "github:tidewave/tidewave").expect("taken on");
    assert_eq!((entry.version.as_str(), entry.found_at.as_str()), ("3.0.0", old.to_str().unwrap()));
    assert_eq!(s.saved().shared.library.len(), 1, "the one that says nothing is not guessed at");
    // Looking again adds nothing twice.
    s.app.find_apps(&s.ui);
    assert_eq!(s.saved().shared.library.len(), 1);

    // It has an update, like anything else in the library, and can be opened where it is.
    assert_eq!(s.store().get_updates_count(), 1);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(s.store().get_can_open());
    s.app.update_app(&s.ui, "github:tidewave/tidewave");
    let entry = s.saved().shared.library.into_iter().find(|a| a.id == "github:tidewave/tidewave").unwrap();
    assert_eq!(entry.version, "v3.4.0");
    assert_eq!(entry.found_at, old.to_str().unwrap(), "still the person's own file");
    assert_ne!(std::fs::read(&old).unwrap(), before, "written over with the new version");
    let left: Vec<_> = std::fs::read_dir(&s.dirs.applications).map(|d| d.flatten().collect()).unwrap_or_default();
    assert!(left.iter().all(|f| !f.file_name().to_string_lossy().contains("AppImage")), "no second copy: {left:?}");
    assert!(silent.is_file());
}

#[test]
fn everything_the_store_is_doing_is_in_one_list() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let rows = |s: &Session| -> Vec<(String, i32, String)> {
        s.store().get_activity().iter().map(|row| (row.name.to_string(), row.state, row.status.to_string())).collect()
    };
    assert!(rows(&s).is_empty() && !s.has("Activity: Kestrel"));
    // One is downloading and another is asked for: under way, and waiting its turn.
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.app.install(&s.ui, 0);
    let listed = rows(&s);
    assert_eq!((listed[0].0.as_str(), listed[0].1), ("Kestrel", 0));
    assert_eq!(listed[1], ("Tidewave".to_string(), 1, "Waiting its turn".to_string()));
    assert_eq!(s.store().get_activity_running(), 2);
    // It is in view from the page that is open, and leads to the whole list.
    assert!(s.has("Activity: Kestrel"));
    s.click("Activity: Kestrel");
    assert_eq!((s.store().get_page(), s.store().get_details_open()), (2, false));
    assert!(s.has("Stop Kestrel"));
    // The first finishes and the second is installed: how it ended is kept.
    s.app.hold_download(&s.ui, None);
    let listed = rows(&s);
    assert_eq!(s.store().get_activity_running(), 0);
    assert_eq!((listed[0].0.as_str(), listed[0].1), ("Tidewave", 2));
    assert!(listed[0].2.contains("Installed to"), "{}", listed[0].2);
    assert!(!s.has("Activity: Kestrel"), "nothing is under way any more");
    // And is put away when the person says so.
    s.click("Clear what has finished");
    assert!(rows(&s).is_empty());
}

#[test]
fn an_app_can_be_kept_at_the_version_that_is_installed() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_KESTREL));
    s.app.check_updates(&s.ui, false);
    assert_eq!(s.store().get_updates_count(), 1);
    let status = |s: &Session| s.store().get_library().row_data(0).unwrap().status_text.to_string();
    assert!(status(&s).starts_with("Update available"), "{}", status(&s));
    // Asked for on its page: the update is no longer offered, nor made with the rest.
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    s.click("Manage");
    s.click("Keep Kestrel at this version");
    assert!(s.store().get_held() && s.saved().shared.library[0].held);
    assert_eq!(s.store().get_updates_count(), 0);
    let installed = s.saved().shared.library[0].version.clone();
    assert_eq!(status(&s), format!("Kept at {installed}"));
    s.app.check_updates(&s.ui, false);
    assert_eq!(s.store().get_updates_count(), 0, "looking again does not bring it back");
    s.app.update_all(&s.ui);
    assert_eq!(s.saved().shared.library[0].version, installed, "updating everything leaves it where it is");
    // And offered again when the person says so.
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    s.click("Get updates for Kestrel again");
    assert!(!s.store().get_held() && !s.saved().shared.library[0].held);
    assert_eq!(s.store().get_updates_count(), 1);
}

/// Each app can update by itself or not, whatever the setting for every app says: an
/// unattended round updates only the apps that do.
#[test]
fn each_app_updates_by_itself_or_not() {
    // An AppImage on a computer that can run it as it is, which updates with nobody
    // there (an archive, or one that needs FUSE put in first, waits for the person).
    const OLD_TIDEWAVE: &str = r#"{"library":[{"id":"github:tidewave/tidewave","name":"Tidewave","author":"tidewave",
      "summary":"Music player","version":"v3.3.0","label":"AppImage · x86_64","file":"Tidewave-3.3.0-x86_64.AppImage","installed_at":1700000000}]}"#;
    // Always, with the setting off: updated with nobody asked.
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(OLD_TIDEWAVE));
    s.app.check_updates(&s.ui, false);
    let before = s.saved().shared.library[0].version.clone();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.click("Manage");
    assert!(s.has("Updates by itself") && s.has("As in Settings (off)"));
    assert_eq!(s.store().get_app_auto_update(), 0);
    s.app.update_unattended(&s.ui);
    assert_eq!(s.saved().shared.library[0].version, before, "as the setting says: off");
    s.click("Always");
    assert_eq!((s.store().get_app_auto_update(), s.saved().shared.library[0].auto_update), (1, Some(true)));
    s.app.update_unattended(&s.ui);
    assert_ne!(s.saved().shared.library[0].version, before, "updated by itself");

    // Never, with the setting then switched on: left as it is.
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(OLD_TIDEWAVE));
    s.app.check_updates(&s.ui, false);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.click("Manage");
    s.click("Never");
    assert_eq!(s.saved().shared.library[0].auto_update, Some(false));
    s.store().invoke_set_auto_update(true);
    assert!(s.has("As in Settings (on)"));
    s.app.update_unattended(&s.ui);
    assert_eq!(s.saved().shared.library[0].version, before, "it said never");
    assert_eq!(s.store().get_gate(), 0, "nothing updates by itself: nothing to offer to finish");

    // An app that never updates by itself is not "waiting for you to finish" beside
    // others that do, and a PIN stands before "Always" as before the setting itself.
    const TWO: &str = r#"{"settings":{"welcomed":true,"auto_update":true},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","label":"AppImage · x86_64","file":"Tidewave-3.3.0-x86_64.AppImage","installed_at":1700000000,"auto_update":false},
      {"id":"github:marquee-tv/marquee","name":"Marquee","version":"v999.0","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(TWO));
    s.app.check_updates(&s.ui, false);
    s.app.update_unattended(&s.ui);
    s.app.offer_to_finish(&s.ui);
    assert_eq!(s.store().get_gate(), 0, "{}", s.store().get_gate_text());
    assert_eq!(s.saved().shared.library[0].version, "v3.3.0");

    let s = start_with("linux-x64-arch", Shell::Desktop, Some(OLD_TIDEWAVE));
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.click("Manage");
    s.click("Always");
    assert_eq!(s.saved().shared.library[0].auto_update, None, "not without the PIN's say");
    assert_eq!(s.store().get_toast(), "Switch on automatic updates in Settings first.");

    // How often to look: offered in Settings, kept.
    s.store().invoke_set_check_every(3);
    assert_eq!((s.store().get_check_every(), s.saved().settings.check_every_hours), (3, Some(24)));
}

/// A download paused part-way is kept: its page and the Library's Activity offer to
/// carry it on, and carrying it on installs the app. Let go instead, nothing is installed.
#[test]
fn a_download_is_paused_resumed_or_let_go_from_its_page_and_the_library() {
    let id = "github:tidewave/tidewave";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, id);
        s.app.pause_the_next_download();
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_state(), 4, "{shell:?}: paused, not failed and not done");
        assert!(s.saved().shared.library.is_empty(), "{shell:?}");
        assert_eq!(s.store().get_toast(), "Tidewave paused", "{shell:?}");
        // Its page says Resume where it said Install.
        assert!(s.has("Resume"), "{shell:?}");
        // Carried on: installed.
        s.store().invoke_resume_install(id.into());
        assert_ne!(s.store().get_install_state(), 4, "{shell:?}");
        assert_eq!(s.saved().shared.library.len(), 1, "{shell:?}");
    }

    // In the Library's Activity, by name; and let go from there.
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, id);
    s.app.pause_the_next_download();
    s.store().invoke_install(0);
    s.store().invoke_close_details();
    s.store().set_page(2);
    assert!(s.has("Resume downloading Tidewave"), "the Activity list offers it");
    s.store().invoke_discard_paused(id.into());
    assert!(!s.has("Resume downloading Tidewave"));
    assert!(s.saved().shared.library.is_empty());
    s.app.open(&s.ui, id);
    assert_eq!(s.store().get_install_state(), 0, "its page offers Install again");

    // Resumed while another download is going: it waits its turn, and its page says so.
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, id);
    s.app.pause_the_next_download();
    s.store().invoke_install(0);
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.store().invoke_resume_install(id.into());
    assert_eq!(s.store().get_install_state(), 0);
    assert!(s.store().get_queued(), "queued behind the one that is going, not still paused");
    assert!(s.saved().shared.library.is_empty());
    s.app.hold_download(&s.ui, None);
    assert_eq!(s.saved().shared.library.len(), 1, "installed when its turn came");
}

#[test]
fn games_on_a_wishlist_join_the_favourites_once() {
    use crumpet_fetch::model::SourceKind;
    let seed = r#"{"settings":{"welcomed":true},"favourites":[{"id":"gog:7","name":"Messiah"}],
        "gog":{"user":"48628349957132247","owned":[]}}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let ids = || s.app.state().favourites.iter().map(|favourite| favourite.id.clone()).collect::<Vec<_>>();
    // GOG's wishlist, named by GOG's public listing: what is new joins the
    // favourites, last and in the wishlist's order; one already there stays as it is.
    let wished: Vec<String> = ["1207658924", "1495134320", "7"].map(String::from).to_vec();
    s.app.bring_in_wishlist(SourceKind::Gog, wished.clone());
    assert_eq!(ids(), ["gog:7", "gog:1207658924", "gog:1495134320"]);
    assert_eq!(s.store().get_toast(), "2 games from your wishlist are now in your Favourites.");
    let names: Vec<String> = s.store().get_favourites().iter().map(|card| card.name.to_string()).collect();
    assert!(names.contains(&"Lanternlight".to_string()), "{names:?}");
    // Looked at again: nothing new, nothing said.
    s.store().set_toast("".into());
    s.app.bring_in_wishlist(SourceKind::Gog, wished.clone());
    assert_eq!(s.store().get_toast(), "");
    assert_eq!(ids().len(), 3);
    // One at a time is said by its name.
    let one = crumpet_market::state::Favourite {
        id: "steam:620".into(),
        name: "Portal 2".into(),
        author: String::new(),
        summary: String::new(),
        brought: false,
        adult: false,
    };
    s.app.show_brought(&s.ui, vec![one]);
    assert_eq!(s.store().get_toast(), "Portal 2 from your wishlist is now in your Favourites.");

    // Switched off in Settings: kept so, and nothing is brought.
    assert!(s.store().get_wishlists());
    s.store().invoke_set_wishlists(false);
    assert!(!s.store().get_wishlists() && s.saved().settings.leave_wishlists);
    let s = start_with(
        "linux-x64-debian",
        Shell::Desktop,
        Some(r#"{"settings":{"welcomed":true,"leave_wishlists":true}}"#),
    );
    s.app.bring_in_wishlist(SourceKind::Gog, wished);
    assert!(s.app.state().favourites.is_empty());
}

#[test]
fn the_wishlist_switch_is_in_settings_once_signed_in() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.store().set_settings_section(4);
    assert!(!s.has("Add wishlist games to Favourites"), "nothing to bring from, signed out");
    s.click("Sign in to Steam in a browser");
    assert!(s.has("Add wishlist games to Favourites"));
}

/// Comet stands in for GOG Galaxy only where the store starts GOG games itself.
#[cfg(target_os = "linux")]
#[test]
fn the_switch_for_gog_achievements_is_in_settings_once_signed_in_on_every_layout() {
    let signed_in = r#"{"settings":{"welcomed":true},"gog":{"user":"48628349957132247","owned":[]}}"#;
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.store().set_settings_section(4);
    assert!(!s.has("Record achievements in GOG games"), "signed out of GOG, there is nothing to record to");
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(signed_in));
    s.store().set_page(3);
    s.store().set_settings_section(4);
    assert!(s.has("Record achievements in GOG games"));
    assert!(s.store().get_gog_galaxy(), "on unless switched off");
    s.store().invoke_set_gog_galaxy(false);
    assert!(!s.store().get_gog_galaxy() && s.saved().settings.leave_galaxy);
    // On a TV, a row of the settings, reached and switched with the remote.
    let s = start_with("linux-tv", Shell::Tv, Some(signed_in));
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    s.tv_down_to("Record achievements in GOG games");
    s.press(Key::Return);
    assert!(!s.store().get_gog_galaxy() && s.saved().settings.leave_galaxy);
}

/// GOG is told how long its games were played only where the store starts them.
#[cfg(target_os = "linux")]
#[test]
fn the_switch_for_telling_gog_playtime_is_in_settings_once_signed_in_on_every_layout() {
    let signed_in = r#"{"settings":{"welcomed":true},"gog":{"user":"48628349957132247","owned":[]}}"#;
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.store().set_settings_section(4);
    assert!(!s.has("Tell GOG how long you play"), "signed out of GOG, there is no one to tell");
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(signed_in));
    s.store().set_page(3);
    s.store().set_settings_section(4);
    assert!(s.has("Tell GOG how long you play"));
    assert!(s.store().get_gog_playtime(), "on unless switched off");
    // What was waiting to be told goes, unsent, when it is switched off.
    let waiting = s.dirs.config.join("gog-sessions.json");
    let session = r#"[{"user":"48628349957132247","game":1,"started":1765000000,"seconds":600}]"#;
    std::fs::write(&waiting, session).unwrap();
    s.store().invoke_set_gog_playtime(false);
    assert!(!s.store().get_gog_playtime() && s.saved().settings.leave_gog_playtime);
    assert!(!waiting.exists());
    s.store().invoke_set_gog_playtime(true);
    assert!(s.store().get_gog_playtime() && !s.saved().settings.leave_gog_playtime);
    // And when the person signs out of GOG.
    std::fs::write(&waiting, session).unwrap();
    s.app.gog_signout(&s.ui);
    assert!(!waiting.exists());
    // On a TV, a row of the settings, reached and switched with the remote.
    let s = start_with("linux-tv", Shell::Tv, Some(signed_in));
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    s.tv_down_to("Tell GOG how long you play");
    s.press(Key::Return);
    assert!(!s.store().get_gog_playtime() && s.saved().settings.leave_gog_playtime);
}

/// What the makers of the person's games posted lately is on Home, with the game it
/// is from; pressed, it opens that game's page.
#[test]
fn home_has_news_from_the_persons_apps() {
    let seed = r#"{"settings":{"welcomed":true},
        "library":[{"id":"steam:4100010","name":"Hollow Peaks","version":"1.0"}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        let rows = if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() };
        let row = rows.iter().find(|row| row.title == "News from apps you have").expect("no news");
        assert_eq!(row.look, 6);
        assert_eq!(row.note, "Written by their makers");
        // On a TV, the game's card, titled with its post.
        let card = row.apps.row_data(0).unwrap();
        assert_eq!((card.name.as_str(), card.summary.as_str()), ("Hollow Peaks", "The winter routes are open"));
        let post = s.store().get_home_news().row_data(0).unwrap();
        assert_eq!(post.title, "The winter routes are open");
        assert!(post.meta.contains("Tarn Studio"), "{}", post.meta);
        assert!(post.text.starts_with("Four new climbs"), "{}", post.text);
        // A card says how the post starts, not the whole of it: about three
        // lines' worth (a patch's whole list of fixes made cards as tall as the page).
        assert!(post.text.chars().count() <= 241, "{}", post.text);
        if shell == Shell::Desktop {
            s.activate("Hollow Peaks: The winter routes are open");
            assert_eq!(s.store().get_app().id, "steam:4100010");
            // The page opens at its News, where the whole post is.
            assert_eq!((s.store().get_opened_at(), s.store().get_opened_at_for().as_str()), (8, "steam:4100010"));
            // Any other way into a page opens it at its start.
            s.app.open(&s.ui, "steam:4100010");
            assert_eq!(s.store().get_opened_at_for(), "");
        }
        // On a TV the post itself is what the remote is on, not a tile of its game.
        if shell == Shell::Tv {
            s.tv_down_to("Hollow Peaks: The winter routes are open");
            assert_eq!(s.ui.root_element().query_descendants().match_inherits("TvNewsBanner").find_all().len(), 1);
            s.press(Key::Return);
            assert_eq!(s.store().get_app().id, "steam:4100010");
        }
    }
}

/// A post's video is watched where it can be: Steam's own clip in the store's player,
/// a YouTube video on YouTube, by its own address, never the post's.
#[test]
fn a_posts_video_plays_here_or_opens_on_youtube() {
    let seed = r#"{"settings":{"welcomed":true},
        "library":[{"id":"steam:4100010","name":"Hollow Peaks","version":"1.0"}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        s.app.open(&s.ui, "steam:4100010");
        let posts: Vec<crumpet_market::NewsRow> = s.store().get_news().iter().collect();
        let titles: Vec<&str> = posts.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(
            titles,
            ["The winter routes are open", "A look at the summit trail", "Snow that settles"],
            "newest first"
        );
        assert_eq!((posts[0].watch.as_str(), posts[0].watch_here), ("", false), "no video");
        assert_eq!(posts[1].watch, "https://www.youtube.com/watch?v=Tarn0Summit");
        assert!(!posts[1].watch_here, "only YouTube plays YouTube's");
        assert!(posts[1].text.starts_with("The new trail"), "the video's mark is not words: {}", posts[1].text);
        assert_eq!(posts[2].watch, "https://clan.akamai.steamstatic.com/images/4100010/snow.mp4");
        assert!(posts[2].watch_here, "Steam's own clip plays here");
        if shell == Shell::Desktop {
            // Watching the YouTube one opens YouTube itself.
            s.app.watch_news(&s.ui, 1);
            let opened = s.opened.lock().unwrap().last().cloned();
            assert_eq!(opened, Some(std::path::PathBuf::from("https://www.youtube.com/watch?v=Tarn0Summit")));
        }
    }
}

/// A card whose store was asked about it says how much room it takes, as the store
/// says before it is installed.
#[test]
fn a_card_says_how_much_room_the_app_takes() {
    let seed =
        r#"{"settings":{"welcomed":true},"favourites":[{"id":"flathub:io.quillpad.Quillpad","name":"Quillpad"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let row = s.store().get_sections().iter().find(|row| row.title == "Yours, not on this device").expect("no row");
    let card = row.apps.row_data(0).unwrap();
    assert_eq!(card.id, "flathub:io.quillpad.Quillpad");
    assert!(card.size.ends_with(" MB") || card.size.ends_with(" KB"), "{:?}", card.size);
}

/// Home puts forward one review of an app it shows, whole, beside what everyone who
/// rated the app thinks: never one of few stars, never one cut short.
#[test]
fn home_shows_one_review_whole() {
    // On a TV, only of what belongs on a TV (here, none of those has reviews).
    let tv = start("linux-x64-debian", Shell::Tv);
    for row in tv.store().get_tv_rows().iter().filter(|row| row.look == 7) {
        assert!(row.apps.iter().all(|card| !card.alert.starts_with("For ")), "{}", row.title);
    }
    for shell in [Shell::Desktop, Shell::Mobile] {
        // (High enough for the row to be drawn.)
        let s = start("linux-x64-debian", shell).tall();
        let review = s.store().get_home_review();
        assert!(!review.app.id.is_empty(), "{shell:?}: no review");
        // The most helpful of four stars or more, as the service gave it.
        assert_eq!((review.stars, review.title.as_str()), (5, "Exactly what I wanted"), "{shell:?}");
        assert!(review.text.ends_with("I moved everything over in an evening."), "{}", review.text);
        assert!(review.by.starts_with("Marta"), "{}", review.by);
        let row = s.store().get_sections().iter().find(|row| row.title == "What people say").expect("no row");
        assert_eq!(row.look, 7);
        assert_eq!(row.apps.row_data(0).unwrap().summary, "“Exactly what I wanted”");
        if shell == Shell::Desktop {
            s.activate(&format!("What people say: {}", review.app.name));
            assert_eq!(s.store().get_app().id, review.app.id);
        }
    }
    // Not where the person hid ratings.
    let hidden =
        start_with("linux-x64-debian", Shell::Desktop, Some(r#"{"settings":{"welcomed":true,"hide_ratings":true}}"#));
    assert!(hidden.store().get_sections().iter().all(|row| row.look != 7));
}

/// Home says how much room is left and what the person's apps take, the largest
/// first, each a way to its page (where it is removed).
#[test]
fn home_says_what_is_taking_room() {
    let folder = std::env::temp_dir().join(format!("bilby-room-ui-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (big, small) = (folder.join("Big.AppImage"), folder.join("Small.AppImage"));
    std::fs::write(&big, vec![0u8; 3 * 1024 * 1024]).unwrap();
    std::fs::write(&small, vec![0u8; 1024 * 1024]).unwrap();
    let seed = format!(
        r#"{{"settings":{{"welcomed":true}},"library":[
            {{"id":"github:small/small","name":"Small","version":"1","path":{:?},"store_managed":true}},
            {{"id":"github:big/big","name":"Big","version":"1","path":{:?},"store_managed":true}}]}}"#,
        small.to_string_lossy(),
        big.to_string_lossy()
    );
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(&seed));
        let rows = if shell == Shell::Tv { s.store().get_tv_rows() } else { s.store().get_sections() };
        let row = rows.iter().find(|row| row.title == "Room on this device").expect("no room row");
        assert_eq!(row.look, 9);
        assert!(row.note.contains(" free  ·  Your apps take 4.0 MB"), "{shell:?}: {}", row.note);
        let shown: Vec<(String, String)> =
            row.apps.iter().map(|card| (card.name.to_string(), card.size.to_string())).collect();
        assert_eq!(shown, [("Big".to_string(), "3.0 MB".to_string()), ("Small".to_string(), "1.0 MB".to_string())]);
        // What share of the whole disk each is, and what is free, as a TV's bar shows it.
        let shares: Vec<f32> = s.store().get_home_room_shares().iter().collect();
        assert_eq!(shares.len(), 2, "{shell:?}");
        assert!(shares[0] > shares[1] && shares[1] > 0.0 && shares[0] < 1.0, "{shell:?}: {shares:?}");
        let free = s.store().get_home_room_free();
        assert!((0.0..1.0).contains(&free), "{shell:?}: {free}");
        if shell == Shell::Tv {
            s.tv_down_to("Big");
            s.press(Key::RightArrow);
            assert!(s.tv_on("Small"), "along the banner, app by app");
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// What the person installed from a code host has news too: its newest release, by
/// its version, with the first of what its notes say.
#[test]
fn a_projects_newest_release_is_news_from_its_makers() {
    let seed = r#"{"settings":{"welcomed":true},
        "library":[{"id":"github:tidewave/tidewave","name":"Tidewave","version":"3.0.0"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let posts: Vec<crumpet_market::HomeNews> = s.store().get_home_news().iter().collect();
    let post = posts.iter().find(|post| post.app.id == "github:tidewave/tidewave").expect("no news of Tidewave");
    assert_eq!(post.title, "Version 3.4.0", "the tag's v is not the version's");
    assert!(!post.text.is_empty() && !post.text.contains("##"), "{}", post.text);
    // With looking for updates at the start switched off, nobody is asked for news either.
    let quiet = seed.replace(r#""welcomed":true"#, r#""welcomed":true,"skip_update_check_on_start":true"#);
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&quiet));
    assert_eq!(s.store().get_home_news().row_count(), 0);
}

#[test]
fn finding_apps_already_here_is_offered_only_where_there_are_appimages() {
    // AppImages are Linux's alone: elsewhere the button would find nothing, ever.
    for (platform, shell, offered) in [
        ("linux-x64-debian", Shell::Desktop, true),
        ("windows-x64", Shell::Desktop, false),
        ("android-arm64", Shell::Mobile, false),
    ] {
        let s = start(platform, shell);
        s.store().set_page(3);
        // In whichever section holds the updates, which differ by device.
        let found = (0..10).any(|section| {
            s.store().set_settings_section(section);
            s.has("Find apps already on this computer")
        });
        assert_eq!(found, offered, "{platform}");
    }
}

#[test]
fn what_the_command_does_to_the_library_meanwhile_is_kept_and_shown() {
    use crumpet_fetch::library::Library;
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.click("Install Debian package · x86_64");
    let file = s.state_file.parent().unwrap().parent().unwrap().join("demo-library.json");
    let listed =
        |s: &Session| -> Vec<String> { s.store().get_library().iter().map(|row| row.card.id.to_string()).collect() };
    assert_eq!(listed(&s), ["github:lumen-labs/lumen"]);

    // `crumpet-fetch install` puts something of its own in the library while the
    // store is open.
    let by_command = |id: &str| {
        let mut theirs = Library::open(&file).0;
        let app = serde_json::json!({"id": id, "name": "By command", "version": "v1"});
        theirs.record_install(serde_json::from_value(app).unwrap());
        theirs.save(&file).unwrap();
    };
    by_command("github:someone/by-command");
    // The store saves next (something was played): the command's app is still there.
    s.app.note_played(&s.ui, "github:lumen-labs/lumen", 60);
    let ids = |library: &Library| -> Vec<String> { library.library.iter().map(|app| app.id.clone()).collect() };
    assert_eq!(ids(&Library::open(&file).0), ["github:someone/by-command", "github:lumen-labs/lumen"]);
    assert_eq!(Library::open(&file).0.library[1].played, 60);
    // And the Library page has it, at the next look.
    s.app.look_at_library(&s.ui);
    assert_eq!(listed(&s), ["github:someone/by-command", "github:lumen-labs/lumen"]);

    // Nothing saved here at all: the look alone finds what the command installed,
    // and what it removed.
    by_command("github:someone/another");
    let mut theirs = Library::open(&file).0;
    theirs.remove("github:someone/by-command");
    theirs.save(&file).unwrap();
    s.app.look_at_library(&s.ui);
    assert_eq!(listed(&s), ["github:someone/another", "github:lumen-labs/lumen"]);
    // The page of an app that is open follows: installed by the command, it offers
    // to install again, and removed by it (just before the store saves something
    // of its own), to install.
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    assert_eq!(s.store().get_installed_version(), "");
    by_command("github:kestrel-sh/kestrel");
    s.app.look_at_library(&s.ui);
    assert_eq!(s.store().get_installed_version(), "v1");
    let mut theirs = Library::open(&file).0;
    theirs.remove("github:kestrel-sh/kestrel");
    theirs.save(&file).unwrap();
    s.app.note_played(&s.ui, "github:lumen-labs/lumen", 60);
    s.app.look_at_library(&s.ui);
    assert_eq!(s.store().get_installed_version(), "");
    assert!(s.saved().installed("github:kestrel-sh/kestrel").is_none());
    // Removing here does not bring it back, nor take the command's other one away.
    s.app.remove_from_library(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(ids(&Library::open(&file).0), ["github:someone/another"]);
}

/// Steam's manifest of a game, as Steam writes it: `flags` 1026 while it is coming,
/// 4 once it is all there.
fn steam_manifest(library: &std::path::Path, id: &str, name: &str, flags: u32, done: u64, of: u64) {
    let text = format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"{of}\"\n\t\"BytesDownloaded\"\t\t\"{done}\"\n}}\n"
    );
    std::fs::write(library.join(format!("appmanifest_{id}.acf")), text).unwrap();
}

/// A game handed to Steam to install: how far Steam has got is shown as it goes, in
/// the Activity list and the corner, and once Steam says it is all there it is among
/// what is installed, without a restart. Uninstalled from its page: Steam is asked,
/// and once Steam has taken it off, the store says so.
#[test]
fn a_game_steam_installs_shows_its_progress_joins_the_library_and_can_be_uninstalled() {
    let library = temp_root().join("steamapps");
    std::fs::create_dir_all(&library).unwrap();
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![library.clone()]));
    let s = start("linux-x64-arch", Shell::Desktop);
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
    // A game that costs money, Steam is here and the store is not signed in to it:
    // whether it is owned is not known, and the page says how to know.
    s.app.open(&s.ui, "steam:4100010");
    assert_eq!(s.store().get_page_sign_in(), 3);
    assert!(s.has("Already own it on Steam? Sign in to see if you can install it here."));
    // "See it in Steam" opens its page there: nothing is installed, and the Activity
    // list keeps no row for it.
    s.store().invoke_install(0);
    let opened: Vec<String> = s.opened.lock().unwrap().iter().map(|p| p.display().to_string()).collect();
    assert_eq!(opened, ["steam://store/4100010"]);
    assert_eq!(s.store().get_toast(), "Its page is open in Steam.");
    assert!(!s.store().get_activity().iter().any(|row| row.id == "steam:4100010"), "no Activity row");
    s.opened.lock().unwrap().clear();
    // Signed in, a game the account owns is installed with Steam.
    s.store().set_details_open(false);
    s.store().set_page(3);
    s.click("Sign in to Steam in a browser");
    let mut account = s.saved().shared.steam.unwrap();
    account.owned = vec![4_100_010];
    s.app.steam_signed_in(&s.ui, account);
    s.app.open(&s.ui, "steam:4100010");
    assert_eq!(s.store().get_page_sign_in(), 0, "signed in: known");
    s.store().invoke_install(0);
    let opened: Vec<String> = s.opened.lock().unwrap().iter().map(|p| p.display().to_string()).collect();
    assert!(opened.iter().any(|p| p == "steam://install/4100010"), "{opened:?} {:?}", s.store().get_toast());
    let row = |s: &Session| s.store().get_activity().iter().find(|row| row.id == "steam:4100010");
    assert_eq!(row(&s).map(|row| row.status.to_string()).as_deref(), Some("Waiting for Steam to start it…"));

    // Steam has begun: a quarter of it is here.
    steam_manifest(&library, "4100010", "Hollow Peaks", 1026, 2_000, 8_000);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    let coming = row(&s).expect("still listed while it comes");
    assert_eq!(coming.status, "Steam is downloading it  ·  25%");
    assert!((coming.progress - 0.25).abs() < 0.01);
    assert_eq!(s.store().get_corner_id(), "steam:4100010", "the corner shows it");
    assert_eq!(s.store().get_install_message(), "Steam is downloading it  ·  25%", "and its page");

    // All there.
    steam_manifest(&library, "4100010", "Hollow Peaks", 4, 8_000, 8_000);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    assert_eq!(s.store().get_toast(), "Hollow Peaks is installed");
    assert_eq!(row(&s).map(|row| row.state), Some(2), "done");
    assert_eq!(s.store().get_corner_id(), "", "the corner is free again");
    assert!(
        s.store().get_everything().iter().any(|row| row.card.id == "steam:4100010"),
        "in the library without a restart"
    );

    // Uninstalled from its page: Steam is asked, and once it is gone the store says so.
    s.app.open(&s.ui, "steam:4100010");
    s.app.remove_from_library(&s.ui, "steam:4100010");
    let opened: Vec<String> = s.opened.lock().unwrap().iter().map(|p| p.display().to_string()).collect();
    assert!(opened.iter().any(|p| p == "steam://uninstall/4100010"), "{opened:?}");
    assert_eq!(s.store().get_toast(), "Steam asks whether to uninstall Hollow Peaks");
    std::fs::remove_file(library.join("appmanifest_4100010.acf")).unwrap();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(3));
    assert_eq!(s.store().get_toast(), "Hollow Peaks is uninstalled");
    assert!(!s.store().get_everything().iter().any(|row| row.card.id == "steam:4100010"), "gone from the library");
}

/// A Windows program its own installer put on (an .msi from a project's releases) is
/// not said to be removed when it only leaves the library: where Windows Installer
/// cannot be asked to take it off, it is said to be still installed, and where.
#[test]
fn a_windows_installer_app_that_stays_installed_is_not_said_to_be_removed() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:lumen-labs/lumen","name":"Lumen",
      "version":"1.4.0","label":"Windows installer · x86_64","file":"Lumen-1.4.0-x64.msi","installed_at":1700000000}]}"#;
    let s = start_with("windows-x64", Shell::Desktop, Some(seed));
    s.app.remove_from_library(&s.ui, "github:lumen-labs/lumen");
    assert_eq!(
        s.store().get_toast(),
        "Lumen removed from your library. It is still installed: uninstall it in Windows' Settings, under Apps."
    );
}

/// What the system's tools look after leaves the library once they have taken it off, and
/// not before: where one refuses, the app is still on the device, and the library goes on
/// saying so.
#[test]
#[cfg(target_os = "linux")]
fn an_app_that_could_not_be_uninstalled_stays_in_the_library() {
    use std::os::unix::fs::PermissionsExt;
    for id in ["snap:harbor-notes", "apt:harbor"] {
        let seed = format!(
            r#"{{"settings":{{"welcomed":true}},"library":[
              {{"id":"{id}","name":"Harbor Notes","version":"1.0","installed_at":1700000000}}]}}"#
        );
        let s = start_with("linux-x64-debian+snapd", Shell::Desktop, Some(&seed));
        let answers = |code: u32| {
            std::fs::write(&s.dirs.elevate, format!("#!/bin/sh\nexit {code}\n")).unwrap();
            std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
            s.app.remove_from_library(&s.ui, id);
            s.app.state().installed(id).is_some()
        };
        assert!(answers(1), "{id} was refused");
        assert_eq!(s.store().get_toast(), "Harbor Notes could not be uninstalled.");
        // (No real apt has a "harbor" to say what else its removal would take away, so
        // for that one the way to the end is not walked here.)
        if id.starts_with("apt:") {
            continue;
        }
        assert!(!answers(0), "{id} was taken off");
        assert_eq!(s.store().get_toast(), "Harbor Notes uninstalled");
    }
}

/// An entry is not kept for ever by a tool that is not there: a snap on a computer
/// without snapd (a library brought over from another one), a winget app where winget has
/// nothing by its name, or is missing, as here. That one is not said to be gone.
#[test]
#[cfg(target_os = "linux")]
fn an_app_whose_tool_is_not_there_can_leave_the_library() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"snap:harbor-notes","name":"Harbor Notes","version":"1.0","label":"snap","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-fedora", Shell::Desktop, Some(seed));
    s.app.remove_from_library(&s.ui, "snap:harbor-notes");
    assert!(s.app.state().installed("snap:harbor-notes").is_none());
    assert_eq!(s.store().get_toast(), "Harbor Notes removed from your library");

    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"winget:Harbor.Notes","name":"Harbor Notes","version":"1.0","label":"winget package","installed_at":1700000000}]}"#;
    let s = start_with("windows-x64", Shell::Desktop, Some(seed));
    s.app.remove_from_library(&s.ui, "winget:Harbor.Notes");
    assert!(s.app.state().installed("winget:Harbor.Notes").is_none());
    assert_eq!(
        s.store().get_toast(),
        "Harbor Notes removed from your library. If it is still installed, uninstall it in Windows' Settings, under Apps."
    );
}

/// A Windows app from winget that Crumpet Market set up on Linux is its own to delete:
/// there is no winget to ask.
#[test]
#[cfg(target_os = "linux")]
fn a_winget_app_set_up_on_linux_is_deleted_by_crumpet_market() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"winget:Harbor.Notes","name":"Harbor Notes","version":"1.0","store_managed":true,
       "path":"{root}/Applications/Harbor Notes","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    let file = s.dirs.applications.join("Harbor Notes");
    std::fs::write(&file, "x").unwrap();
    s.app.remove_from_library(&s.ui, "winget:Harbor.Notes");
    assert!(s.app.state().installed("winget:Harbor.Notes").is_none());
    assert_eq!(s.store().get_toast(), "Harbor Notes uninstalled");
    assert!(!file.exists());
}

/// A game that was set up through Teacake, and a stand-in for Teacake: `answer` is what it
/// does when asked to uninstall, `list` what it says it has.
#[cfg(target_os = "linux")]
fn with_a_teacake(s: &Session, package: &str, answer: &str, list: &str) {
    use std::os::unix::fs::PermissionsExt;
    let android = s.dirs.applications.join("Android");
    std::fs::create_dir_all(android.join(package)).unwrap();
    std::fs::write(android.join(package).join("run"), "x").unwrap();
    std::fs::create_dir_all(android.join(".runner")).unwrap();
    let runner = android.join(".runner/teacake");
    let asked = android.join("asked");
    std::fs::write(
        &runner,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$2\" in\nuninstall) {answer} ;;\n*) echo '{list}' ;;\nesac\n",
            asked.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&runner, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Its engine, as Flatpak keeps it.
    let engine = s.dirs.flatpak_roots[0].join("app/io.github.Jimbambuli.ApkStarter/x86_64/teacake/active");
    std::fs::create_dir_all(engine).unwrap();
}

/// An Android app on Linux is Teacake's to take off: it is asked to, and the app stays in
/// the library, still there to be removed, where it could not.
#[test]
#[cfg(target_os = "linux")]
fn an_android_app_on_linux_is_removed_by_teacake() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"fdroid:org.example.mines","name":"Harbor Mines","version":"1.0","store_managed":true,
       "path":"{root}/Applications/Android/org.example.mines/run","installed_at":1700000000}]}"#;
    let start = |answer: &str, list: &str| {
        let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
        with_a_teacake(&s, "org.example.mines", answer, list);
        s
    };
    let has = r#"{"ok":true,"data":[{"package":"org.example.mines","engine":"apk-starter"}]}"#;
    let folder = "Android/org.example.mines";

    let s = start(r#"echo '{"ok":true,"data":{}}'"#, has);
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(s.app.state().installed("fdroid:org.example.mines").is_none());
    assert_eq!(s.store().get_toast(), "Harbor Mines uninstalled");
    assert!(!s.dirs.applications.join(folder).exists());
    let asked = std::fs::read_to_string(s.dirs.applications.join("Android/asked")).unwrap();
    assert_eq!(asked.matches("uninstall org.example.mines").count(), 1, "asked once: {asked}");

    // While an update of it is on its way it is not taken off: the update would put it back
    // without what was saved in it.
    let s = start(r#"echo '{"ok":true,"data":{}}'"#, has);
    s.app.hold_download(&s.ui, Some(("fdroid:org.example.mines".into(), "Harbor Mines".into())));
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(s.app.state().installed("fdroid:org.example.mines").is_some());
    assert_eq!(s.store().get_toast(), "Harbor Mines is being installed or updated. Remove it when that has finished.");
    assert!(!s.dirs.applications.join("Android/asked").exists(), "Teacake was not asked");
    s.app.hold_download(&s.ui, None);
    // Nor while the update is being looked up.
    s.store().set_updating_id("fdroid:org.example.mines".into());
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(!s.dirs.applications.join("Android/asked").exists(), "Teacake was not asked");
    s.store().set_updating_id("".into());
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(s.app.state().installed("fdroid:org.example.mines").is_none());

    let s = start("exit 6", has);
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(s.app.state().installed("fdroid:org.example.mines").is_some(), "it is still here");
    assert_eq!(s.store().get_toast(), "Harbor Mines could not be uninstalled.");
    assert!(s.dirs.applications.join(folder).join("run").is_file());
    // And it can be asked for another time.
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    let asked = std::fs::read_to_string(s.dirs.applications.join("Android/asked")).unwrap();
    assert_eq!(asked.matches("uninstall org.example.mines").count(), 2, "{asked}");

    // Taken out of APK Starter without Crumpet Market: what it may have left is said.
    let s = start("exit 6", r#"{"ok":true,"data":[]}"#);
    s.app.remove_from_library(&s.ui, "fdroid:org.example.mines");
    assert!(s.app.state().installed("fdroid:org.example.mines").is_none());
    assert_eq!(
        s.store().get_toast(),
        "This app had been removed from APK Starter before. What you saved in it may still be there."
    );
}

/// Removed with an update of it paused: nothing of that is left to carry on. (The made-up
/// F-Droid gives no checksums, without which nothing is fetched, so this one is from GitHub:
/// which kind it is goes by the file that starts it.)
#[test]
#[cfg(target_os = "linux")]
fn an_android_app_removed_with_its_update_paused_leaves_nothing_to_resume() {
    let id = "github:tidewave/tidewave";
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v0.0.1","store_managed":true,
       "path":"{root}/Applications/Android/org.example.lantern/run","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(seed));
    let has = r#"{"ok":true,"data":[{"package":"org.example.lantern","engine":"apk-starter"}]}"#;
    with_a_teacake(&s, "org.example.lantern", r#"echo '{"ok":true,"data":{}}'"#, has);
    s.app.open(&s.ui, id);
    assert!(s.store().get_options().row_data(0).unwrap().label.starts_with("APK"), "an update of the Android app");
    s.app.pause_the_next_download();
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 4, "{}", s.store().get_install_message());
    s.app.remove_from_library(&s.ui, id);
    assert!(s.app.state().installed(id).is_none());
    assert_eq!(s.store().get_install_state(), 0, "its page offers Install, not Resume");
    assert!(!s.has("Resume"));
}

/// What Remove will do is said before it is pressed, as it is.
#[test]
fn remove_says_what_it_does_to_each_kind_of_app() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:a/placed","name":"Placed","version":"1","file":"a.AppImage","store_managed":true},
      {"id":"github:a/unpacked","name":"Unpacked","version":"1","file":"a.tar.gz","store_managed":true,
       "path":"{root}/Applications/Unpacked/a-unpacked/run"},
      {"id":"github:a/windows","name":"Windows","version":"1","file":"a.exe","store_managed":true,
       "path":"{root}/Applications/Windows/a-windows/run"},
      {"id":"recipe:larkspur","name":"Larkspur","version":"1","package":"apt:larkspur"},
      {"id":"github:a/bundle","name":"Bundle","version":"1","flatpak":"org.example.Bundle"},
      {"id":"flathub:org.example.Paint","name":"Paint","version":"1"},
      {"id":"openstore:weather.example","name":"Weather","version":"1"},
      {"id":"github:a/known","name":"Known","version":"1","file":"a.tar.gz"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let rows = s.store().get_everything();
    let said = |id: &str| rows.iter().find(|row| row.card.id == id).expect(id).removal.to_string();
    assert_eq!(said("github:a/placed"), "This deletes the app's file from your Applications folder.");
    let whole = "This deletes the app's folder, with anything it saved in there.";
    for id in ["github:a/unpacked", "github:a/windows"] {
        assert_eq!(said(id), whole, "{id}");
        // And on its own page, beside the button.
        s.app.open(&s.ui, id);
        assert_eq!(
            (s.store().get_uninstall_note().as_str(), s.store().get_uninstall_note_more().as_str()),
            (whole, "")
        );
    }
    s.app.open(&s.ui, "github:a/placed");
    assert_eq!(s.store().get_uninstall_note(), "", "a file is a file");
    // What an earlier version was unpacked into, or its Windows, is here still: it goes too.
    // (With a Flatpak that came after it too, and with one that is only kept in the library.)
    for id in ["github:a/placed", "github:a/bundle", "github:a/known"] {
        let windows = crumpet_fetch_install::winrun::folder_for_app(&s.dirs, id, None);
        let unpacked = s.dirs.applications.join("Unpacked").join(windows.file_name().unwrap());
        for folder in [windows, unpacked] {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("run"), "").unwrap();
            s.app.open(&s.ui, id);
            assert_eq!(s.store().get_uninstall_note(), whole, "{id}, {}", folder.display());
            std::fs::remove_dir_all(&folder).unwrap();
        }
    }
    assert_eq!(
        said("recipe:larkspur"),
        "This uninstalls it, with the settings it keeps on the system. Your own files stay."
    );
    for id in ["github:a/bundle", "flathub:org.example.Paint", "openstore:weather.example"] {
        assert_eq!(said(id), "This uninstalls it from this device.", "{id}");
    }
    assert!(said("github:a/known").starts_with("This only forgets the app here."));
}

/// An update of a game from GOG can leave saves in a folder beside it, and says where. That one
/// goes with the game too, so it is named before, in the library and on the game's page.
#[test]
fn removing_a_game_says_where_else_its_saves_are() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"gog:7","name":"Tidewater","version":"1","file":"tidewater_1.sh","store_managed":true,
       "path":"{root}/Applications/GOG/7/start.sh"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let said = || {
        s.app.refresh(&s.ui);
        s.app.open(&s.ui, "gog:7");
        let row = s.store().get_everything().iter().find(|row| row.card.id == "gog:7").unwrap();
        assert_eq!(s.store().get_uninstall_note(), row.removal);
        row.removal.to_string()
    };
    let game = s.dirs.applications.join("GOG").join("7");
    std::fs::create_dir_all(&game).unwrap();
    let plain = "Saved games and settings in the game's own folder are removed with it.";
    assert_eq!(said(), plain);
    let aside = game.with_extension("kept-1");
    std::fs::create_dir_all(&aside).unwrap();
    assert_eq!(said(), format!("{plain} So is what is left in {}.", aside.display()));
}

/// While a game is installed or updated it is not taken off, nor out of the library: also where
/// another Crumpet app is at it, which has the turn at its folder.
#[test]
fn a_game_that_is_being_updated_is_not_removed() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"gog:7","name":"Tidewater","version":"1","file":"tidewater_1.sh","store_managed":true,
       "path":"{root}/Applications/GOG/7/start.sh"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let game = s.dirs.applications.join("GOG").join("7");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("start.sh"), "").unwrap();
    std::fs::write(game.join("save.dat"), "forty hours").unwrap();
    let refused = || {
        s.app.remove_from_library(&s.ui, "gog:7");
        assert_eq!(s.store().get_toast(), "Tidewater is being installed or updated. Remove it when that has finished.");
        assert!(s.app.state().installed("gog:7").is_some() && game.join("save.dat").is_file());
        s.store().set_toast("".into());
    };
    let theirs = crumpet_fetch::turn::Turn::now(&game).unwrap();
    refused();
    drop(theirs);
    s.store().set_updating_id("gog:7".into());
    refused();
    s.store().set_updating_id("".into());
    s.app.remove_from_library(&s.ui, "gog:7");
    assert_eq!(s.store().get_toast(), "Tidewater uninstalled");
    assert!(s.app.state().installed("gog:7").is_none() && !game.exists());
}

/// Not all of what is here is looked at, so it is not all said to be up to date; and where
/// there is nothing to look at, a press on the button is answered all the same.
#[test]
fn a_library_with_a_game_nobody_updates_is_not_called_up_to_date() {
    let entry = |id: &str, name: &str, version: &str| serde_json::json!({ "id": id, "name": name, "version": version });
    let tide = entry("amazon:tide-1", "Tidewater Lanterns", "latest");
    let seeded = |library: serde_json::Value| {
        let seed = serde_json::json!({ "settings": { "welcomed": true }, "library": library }).to_string();
        let s = start_with("windows-x64", Shell::Desktop, Some(&seed));
        s.store().set_page(2);
        s.app.check_updates(&s.ui, true);
        s
    };
    let s = seeded(serde_json::json!([tide]));
    assert_eq!(s.store().get_toast(), "There is nothing to check for updates.");
    assert_eq!(s.store().get_last_checked(), "");
    let current = entry("github:tidewave/tidewave", "Tidewave", "v99.0.0");
    let s = seeded(serde_json::json!([tide, current]));
    assert_eq!(
        (s.store().get_toast().as_str(), s.store().get_last_checked().as_str()),
        ("No updates found", "just now")
    );
    assert!(s.has("No updates found") && !s.has("Everything is up to date"));
    let s = seeded(serde_json::json!([current]));
    assert_eq!(s.store().get_toast(), "Everything is up to date");
}

/// Google Play's own pages are not read, so its well-known apps have their pictures from the
/// same software on Flathub or from their makers' websites. The rest show their initials.
#[test]
fn an_app_on_google_play_has_its_icon_from_its_makers() {
    let seed = r#"{"settings":{"welcomed":true},"favourites":[
        {"id":"play:org.mozilla.firefox","name":"Firefox"},{"id":"play:com.netflix.mediaclient","name":"Netflix"},
        {"id":"play:org.nowhere.nothing","name":"Nothing"}]}"#;
    let s = start_with("android-arm64", Shell::Mobile, Some(seed));
    let has_icon = |id: &str| {
        let row = s.store().get_favourites().iter().find(|card| card.id == id).expect("in the list");
        row.icon.size().width > 0
    };
    assert!(has_icon("play:org.mozilla.firefox"), "from Flathub");
    assert!(has_icon("play:com.netflix.mediaclient"), "from its website");
    assert!(!has_icon("play:org.nowhere.nothing"));
}

/// A website learns that its picture was fetched, so it is asked for one of these apps only
/// once the app's row has been in view, as for a web app.
#[test]
fn a_website_is_not_asked_for_an_app_in_a_row_nobody_has_seen() {
    let s = start("android-arm64", Shell::Mobile);
    s.store().set_page(1);
    let card = |id: &str| AppCard { id: id.into(), name: id.into(), ..Default::default() };
    let section = crumpet_market::Section {
        title: "Far down".into(),
        apps: slint::ModelRc::new(slint::VecModel::from(vec![
            card("play:com.netflix.mediaclient"),
            card("play:org.mozilla.firefox"),
        ])),
        ..Default::default()
    };
    s.store().set_sections(slint::ModelRc::new(slint::VecModel::from(vec![section])));
    let has_icon =
        |at: usize| s.store().get_sections().row_data(0).unwrap().apps.row_data(at).unwrap().icon.size().width > 0;
    s.app.load_pictures(&s.ui);
    assert!(!has_icon(0), "netflix.com was asked");
    assert!(has_icon(1), "Flathub is asked for any");
    s.store().invoke_row_seen("Far down".into());
    assert!(has_icon(0));
}

/// An Android app on a Linux takes what was saved in it with it, whichever source it is from.
#[test]
#[cfg(target_os = "linux")]
fn remove_says_that_what_was_saved_in_an_android_app_goes_too() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"fdroid:org.example.mines","name":"Mines","version":"1","store_managed":true,
       "path":"{root}/Applications/Android/org.example.mines/run"},
      {"id":"github:a/lamp","name":"Lamp","version":"1","store_managed":true,
       "path":"{root}/Applications/Android/org.example.lamp/run"}]}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    let rows = s.store().get_everything();
    for id in ["fdroid:org.example.mines", "github:a/lamp"] {
        let row = rows.iter().find(|row| row.card.id == id).expect(id);
        assert_eq!(row.removal, "This uninstalls it from this device, with everything you saved in it.", "{id}");
    }
}

/// Its own page says so too, beside Uninstall and before it is pressed. There is no more to
/// tell, so no "More info"; and an app that takes nothing with it says nothing.
#[test]
#[cfg(target_os = "linux")]
fn the_page_of_an_android_app_says_that_what_was_saved_in_it_goes_too() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","store_managed":true,
       "path":"{root}/Applications/PLACE/run","installed_at":1700000000}]}"#;
    let says = "This uninstalls it from this device, with everything you saved in it.";
    for (place, takes) in [("Android/org.example.tidewave", true), ("Tidewave", false)] {
        for shell in [Shell::Desktop, Shell::Mobile] {
            let s = start_with("linux-x64-arch+android", shell, Some(&seed.replace("PLACE", place)));
            s.app.open(&s.ui, "github:tidewave/tidewave");
            // (Tall enough for all of it: what is scrolled out of view is not found.)
            s.ui.window()
                .set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 412.0 } else { 1280.0 }, 4000.0));
            s.click("Manage");
            assert!(s.has("Uninstall Tidewave"), "{shell:?}, {place}");
            assert_eq!(s.has(says), takes, "{shell:?}, {place}");
            assert!(!s.has("More info"), "{shell:?}, {place}");
        }
    }
}

/// An Android app that a version for Linux took the place of goes with that one, and what was
/// saved in it too. The Library and the page say so, and still what the package takes: they do
/// not say that what was saved in the version for Linux goes.
#[test]
#[cfg(target_os = "linux")]
fn what_an_android_app_that_was_replaced_takes_with_it_is_said_of_the_one_that_replaced_it() {
    let too = "The Android version it replaced will be removed, with everything you saved in that one.";
    let kinds = [
        (
            r#""package":"apt:tidewave""#,
            "This uninstalls it, with the settings it keeps on the system. Your own files stay. ",
            "This also removes its system settings. ",
        ),
        (
            r#""store_managed":true,"path":"{root}/Applications/Tidewave.AppImage""#,
            "This deletes the app's file from your Applications folder. ",
            "",
        ),
    ];
    for (by, row, page) in kinds {
        let seed = r#"{"settings":{"welcomed":true},"library":[
          {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0",BY,
           "left_behind":["{root}/Applications/Android/org.example.tidewave/run"]}]}"#;
        let s = start_with("linux-x64-debian+android", Shell::Desktop, Some(&seed.replace("BY", by)));
        let said = s.store().get_everything().iter().next().unwrap().removal;
        assert_eq!(said, format!("{row}{too}"));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        s.click("Manage");
        assert!(s.has(&format!("{page}{too}")), "{by}");
        assert_eq!(s.has("More info"), by.contains("apt:"), "{by}");
        // On a TV the reason, which is of the package, comes before the Android version.
        let whole = s.store().get_uninstall_note_whole();
        assert!(whole.starts_with(page) && whole.ends_with(too), "{whole}");
        assert_eq!(whole.contains("Your own files stay. The Android version"), by.contains("apt:"), "{whole}");
    }
}

/// Its page, open meanwhile, goes by what is here: once the Android app is removed, the version
/// for Linux can be had again. With Android apps switched off, the app itself cannot.
#[test]
#[cfg(target_os = "linux")]
fn the_page_of_an_android_app_that_was_removed_offers_what_can_be_had_now() {
    let id = "github:tidewave/tidewave";
    let seed = r#"{"settings":{"welcomed":true,"show_android_apps":ON},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","store_managed":true,"label":"APK · x86_64",
       "path":"{root}/Applications/Android/org.example.tidewave/run","installed_at":1700000000}]}"#;
    let has = r#"{"ok":true,"data":[{"package":"org.example.tidewave","engine":"apk-starter"}]}"#;
    for on in [true, false] {
        let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(&seed.replace("ON", &on.to_string())));
        with_a_teacake(&s, "org.example.tidewave", r#"echo '{"ok":true,"data":{}}'"#, has);
        s.app.open(&s.ui, id);
        let android = |s: &Session| -> Vec<bool> {
            s.store().get_options().iter().map(|option| option.label.starts_with("APK")).collect()
        };
        assert!(android(&s).iter().all(|android| *android));
        s.app.remove_from_library(&s.ui, id);
        assert_eq!(s.store().get_toast(), "Tidewave uninstalled");
        assert!(!android(&s)[0], "the version for Linux leads");
        assert_eq!(android(&s).contains(&true), on);
    }
}

/// The same the other way round, where the version made for Linux was a package.
#[test]
#[cfg(target_os = "linux")]
fn the_page_of_a_package_that_was_removed_offers_the_android_app_again() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","package":"apt:tidewave"}]}"#;
    let s = start_with("linux-x64-debian+android", Shell::Desktop, Some(seed));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let android = || s.store().get_options().iter().any(|option| option.label.starts_with("APK"));
    assert!(s.store().get_options().row_count() > 0 && !android());
    s.app.remove_from_library(&s.ui, "github:tidewave/tidewave");
    assert_eq!(s.store().get_toast(), "Tidewave uninstalled");
    assert!(android());
}

/// A project's Android app was here, and its page was seen. Once it is removed, the project is
/// known by what it leads with again, which is made for Linux.
#[test]
#[cfg(target_os = "linux")]
fn a_project_is_not_called_android_once_its_android_app_is_removed() {
    use crumpet_fetch::model::{AppId, AppSummary};
    const COUCHPLAY: &str = "github:couchplay/couchplay";
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:couchplay/couchplay","name":"Couchplay","version":"v6.0.0","store_managed":true,"label":"APK · Universal",
       "path":"{root}/Applications/Android/org.example.couchplay/run","installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-arch+android", Shell::Desktop, Some(seed));
    let has = r#"{"ok":true,"data":[{"package":"org.example.couchplay","engine":"apk-starter"}]}"#;
    with_a_teacake(&s, "org.example.couchplay", r#"echo '{"ok":true,"data":{}}'"#, has);
    // (Two that no other test opens: what is known to be one app is known to the whole run.)
    let app = |id: &str, name: &str| {
        let mut app = AppSummary::new(AppId::parse(id).unwrap(), name);
        app.homepage = format!(
            "https://{}.{}/{}",
            app.id.source.prefix(),
            if id.starts_with("github") { "com" } else { "org" },
            app.id.key
        );
        app
    };
    let (couchplay, other) = (app(COUCHPLAY, "Couchplay"), app("codeberg:fernleaf/fernleaf", "Fernleaf"));
    let mut entry = AppSummary::new(AppId::parse("brew:couchplay").unwrap(), "Couchplay");
    entry.homepage = other.homepage.clone();
    entry.links = vec![("source", couchplay.homepage.clone())];
    crumpet_fetch::merge::remember([&couchplay, &other, &entry]);
    let called_android = || {
        let tabs = s.store().get_source_tabs();
        let tab = tabs.iter().find(|tab| tab.id == COUCHPLAY).expect("a tab of its own");
        tab.why.contains("Android version, through Teacake")
    };
    s.app.open(&s.ui, COUCHPLAY);
    assert!(s.store().get_options().iter().all(|option| option.label.starts_with("APK")));
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    s.app.remove_from_library(&s.ui, COUCHPLAY);
    s.store().invoke_switch_source("codeberg:fernleaf/fernleaf".into());
    assert!(!called_android());
}

/// A version for Linux that took an Android app's place goes together with that app. Where
/// Teacake cannot remove that one now, both stay, and so does the way to remove them.
#[test]
#[cfg(target_os = "linux")]
fn an_android_app_that_a_linux_version_replaced_is_not_forgotten() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:a/mines","name":"Harbor Mines","version":"2.0","store_managed":true,
       "path":"{root}/Applications/mines.AppImage","file":"mines.AppImage",
       "left_behind":["{root}/Applications/Android/org.example.mines/run"]}]}"#;
    let has = r#"{"ok":true,"data":[{"package":"org.example.mines","engine":"apk-starter"}]}"#;
    let left = |answer: &str| {
        let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
        with_a_teacake(&s, "org.example.mines", answer, has);
        std::fs::write(s.dirs.applications.join("mines.AppImage"), "x").unwrap();
        s.app.remove_from_library(&s.ui, "github:a/mines");
        let on_disk = |name: &str| s.dirs.applications.join(name).exists();
        (
            s.app.state().installed("github:a/mines").is_some(),
            on_disk("mines.AppImage"),
            on_disk("Android/org.example.mines/run"),
            s.store().get_toast().to_string(),
        )
    };
    let failed = r#"echo '{"ok":false,"error":{"kind":"engine_start","message":"it did not start"}}'; exit 1"#;
    assert_eq!(left(failed), (true, true, true, "Harbor Mines could not be uninstalled.".to_string()));
    let went = left(r#"echo '{"ok":true,"data":{}}'"#);
    assert_eq!(went, (false, false, false, "Harbor Mines uninstalled".to_string()));
}

/// The same where the version for Linux is a package, or a Flatpak, which something else
/// removes: Teacake is asked first, and that one only once the Android app is gone.
#[test]
#[cfg(target_os = "linux")]
fn an_android_app_that_a_package_replaced_goes_before_the_package() {
    let has = r#"{"ok":true,"data":[{"package":"org.example.mines","engine":"apk-starter"}]}"#;
    let failed = r#"echo '{"ok":false,"error":{"kind":"engine_start","message":"it did not start"}}'; exit 1"#;
    let removed = r#"echo '{"ok":true,"data":{}}'"#;
    for by in [r#""package":"apt:harbor-mines""#, r#""flatpak":"org.example.Mines""#] {
        let seed = r#"{"settings":{"welcomed":true},"library":[
          {"id":"github:a/mines","name":"Harbor Mines","version":"2.0",BY,
           "left_behind":["{root}/Applications/Android/org.example.mines/run"]}]}"#;
        let s = start_with("linux-x64-debian", Shell::Desktop, Some(&seed.replace("BY", by)));
        let run = s.dirs.applications.join("Android/org.example.mines/run");
        with_a_teacake(&s, "org.example.mines", failed, has);
        s.app.remove_from_library(&s.ui, "github:a/mines");
        assert_eq!(s.store().get_toast(), "Harbor Mines could not be uninstalled.", "{by}");
        assert!(run.is_file() && s.app.state().installed("github:a/mines").is_some(), "{by}");
        with_a_teacake(&s, "org.example.mines", removed, has);
        s.app.remove_from_library(&s.ui, "github:a/mines");
        // (Whether the other went is that one's to say, as for any other.)
        assert!(!run.exists(), "{by}");
        assert!(s.app.state().installed("github:a/mines").is_none_or(|entry| entry.left_behind.is_empty()), "{by}");
        assert_ne!(s.store().get_toast(), "Harbor Mines could not be uninstalled.", "{by}");
    }
}

/// A game that closed with an error right after it was opened was not played: the page says
/// why, and when it was last played is what it was.
#[test]
fn a_game_that_closed_at_once_was_not_played() {
    let seed = r#"{"library":[{"id":"gog:1207658924","name":"Starfall Tactics","version":"1","played":7200,"last_played":1700000000}]}"#;
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        s.app.open(&s.ui, "gog:1207658924");
        let kept = || s.saved().shared.installed("gog:1207658924").map(|app| (app.played, app.last_played)).unwrap();
        let open = || {
            s.app.opens("gog:1207658924");
            s.app.note_played(&s.ui, "gog:1207658924", 0);
            assert!(kept().1 > 1_700_000_000, "{shell:?}: opened just now");
        };
        open();
        s.app.closed_soon(&s.ui, "gog:1207658924");
        assert_eq!(kept(), (7200, 1_700_000_000), "{shell:?}");
        let said = s.store().get_toast();
        assert_eq!(said, "Starfall Tactics closed soon after it started, with an error.", "{shell:?}");
        // Opened twice, as somebody does who sees nothing come: not before both are gone.
        open();
        open();
        s.app.closed_soon(&s.ui, "gog:1207658924");
        assert!(kept().1 > 1_700_000_000, "{shell:?}: the other may be running");
        s.app.closed_soon(&s.ui, "gog:1207658924");
        assert_eq!(kept(), (7200, 1_700_000_000), "{shell:?}");
        // One that never got as far as opening leaves nothing behind for the next.
        s.app.opens("gog:1207658924");
        s.app.came_to_nothing(&s.ui, "gog:1207658924");
        open();
        s.app.closed_soon(&s.ui, "GOG:1207658924");
        assert_eq!(kept(), (7200, 1_700_000_000), "{shell:?}");
    }
}

/// Settings with this many games on an Epic account, and what else they hold.
fn epic_games(many: usize, more: &str) -> String {
    let game = |n| {
        format!(r#"{{"namespace":"ns{n:02}","title":"Game {n:02}","picture":"https://cdn1.epicgames.com/{n}.png"}}"#)
    };
    let owned: Vec<String> = (0..many).map(game).collect();
    format!(
        r#"{{"settings":{{"welcomed":true,"reduce_motion":true}},{more}"epic":{{"name":"Ada","owned":[{}]}}}}"#,
        owned.join(",")
    )
}

/// One store with many games is not all there is in the row: the others have their turn.
#[test]
fn yours_on_home_is_not_from_one_store_alone() {
    let more = r#""favourites":[{"id":"github:lumen-labs/lumen","name":"Lumen"}],"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&epic_games(30, more)));
    let rows = s.store().get_sections();
    let row = rows.iter().find(|row| row.title == "Yours, not on this device").expect("no row of them");
    let ids: Vec<String> = row.apps.iter().map(|card| card.id.to_string()).collect();
    assert_eq!(ids[..3], ["epic:ns00", "github:lumen-labs/lumen", "epic:ns01"], "{ids:?}");
}

/// Something installed puts a row above the others, and another list comes to stand where the
/// remote is: that one's pictures are wanted from there on.
#[test]
fn a_list_that_comes_to_stand_under_the_remote_says_where_it_is() {
    let s = start_with("linux-tv", Shell::Tv, Some(&epic_games(60, "")));
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    s.store().set_page(2);
    settle();
    let rows = s.store().get_tv_library_rows();
    let row = rows.iter().position(|row| row.title == "Yours on Epic").unwrap();
    for _ in 0..=row {
        s.press(Key::DownArrow);
    }
    for _ in 0..25 {
        s.press(Key::RightArrow);
    }
    settle();
    let mut other = rows.row_data(row).unwrap();
    other.title = "Another list".into();
    rows.set_row_data(row, other);
    settle();
    let near = s.app.near_tiles_for_tests().get("Another list").copied();
    assert!(near.is_some_and(|at| at > 15), "{near:?}");
}

/// An account can own a thousand games. The Library fetches pictures for the first of them, and
/// on a TV for those the remote comes near; a list opened in full has them all.
#[test]
fn only_the_owned_games_near_the_person_have_their_pictures_fetched() {
    let seed = epic_games(90, "");
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    let s = start_with("linux-tv", Shell::Tv, Some(&seed));
    assert_eq!(s.store().get_owned_epic().row_count(), 90);
    s.app.load_pictures(&s.ui);
    let asked = |s: &Session, n: usize| s.app.asked_for_picture(&format!("epic:ns{n:02}"));
    assert!(asked(&s, 0) && asked(&s, 11), "the first have theirs");
    assert!(!asked(&s, 40) && !asked(&s, 89), "one far away was fetched");
    // Along the row with the remote.
    s.store().set_page(2);
    settle();
    let row = s.store().get_tv_library_rows().iter().position(|row| row.title == "Yours on Epic").unwrap();
    s.press(Key::DownArrow);
    for _ in 0..row {
        s.press(Key::DownArrow);
    }
    for _ in 0..25 {
        s.press(Key::RightArrow);
    }
    settle();
    assert!(asked(&s, 25) && asked(&s, 30), "the remote is there: {:?}", s.focused());
    assert!(!asked(&s, 89), "one far away was fetched");

    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&seed));
    s.app.load_pictures(&s.ui);
    s.store().set_page(2);
    settle();
    assert!(asked(&s, 0) && !asked(&s, 40));
    s.click("Show all of your Epic games");
    settle();
    // (As many as are fetched at once, and the rest as those arrive.)
    for _ in 0..8 {
        s.app.load_pictures(&s.ui);
    }
    assert!(asked(&s, 40) && asked(&s, 89), "shown in full, each has its own");
}
