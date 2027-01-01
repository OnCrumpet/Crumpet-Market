//! The TV layout, driven by a remote.

use super::remote::{settle, tv};
use super::*;

#[test]
fn moving_to_another_row_after_scrolling_along_one_starts_at_its_beginning() {
    // (Without what the shops give away, whose banner is between the rows of cards.)
    let seed = no_tips().replace(r#""welcomed":true"#, r#""welcomed":true,"disabled_sources":["epic","steam"]"#);
    let s = start_with("linux-tv", Shell::Tv, Some(&seed));
    let rows = s.store().get_tv_rows();
    // A long row with a row of cards above it (not today's picks, which are a banner).
    let long = (2..rows.row_count())
        .find(|r| {
            let above = rows.row_data(r - 1).unwrap();
            rows.row_data(*r).unwrap().apps.row_count() > 5 && above.apps.row_count() > 1 && above.look == 0
        })
        .unwrap_or_else(|| {
            let sizes: Vec<(String, usize)> =
                rows.iter().map(|row| (row.title.to_string(), row.apps.row_count())).collect();
            panic!("a long row with another above it: {sizes:?}")
        });
    // (The remote starts on today's picks, above the first row of cards.)
    for _ in 0..long {
        s.press(Key::DownArrow);
    }
    let first_above = rows.row_data(long - 1).unwrap().apps.row_data(0).unwrap().id;
    let second_above = rows.row_data(long - 1).unwrap().apps.row_data(1).unwrap().id;
    // One step along, nothing has scrolled: up is the app straight above.
    s.press(Key::RightArrow);
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, second_above);
    s.press(Key::Escape);
    s.press(Key::DownArrow);
    // Far along the row, it has scrolled: the row above is entered at its first app.
    for _ in 0..4 {
        s.press(Key::RightArrow);
    }
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, first_above);
}

#[test]
fn tv_is_driven_entirely_by_the_remote() {
    let s = start_with("android-tv", Shell::Tv, Some(&no_tips()));
    assert_eq!(s.ui.get_effective(), Shell::Tv);
    let rows = s.store().get_tv_rows();
    // Today's picks are above the first row, where the remote starts.
    assert_eq!(rows.row_data(0).unwrap().title, "Today’s picks");
    assert_eq!(rows.row_data(1).unwrap().title, "Made for TV");
    let second = rows.row_data(1).unwrap().apps.row_data(1).unwrap();

    // Down off the picks, Right, OK: open the second app in the first row.
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_app().id, second.id);

    // OK installs the focused (best) option. Only Android itself installs an APK, and
    // this test runs on a computer acting the TV: the interface says so instead of
    // pretending.
    s.press(Key::Return);
    assert_eq!(s.store().get_install_state(), 3);
    assert!(s.store().get_install_message().contains("Only Android itself can install it"));

    // Back returns to the grid; Down and OK opens the first app of the next row.
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
    s.press(Key::LeftArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    let first_of_next = rows.row_data(2).unwrap().apps.row_data(0).unwrap();
    assert_eq!(s.store().get_app().id, first_of_next.id);
}

#[test]
fn the_top_bar_is_reachable_from_an_app_page_on_a_tv() {
    let s = start("linux-tv", Shell::Tv);
    // (Not the first on Home, which changes by the day: above a game's buttons are its tags.)
    let open = || s.store().invoke_open("github:relay-app/relay".into());
    open();
    assert_eq!(s.store().get_app_tags().row_count(), 0);
    assert!(s.store().get_details_open());
    // Up from the page's buttons is the top bar; Down is the page again, still open,
    // and OK there is the page's own button, not the bar's.
    // (By way of the app's sources, where it has more than one: what one search finds to be the
    // same app holds for the whole program, and other tests search beside this one.)
    s.tv_up_to("Home");
    s.press(Key::DownArrow);
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_page(), 0);
    // Up, along to Library, OK: the app's page is put away and the library is shown.
    s.tv_up_to("Home");
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(!s.store().get_details_open());
    assert_eq!(s.store().get_page(), 2);
    // And Home from an app's page, the same way.
    open();
    assert!(s.store().get_details_open());
    s.tv_up_to("Library");
    s.press(Key::LeftArrow);
    s.press(Key::Return);
    assert!(!s.store().get_details_open());
    assert_eq!(s.store().get_page(), 0);
    // Back in the bar, on an app's page, is the page again; Back again closes it.
    open();
    assert!(s.store().get_details_open());
    s.tv_up_to("Home");
    s.press(Key::Escape);
    assert!(s.store().get_details_open());
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
}

#[test]
fn tv_focus_survives_rows_changing_under_it() {
    let s = start("android-tv", Shell::Tv);
    // Move to the last row and its last tile, then make the grid shorter by searching
    // for something with a single result row in front.
    for _ in 0..6 {
        s.press(Key::DownArrow);
    }
    for _ in 0..6 {
        s.press(Key::RightArrow);
    }
    s.app.search(&s.ui, "play");
    // Whatever is focused now must be a real app: OK opens it.
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    let landed = s.store().get_app().id;
    assert!(landed.starts_with("github:") || landed.starts_with("web:"), "focus landed on {landed:?}");
    assert!(s.store().get_details_error().is_empty());
}

#[test]
fn the_tv_has_a_library_page_and_a_home_that_is_the_store() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:marquee-tv/marquee","name":"Marquee","version":"v20.0"},
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.4.0"}]}"#;
    let s = start_with("android-tv", Shell::Tv, Some(seed));
    // Home is the store: what is installed is not what it leads with.
    let home: Vec<String> = s.store().get_tv_rows().iter().map(|row| row.title.to_string()).collect();
    assert_eq!(home[..2], ["Today’s picks", "Made for TV"], "{home:?}");
    assert!(!home.iter().any(|t| t == "Developer tools"), "nobody writes code from the sofa: {home:?}");

    s.app.check_updates(&s.ui, false);
    assert_eq!(s.store().get_toast(), "", "a start-up check stays quiet");
    let library: Vec<String> = s.store().get_tv_library_rows().iter().map(|row| row.title.to_string()).collect();
    assert_eq!(library, ["This TV", "Updates available", "Installed"], "the device and the store itself come first");
    assert!(s.has("Library  ·  1 update"), "the top bar says an update is waiting");

    // With the remote, from today's picks: Up to search, Up to the tabs, Right to
    // Library, OK.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 2);
    // One app has an update: "Update apps" is there for it, with nothing else waiting.
    assert!(s.has("Update apps") && s.has("Check again") && !s.has("Update all"));
    // It opens on its rows, not on a button one OK would start an update with: Up
    // reaches the buttons; from there Down goes to the device's own row, Down again
    // to the apps, OK opens the first.
    assert!(!s.tv_on("Update apps"));
    s.press(Key::UpArrow);
    assert!(s.tv_on("Update apps"));
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_app().id, "github:marquee-tv/marquee", "the app with an update comes first");

    // Back closes the app, Back again goes up to the bar, and Back from there goes Home.
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());
    assert_eq!(s.store().get_page(), 2);
    s.press(Key::Escape);
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
}

#[test]
fn the_tv_app_page_has_one_main_button_and_the_rest_a_step_away() {
    let s = start_with("android-tv", Shell::Tv, Some(&no_tips()));
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.store().invoke_open("github:marquee-tv/marquee".into());
    let id = s.store().get_app().id.to_string();
    assert_eq!(id, "github:marquee-tv/marquee");
    assert_eq!(s.store().get_screenshots().row_count(), 3, "the page has pictures to show");

    // Favourite is at the end of the tabs' line: Down to the tabs, Right past the
    // last of them, and OK stars the app without leaving the page.
    s.press(Key::DownArrow);
    for _ in 0..8 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert!(s.store().get_is_favourite());
    assert!(s.store().get_details_open());
    assert_eq!(s.store().get_install_state(), 0, "nothing was installed by starring");

    // The files are under their tab: Down goes in, Down again is the second file, OK
    // takes it.
    s.activate("Files and versions");
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_install_index(), 1, "the second file, not the recommended one");

    // Back goes up to the tabs first, and only then leaves the page.
    s.press(Key::Escape);
    assert!(s.store().get_details_open());
    s.press(Key::Escape);
    assert!(!s.store().get_details_open());

    // Opening another app starts on its main button again: OK goes straight to installing.
    // (The app just starred is now in a row of the person's own, where the remote
    // comes back to it; the row under it has others.)
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_ne!(s.store().get_app().id, id);
    s.press(Key::Return);
    assert_eq!(s.store().get_install_index(), 0);
}

#[test]
fn on_a_linux_tv_a_website_is_added_and_opened_like_an_app() {
    let s = start("linux-tv", Shell::Tv);
    let rows = s.store().get_tv_rows();
    let websites = rows.iter().find(|r| r.title == "Web apps").expect("a Web apps row on a Linux TV");
    assert!(websites.apps.iter().any(|a| a.id == "web:lichess.org"));

    // The site's picture, as the store keeps it once it has been fetched.
    std::fs::create_dir_all(s.dirs.cache.join("icons")).unwrap();
    std::fs::write(s.dirs.cache.join("icons").join("app-web-lichess-org.png"), b"\x89PNG stand-in").unwrap();
    // Without Crumpet Browser the page says the store will fetch it, and adding the site does:
    // nobody is sent to install it themselves.
    s.app.open(&s.ui, "web:lichess.org");
    assert_eq!(s.store().get_app().name, "Lichess");
    assert!(
        s.store().get_warning().contains("Crumpet Market installs it along with this"),
        "{}",
        s.store().get_warning()
    );
    s.press(Key::Return);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert!(s.store().get_install_message().contains("Crumpet Browser was installed for it"));
    let browser = s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage");
    assert!(browser.is_file(), "Crumpet Browser was fetched and placed");
    let library: Vec<String> = s.saved().shared.library.iter().map(|a| a.id.clone()).collect();
    assert_eq!(library, ["web:lichess.org", "github:OnCrumpet/Crumpet-Browser"], "both are in the library");
    assert!(s.dirs.menu.join("crumpet-github-oncrumpet-crumpet-browser.desktop").exists());

    // With Crumpet Browser there the page has nothing to warn about, and nothing more is fetched.
    s.app.remove_from_library(&s.ui, "web:lichess.org");
    s.app.open(&s.ui, "web:lichess.org");
    assert_eq!(s.store().get_warning(), "");
    s.press(Key::Return);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert!(!s.store().get_install_message().contains("Crumpet Browser was installed"));
    assert_eq!(s.saved().shared.library[0].id, "web:lichess.org");
    let entry = std::fs::read_to_string(s.dirs.menu.join("crumpet-web-lichess-org.desktop")).unwrap();
    assert!(entry.contains("Name=Lichess\n"), "{entry}");
    assert!(entry.contains("Crumpet-Browser-x86_64.AppImage\" \"--url=https://lichess.org/\"\n"), "{entry}");
    // It carries the site's own picture, so the TV's list does not show a blank tile
    // or Crumpet Browser's picture for every website.
    assert!(entry.contains("\nIcon=") && entry.contains("app-web-lichess-org"), "{entry}");

    // The same button now opens it: Crumpet Browser is started on the site's address.
    assert!(s.store().get_can_open());
    s.press(Key::Return);
    assert_eq!(s.web_opened.lock().unwrap().as_slice(), [(browser.clone(), "--url=https://lichess.org/".to_string())]);

    // Removing it takes the entry out of the TV's app list.
    s.app.remove_from_library(&s.ui, "web:lichess.org");
    assert!(!s.dirs.menu.join("crumpet-web-lichess-org.desktop").exists());
    assert_eq!(s.store().get_toast(), "Lichess removed from your apps");
}

#[test]
fn on_a_tv_a_review_is_written_with_the_remote_and_the_on_screen_keyboard() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.load_ratings(&s.ui);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_review_places().row_count(), 1);
    // The reviews are under their tab; above the first of them is the box to
    // write one in, where Down from the tabs lands.
    s.activate("Reviews");
    s.press(Key::DownArrow);
    assert!(s.has("Write a review"), "offered above the reviews");
    let type_out = |words: &str| {
        for letter in words.chars() {
            s.press(SharedString::from(letter.to_string()));
        }
    };

    s.press(Key::Return);
    assert!(s.has("Title of your review") && s.has("Your review") && s.has("Name to show next to your review"));
    // Sending straight away says what is missing.
    let send = match s.store().get_review_button().to_string() {
        words if words.is_empty() => "Send review".to_string(),
        words => words,
    };
    s.activate(&send);
    assert_eq!(s.store().get_review_problem(), "Choose how many stars first.");

    // The stars: Right adds one. Then down the form, OK on a row to type into it.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    for _ in 0..4 {
        s.press(Key::RightArrow);
    }
    let stars = |s: &Session| s.labelled("Stars").iter().find_map(|row| row.accessible_value());
    assert_eq!(stars(&s).as_deref(), Some("4"), "a number that can be changed, for a screen reader too");
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.has("On-screen keyboard") && s.has("What you have typed"));
    assert!(s.has("done"), "the last key puts the keyboard away; nothing is searched for");
    type_out("Does the job");
    s.press(Key::Return);
    assert!(!s.has("On-screen keyboard"));
    assert_eq!(s.store().get_review_title(), "Does the job");
    assert_eq!(s.store().get_query(), "", "the search was not typed into");

    s.press(Key::DownArrow);
    s.press(Key::Return);
    type_out("Starts fast and stays out of the wayy");
    s.press(Key::Backspace);
    s.press(Key::Return);
    assert_eq!(s.store().get_review_text(), "Starts fast and stays out of the way");

    s.press(Key::DownArrow);
    s.press(Key::Return);
    type_out("Ana");
    s.press(Key::Return);

    // Down to "Send review", and OK.
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_review_state(), 2, "{}", s.store().get_review_problem());
    assert!(s.store().get_review_result().starts_with("Sent, thank you."));
    assert_eq!(s.saved().reviewer_name, "Ana");
    // OK closes it, back on the app's page.
    s.press(Key::Return);
    assert!(!s.has("Title of your review") && s.store().get_details_open());

    // Back leaves a review half written without sending anything.
    s.app.open(&s.ui, "flathub:org.sundial.Sundial");
    s.press(Key::DownArrow);
    if s.has("Write a review") {
        s.activate("Write a review");
        assert!(s.has("Title of your review"));
        assert_eq!(s.store().get_review_title(), "", "the last app's words do not linger");
        s.press(Key::Escape);
        assert!(!s.has("Title of your review"), "Back closes the form");
        assert!(s.store().get_details_open(), "and the app's page stays");
    }
}

#[test]
fn a_tv_remote_reaches_the_system_page_and_updates_from_it() {
    let s = start("linux-tv", Shell::Tv);
    s.app.check_system(&s.ui, false);
    assert_eq!(s.store().get_system_state(), 3);
    // Up to search, Up to the tabs, Right along them (past Library, Categories, Plugins, Tips and Settings) to the device's, OK.
    s.tv_tab("This TV");
    assert_eq!(s.store().get_page(), 4);
    assert!(s.has("Update system") && s.has("Check again"));
    // The first button is the update.
    s.press(Key::Return);
    assert_eq!(s.store().get_system_headline(), "Up to date");
    assert!(!s.has("Update system"));
    // Back returns to the apps.
    s.press(Key::Escape);
    assert_eq!(s.store().get_page(), 0);
}

#[test]
fn the_tv_layout_has_a_way_back_that_a_remote_can_reach() {
    let (ui, _app, state_file) =
        start_unforced("linux-x64-debian", r#"{"settings":{"welcomed":true,"interface":"tv"}}"#, false);
    let press = |key: slint::platform::Key| {
        let text: SharedString = key.into();
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window().dispatch_event(WindowEvent::KeyReleased { text });
    };
    // Up past today's picks, Up to search, Up to the tabs, Right along them to "This TV",
    // OK; then right to the last button.
    press(Key::UpArrow);
    press(Key::UpArrow);
    press(Key::UpArrow);
    for _ in 0..6 {
        press(Key::RightArrow);
    }
    press(Key::Return);
    assert_eq!(ui.global::<Store>().get_page(), 4);
    press(Key::RightArrow);
    press(Key::RightArrow);
    press(Key::Return);
    // Asked first, with "Stay" chosen: Right to "Leave", OK.
    assert_eq!((ui.get_effective(), ui.global::<Store>().get_gate()), (Shell::Tv, 1));
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(ui.get_effective(), Shell::Desktop);
    assert_eq!(
        State::load(&crumpet_market::state::Files::of(state_file.parent().unwrap().parent().unwrap(), "market", true))
            .settings
            .interface,
        "desktop"
    );
}

#[test]
fn a_tv_remote_reaches_settings_and_can_remove_an_app() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
        {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.4.0"}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));

    // Settings have a tab of their own: Up past search to the tabs, Right to it, OK, and
    // the first setting is highlighted.
    assert!(s.has("Settings"));
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    assert!(s.tv_on("Language"), "the first is the language, as in General elsewhere");
    s.tv_down_to("Offer test versions of apps");
    s.press(Key::Return);
    assert!(s.saved().settings.include_prereleases);
    s.tv_down_to("Best here: always pick the lowest price");
    assert!(!s.store().get_lowest_price());
    s.press(Key::Return);
    assert!(s.store().get_lowest_price(), "OK switches the focused setting");
    assert!(s.saved().settings.best_lowest_price);
    // Up climbs back through the settings to the top bar.
    for _ in 0..60 {
        s.press(Key::UpArrow);
    }
    for _ in 0..4 {
        s.press(Key::LeftArrow);
    }
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 2, "Library, from the top bar");

    // Past the device's own row to the installed app: its page offers Remove, which asks twice.
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open() && s.store().get_in_library());
    assert!(s.has("Install again"), "an installed app is not offered as if it were new");
    // Remove is the last thing in the menu of Manage, the button beside the main one.
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    s.press(Key::Return);
    s.tv_down_to("Remove");
    s.press(Key::DownArrow);
    assert!(s.tv_on("Remove"), "the last");
    s.press(Key::Return);
    assert!(s.tv_on("Press OK again to remove Tidewave from this TV"), "said of the row the remote is on");
    assert_eq!(s.saved().shared.library.len(), 1, "the first OK only asks");
    // However long it takes to read, it still asks; moved away from, it does not.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(120));
    assert!(s.has("Press OK again to remove Tidewave from this TV"), "there is no hurry");
    s.press(Key::UpArrow);
    assert!(!s.has("Press OK again to remove Tidewave from this TV"), "moving away takes it back");
    s.press(Key::DownArrow);
    assert!(s.tv_on("Remove"));
    s.press(Key::Return);
    assert_eq!(s.saved().shared.library.len(), 1, "and it asks from the start");
    s.press(Key::Return);
    assert_eq!(s.saved().shared.library.len(), 1, "a second press at once has not read the question");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    s.press(Key::Return);
    assert!(s.saved().shared.library.is_empty());
    s.press(Key::Return);
    assert_eq!(s.store().get_install_state(), 0, "an OK too many does not install it again");
    assert!(s.saved().shared.library.is_empty() && s.store().get_gate() == 0);
    assert!(!s.store().get_in_library() && !s.has("Remove"));
}

#[test]
fn a_tv_remote_reads_reviews_and_picks_an_older_version() {
    // Without motion: the page is where it is going at once, as the test's clock stands still.
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.load_ratings(&s.ui);

    // An app with reviews: they are a row on its page, and OK on one reads it in full.
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    assert_eq!(s.store().get_reviews().row_count(), 3);
    // The reviews are under their tab, below the box to write one in; OK reads
    // the first.
    s.activate("Reviews");
    s.press(Key::DownArrow);
    assert!(s.has("Review: Exactly what I wanted"), "the reviews are on the page");
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.has("Review 1: Exactly what I wanted"));
    s.press(Key::DownArrow);
    assert!(s.has("Review 2: Good, with one wish") && !s.has("Review 1: Exactly what I wanted"));
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    assert!(s.has("Review 3: Lost my window layout"), "it stops at the last one");
    // Back closes the reviews, not the page.
    s.press(Key::Escape);
    assert!(s.store().get_details_open() && !s.has("Review 3: Lost my window layout"));

    // Versions: a list to pick from. Left leaves the list instead of changing version.
    s.app.open(&s.ui, "github:kestrel-sh/kestrel");
    s.press(Key::RightArrow);
    s.press(Key::LeftArrow);
    assert!(s.has("Favourite"), "the favourites button says what it is");
    let versions = s.store().get_versions().row_count();
    assert!(versions > 1, "the demo app has older releases");
    // Under Files and versions, the first row is "Change version".
    s.activate("Files and versions");
    s.press(Key::DownArrow);
    assert!(s.has("Change version"));
    assert_eq!(s.store().get_selected_version(), 0);
    let newest = s.store().get_app().version;
    // OK opens the releases; Down and OK takes the next one, and the files follow it.
    s.press(Key::Return);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_selected_version(), 1, "an older version was picked from the list");
    assert_ne!(s.store().get_app().version, newest);
    assert!(s.has("Change version"), "and the list of releases closed again");
    // Left and Right do not change the version, nor leave the page.
    s.press(Key::RightArrow);
    assert_eq!(s.store().get_selected_version(), 1);
    s.press(Key::LeftArrow);
    assert_eq!(s.store().get_selected_version(), 1);
    assert!(s.store().get_details_open());
}

/// A file that is not the first may be less safe than what the page says (not
/// sandboxed, where the first is a package of the system's). The TV says so on the file
/// the remote is on, before OK is pressed, as a desk does on every file's row.
#[test]
fn on_a_tv_the_file_the_remote_is_on_says_what_is_different_about_its_security() {
    let s = start_with("linux-x64-fedora", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let options: Vec<crumpet_market::OptionRow> = s.store().get_options().iter().collect();
    let said =
        |row: &crumpet_market::OptionRow| row.safety.iter().map(|fact| fact.text.to_string()).collect::<Vec<_>>();
    assert_eq!((said(&options[0]).len(), said(&options[1]).len(), said(&options[2]).len()), (0, 1, 1));
    let checked = "✓  Checked against the publisher's SHA-256 after download";
    assert!(options[1].verified, "the demo's release publishes a SHA-256 for it");
    let shown =
        |text: &str| ["A protection", "Worth knowing", "A risk"].iter().any(|mark| s.has(&format!("{mark}: {text}")));
    let own = "Not sandboxed. It can access your files and anything else you can.";
    assert!(!shown(own), "not on the page, which speaks of the first file");
    // Under Files and versions, Down goes in on the first file.
    s.activate("Files and versions");
    s.press(Key::DownArrow);
    assert!(!shown(own), "the first file is what the page describes");
    s.press(Key::DownArrow);
    assert!(shown(own), "the second file says what is different about it");
    assert!(s.has(checked), "and that its download is checked");
    s.press(Key::DownArrow);
    assert!(shown(&said(&options[2])[0]), "and the third what is different about that");
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    assert!(!shown(own), "back on the first, nothing more is said");
    assert!(!s.has(checked) || options[0].verified);
}

/// On a TV, the other ways to use a service are behind a button beside the main one: every
/// one of them, the page's own app first and marked, whichever of them the page is of.
#[test]
fn a_tv_lists_every_way_to_use_a_service_beside_the_main_button() {
    let s = start("linux-tv", Shell::Tv);
    let ways = |s: &Session| -> Vec<(String, bool, bool)> {
        s.store().get_tv_ways().iter().map(|way| (way.card.name.to_string(), way.official, way.here)).collect()
    };
    let way = |name: &str, official: bool, here: bool| (name.to_string(), official, here);
    s.app.open(&s.ui, "web:youtube.com");
    assert_eq!(
        ways(&s),
        [way("YouTube website", true, true), way("VacuumTube", false, false), way("FreeTube", false, false)]
    );
    assert!(!s.has("Other ways") && !s.has("Files and versions"), "and there is no tab for them");
    s.press(Key::RightArrow);
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert!(s.has("Ways to use YouTube"));
    // The remote starts on the first that is not the page's own; what is known of the one it
    // is on is beside the list.
    assert!(s.tv_on("VacuumTube"), "on {:?}", s.focused());
    assert_eq!(s.store().get_preview_for(), "flathub:rocks.shy.VacuumTube");
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    assert!(s.tv_on("FreeTube"), "the last, on {:?}", s.focused());
    assert_eq!(s.store().get_preview_for(), "flathub:io.freetubeapp.FreeTube");
    // Back is out of the list, not off the page, and the remote is on its button.
    s.press(Key::Escape);
    assert!(s.store().get_details_open() && !s.has("Ways to use YouTube"));
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    // OK on the page's own row is back to it too.
    s.press(Key::Return);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    assert!(s.tv_on("YouTube website"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert!(!s.has("Ways to use YouTube"));
    assert_eq!(s.store().get_app().id, "web:youtube.com");
    // And OK on another opens it: from its page the others are reached the same way, not
    // only the service's own.
    s.press(Key::Return);
    s.press(Key::Return);
    assert!(s.has("Ways to use YouTube"), "a second OK at once is not for the list");
    let settle = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    settle(1000);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, "flathub:rocks.shy.VacuumTube");
    assert!(!s.has("Ways to use YouTube"), "its page, with nothing over it");
    assert_eq!(
        ways(&s),
        [way("VacuumTube", false, true), way("YouTube website", true, false), way("FreeTube", false, false)]
    );
    // A second OK at once, on one in the list, is not for the main button of its page.
    settle(1000);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    settle(1000);
    assert!(s.tv_on("YouTube website"), "on {:?}", s.focused());
    s.press(Key::Return);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, "web:youtube.com");
    assert_eq!(s.store().get_install_state(), 0, "nothing was installed by it");
    // A list that gets shorter while it is open keeps the remote on one of its rows.
    settle(1000);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    assert!(s.tv_on("FreeTube"), "on {:?}", s.focused());
    let two: Vec<_> = s.store().get_tv_ways().iter().take(2).collect();
    s.store().set_tv_ways(slint::ModelRc::new(slint::VecModel::from(two)));
    settle(50);
    assert!(s.tv_on("VacuumTube"), "on {:?}", s.focused());
    // Where the remote's app has gone from the list, an OK on its way opens no other.
    s.press(Key::Return);
    assert!(s.has("Ways to use YouTube"), "OK at once on the row that took its place");
    s.press(Key::Escape);
    // An app that is no way to use a service has no such button.
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    assert!(!s.has("More ways"));
}

/// The page's own row says who made the package it is of, not who made the one of the same
/// name from another source. And a website learns nothing of a visit to another app's page:
/// its picture, which is the site's own, is fetched once the list is opened.
#[test]
fn a_tvs_list_of_ways_knows_a_volunteers_package_and_asks_no_website_too_early() {
    let s = start("linux-tv", Shell::Tv);
    s.app.open(&s.ui, "flathub:com.epicgames.launcher");
    let own = s.store().get_tv_ways().row_data(0).expect("ways to use Epic Games");
    assert!(own.here && !own.official, "{} is a volunteer's package", own.card.id);
    // (Not YouTube's: its website is on Home, and so is its picture.)
    s.app.open(&s.ui, "flathub:dev.geopjr.Tuba");
    assert!(s.has("More ways"));
    s.app.load_pictures(&s.ui);
    assert!(!s.app.asked_for_picture("web:mastodon.social"));
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.has("Ways to use Mastodon"), "on {:?}", s.focused());
    assert!(s.app.asked_for_picture("web:mastodon.social"));
}

/// With a mouse or a finger, the second click of a double one is for nothing that came under
/// it: no row of a menu or list that has just opened, no button of a page opened from it.
#[test]
fn a_double_click_on_a_tvs_buttons_is_one_click() {
    let s = start("linux-tv", Shell::Tv);
    let settle = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let rest = || {
        settle(50);
        settle(1000);
    };
    s.app.open(&s.ui, "web:youtube.com");
    rest();
    s.click("More ways");
    settle(50);
    s.click("FreeTube");
    assert!(s.has("Ways to use YouTube"), "the second click of the one on More ways");
    assert_eq!(s.store().get_app().id, "web:youtube.com");
    rest();
    s.click("FreeTube");
    assert_eq!(s.store().get_app().id, "flathub:io.freetubeapp.FreeTube");
    rest();
    s.click("More ways");
    rest();
    s.click("YouTube website");
    assert_eq!(s.store().get_app().id, "web:youtube.com");
    settle(50);
    let main = s.store().get_options().row_data(0).expect("something to install").verb.to_string();
    s.click(&main);
    assert_eq!(s.store().get_install_state(), 0, "the second click of the one in the list");
    rest();
    s.click(&main);
    assert_ne!(s.store().get_install_state(), 0, "and a click of its own does install");
    // Beside the menu of Manage, over Update: the first click closes the menu, no more.
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    rest();
    s.click("Manage");
    rest();
    assert!(s.has("Keep this version"));
    s.click("Update");
    settle(50);
    assert!(!s.has("Keep this version"));
    s.click("Update");
    assert_eq!(s.store().get_install_state(), 0, "the second click of the one that closed the menu");
    rest();
    s.click("Update");
    assert_ne!(s.store().get_install_state(), 0);
}

/// More ways stands before Manage whatever else is there: beside Open, and after Update and
/// Open. While something is coming down the buttons are that download's, and it is back,
/// with the remote never put on it by itself for an OK that was on its way.
#[test]
fn more_ways_keeps_its_place_among_a_tvs_buttons() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"web:youtube.com","name":"YouTube",
      "version":"1.0.0","file":"","path":"{root}/YouTube","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    let settle = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    s.app.open(&s.ui, "web:youtube.com");
    s.store().set_can_open(true);
    s.store().set_installed_version("1.0.0".into());
    s.store().set_app(AppCard { version: "1.0.0".into(), ..s.store().get_app() });
    settle(1000);
    s.press(Key::LeftArrow);
    for name in ["Open", "More ways", "Manage"] {
        assert!(s.tv_on(name), "{name}, on {:?}", s.focused());
        s.press(Key::RightArrow);
    }
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    s.press(Key::RightArrow);
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    // An update is found with the remote on Open: an OK on its way does not start it.
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Open"), "on {:?}", s.focused());
    s.store().set_app(AppCard { version: "2.0.0".into(), ..s.store().get_app() });
    settle(50);
    assert!(s.tv_on("Update"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(s.store().get_install_state(), 0, "nobody asked for the update");
    s.store().set_app(AppCard { version: "1.0.0".into(), ..s.store().get_app() });
    settle(50);
    settle(1000);
    s.press(Key::RightArrow);
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    // It is found again: Update comes first, and the remote goes along with its button.
    s.store().set_app(AppCard { version: "2.0.0".into(), ..s.store().get_app() });
    settle(50);
    assert!(s.has("Update") && s.has("Open"));
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert!(s.has("Ways to use YouTube"));
    // It starts to come down with the list open: the list goes with its button.
    s.store().set_install_state(1);
    settle(1000);
    assert!(s.has("Pause") && !s.has("More ways") && !s.has("Ways to use YouTube"));
    s.store().set_install_state(0);
    settle(50);
    assert!(s.has("More ways") && !s.has("Ways to use YouTube") && !s.tv_on("More ways"));
    settle(1000);
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    for name in ["Update", "Open", "More ways", "Manage"] {
        assert!(s.tv_on(name), "{name}, on {:?}", s.focused());
        s.press(Key::RightArrow);
    }
    // Drawn larger, More ways and what follows it are on a line under the others: Down goes
    // there, and Up comes back.
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Open"), "on {:?}", s.focused());
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    s.store().set_text_size(1.3);
    settle(1000);
    s.press(Key::DownArrow);
    assert!(s.tv_on("More ways"), "on {:?}", s.focused());
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    s.press(Key::UpArrow);
    assert!(s.tv_on("Update"), "on {:?}", s.focused());
}

#[test]
fn on_a_tv_steam_sign_in_happens_in_the_browser_which_hands_the_list_back() {
    let s = start("linux-tv", Shell::Tv);
    // Without Crumpet Browser the store fetches it first, then signs in through it.
    let browser = s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage");
    assert!(!browser.exists());
    s.store().invoke_steam_signin();
    assert!(browser.is_file(), "{}", s.store().get_toast());
    assert_eq!(s.saved().shared.library[0].id, "github:OnCrumpet/Crumpet-Browser");
    let (program, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert_eq!(program, browser);
    assert!(args.starts_with("--hand-back=steam-library --hand-back-to="), "{args}");
    assert!(args.ends_with("--url=https://store.steampowered.com/login/?redir=&redir_ssl=1"), "{args}");
    assert!(s.store().get_steam_signed_in());
    assert_eq!(s.saved().shared.steam.unwrap().owned, [440, 570]);
    assert!(!s.dirs.cache.join("hand-back").join("steam.json").exists(), "the answer is removed once read");
}

#[test]
fn on_a_tv_gog_sign_in_happens_in_the_browser_which_hands_the_code_back() {
    let s = start("linux-tv", Shell::Tv);
    s.store().invoke_gog_signin();
    let (program, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert_eq!(program, s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage"));
    assert!(args.starts_with("--hand-back=gog-sign-in --hand-back-to="), "{args}");
    assert!(!args.contains("--url="), "Crumpet Browser knows GOG's page itself: {args}");
    assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
    // The store's own sign-in window was not opened for it.
    assert!(!s.dirs.config.join("gog-session").join("cookies").exists());
    // The answer and the mark that said "asked" are both gone once read.
    let left = s.dirs.cache.join("hand-back");
    assert!(!left.join("gog.json").exists() && !left.join("gog.json.asked").exists());
}

/// Signing in to Epic, and out again, with nothing but the remote.
#[cfg(target_os = "linux")]
#[test]
fn on_a_tv_the_remote_signs_in_to_epic_through_the_browser_and_out_again() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    if !crate::accounts::legendary_for(&s.dirs) {
        return;
    }
    s.store().set_page(3);
    s.press(Key::DownArrow);
    s.tv_down_to("Epic Games");
    // OK brings up the screen with the codes (here at once: nobody scans them), and OK
    // there is "Sign in on this TV".
    s.store().set_epic_state(3);
    settle();
    assert!(s.has("Sign in on this TV"));
    s.store().set_epic_reading_behind(true);
    s.press(Key::Return);
    let (_, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert!(args.starts_with("--hand-back=epic-sign-in --hand-back-to="), "{args}");
    assert!(s.store().get_epic_signed_in(), "{}", s.store().get_toast());
    // The library being read was shown, from the start, with how much of it had come.
    assert!(!s.store().get_epic_reading_behind());
    assert_eq!(s.store().get_reading_count(), 2);
    assert!(!s.dirs.config.join("epic-session").exists(), "the store's own window was not opened");
    let left = s.dirs.cache.join("hand-back");
    assert!(!left.join("epic.json").exists() && !left.join("epic.json.asked").exists());
    assert!(s.tv_on("Signed in. Crumpet Market knows 2 games in your Epic library and marks them Owned."));
    // Out: asked for twice.
    s.press(Key::Return);
    assert!(s.store().get_epic_signed_in());
    s.press(Key::Return);
    assert!(!s.store().get_epic_signed_in());
    assert!(!s.dirs.config.join("secrets.json").exists(), "nothing of the sign-in is left");
}

/// A game's page on a TV: beside its main button, the way to sign in to its store, which
/// brings up the codes over the page, and there OK signs in on the TV itself. The page is
/// then looked up again, with the remote on what installs the game.
#[cfg(target_os = "linux")]
#[test]
fn on_a_tv_a_games_page_signs_in_to_its_store_with_the_remote() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with("linux-x64-debian+windows", Shell::Tv, Some(seed));
    if !crate::accounts::legendary_for(&s.dirs) {
        return;
    }
    let id = "epic:d1f00000000000000000000000000001";
    s.app.open(&s.ui, id);
    settle();
    let main = s.store().get_options().row_data(0).expect("Epic's page").verb;
    s.press(Key::RightArrow);
    assert!(s.tv_on("Own it on Epic? Sign in"), "on {:?}", s.focused());
    // (The codes, here at once: nobody scans them.)
    s.store().set_epic_state(3);
    settle();
    assert!(s.has("Sign in on this TV") && s.store().get_details_open());
    s.press(Key::Return);
    let (_, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert!(args.starts_with("--hand-back=epic-sign-in --hand-back-to="), "{args}");
    assert!(s.store().get_epic_signed_in(), "{}", s.store().get_toast());
    settle();
    assert_eq!(s.store().get_app().id, id);
    assert!(!s.store().get_handoff_only() && !s.has("Own it on Epic? Sign in"));
    let now = s.store().get_options().row_data(0).expect("its installer").verb;
    assert_ne!(now, main);
    assert!(s.tv_on(&now), "on {:?}, not {now}", s.focused());
    // Signing in installs nothing by itself.
    assert!(s.saved().shared.installed(id).is_none() && s.store().get_install_state() == 0);
}

/// OK on each of the places a TV's page offers a sign-in at is a press of it: the button
/// beside the main one and, where a log to read has its place, the row among what can be
/// done with the game.
#[test]
fn ok_on_a_tvs_sign_in_on_a_games_page_presses_it() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with("linux-x64-debian+windows", Shell::Tv, Some(seed));
    let pressed = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = pressed.clone();
    s.store().on_page_sign_in_press(move || seen.set(seen.get() + 1));
    s.app.open(&s.ui, "epic:d1f00000000000000000000000000002");
    settle();
    s.press(Key::RightArrow);
    assert!(s.tv_on("Own it on Epic? Sign in"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(pressed.get(), 1);
    // Signed in, and the game is not theirs: the button goes, and the OK that comes just
    // then is not for what came into its place.
    let opened = s.opened.lock().unwrap().len();
    s.store().set_page_sign_in(0);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    s.press(Key::Return);
    assert_eq!((pressed.get(), s.opened.lock().unwrap().len()), (1, opened));
    // An install went wrong, and its log is what the button beside the main one shows.
    s.store().set_page_sign_in(5);
    s.store().set_install_log("It went wrong.".into());
    s.store().set_install_state(3);
    settle();
    assert!(!s.has("Own it on Epic? Sign in"));
    s.tv_down_to("Sign in to Epic");
    s.press(Key::Return);
    assert_eq!(pressed.get(), 2);
}

/// Steam's own code, from the page of a game that costs money, with the remote alone.
#[test]
fn on_a_tv_a_steam_games_page_signs_in_with_steams_code() {
    let library = temp_root().join("steamapps");
    std::fs::create_dir_all(&library).unwrap();
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![library]));
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with("linux-x64-arch", Shell::Tv, Some(seed));
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
    s.app.open(&s.ui, "steam:4100010");
    settle();
    s.press(Key::RightArrow);
    assert!(s.tv_on("Own it on Steam? Sign in"), "on {:?}", s.focused());
    // (The demo's Steam says yes to the code at once.)
    s.press(Key::Return);
    assert!(s.store().get_steam_signed_in(), "{}", s.store().get_toast());
    assert!(s.store().get_details_open() && s.store().get_app().id == "steam:4100010");
    assert_eq!(s.store().get_page_sign_in(), 0, "looked up again");
}

/// The button's own press brings up that store's codes, for another device to sign in with.
#[test]
fn the_button_on_a_games_page_on_a_tv_is_answered_by_a_phone() {
    let here = crumpet_fetch_accounts::handoff::own_address();
    if !here.is_some_and(|ip| matches!(ip, std::net::IpAddr::V4(v4) if v4.is_private())) {
        return eprintln!("not tried: this machine is on no home network");
    }
    let code = "0123456789abcdef0123456789abcdef";
    for (page, name, words) in [(4, "gog", "one-time-code-1"), (5, "epic", code)] {
        let (ui, address) = from_a_phone(false, words, |store| {
            store.set_page_sign_in(page);
            store.invoke_page_sign_in_press();
        });
        assert!(address.contains(&format!("&s={name}&")), "{address}");
        // (Epic's library is read by a program that may not be here.)
        let store = ui.global::<Store>();
        assert!(page != 4 || store.get_gog_signed_in(), "{}", store.get_toast());
        assert!(!store.get_toast().contains("phone"), "{}", store.get_toast());
    }
}

thread_local! {
    /// The window of the test below, for its stand-in of a phone to read the typed code off.
    static ON_SCREEN: std::cell::RefCell<Option<slint::Weak<crumpet_market::AppWindow>>> = const { std::cell::RefCell::new(None) };
}

/// Sign in to a store of a TV from another device: the TV shows its codes, the phone signs
/// in at the store and hands the result back sealed, and the TV opens it. The phone here
/// is a stand-in that does what the page does, over a real connection to the TV's own
/// address, from the code it scanned or (`typed`) from the letters on the screen.
fn from_a_phone(typed: bool, words: &'static str, press: impl Fn(&Store)) -> (crumpet_market::AppWindow, String) {
    init_backend();
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let dirs = dirs_in(&temp_root());
    let shown: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = shown.clone();
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-tv").unwrap()),
        shell: Some(Shell::Tv),
        dirs: Some(dirs.clone()),
        scanned: Some(Arc::new(move |address: &str| {
            seen.lock().unwrap().push(address.to_string());
            // The store's sign-in ended with these words; sealed with the key in the
            // address, or made of the letters, and the browser sent on to the TV with it.
            let onward = match typed {
                false => crumpet_fetch_accounts::sealed::as_the_page_would(address, words),
                true => {
                    let ui = ON_SCREEN.with(|ui| ui.borrow().as_ref().and_then(slint::Weak::upgrade)).unwrap();
                    let code = ui.global::<Store>().get_phone_code();
                    assert_eq!(code.len(), 19, "four times four letters: {code}");
                    crumpet_fetch_accounts::phone::as_the_page_would(&code, words)
                }
            };
            let onward = onward.unwrap();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                std::thread::sleep(std::time::Duration::from_millis(200));
                let rest = onward.strip_prefix("http://").unwrap();
                let (host, path) = rest.split_once('/').unwrap();
                let mut stream = std::net::TcpStream::connect(host).unwrap();
                write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
                let mut answer = String::new();
                let _ = stream.read_to_string(&mut answer);
            });
        })),
        signin: Some(Arc::new(|_site: &str, _session: &std::path::Path| panic!("the store's own window is not used"))),
        runner: Some(Arc::new(|_program: &std::path::Path, _args: &[String]| panic!("nor is Crumpet Browser"))),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    ON_SCREEN.with(|on| *on.borrow_mut() = Some(ui.as_weak()));
    press(&ui.global::<Store>());
    let address = shown.lock().unwrap().first().cloned().expect("a code was shown");
    (ui, address)
}

#[test]
fn on_a_tv_every_store_can_be_signed_in_to_from_a_phone() {
    let here = crumpet_fetch_accounts::handoff::own_address();
    if !here.is_some_and(|ip| matches!(ip, std::net::IpAddr::V4(v4) if v4.is_private())) {
        // (A TV offers no codes there either, and says so: see the test below.)
        return eprintln!("not tried: this machine is on no home network");
    }
    for typed in [false, true] {
        let (ui, address) = from_a_phone(typed, "one-time-code-1", |store| store.invoke_gog_signin_phone());
        let store = ui.global::<Store>();
        // The page on the web, and after its # what no server is sent: where on the home
        // network to hand the result, the key, which sign-in, the person's language.
        let (page, kept) = address.split_once('#').unwrap();
        assert_eq!(page, "https://oncrumpet.github.io/Crumpet-Market/signin/");
        assert!(kept.starts_with("to=") && kept.contains("&k=") && kept.ends_with("&s=gog&l=en"), "{kept}");
        assert!(store.get_gog_signed_in(), "{}", store.get_toast());
        assert_eq!(store.get_gog_state(), 0, "and the code is gone from the screen");

        let (ui, address) =
            from_a_phone(typed, "0123456789abcdef0123456789abcdef", |store| store.invoke_epic_signin_phone());
        let store = ui.global::<Store>();
        assert!(address.ends_with("&s=epic&l=en"), "{address}");
        // (Where Legendary is to be had, which reads the library; else that is said.)
        assert_eq!(store.get_epic_state(), 0, "{}", store.get_toast());
        assert!(!store.get_toast().contains("phone"), "{}", store.get_toast());
    }
}

/// Whichever account it is, its screen has all three ways: a picture to scan, a link with a
/// code, and the button to sign in on the TV; and Back leaves it.
#[test]
fn a_tvs_sign_in_screen_offers_all_three_ways() {
    let s = tv();
    let store = s.store();
    store.set_page(3);
    store.set_phone_code("81G0-4A14-D2PF-2DBX".into());
    store.set_phone_page("oncrumpet.github.io/Crumpet-Market/signin".into());
    let paper = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(29, 29);
    store.set_phone_picture(slint::Image::from_rgba8(paper.clone()));
    store.set_steam_qr(slint::Image::from_rgba8(paper));
    type Set = fn(&Store<'_>, i32);
    let accounts: [(&str, Set); 3] = [
        ("GOG", |store, state| store.set_gog_state(state)),
        ("Epic", |store, state| store.set_epic_state(state)),
        ("Steam", |store, state| store.set_steam_state(state)),
    ];
    for (name, set) in accounts {
        set(&store, 3);
        settle();
        assert!(s.has(&format!("Sign in to {name}")), "{name}");
        assert!(s.has("Sign-in code 81G0-4A14-D2PF-2DBX"), "{name}");
        assert!(s.tv_on("Sign in on this TV"), "{name}: {:?}", s.focused());
        // Side by side and of one size: none of them is a footnote to the others.
        let second = if name == "Steam" { "With the Steam app" } else { "Scan with your phone" };
        let cards = ["Sign in on this TV", second, "On any other device"].map(|way| {
            let card = &s.labelled(way)[0];
            (card.absolute_position(), card.size())
        });
        for (at, size) in &cards[1..] {
            assert!((size.width - cards[0].1.width).abs() < 1.0, "{name}: {cards:?}");
            assert!((size.height - cards[0].1.height).abs() < 1.0, "{name}: {cards:?}");
            assert!((at.y - cards[0].0.y).abs() < 1.0, "{name}: {cards:?}");
        }
        // The address is a line by itself, not the end of a sentence that breaks in it.
        assert!(s.has(&store.get_phone_page()), "{name}");
        s.press(Key::Escape);
        settle();
        assert!(!s.has("Sign in on this TV"), "{name}: Back leaves it");
        assert_eq!(store.get_page(), 3, "{name}: and nothing else");
    }
    // Back also ends GitHub's while its code is still on its way.
    store.set_signin_state(1);
    settle();
    assert!(s.has("Sign in to GitHub"));
    s.press(Key::Escape);
    settle();
    assert_eq!((store.get_signin_state(), store.get_page()), (0, 3), "it is stopped, and nothing else");
    // Where no phone can reach the TV, that is said, and it can be done there.
    store.set_phone_unreachable(true);
    store.set_phone_picture(Default::default());
    store.set_phone_code("".into());
    store.set_epic_state(3);
    settle();
    assert!(s.tv_on("Sign in on this TV"));
    assert!(!s.has("QR code to scan with your phone's camera"));
}

/// A large library takes minutes to read after signing in: that is said, with how far it has
/// come, and neither OK nor Back stops it.
#[test]
fn a_tv_says_that_a_library_is_being_read_and_lets_the_person_go_on() {
    for (key, name) in [(Key::Return, "Epic"), (Key::Escape, "GOG")] {
        let s = tv();
        let store = s.store();
        store.set_page(3);
        store.set_reading_count(412);
        let set = |state| if name == "Epic" { store.set_epic_state(state) } else { store.set_gog_state(state) };
        let state = || if name == "Epic" { store.get_epic_state() } else { store.get_gog_state() };
        set(4);
        settle();
        assert!(s.has(&format!("Reading your {name} library…")), "{name}");
        // (The count is of Epic's alone.)
        assert_eq!(s.has("Read so far: 412"), name == "Epic", "{name}");
        assert!(s.tv_on("Carry on meanwhile"), "{name}: {:?}", s.focused());
        assert!(!s.has("Press Back to stop."), "{name}");
        s.press(key);
        settle();
        assert!(!s.has("Carry on meanwhile"), "{name}");
        assert_eq!((state(), store.get_page()), (4, 3), "{name}: it is still being read");
        // (The press that was for that screen is over.)
        set(0);
        settle();
        assert!(!s.has(&format!("Reading your {name} library…")), "{name}");
    }
}

/// Two at once: what is done on the screen of the one is not done to the other.
#[test]
fn a_tv_keeps_two_sign_ins_apart() {
    for key in [Key::Return, Key::Escape] {
        let s = tv();
        let store = s.store();
        store.set_page(3);
        // Epic's library is being read behind what the person does, which is signing in to GOG.
        store.set_epic_state(4);
        store.set_epic_reading_behind(true);
        store.set_gog_state(4);
        settle();
        assert!(s.has("Reading your GOG library…"));
        s.press(key);
        settle();
        assert!(!s.has("Carry on meanwhile"), "{key:?}: neither comes back");
        store.set_gog_state(0);
        settle();
        assert!(!s.has("Carry on meanwhile"), "{key:?}: nor when the other is done");
        // GOG's is read while Epic's codes wait under it: the press is for what is seen.
        store.set_gog_reading_behind(false);
        store.set_gog_state(4);
        store.set_epic_state(3);
        settle();
        std::thread::sleep(std::time::Duration::from_millis(750));
        s.press(key);
        settle();
        assert!(store.get_gog_reading_behind(), "{key:?}");
        assert_eq!((store.get_gog_state(), store.get_epic_state()), (4, 3), "{key:?}");
        assert!(s.has("Sign in to Epic"), "{key:?}");
    }
}

/// An OK on its way to the library being read, as that ends, is not for what stood behind it;
/// and one OK on a store's row does not throw the finished sign-in away.
#[cfg(target_os = "linux")]
#[test]
fn a_tv_takes_a_late_ok_for_nothing_and_asks_before_it_stops_reading() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    if !crate::accounts::legendary_for(&s.dirs) {
        return;
    }
    let store = s.store();
    store.set_page(3);
    s.press(Key::DownArrow);
    s.tv_down_to("Epic Games");
    store.set_epic_state(4);
    settle();
    assert!(s.tv_on("Carry on meanwhile"), "{:?}", s.focused());
    // Two quick presses: the second is not for the row behind it, where it would ask to stop.
    s.press(Key::Return);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.press(Key::Return);
    assert!(!s.has("Press OK again") && store.get_epic_state() == 4, "pressed for what stood behind");
    settle();
    store.set_epic_reading_behind(false);
    settle();
    // (Signed in, the row asks before it signs out, which shows whether it took a press. What
    // a sign-in starts is over at once here, with nobody to scan its codes, and shows nothing.)
    let it_ends = || {
        store.set_epic_signed_in(true);
        store.set_epic_state(0);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
        s.press(Key::Return);
        assert!(store.get_epic_signed_in(), "the press signed out");
        assert!(!s.has("Press OK again"), "pressed for what has gone");
    };
    it_ends();
    settle();
    store.set_epic_reading_behind(true);
    store.set_epic_state(4);
    settle();
    s.press(Key::Return);
    assert_eq!(store.get_epic_state(), 4, "one press only asks");
    assert!(s.has("Press OK again"));
    // It ends between the two: the second is for a question that is no longer there.
    settle();
    it_ends();
    settle();
    store.set_epic_reading_behind(true);
    store.set_epic_state(4);
    settle();
    s.press(Key::Return);
    settle();
    s.press(Key::Return);
    assert_eq!(store.get_epic_state(), 0);
}

/// What there is to read in a TV's Settings is beside the list, never a stop in it.
#[test]
fn a_tvs_settings_list_holds_nothing_that_is_only_to_be_read() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().set_page(3);
    s.press(Key::DownArrow);
    // The facts of what leaves the device are one row; Right goes into them, and Left back.
    s.tv_down_to("What leaves this device");
    let facts =
        ["Searching, opening or resting on an app: ", "What others know of an app: ", "Extra pictures and prices: "];
    s.press(Key::RightArrow);
    for fact in facts {
        assert!(s.focused().is_some_and(|on| on.starts_with(fact)), "{fact}: {:?}", s.focused());
        s.press(Key::DownArrow);
    }
    s.press(Key::LeftArrow);
    assert!(s.tv_on("What leaves this device"), "{:?}", s.focused());
    // All the way down and up again, no fact is a stop.
    for key in [Key::DownArrow, Key::UpArrow] {
        let mut stops = Vec::new();
        for _ in 0..200 {
            s.press(key);
            stops.extend(s.focused());
        }
        assert!(stops.iter().any(|on| on == "Sign in to Steam, to see what you own"), "{stops:?}");
        assert!(!stops.iter().any(|on| facts.iter().any(|fact| on.starts_with(fact)) || on == "No PIN is set"));
    }
}

/// A Crumpet Browser from before it could sign anyone in to GOG never says it was asked:
/// the store does not wait on it, says why, and opens its own sign-in window.
#[test]
fn a_browser_too_old_to_sign_in_to_gog_is_not_waited_for() {
    init_backend();
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let dirs = dirs_in(&temp_root());
    let started: Arc<Mutex<Vec<String>>> = Arc::default();
    let noted = started.clone();
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-tv").unwrap()),
        shell: Some(Shell::Tv),
        dirs: Some(dirs.clone()),
        // It starts, shows a page, and writes nothing.
        runner: Some(Arc::new(move |_program: &std::path::Path, args: &[String]| {
            noted.lock().unwrap().push(args.join(" "));
            Ok(())
        })),
        signin: Some(Arc::new(|site: &str, session: &std::path::Path| {
            assert_eq!(site, "gog");
            std::fs::create_dir_all(session)?;
            std::fs::write(session.join("cookies"), b"stand-in")?;
            Ok(Some(r#"{"code":"one-time-code-1"}"#.to_string()))
        })),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    store.invoke_gog_signin();
    assert!(
        started.lock().unwrap().iter().any(|args| args.starts_with("--hand-back=gog-sign-in ")),
        "Crumpet Browser was asked first"
    );
    assert!(dirs.config.join("gog-session").join("cookies").exists(), "then the store's own window");
    assert!(store.get_gog_signed_in(), "{}", store.get_toast());
    assert!(!dirs.cache.join("hand-back").join("gog.json.asked").exists());
}

/// Where Crumpet Browser cannot be started at all, signing in to GOG is not broken by it:
/// the store's own window, as before there was another way.
#[test]
fn a_browser_that_cannot_be_started_does_not_stop_a_gog_sign_in() {
    init_backend();
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, Ordering::Relaxed);
    let dirs = dirs_in(&temp_root());
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-tv").unwrap()),
        shell: Some(Shell::Tv),
        dirs: Some(dirs.clone()),
        runner: Some(Arc::new(|_program: &std::path::Path, _args: &[String]| {
            Err(crumpet_fetch::Error::Unsupported("it will not start here".to_string()))
        })),
        signin: Some(Arc::new(|_site: &str, session: &std::path::Path| {
            std::fs::create_dir_all(session)?;
            std::fs::write(session.join("cookies"), b"stand-in")?;
            Ok(Some(r#"{"code":"one-time-code-1"}"#.to_string()))
        })),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    store.invoke_gog_signin();
    assert!(dirs.config.join("gog-session").join("cookies").exists(), "the store's own window was used");
    assert!(store.get_gog_signed_in(), "{}", store.get_toast());
    // The Crumpet Browser that was fetched for it is in the library all the same.
    assert!(State::load(&crumpet_market::state::Files::of(&dirs.config, "market", true))
        .library
        .iter()
        .any(|app| app.id == "github:OnCrumpet/Crumpet-Browser"));
}

#[test]
fn a_tv_app_page_is_sections_to_move_down_through_and_open() {
    // Without motion, so the page is where it is going at once: the test's clock stands still.
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.press(Key::RightArrow);
    s.press(Key::LeftArrow);
    assert!(s.has("Description"), "the description is a thing to select, below the buttons");

    // OK on the description opens it to read; Back closes it and the page stays.
    s.activate("Description");
    assert!(!s.has("Description") || s.store().get_details_open());
    s.press(Key::DownArrow);
    s.press(Key::Escape);
    assert!(s.store().get_details_open(), "Back closes the description, not the page");
    s.press(Key::Escape);
    assert!(s.store().get_details_open(), "Back again goes up to the tabs");
    s.press(Key::Escape);
    assert!(!s.store().get_details_open(), "and once more closes the page");
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.press(Key::RightArrow);
    s.press(Key::LeftArrow);

    // Further down are the app's own details, not the device's.
    let from = format!("From: {}", s.store().get_app().source);
    s.activate("About");
    let mut seen = s.has(&from);
    for _ in 0..3 {
        s.press(Key::DownArrow);
        seen |= s.has(&from);
    }
    assert!(seen, "{from}");
    assert!(!s.has("C library: glibc"));
    // And Up comes all the way back to the buttons, and past them to the top bar; Down
    // from there is the buttons again, which still work.
    for _ in 0..8 {
        s.press(Key::UpArrow);
    }
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(
        s.store().get_install_state() != 0 || s.store().get_in_library() || s.store().get_can_open(),
        "OK presses the main button again"
    );
}

/// On a TV only OK changes a setting: Right, pressed on the way somewhere, leaves it
/// as it is. Leaving the TV layout is asked about, with "Stay" the answer OK gives.
#[test]
fn on_a_tv_only_ok_changes_a_setting_and_leaving_the_tv_layout_is_asked_about() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    // Into the first section, and down to how the price counts.
    s.press(Key::Return);
    s.tv_down_to("Best here: always pick the lowest price");
    let shown = s.store().get_lowest_price();
    s.press(Key::RightArrow);
    assert_eq!(s.store().get_lowest_price(), shown, "Right changes nothing");
    s.press(Key::Return);
    assert_eq!(s.store().get_lowest_price(), !shown, "OK does");
    // Up near the top is the desktop layout: OK asks, and OK again stays.
    s.tv_up_to("Use the desktop layout, for a mouse and keyboard");
    s.press(Key::RightArrow);
    assert_eq!(s.store().get_gate(), 0, "Right does not even ask");
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 1);
    assert_eq!(s.store().get_gate_title(), "Leave the TV layout?");
    assert_eq!((s.store().get_gate_no().as_str(), s.store().get_gate_yes().as_str()), ("Stay", "Leave"));
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 0);
    assert_eq!(s.store().get_shell(), Shell::Tv, "still the TV layout");
    // Choosing "Leave" does leave.
    s.press(Key::Return);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_ne!(s.store().get_shell(), Shell::Tv);
}

#[test]
fn the_tv_has_a_settings_tab_with_every_setting_reachable_by_remote() {
    // Without motion, so the list is where it is going at once: the test's clock stands still.
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    // Up past today's picks first.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    // Library, Categories, Plugins, Make Crumpet better, Settings.
    for _ in 0..5 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 3);
    // Every setting comes into view on the way down the list.
    let mut seen: Vec<&str> = Vec::new();
    let wanted = [
        "Language",
        "Use the desktop layout, for a mouse and keyboard",
        "Kind of app to offer first when there is a choice",
        "Also show apps that do not run on this device",
        "More about an app",
        "Sign in to Steam, to see what you own",
        "Sign in to Epic",
        "Family mode: nothing for adults is shown anywhere",
        "Set a PIN to guard these settings, adult content and new sources",
        "Update apps automatically",
        "Save my list of apps to a file",
    ];
    for _ in 0..80 {
        seen.extend(wanted.iter().filter(|label| s.has(label)));
        s.press(Key::DownArrow);
    }
    for label in wanted {
        assert!(seen.contains(&label), "{label}");
    }
    // Whether apps are updated without being asked is under "Updates": Left for the
    // list of sections (the highlight is in General), down to Updates (past Windows
    // apps, which this TV does not offer), and in: its second row.
    s.tv_up_to("Language");
    s.press(Key::LeftArrow);
    for _ in 0..5 {
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Update apps automatically"));
    assert!(!s.saved().settings.auto_update);
    s.press(Key::Return);
    assert!(s.saved().settings.auto_update && s.store().get_auto_update());
    // (Switching that on looks for updates at once, and may ask about finishing them.)
    if s.store().get_gate() != 0 {
        s.store().invoke_gate_answer(false);
    }
    // Just below: how often to look while Crumpet Market stays open. OK goes round the choices.
    let every = s.store().get_check_every();
    s.press(Key::DownArrow);
    assert!(s.tv_on("Look for updates while Crumpet Market stays open"));
    s.press(Key::Return);
    assert_eq!(s.store().get_check_every(), (every + 1) % 4);
    // Under What is shown: whether to show what does not run here.
    s.tv_up_to("Also show apps that do not run on this device");
    assert!(!s.saved().settings.show_everything);
    s.press(Key::Return);
    assert!(s.saved().settings.show_everything && s.store().get_show_everything());
    // And below it the country for prices: Right is the next in the list (from the
    // system's own to the first by name), Left the one before.
    s.tv_down_to("Country for prices");
    assert!(s.saved().settings.country.is_empty());
    s.press(Key::RightArrow);
    assert_eq!(s.saved().settings.country, "US");
    assert_eq!(s.store().get_country_name(), "United States");
    s.press(Key::LeftArrow);
    assert!(s.saved().settings.country.is_empty());
    // At the top is the language: OK steps to the next one in the list (from the
    // system's own to English by name, here).
    s.tv_up_to("Language");
    assert!(s.saved().settings.language.is_empty());
    s.press(Key::Return);
    assert_eq!(s.saved().settings.language, "en");
    assert_eq!(s.store().get_language_name(), "English");
    for _ in 0..60 {
        s.press(Key::UpArrow);
    }
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 4);
}

#[test]
fn down_from_a_tab_goes_into_the_page_showing_and_only_ok_changes_page() {
    let s = start("linux-tv", Shell::Tv);
    // Home: up to search, up to the tabs, right to Library, then Down.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.press(Key::RightArrow);
    s.press(Key::DownArrow);
    assert_eq!(s.store().get_page(), 0, "Down from the Library tab does not open the Library");
    // It went to search, the first thing on Home; Down again is the apps.
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open(), "and the apps are below that");
}

#[test]
fn a_tv_remote_enters_the_pin_digit_by_digit() {
    let s = start("linux-tv", Shell::Tv);
    s.store().invoke_set_pin();
    assert_eq!(s.store().get_gate(), 3);
    // The digits are a row: Right twice is 2, OK enters it; number keys work as well.
    let two = || {
        s.press(Key::Return);
    };
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    for _ in 0..4 {
        two();
    }
    assert_eq!(s.store().get_gate(), 4, "2222 entered once");
    // A new question starts with the highlight back at the first digit.
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    for _ in 0..4 {
        two();
    }
    assert!(s.store().get_has_pin() && s.store().get_gate() == 0);
    // Back steps away from a question without answering it.
    s.store().invoke_remove_pin();
    assert_eq!(s.store().get_gate(), 2);
    s.press(Key::Escape);
    assert!(s.store().get_gate() == 0 && s.store().get_has_pin());
}

#[test]
fn on_tv_typing_with_the_search_bar_highlighted_goes_straight_into_it() {
    let s = start("linux-tv", Shell::Tv);
    // Up from today's picks to search: highlighted, not yet typing.
    s.press(Key::UpArrow);
    assert!(!s.store().get_query().contains('x'));
    // A keyboard, or a remote's keys, types without OK.
    s.press("t");
    s.press("i");
    s.press("d");
    s.press("e");
    assert_eq!(s.store().get_query(), "tide", "the letters went into the box");
    // Keys that act are not taken into the box: an arrow still moves the highlight.
    s.press(Key::RightArrow);
    assert!(s.store().get_query() == "tide", "arrow keys are not typed");
    // OK still searches, as before.
    s.press(Key::Return);
    assert_eq!(s.store().get_page(), 1);
}

#[test]
fn on_a_tv_an_apps_page_at_its_source_opens_in_the_browser() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    // Under About, with its other pages, is the way to its page there; OK opens it.
    s.activate("About");
    // (Its website is that same page: one page, one row.)
    assert!(!s.has("Its website"));
    s.tv_down_to("See it on GitHub");
    // Without Crumpet Browser on the TV it goes to whatever browser there is.
    s.press(Key::Return);
    assert_eq!(*s.opened.lock().unwrap(), [PathBuf::from("https://github.com/lumen-labs/lumen")]);
    assert!(s.web_opened.lock().unwrap().is_empty());
    // With Crumpet Browser there, that is what opens it: the browser a remote can work.
    let browser = s.dirs.applications.join("Crumpet-Browser-x86_64.AppImage");
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(&browser, "").unwrap();
    s.press(Key::Return);
    let (program, args) = s.web_opened.lock().unwrap().last().cloned().expect("Crumpet Browser was started");
    assert_eq!((program, args.as_str()), (browser, "--url=https://github.com/lumen-labs/lumen"));
    assert_eq!(s.opened.lock().unwrap().len(), 1, "and not the other browser a second time");
}

/// On a TV a torrent's download shows on its page and as a row of the Library.
#[test]
fn a_torrent_download_shows_on_a_tv() {
    let s = start("linux-x64-arch", Shell::Tv);
    let hash = "00000000000000000000000000000000000000d9";
    s.app.open(&s.ui, &format!("torrent:{hash}"));
    assert!(!s.store().get_details_open() || s.store().get_details_error() != "", "not known until it is given");
    s.store().invoke_search(format!("magnet:?xt=urn:btih:{hash}&dn=Tv%20Pack").into());
    assert!(s.store().get_details_open(), "{}", s.store().get_toast());
    // What a torrent is, among what is known of it: that anyone can publish one,
    // that it is shared in public, and that what arrives is checked.
    let known: Vec<(String, String)> =
        s.store().get_glance_all().iter().map(|row| (row.title.to_string(), row.note.to_string())).collect();
    for wanted in [
        ("Not reviewed", "Anyone can publish a torrent"),
        ("Shared in public", "Others see your address"),
        ("Checked as it arrives", "Every piece is verified"),
    ] {
        assert!(known.iter().any(|(title, note)| (title.as_str(), note.as_str()) == wanted), "{wanted:?} in {known:?}");
    }
    s.store().invoke_install(0);
    // (The first time: a word on torrents, and whether to share what it downloads.)
    for _ in 0..2 {
        if s.store().get_gate() != 0 {
            s.store().invoke_gate_answer(true);
        }
    }
    assert_eq!(s.store().get_torrent_status(), "Downloading: 50%");
    assert!(s.store().get_torrent_detail().contains("People connected: 7"));
    // The Library has it in a row of downloads.
    let rows: Vec<(String, Vec<String>)> = s
        .store()
        .get_tv_library_rows()
        .iter()
        .map(|row| {
            (row.title.to_string(), row.apps.iter().map(|app| format!("{}: {}", app.name, app.summary)).collect())
        })
        .collect();
    let downloads = rows.iter().find(|(title, _)| title == "Downloads").expect("a row of downloads");
    assert_eq!(downloads.1, ["A torrent: Downloading: 50%"]);
}

#[test]
fn a_tv_library_has_a_row_for_what_the_store_is_doing() {
    let s = start("linux-x64-arch", Shell::Tv);
    let row = |s: &Session| -> Vec<(String, String)> {
        s.store()
            .get_tv_library_rows()
            .iter()
            .find(|section| section.title == "Activity")
            .map(|section| section.apps.iter().map(|card| (card.name.to_string(), card.summary.to_string())).collect())
            .unwrap_or_default()
    };
    assert!(row(&s).is_empty(), "no row while nothing is going on");
    // One is downloading and another waits behind it.
    s.app.hold_download(&s.ui, Some(("github:kestrel-sh/kestrel".into(), "Kestrel".into())));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.app.install(&s.ui, 0);
    s.app.refresh(&s.ui);
    let doing = row(&s);
    assert_eq!(doing[0].0, "Kestrel");
    assert_eq!(doing[1], ("Tidewave".to_string(), "Waiting its turn".to_string()));
    // Finished: the row says how it ended.
    s.app.hold_download(&s.ui, None);
    s.app.refresh(&s.ui);
    let ended = row(&s);
    assert!(ended[0].0 == "Tidewave" && ended[0].1.contains("Installed to"), "{ended:?}");
}

#[test]
fn a_tv_can_reach_the_projects_own_page() {
    let s = start("linux-x64-arch", Shell::Tv);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    let links: Vec<String> = s.store().get_about_links().iter().map(|link| link.to_string()).collect();
    assert_eq!(links.first().map(String::as_str), Some("https://example.invalid/quillpad"), "{links:?}");
}

#[test]
fn a_tv_reaches_the_rest_of_an_apps_page_from_more() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().invoke_open("github:kestrel-sh/kestrel".into());
    // The last row under About.
    s.activate("About");
    s.tv_down_to("Is this the same app as another listing?");
    // Saying it is the same app as another listing: its name is typed on the
    // keyboard (here, put where the keyboard puts it), found, picked and sent.
    s.activate("Is this the same app as another listing?");
    assert!(s.store().get_same_open());
    s.store().set_same_query("player".into());
    s.store().invoke_same_search("player".into());
    assert!(s.store().get_same_found().row_count() > 0);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    let picked = s.store().get_same_picked().id.to_string();
    assert!(!picked.is_empty() && s.has("Send"));
    // Sending asks GitHub's leave first; given (the demo's GitHub says yes), it goes.
    s.press(Key::Return);
    assert_eq!(s.store().get_same_state(), 1);
    assert!(s.has("Allow at GitHub"));
    s.press(Key::Return);
    assert_eq!(s.store().get_same_state(), 3, "{}", s.store().get_toast());
    assert_eq!(s.saved().settings.reported_same.len(), 1);
    s.press(Key::Return);
    assert!(!s.store().get_same_open(), "OK on Close goes back to the list");
    // The technical details open to be read, with what installing it will do, as the
    // desk's "What will happen?", and what the facts beside the list say.
    while !s.tv_on("Technical details") {
        s.press(Key::UpArrow);
    }
    assert!(!s.has("What will happen?"), "not a button of its own as well");
    s.press(Key::Return);
    assert!(s.has("What will happen when you install"));
    assert!(s.has("2.  Check it against the SHA-256 published with the release"));
    assert_eq!(s.labelled("From: GitHub").len(), 2, "beside the list, and again in full");
    // Its end is reached with Down, and what the facts said is not said again there.
    for _ in 0..20 {
        s.press(Key::DownArrow);
    }
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    assert!(s.has("Known to Crumpet Market as: github:kestrel-sh/kestrel"));
    assert!(s.has("Popularity: 23k stars on GitHub") && !s.has("Popularity: 23k stars"));
    // Back leaves each thing in turn, and the remote is where it was.
    s.press(Key::Escape);
    assert!(s.tv_on("Technical details") && s.store().get_details_open());
    s.press(Key::Escape);
    assert!(s.store().get_details_open(), "Back goes up to the tabs, not off the page");
}

#[test]
#[cfg(unix)]
fn a_tv_chooses_a_run_recipe_and_says_whether_it_worked() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:winspect/winspect","name":"Winspect",
      "author":"winspect","summary":"","version":"v0.77","label":"Installer (.exe)","file":"WinspectSetup-0.77-x64.exe",
      "path":"{root}/Applications/Windows/github.com-winspect-winspect/run","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv+windows", Shell::Tv, Some(seed));
    let folder = s.dirs.applications.join("Windows/github.com-winspect-winspect");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("run"), "#!/bin/sh\n").unwrap();
    std::fs::write(
        folder.join("recipe"),
        "# Written by Crumpet Market from the run recipe \"winspect\". Rewritten on every install.\n",
    )
    .unwrap();
    s.store().invoke_open("github:winspect/winspect".into());
    assert_eq!(s.store().get_vote_state(), 1);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.activate("Manage");
    // (The menu's own pause after it opens begins with the next look at the clock.)
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    // First in the menu: which recipe it is set up with, then whether it worked.
    assert!(s.has("Set up with: Winspect") && s.has("It worked") && s.has("It did not") && s.has("Keep this version"));
    s.press(Key::Return);
    assert!(s.store().get_recipes_open());
    assert!(s.has("Winspect on GE-Proton"), "the recipes are listed to choose from");
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(!s.store().get_recipes_open());
    assert_eq!(s.store().get_recipe_name(), "Winspect on GE-Proton");
    assert!(std::fs::read_to_string(folder.join("recipe")).unwrap().contains("GE-Proton"));
    // "It worked": leave is asked of GitHub, with what it is for, and given, the answer is
    // sent. (The recipes had the page to themselves: the remote is on Manage again.)
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    s.press(Key::Return);
    s.press(Key::DownArrow);
    assert!(s.tv_on("It worked"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(s.store().get_vote_state(), 2);
    assert!(s.has("To post it for you, Crumpet Market needs your permission at GitHub, once. GitHub calls it access to public repositories: it is what writing an issue takes. Crumpet Market uses it only to send what you ask it to send."));
    assert!(s.has("Allow at GitHub"));
    s.press(Key::Return);
    assert_eq!(s.store().get_vote_state(), 4, "{}", s.store().get_toast());
    assert_eq!(s.saved().settings.recipe_votes.len(), 1);
    // Whether it updates by itself, from the same list: OK goes round the choices.
    assert!(s.has("Updates by itself"));
    s.click("Updates by itself");
    assert_eq!(s.store().get_app_auto_update(), 1);
    assert!(s.has("Always"));
    // And the version is kept from the same list.
    assert!(!s.store().get_held());
    s.click("Keep this version");
    assert!(s.store().get_held() && s.has("Get updates again"));
    assert!(!s.has("Updates by itself"), "one kept at its version updates in no way");
}

#[test]
fn a_tv_sorts_and_narrows_a_search_and_browses_one_source_with_tiles() {
    let s = start("linux-tv", Shell::Tv);
    let rows = |s: &Session| s.store().get_tv_rows().iter().collect::<Vec<_>>();
    let tiles = |s: &Session, title: &str| -> Vec<String> {
        let row = rows(s).into_iter().find(|row| row.title == title);
        row.map(|row| row.apps.iter().map(|card| card.id.to_string()).collect()).unwrap_or_default()
    };
    // Among the first rows of the home page: the sources that can be browsed by themselves.
    let at = rows(&s).iter().position(|row| row.title == "Browse one source").expect("the row of sources");
    assert!(at <= 4, "row {at}");
    let sources = tiles(&s, "Browse one source");
    assert!(sources.contains(&"browse:github".to_string()), "{sources:?}");
    s.store().invoke_search("music".into());
    // Under the likeliest results: tiles to sort by, for what is free, and per source.
    assert_eq!(rows(&s)[1].title, "Sort and narrow");
    let narrow = tiles(&s, "Sort and narrow");
    assert_eq!(narrow[..5], ["sort:0", "sort:1", "sort:2", "sort:3", "free:"]);
    assert!(narrow.contains(&"source:".to_string()) && narrow.contains(&"source:web".to_string()), "{narrow:?}");
    // Reached with the remote, and pressed like any tile.
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_result_order(), 1, "OK on the second tile sorts by popularity");
    assert!(!s.store().get_details_open());
    s.store().invoke_open("free:".into());
    assert!(s.store().get_free_only());
    s.store().invoke_open("free:".into());
    s.store().invoke_open("source:web".into());
    let shown: Vec<String> = rows(&s)[0].apps.iter().map(|card| card.id.to_string()).collect();
    assert!(!shown.is_empty() && shown.iter().all(|id| id.starts_with("web:")), "{shown:?}");
    // One source by itself, and back to all of them.
    s.store().invoke_open("browse:github".into());
    assert_eq!(s.store().get_pinned_source(), "GitHub");
    assert_eq!(tiles(&s, "Browse one source").first().map(String::as_str), Some("browse:"));
    s.store().invoke_open("browse:".into());
    assert_eq!(s.store().get_pinned_source(), "");
}

/// The first rows there, more of them come in under it as the remote goes down the page.
#[test]
fn the_row_of_sources_on_a_tvs_home_can_be_reached_and_stays_where_it_is() {
    let s = start_with("android-arm64", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    let titles = |s: &Session| s.store().get_tv_rows().iter().map(|row| row.title.to_string()).collect::<Vec<_>>();
    let at = titles(&s).iter().position(|title| title == "Browse one source").expect("the row of sources");
    let before = titles(&s);
    s.store().invoke_row_seen(before.last().unwrap().as_str().into());
    let after = titles(&s);
    assert!(after.len() > before.len(), "the page has grown: {after:?}");
    assert_eq!(after[at], "Browse one source", "{after:?}");
    // With the remote alone, from where it starts.
    for _ in 0..at {
        s.press(Key::DownArrow);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    }
    s.press(Key::Return);
    assert_ne!(s.store().get_pinned_source(), "", "OK on its first tile browses that source");

    // What was searched for lately is right under it, within reach as well.
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true},"recent_searches":["editor"]}"#;
    let s = start_with("android-arm64", Shell::Tv, Some(seed));
    assert_eq!(titles(&s)[at..at + 2], ["Browse one source", "Recent searches"]);
}

/// Back from a search made with the remote goes to Plugins while one source chosen there is
/// being looked through, and Home otherwise.
#[test]
fn on_a_tv_back_from_a_search_goes_to_plugins_only_within_a_source_chosen_there() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    // Up to the search bar, OK, two letters, and Start on a controller to finish.
    let search = || {
        for _ in 0..12 {
            if s.focused().is_some_and(|on| on == "Search") {
                break;
            }
            s.press(Key::UpArrow);
            settle();
        }
        s.press(Key::Return);
        s.press("t");
        s.press("i");
        s.press(Key::Menu);
        settle();
        assert_eq!((s.store().get_page(), s.store().get_query().as_str()), (1, "ti"), "{:?}", s.focused());
    };
    s.tv_tab("Plugins");
    settle();
    s.press(Key::Return);
    settle();
    assert!(s.store().get_from_plugins());
    search();
    s.press(Key::Escape);
    settle();
    assert_eq!(s.store().get_page(), 6, "within the source");
    // All sources again, from the row under what it has: a search is one of the whole store.
    s.press(Key::Return);
    settle();
    s.store().invoke_open("browse:".into());
    settle();
    search();
    s.press(Key::Escape);
    settle();
    assert_eq!(s.store().get_page(), 0, "in all of them");
    // Another page gone to in between: the same.
    s.store().set_page(6);
    settle();
    s.press(Key::Return);
    settle();
    assert!(s.store().get_from_plugins());
    s.store().set_page(2);
    settle();
    assert!(!s.store().get_from_plugins(), "another page is gone to");
}

/// Plugins has its own place in the top bar. It opens on what each source has; Back from
/// one returns to its tile.
#[test]
fn a_tv_browses_one_source_from_plugins_and_back_returns_to_its_tile() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    // Past today's picks and the search, to the bar: Library, Categories, Plugins.
    for key in [Key::UpArrow, Key::UpArrow, Key::RightArrow, Key::RightArrow, Key::RightArrow, Key::Return] {
        s.press(key);
        settle();
    }
    assert_eq!(s.store().get_page(), 6);
    let tiles: Vec<String> = s.store().get_browse_tiles().iter().map(|tile| tile.name.to_string()).collect();
    assert!(tiles.len() > 2, "{tiles:?}");
    // Opened from the bar, the remote is on the first of them.
    assert!(s.tv_on(&tiles[0]), "{:?}", s.focused());
    s.press(Key::RightArrow);
    settle();
    assert!(s.tv_on(&tiles[1]), "{:?}", s.focused());
    s.press(Key::Return);
    assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (1, tiles[1].as_str()));
    s.press(Key::Escape);
    settle();
    assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (6, ""));
    assert!(s.tv_on(&tiles[1]), "{:?}", s.focused());
    // Back from an app opened there is what the source has, and then its tile again.
    s.press(Key::Return);
    settle();
    let first = s.store().get_tv_rows().iter().next().and_then(|row| row.apps.row_data(0));
    s.store().invoke_open(first.expect("it puts something forward").id);
    s.press(Key::Escape);
    settle();
    assert_eq!((s.store().get_page(), s.store().get_details_open()), (1, false));
    s.press(Key::Escape);
    settle();
    assert_eq!(s.store().get_page(), 6);
    assert!(s.tv_on(&tiles[1]), "{:?}", s.focused());
    // Under the tiles, the switches: OK on a source's own switches it off, and its tile goes.
    let sources: Vec<SourceChoice> = s.store().get_sources().iter().collect();
    assert!(sources.len() >= 2 && sources.iter().all(|c| c.on));
    s.tv_down_to(&sources[0].label);
    s.press(Key::Return);
    assert!(!s.store().get_sources().row_data(0).unwrap().on, "OK on a source switches it off");
    assert_eq!(s.saved().settings.disabled_sources, [sources[0].id.to_string()]);
    assert_eq!(s.store().get_browse_tiles().row_count(), tiles.len() - 1);
    // Everything else about sources is here, on the way down; and up again, the tiles.
    s.tv_down_to("Torrent client");
    s.tv_up_to(&sources[0].label);
    s.press(Key::UpArrow);
    settle();
    // What is searched for within a source goes back to Plugins too; a search of its own
    // goes back to Home, as any does.
    s.press(Key::Return);
    s.store().invoke_search("music".into());
    s.press(Key::Escape);
    settle();
    assert_eq!(s.store().get_page(), 6);
    s.store().invoke_search("music".into());
    s.press(Key::Escape);
    settle();
    assert_ne!(s.store().get_page(), 6);
}

/// With one source on there is nothing to choose from: no tiles, and the remote is on the
/// first switch, however Plugins was come to.
#[test]
fn a_tvs_plugins_without_tiles_start_on_the_switches() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    s.tv_tab("Plugins");
    settle();
    let sources: Vec<SourceChoice> = s.store().get_sources().iter().collect();
    // All but the first switched off with the remote. (The tiles go with the last but one.)
    for source in &sources[1..] {
        s.tv_down_to(&source.label);
        s.press(Key::Return);
        settle();
        assert!(s.tv_on(&source.label), "the remote stays on {}: {:?}", source.label, s.focused());
    }
    assert_eq!(s.store().get_browse_tiles().row_count(), 0);
    s.tv_up_to(&sources[0].label);
    // Up is the top bar, and Left the list of sections, which starts with the switches.
    s.press(Key::LeftArrow);
    settle();
    assert!(s.tv_on("Sources") && !s.has("Browse one source"), "{:?}", s.focused());
    s.press(Key::UpArrow);
    s.press(Key::DownArrow);
    settle();
    assert!(s.tv_on(&sources[0].label), "{:?}", s.focused());
    // The tiles go while the remote is on their section in the list: it is on the next.
    s.store().invoke_set_source(sources[1].id.clone(), true);
    settle();
    s.press(Key::UpArrow);
    settle();
    s.press(Key::LeftArrow);
    settle();
    assert!(s.tv_on("Browse one source"), "{:?}", s.focused());
    s.store().invoke_set_source(sources[1].id.clone(), false);
    settle();
    assert!(s.tv_on("Sources"), "{:?}", s.focused());
    s.press(Key::Return);
    settle();
    assert!(s.tv_on(&sources[0].label), "{:?}", s.focused());
    // Away and back again.
    s.store().set_page(3);
    settle();
    assert!(s.tv_on("Language"), "{:?}", s.focused());
    s.store().set_page(6);
    settle();
    assert!(s.tv_on(&sources[0].label), "{:?}", s.focused());
}

#[test]
fn a_tv_has_the_settings_the_other_layouts_have() {
    let s = start("linux-tv", Shell::Tv);
    s.store().set_page(3);
    // The look of things is under General, the first section: on a TV, how the
    // computer and phone layouts look, since a TV is always dark.
    s.press(Key::DownArrow);
    s.tv_down_to("Theme of the computer and phone layouts");
    // OK on the theme goes round its three choices.
    assert_eq!(s.store().get_theme_mode(), 0);
    s.press(Key::Return);
    assert_eq!(s.store().get_theme_mode(), 1);
    assert_eq!(s.saved().settings.theme, "light");
    s.press(Key::Return);
    s.press(Key::Return);
    assert_eq!(s.store().get_theme_mode(), 0);
    // Down in Storage: asking where each download goes is switched with OK.
    s.tv_down_to("Ask where to save each download");
    assert!(!s.store().get_ask_where());
    s.press(Key::Return);
    assert!(s.store().get_ask_where());
    // In Plugins, Torrents: the client goes round those there are, and each brings its
    // own rows.
    s.store().set_page(6);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    s.tv_down_to("Torrent client");
    let client = s.store().get_torrent_client();
    s.press(Key::Return);
    assert_ne!(s.store().get_torrent_client(), client);
    while s.store().get_torrent_client() != 2 {
        s.press(Key::Return);
    }
    assert!(s.has("Connect to qBittorrent") && s.has("Address of qBittorrent's web interface"));
    let a_moment = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    // Just above, the person's own sources: an address is typed on the keyboard, and
    // Back puts the keyboard away with nothing added.
    s.tv_up_to("Add a store");
    assert!(s.store().get_added_stores().row_count() == 0);
    s.press(Key::Return);
    assert_eq!(s.store().get_osk_target(), 5, "OK brings up the keyboard for it");
    assert!(s.has("What you have typed"));
    s.press(Key::Escape);
    assert_eq!(s.store().get_osk_target(), 0);
    assert!(s.store().get_added_stores().row_count() == 0);
    // A store that is added puts its rows above, and the remote stays where it was.
    let signed_in = || s.store().get_store_accounts().row_data(0).map(|row| row.account);
    s.store().invoke_add_store("meadow.example".into());
    s.store().invoke_gate_answer(true);
    assert_eq!(signed_in(), Some(1));
    a_moment();
    s.press(Key::Return);
    assert_eq!(s.store().get_osk_target(), 5, "still on the row that adds one: {:?}", s.focused());
    s.press(Key::Escape);
    // Signed in to with the remote; out again, and taken out, with a second OK for each.
    s.tv_up_to("Sign in to Meadow");
    s.press(Key::Return);
    assert_eq!(signed_in(), Some(2));
    s.press(Key::Return);
    assert_eq!(signed_in(), Some(2), "asked first");
    s.press(Key::Return);
    assert_eq!(signed_in(), Some(1));
    s.tv_down_to("Remove the store Meadow");
    s.press(Key::Return);
    // The store's accounts are gone before the second OK: it is not another row's.
    let accounts = s.store().get_store_accounts();
    s.store().set_store_accounts(slint::ModelRc::default());
    a_moment();
    s.press(Key::Return);
    assert_eq!(s.store().get_added_stores().row_count(), 1, "the first OK no longer counts");
    s.store().set_store_accounts(accounts);
    a_moment();
    // Nor where another store has come to be on that row by then.
    let stores = s.store().get_added_stores();
    let meadow = stores.row_data(0).unwrap();
    let another = crumpet_market::StoreRow { id: "another".into(), name: "Another".into(), ..meadow.clone() };
    let asks = || {
        let rows =
            ["Remove the store Meadow", "Remove the store Another"].into_iter().flat_map(|name| s.labelled(name));
        rows.filter_map(|row| row.accessible_description()).any(|said| said.starts_with("Press OK again"))
    };
    s.press(Key::Return);
    assert!(asks());
    s.store().set_added_stores(slint::ModelRc::new(slint::VecModel::from(vec![another, meadow])));
    a_moment();
    assert!(!asks());
    s.store().set_added_stores(stores);
    a_moment();
    s.press(Key::Return);
    s.press(Key::Return);
    assert_eq!(s.store().get_added_stores().row_count(), 0, "{}", s.store().get_toast());
    a_moment();
    // The last of the torrent rows: the Internet Archive.
    s.tv_down_to("Search the Internet Archive");
    let unstated = s.store().get_archive_unstated();
    let archive = s.store().get_archive_search();
    s.press(Key::Return);
    assert!(s.store().get_archive_unstated() != unstated || s.store().get_archive_search() != archive);
    // Under it, where whoever owns something there has it taken down.
    s.tv_down_to("Copyright and takedowns");
    s.press(Key::Return);
    let opened = s.opened.lock().unwrap().last().cloned().unwrap_or_default();
    assert!(opened.to_string_lossy().ends_with("/docs/COPYRIGHT.md"), "{opened:?}");
}

/// Back goes up one level at a time: from a setting to the list of sections, and only
/// from there to Home. On an app's page, Left stops at the first button; Back leaves.
#[test]
fn on_a_tv_back_goes_up_one_level_and_left_does_not_leave_a_page() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    s.press(Key::Return);
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Back);
    assert_eq!(s.store().get_page(), 3, "Back from a setting stays in Settings");
    // On the list of sections, on the first: OK goes back into it, on its first row.
    s.press(Key::Return);
    assert!(s.tv_on("Language"), "back in the section, on its first row");
    s.press(Key::Back);
    s.press(Key::Back);
    assert_eq!(s.store().get_page(), 0, "and from the list of sections, Home");

    s.app.open(&s.ui, "github:tidewave/tidewave");
    for _ in 0..4 {
        s.press(Key::LeftArrow);
    }
    assert!(s.store().get_details_open(), "Left does not leave the page");
    s.press(Key::Back);
    assert!(!s.store().get_details_open(), "Back does");
}

/// Signing out on a TV takes two presses of OK: the first only asks, as the row says.
/// Moving away, it asks nothing more.
#[test]
fn on_a_tv_signing_out_takes_a_second_ok() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,"github_token":"a-token"}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    s.tv_tab("Settings");
    // Into a section, Left to the list of them, down to the fourth, Accounts: GitHub
    // first.
    s.press(Key::Return);
    s.press(Key::LeftArrow);
    for _ in 0..3 {
        s.press(Key::DownArrow);
    }
    s.press(Key::Return);
    assert!(s.tv_on("Signed in to GitHub"));
    assert!(s.store().get_has_token());
    s.press(Key::Return);
    assert!(s.store().get_has_token(), "one OK only asks");
    let row = s.labelled("Signed in to GitHub").into_iter().next().expect("the GitHub row");
    let said = row.accessible_description().unwrap_or_default();
    assert!(said.starts_with("Press OK again"), "and its row says so: {said}");
    // Moved away and back: asked nothing.
    s.press(Key::UpArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_has_token(), "moving away undid the asking");
    s.press(Key::Return);
    assert!(!s.store().get_has_token(), "the second OK signs out");
}

/// What is typed on a phone takes the place of what had been typed with the remote,
/// in whatever the keyboard was typing into, and the highlight goes to the key that
/// finishes.
#[test]
fn what_a_phone_types_lands_where_the_keyboard_was_typing() {
    let s = start("linux-tv", Shell::Tv);
    let store = s.store();
    // A setting (an address), typed partly with the remote first.
    store.set_osk_target(5);
    store.set_tv_typed("htt".into());
    s.app.typed_on_phone(&s.ui, "  http://nas.local:9696  ");
    assert_eq!(store.get_tv_typed(), "http://nas.local:9696");
    let at = store.get_osk_at() as usize;
    assert!(store.get_osk_keys().row_data(at).unwrap().go, "the highlight is on the key that finishes");
    assert!(store.get_toast().contains("phone"), "{}", store.get_toast());
    // A review's words, held to the ratings service's limit.
    store.set_osk_target(2);
    s.app.typed_on_phone(&s.ui, &"word ".repeat(2000));
    assert_eq!(store.get_review_text().chars().count(), crumpet_fetch::reviewing::TEXT_LIMIT);
    // The search.
    store.set_osk_target(0);
    s.app.typed_on_phone(&s.ui, "firefox");
    assert_eq!(store.get_query(), "firefox");
    // The keyboard coming up offers no code by itself: that is asked for.
    store.invoke_osk_open();
    assert_eq!(store.get_handoff_address(), "");
}

/// The TV's keyboard: letters as on a keyboard at a desk, shift and delete at the
/// ends of the last row of letters, and one row under them of the same few keys. A
/// review's words get a key for a new line. Typing on a phone is the last key, and
/// nothing answers on the network until it is pressed; a secret is given no such key.
#[test]
fn a_tvs_keyboard_lies_as_a_desks_does_and_a_phone_types_only_when_asked() {
    let s = start("linux-tv", Shell::Tv);
    let store = s.store();
    let keys = |store: &Store| -> Vec<crumpet_market::OskKey> { store.get_osk_keys().iter().collect() };
    let labels = |store: &Store| -> Vec<String> { keys(store).iter().map(|key| key.label.to_string()).collect() };
    // A review's words.
    store.set_osk_target(2);
    store.invoke_osk_open();
    let said = labels(&store);
    assert_eq!(said[..10].join(""), "qwertyuiop");
    assert_eq!(said[10..19].join(""), "asdfghjkl");
    assert_eq!((said[19].as_str(), said[29].as_str()), ("shift", "delete"), "{said:?}");
    assert_eq!(said[30..34], ["123", "space", "New line", "done"], "{said:?}");
    assert_eq!(store.get_osk_rows(), 4, "the way to a phone is in the strip under the keys");
    let last = keys(&store).len() - 1;
    assert!(keys(&store)[last].phone && said[last].starts_with("Write it on your phone"));
    // A new line is typed as one.
    store.set_review_text("One".into());
    assert!(!store.invoke_osk_tap(32));
    store.invoke_osk_type("T".into());
    assert_eq!(store.get_review_text(), "One\nT");
    // Asked for, the phone's page is offered; put away again, it is gone.
    assert_eq!(store.get_handoff_address(), "");
    assert!(!store.invoke_osk_tap(last as i32));
    assert_ne!(store.get_handoff_address(), "");
    store.invoke_osk_phone_stop();
    assert_eq!(store.get_handoff_address(), "");
    // A search is one line: no key for another.
    store.set_osk_target(0);
    store.invoke_osk_open();
    assert!(!labels(&store).iter().any(|label| label == "New line"));
    assert_eq!(labels(&store)[30..33], ["123", "space", "search"]);
    // A secret is never typed on a phone: its keyboard has no such key.
    store.set_osk_target(5);
    store.set_osk_secret(true);
    store.invoke_osk_open();
    assert!(!keys(&store).iter().any(|key| key.phone));
}

/// The button a review is sent with says what it does: Crumpet Market posts to the
/// open service itself; a store that takes a review only in its own box is opened,
/// and the button says that, not "post".
#[test]
fn the_button_for_a_review_says_whether_it_posts_or_opens_the_stores_page() {
    use crumpet_fetch::reviewing::{open_place, Place};
    let s = start("linux-tv", Shell::Tv);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.app.offer_review_at(&s.ui, vec![open_place("org.example.Tidewave")]);
    assert_eq!(s.store().get_review_button(), "Post to Linux app stores");
    let steam = Place {
        id: "steam".into(),
        name: "Steam".into(),
        from_here: false,
        target: "https://store.steampowered.com/app/1/".into(),
        note: "Opens Steam's page with your words copied, ready to paste.".into(),
        key: "1".into(),
        account: false,
    };
    // (On a TV a store's own page cannot post for the person: its window is not
    // one a remote can work.)
    s.app.offer_review_at(&s.ui, vec![steam]);
    assert_eq!(s.store().get_review_button(), "Open Steam to post");
    assert!(s.store().get_review_copies() && !s.store().get_review_from_here());
}

/// On a TV, the Library's Favourites row starts with a tile that installs them all,
/// while some are not here yet.
#[test]
fn a_tv_installs_its_favourites_from_a_tile() {
    let s = start("linux-tv", Shell::Tv);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.store().invoke_toggle_favourite();
    let favourites = |s: &Session| -> Vec<String> {
        let rows = s.store().get_tv_library_rows();
        let row = rows.iter().find(|row| row.title == "Favourites").expect("the row");
        row.apps.iter().map(|card| card.id.to_string()).collect()
    };
    let ids = favourites(&s);
    assert_eq!(ids.first().map(String::as_str), Some("install:favourites"), "{ids:?}");
    assert!(ids.contains(&"github:tidewave/tidewave".to_string()));
    s.store().invoke_open("install:favourites".into());
    let toast = s.store().get_toast().to_string();
    assert!(
        toast.starts_with("Installing 1 app") || toast.starts_with("None of them") || toast.contains("Open these"),
        "{toast}"
    );
}

/// A secret typed on the TV (qBittorrent's password, an indexer's key) is never offered
/// to a phone to type: the phone's page is plain http on the home network.
#[test]
fn a_secret_is_never_typed_on_a_phone() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().invoke_set_torrent_client(2);
    s.tv_tab("Plugins");
    assert_eq!(s.store().get_page(), 6);
    // An address may be typed on a phone.
    s.tv_down_to("Address of qBittorrent's web interface");
    s.press(Key::Return);
    assert!(!s.store().get_osk_secret() && s.app.phone_may_type(&s.ui));
    s.press(Key::Escape);
    // The password may not, and what a phone sent anyway goes nowhere.
    s.tv_down_to("Password to sign in to qBittorrent with");
    s.press(Key::Return);
    assert!(s.store().get_osk_secret(), "the password row marks what is typed as a secret");
    assert!(!s.app.phone_may_type(&s.ui));
    s.app.typed_on_phone(&s.ui, "hunter2");
    assert_eq!(s.store().get_tv_typed(), "");
}

#[test]
fn a_tv_games_page_has_a_row_of_achievements_to_move_along() {
    use crumpet_fetch::achievements::Achievement;
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "steam:620");
    let one = |name: &str, earned: Option<u64>, hidden: bool| Achievement {
        name: name.into(),
        about: format!("About {name}"),
        earned,
        percent: Some(50.0),
        hidden,
    };
    s.app.show_achievements(
        &s.ui,
        &[one("First", Some(0), false), one("Second", None, false), one("Third", None, false)],
    );
    let (first, second, third) = (
        "First. About First. Earned. 50% of players have it",
        "Second. About Second. Not earned yet. 50% of players have it",
        "Third. About Third. Not earned yet. 50% of players have it",
    );
    // Under their tab; Right moves along the row and stops at its end.
    s.activate("Achievements");
    s.press(Key::DownArrow);
    assert!(s.tv_on(first));
    s.press(Key::RightArrow);
    assert!(s.tv_on(second));
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    assert!(s.tv_on(third), "the last stays highlighted");
    // Up goes to the tabs, and Down comes back to it.
    s.press(Key::UpArrow);
    assert!(!s.tv_on(third));
    s.press(Key::DownArrow);
    assert!(s.tv_on(third));
    // Only hidden ones not yet earned: said, with no row for the remote to rest on.
    s.app.show_achievements(&s.ui, &[one("Secret", None, true)]);
    assert!(
        s.store().get_achievements_hidden() != ""
            && !s.has("Secret. About Secret. Not earned yet. 50% of players have it")
    );
    s.press(Key::RightArrow);
    s.press(Key::UpArrow);
    s.press(Key::DownArrow);
    assert!(s.store().get_details_open());
}

/// A TV recommends only what belongs on a TV; a search there still finds the rest,
/// each saying what kind of device it was made for where something says so, and
/// "not checked" where nothing does (never "for desktop" by guess).
#[test]
fn a_tv_recommends_what_belongs_on_a_tv_and_finds_the_rest() {
    let s = start("linux-tv", Shell::Tv);
    for row in s.store().get_tv_rows().iter() {
        for card in row.apps.iter() {
            assert!(!card.alert.starts_with("For "), "{}: {} ({})", row.title, card.name, card.alert);
        }
    }
    s.store().invoke_search("lumen".into());
    let lumen = s.store().get_results().iter().find(|card| card.id == "github:lumen-labs/lumen").expect("found");
    // Nothing of its own says what it needs: no "For desktop", and not checked on TVs.
    assert_eq!(lumen.alert, "");
    assert_eq!(lumen.fit, 5);
    // Not on a desktop, where all of them are for one.
    let desk = start("linux-x64-debian", Shell::Desktop);
    desk.store().invoke_search("lumen".into());
    assert!(desk.store().get_results().iter().all(|card| card.alert != "For desktop"));
}

/// A TV's Library has the buttons a desk's has, in two lines the remote meets in the
/// order they are read: the system's own, then "Update all" and the apps'. While
/// something is being updated they stay where they are, and do nothing.
#[test]
fn the_tv_library_has_the_systems_buttons_and_the_apps_on_lines_of_their_own() {
    let platform = crumpet_fetch::platform::Platform::preset("linux-x64-fedora").unwrap();
    let host = std::sync::Arc::new(crumpet_fetch_install::os::demo_host(&platform).file("/run/reboot-required", ""));
    let seed = Some(r#"{"settings":{"welcomed":true}}"#);
    let s = start_on("linux-x64-fedora", Shell::Tv, seed, Some(host.clone()));
    s.app.check_system(&s.ui, false);
    // From today's picks: Up to search, Up to the tabs, Right to Library, OK.
    for key in [Key::UpArrow, Key::UpArrow, Key::RightArrow, Key::Return] {
        s.press(key);
    }
    assert_eq!(s.store().get_page(), 2);
    for button in ["Update system", "Update firmware", "Restart now", "Update all", "Check again"] {
        assert!(s.has(button), "{button}");
    }
    // It opens on the apps, so that one OK never starts a system update; above them
    // the system's line first, left to right; then the line under it.
    assert!(!s.tv_on("Update system"), "not on the system's update");
    s.tv_up_to("Update system");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Update firmware"));
    s.press(Key::RightArrow);
    assert!(s.tv_on("Restart now"));
    s.press(Key::DownArrow);
    assert!(s.tv_on("Update all"));
    s.press(Key::UpArrow);
    assert!(s.tv_on("Update system"));
    // They are drawn on one line, the apps' first: sideways goes through them all.
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Check again"), "Left of the system's first is the apps' last");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Update system"));
    // While something is being installed nothing more is started, and nothing moves.
    s.store().set_system_state(4);
    assert!(s.has("Update system") && s.has("Update all"), "the buttons stay");
    s.press(Key::Return);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Update all"));
    s.press(Key::Return);
    assert!(host.streamed.lock().unwrap().is_empty(), "nothing was run");
    // Back to waiting: OK on "Update system" asks the system's tools.
    s.store().set_system_state(3);
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert!(!host.streamed.lock().unwrap().is_empty(), "the system's update was started");
}

/// A TV's tiles of the sources to browse say what each is and what it does for the
/// person, as a desk's panel of them does; and the pages are not made again for
/// nothing.
#[test]
fn a_source_to_browse_says_what_it_is_and_rows_that_did_not_change_are_kept() {
    let s = start("linux-x64-fedora", Shell::Tv);
    let rows = s.store().get_tv_rows();
    let browse = rows.iter().find(|row| row.look == 11).expect("the row of sources");
    let tiles = s.store().get_browse_tiles();
    assert_eq!(tiles.row_count(), browse.apps.row_count(), "one of each, in step");
    for (card, tile) in browse.apps.iter().zip(tiles.iter()) {
        assert_eq!(card.name, tile.name);
        assert!(!tile.about.is_empty() && !tile.status.is_empty(), "{}", tile.name);
    }
    let github = tiles.iter().find(|tile| tile.name == "GitHub").expect("GitHub");
    assert_eq!(github.about, "Open-source projects, from their makers' release pages");
    // Made again with nothing different, the rows are the ones that were there: the
    // list itself, and each row's own list of cards.
    let first = rows.row_data(1).unwrap().apps;
    s.app.refresh(&s.ui);
    assert!(s.store().get_tv_rows() == rows, "the same list");
    assert!(s.store().get_tv_rows().row_data(1).unwrap().apps == first, "and the same cards in it");
    // The desk's panel says the same of it. (Last: pictures are kept per thread, at
    // the size of the layout that asked last.)
    let desk = start("linux-x64-fedora", Shell::Desktop);
    let panel = desk.store().get_home_sources().iter().find(|tile| tile.name == "GitHub").unwrap();
    assert_eq!((panel.about, panel.status), (github.about.clone(), github.status.clone()));
}

#[test]
fn a_tv_has_what_the_desk_has_the_welcome_the_comparison_and_the_rest() {
    // The first start says what Crumpet Market is, once; OK has read it.
    let s = start_with("linux-tv", Shell::Tv, None);
    assert!(s.store().get_show_welcome() && s.has("Welcome to Crumpet Market") && s.has("Got it"));
    s.press(Key::DownArrow);
    assert!(s.store().get_show_welcome(), "nothing behind it is moved about meanwhile");
    s.press(Key::Return);
    assert!(!s.store().get_show_welcome() && !s.has("Welcome to Crumpet Market"));
    assert!(s.saved().settings.welcomed);
    // A made-up catalog says so on a TV too.
    assert!(s.has("Demo catalogue"));

    // Apps that do the same job, side by side, after more like it. (Without motion: the
    // page is where it is going at once, as the test's clock stands still.)
    let s = start_with("linux-x64-arch", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.tv_down_to("Compare side by side");
    s.activate("Compare side by side");
    for said in ["Rating", "Licence", "Security", "Used by", "Reviewed by Flathub, Sandboxed", "8.3k installs a month"]
    {
        assert!(s.has(said), "the comparison does not say {said}");
    }
    s.press(Key::Escape);
    assert!(s.has("Compare side by side") && !s.has("Used by"), "Back closes the table, not the list");

    // What was searched for lately is a row of Home, to search again with one press.
    let s = start("linux-tv", Shell::Tv);
    s.app.search(&s.ui, "kestrel");
    s.app.leave_search(&s.ui);
    let recent = s.store().get_tv_rows().iter().find(|row| row.title == "Recent searches").expect("no such row");
    let again: Vec<String> = recent.apps.iter().map(|card| card.name.to_string()).collect();
    assert_eq!(again, ["kestrel"]);
    s.store().invoke_open("recent:kestrel".into());
    assert_eq!(s.store().get_query(), "kestrel");
    assert!(s.store().get_tv_rows().iter().any(|row| row.title.starts_with("Top results")));

    // Settings says what leaves the device, occasion by occasion.
    let s = start("linux-tv", Shell::Tv);
    s.store().set_page(3);
    s.press(Key::DownArrow);
    s.tv_down_to("More about an app");
    s.tv_down_to("What leaves this device");
    s.press(Key::RightArrow);
    s.tv_down_to("Signing in: Only the store signed in to");
}

/// Beside an app's main button a TV shows the three things most worth knowing and
/// how many there are in all; OK on them lists every one. What an install is doing
/// can be read while it goes, and a source's figures are its own.
#[test]
fn a_tv_lists_all_that_is_known_of_an_app_and_shows_what_an_install_is_doing() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();
    assert_eq!(store.get_glance().row_count(), 3, "three beside the button");
    let all = store.get_glance_all();
    assert!(all.row_count() > 3, "and the rest one press away");
    // A warning is never left out for something good: none of the three is a tick
    // while a warning waits in the list.
    let marks: Vec<i32> = all.iter().map(|check| check.mark).collect();
    let warnings = marks.iter().filter(|mark| **mark == 2 || **mark == 3).count();
    assert!(marks.iter().take(warnings.min(3)).all(|mark| *mark == 2 || *mark == 3), "{marks:?}");
    // Every one has a few words under it that fit beside the button.
    assert!(all.iter().all(|check| check.note.chars().count() <= 40), "short lines");
    assert!(s.has(&format!("All {} things about it", all.row_count())));
    // Right from the last button is the column; OK goes to all of them, under Safety;
    // Back goes up to the tabs, and from there to the button.
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    assert!(s.has("What is known about it") && s.tv_on(&said_of(&all.row_data(0).unwrap())));
    s.press(Key::Escape);
    assert!(store.get_details_open());
    s.press(Key::UpArrow);
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    // A project's figures are its stars and its downloads, not a rating made up.
    let app = store.get_app();
    assert!(app.fig1_note.contains("GitHub") && !app.fig1.contains('★'), "{} {}", app.fig1, app.fig1_note);
    // While it installs, the progress says so and opens the log.
    store.set_install_state(1);
    store.set_install_progress(0.4);
    store.set_install_live("Fetching the file".into());
    assert!(s.has("Downloading  ·  40%") && s.has("Pause") && s.has("Cancel"));
    // (Left off the column, then Left from Pause to the progress.)
    s.press(Key::LeftArrow);
    s.press(Key::LeftArrow);
    s.press(Key::Return);
    assert!(s.has("Installing Tidewave") && s.has("Save to a file"));
    s.press(Key::Escape);
    // Paused, it can be carried on with; failed, the log is still to be had.
    store.set_install_state(4);
    assert!(s.has("Paused  ·  40%") && s.has("Resume"));
    store.set_install_state(3);
    store.set_install_message("It could not be fetched.".into());
    store.set_install_log("Fetching the file".into());
    assert!(s.has("Try again") && s.has("See the log"));
    // No tab is called "This app": what is not installed has nothing to manage.
    assert!(!s.has("This app") && !s.has("Manage"));
}

#[test]
fn a_tv_shows_what_is_under_each_tab_of_an_apps_page() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();
    // Overview says what it is in its makers' words, under that name.
    s.press(Key::DownArrow);
    assert!(s.has("What it is"));
    // Safety: the security review to read, and what is known of it as a list, warnings
    // first, beside the review; OK on one tells it in full, and Back closes that.
    while !s.has("What is known about it") {
        s.press(Key::RightArrow);
    }
    assert!(!s.has("What will happen when you install"), "that is with the technical details");
    let all = store.get_glance_all();
    let first = all.row_data(0).unwrap();
    assert!(first.mark == 2 || first.mark == 3, "a warning first: {}", first.title);
    s.press(Key::DownArrow);
    assert!(s.tv_on("Read the security review"));
    s.press(Key::Return);
    assert!(s.has("Security review") && s.has("OK or Back to close."));
    s.press(Key::Return);
    assert!(!s.has("Security review") && s.tv_on("Read the security review"));
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.has("OK or Back to close.") && s.has(&format!("About {}", store.get_app().name)));
    s.press(Key::Escape);
    assert!(s.has("What is known about it") && store.get_details_open());
    s.press(Key::Escape);

    // What is sold to add to it has a tab of its own, with how many there are;
    // OK on a card is that add-on's page.
    let card = |name: &str, price: &str| AppCard {
        id: "github:kestrel-sh/kestrel".into(),
        name: name.into(),
        price: price.into(),
        ..Default::default()
    };
    store.set_add_ons(slint::ModelRc::new(slint::VecModel::from(vec![
        card("Expansion", "$9.99"),
        card("Soundtrack", "Free"),
    ])));
    assert!(s.has("Add-ons") && !s.has("Open Soundtrack"));
    while !s.has("Open Soundtrack") {
        s.press(Key::LeftArrow);
        if s.has("What it is") {
            s.press(Key::RightArrow);
        }
    }
    s.press(Key::DownArrow);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
    assert!(s.has("Expansion") && s.has("$9.99"));
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(store.get_app().id, "github:kestrel-sh/kestrel", "the add-on's own page");
    // Back is the page it was opened from. (Its add-ons were made up above, and are
    // not there when the page is asked for again.)
    s.press(Key::Escape);
    assert_eq!(store.get_app().id, "github:tidewave/tidewave", "back on the page it came from");
    assert!(store.get_details_open());
    // And the remote is at home on it: on its row of tabs (the tab it was under is
    // gone with the made-up add-ons), from where every tab is a few presses away.
    for _ in 0..12 {
        if s.has("What is known about it") {
            break;
        }
        s.press(Key::RightArrow);
    }
    assert!(s.has("What is known about it"), "Safety is reached after coming back");
    // (A page opened afresh for what follows.)
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();

    // What its makers posted is under News: a card each, saying what sort of post
    // it is and what it carries; OK opens it to read, with the way to the whole.
    let post = |kind: i32, title: &str, attached: &str| crumpet_market::NewsRow {
        kind,
        title: title.into(),
        text: "Words of the post.".into(),
        link: "https://example.org/post".into(),
        attached: attached.into(),
        ..Default::default()
    };
    store.set_news(slint::ModelRc::new(slint::VecModel::from(vec![
        post(0, "Version 3.5.0", ""),
        post(1, "A word from us", "video"),
    ])));
    s.press(Key::DownArrow);
    // (So many presses at most: a tab that is never reached fails, and does not spin.)
    for _ in 0..12 {
        if s.has("A word from us") {
            break;
        }
        s.press(Key::RightArrow);
    }
    assert!(s.has("A word from us"), "News is one of the tabs");
    assert!(s.has("New version") && s.has("Announcement"));
    s.press(Key::DownArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.has("Read it there  ↗") || s.has("Watch and read it there  ↗"));
    s.press(Key::Return);
    // (With no Crumpet Browser on the device, the system's own opener is asked.)
    assert_eq!(s.opened.lock().unwrap().last(), Some(&PathBuf::from("https://example.org/post")));
    s.press(Key::Escape);
    assert!(!s.has("Read it there  ↗") && s.has("A word from us"));
    s.press(Key::Escape);

    // Reviews: each store that has them is a row in its own terms. Steam asks
    // whether people recommend a game, so its figure is a share and each review
    // carries its verdict; and going down the list asks for more.
    let row = |id: &str, name: &str, figure: &str, percent: bool, on: bool| crumpet_market::ReviewStore {
        id: id.into(),
        name: name.into(),
        figure: figure.into(),
        note: "recommend it".into(),
        percent,
        on,
        hue: 0,
    };
    store.set_review_stores(slint::ModelRc::new(slint::VecModel::from(vec![
        row("steam:1", "Steam", "94%", true, true),
        row("gog:1", "GOG", "★ 4.3", false, false),
    ])));
    store.set_review_word("Very positive".into());
    store.set_review_share(0.94);
    store.set_review_yes("960k recommend it".into());
    let said = |verdict: i32, n: usize| crumpet_market::ReviewRow {
        verdict,
        title: if verdict == 1 { "Recommended".into() } else { "Not recommended".into() },
        text: format!("What number {n} thought.").into(),
        ..Default::default()
    };
    store.set_reviews(slint::ModelRc::new(slint::VecModel::from(
        (0..6).map(|n| said(1 + (n % 2) as i32, n)).collect::<Vec<_>>(),
    )));
    while !s.has("Very positive") {
        s.press(Key::LeftArrow);
    }
    assert!(s.has("94%") && s.has("★ 4.3") && s.has("960k recommend it"));
    assert!(s.has("Recommended") && s.has("Not recommended") && !s.has("★★★★★"));
    assert!(!s.has("More reviews"), "they carry on by themselves");
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.has("What number 0 thought."), "OK reads the one the remote is on");
    s.press(Key::Escape);
    // Left is the stores; OK on another asks for that store's reviews.
    s.press(Key::LeftArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(store.get_review_stores().row_data(1).unwrap().on, "GOG is the one chosen");
}

/// A TV's settings say what the highlighted one is and does, beside the list, in the
/// words the desk has under the same setting: both read them from one place.
#[test]
fn a_tvs_settings_say_what_the_highlighted_one_does() {
    let s = start("linux-tv", Shell::Tv);
    s.store().set_page(3);
    s.press(Key::DownArrow);
    s.tv_down_to("Reduce motion");
    let motion = "Reduce motion: pages and buttons change at once instead of moving.";
    assert!(s.has(motion), "nothing is said of the highlighted setting");
    // It follows the highlight.
    s.tv_down_to("More about an app");
    assert!(!s.has(motion));
    assert!(s.has(
        "What an app's page tells beside its own store's words is asked of other places, such as Wikipedia, ProtonDB \
         and the ratings service. Each is a plugin, and can be switched off by itself."
    ));
}

#[test]
fn a_game_is_driven_the_same_from_whichever_shop_it_comes() {
    use crumpet_fetch::model::AppSummary;
    let s = start("linux-x64-arch", Shell::Tv);
    let mut steam = AppSummary::new(AppId::parse("steam:770011").unwrap(), "Harbour Lights");
    let gog = AppSummary::new(AppId::parse("gog:770012").unwrap(), "Harbour Lights");
    // GOG says nothing of controllers: by itself its copy is not checked on TVs.
    assert_eq!(s.app.card(&gog).fit, 5);
    // Steam says a controller drives it, and the two are known to be one game: the
    // copy from GOG is marked workable on a TV as the one from Steam is, on its tile
    // and so on its page, whose tag and check are the card's.
    steam.controls.gamepad = true;
    crumpet_fetch::merge::remember([&steam, &gog]);
    assert_eq!((s.app.card(&steam).fit, s.app.card(&gog).fit), (2, 2));
    // What the store itself warns of is told by what it is about, not "Worth knowing".
    s.click("Tidewave");
    s.store().set_warning("This is a pre-release. It may be unfinished or unstable.".into());
    s.app.show_glance(&s.store());
    let titles: Vec<String> = s.store().get_glance_all().iter().map(|check| check.title.to_string()).collect();
    assert!(titles.iter().any(|title| title == "Pre-release version"), "{titles:?}");
    assert!(!titles.iter().any(|title| title == "Worth knowing"), "{titles:?}");
}

/// What an app is wraps once under its name; longer, it is cut with "Read more",
/// which the remote reaches from the sources and which opens the whole of it.
#[test]
fn a_tv_wraps_what_an_app_is_once_and_reads_the_rest_from_read_more() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    // A line or two: all of it shows, and there is nothing more to press.
    assert!(!s.has("Read more of what it is"), "a short line is shown whole");
    let mut app = s.store().get_app();
    app.summary = "A music player for local libraries and self-hosted servers, with gapless playback, \
        replay gain, smart playlists, lyrics that follow the song, a mini player that stays on top, \
        and a remote you can use from your phone while it plays in the next room over the network."
        .into();
    s.store().set_app(app);
    assert!(s.has("Read more of what it is"), "more than two lines: cut, with a way to the rest");
    // Up from the page's first buttons is "Read more"; OK opens the whole of it.
    assert!(!s.has("Reading"));
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert!(s.has("Reading"), "the whole description, opened to read");
    assert!(s.store().get_details_open(), "still on the app's page");
}

/// On a TV, Remove on an app installed from a package file says, as it asks to be
/// pressed again, what else goes with it and why.
#[test]
fn a_tv_says_what_removing_a_package_takes_while_it_asks() {
    let s = start("linux-x64-debian", Shell::Tv);
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    assert_eq!(s.saved().shared.library[0].package, "apt:lumen", "its first file here is the .deb");
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    let short = "This also removes its system settings.";
    assert!(!s.has(short), "said with the question, not before");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    s.press(Key::Return);
    s.tv_down_to("Remove");
    s.press(Key::Return);
    assert!(s.has("Press OK again to remove Lumen from this TV"));
    let long = "Crumpet Market installed it from a package file, so apt removes it together with the settings it keeps on the system, such as a software source it set up. Your own files stay.";
    assert!(s.has(&format!("{short} {long}")), "in the menu, under the question");
}

/// On a TV, Remove on an Android app says, as it asks to be pressed again, that what was saved
/// in it goes too: in the menu, and to a screen reader, which is told only of the row.
#[test]
#[cfg(target_os = "linux")]
fn a_tv_says_that_what_was_saved_in_an_android_app_goes_too() {
    let seed = r#"{"settings":{"welcomed":true},"library":[
      {"id":"github:tidewave/tidewave","name":"Tidewave","version":"v3.3.0","store_managed":true,
       "path":"{root}/Applications/PLACE/run","installed_at":1700000000}]}"#;
    let says = "This uninstalls it from this device, with everything you saved in it.";
    for (place, takes) in [("Android/org.example.tidewave", true), ("Tidewave", false)] {
        let s = start_with("linux-x64-arch+android", Shell::Tv, Some(&seed.replace("PLACE", place)));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        while !s.tv_on("Manage") {
            let before = s.focused();
            s.press(Key::RightArrow);
            assert_ne!(s.focused(), before, "Manage is beside the main button");
        }
        s.press(Key::Return);
        s.tv_down_to("Remove");
        assert!(!s.has(says), "said with the question, not before");
        s.press(Key::Return);
        let asks = "Press OK again to remove Tidewave from this TV";
        assert!(s.tv_on(asks), "on {:?}", s.focused());
        assert_eq!(s.has(says), takes, "{place}");
        let told: Vec<_> = s.labelled(asks).iter().filter_map(|row| row.accessible_description()).collect();
        assert_eq!(told.iter().any(|told| told == says), takes, "{place}: {told:?}");
        // While something of its is coming down, Remove is under a tab, and says the same.
        s.press(Key::Escape);
        s.store().set_install_state(1);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
        s.activate("Manage");
        s.tv_down_to("Remove");
        assert!(!s.has(says));
        s.press(Key::Return);
        assert!(s.tv_on(asks), "on {:?}", s.focused());
        assert_eq!(s.has(says), takes, "{place}, under the tab");
        let told: Vec<_> = s.labelled(asks).iter().filter_map(|row| row.accessible_description()).collect();
        assert_eq!(told.iter().any(|told| told.ends_with(says)), takes, "{place}: {told:?}");
    }
}

/// On a TV, a Flatpak installed from its page is removed from the menu of Manage, beside
/// the main button: OK asks, OK again has Flatpak uninstall it.
#[test]
#[cfg(unix)]
fn a_tv_removes_a_flatpak_from_the_menu_of_manage() {
    let s = start("linux-tv", Shell::Tv);
    let log = fake_flatpak(&s);
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_install_state(), 2, "{}", s.store().get_install_message());
    s.app.open(&s.ui, "flathub:io.quillpad.Quillpad");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    s.press(Key::Return);
    s.tv_down_to("Remove");
    s.press(Key::Return);
    assert!(s.has("Press OK again to remove Quillpad from this TV"), "asked first");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    s.press(Key::Return);
    let ran = std::fs::read_to_string(log).unwrap();
    assert!(
        ran.lines().any(|call| call == "uninstall --noninteractive --assumeyes io.quillpad.Quillpad"),
        "Flatpak is asked to uninstall it: {ran}"
    );
}

/// On a TV, an app with an update waiting has Update, Open and Manage side by side, in that
/// order, and no tab for Manage as well. Its menu has the remote to itself: Back, Left or a
/// press beside it is out of it again, on its button, and a question asked in it is asked no
/// more.
#[test]
fn a_tv_has_update_open_and_manage_side_by_side() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    assert!(s.store().get_can_open(), "it can be opened");
    let manage = |s: &Session| s.labelled("Manage").len();
    s.press(Key::RightArrow);
    s.press(Key::LeftArrow);
    assert!(s.tv_on("Update"), "on {:?}", s.focused());
    s.press(Key::RightArrow);
    assert!(s.tv_on("Open"), "on {:?}", s.focused());
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    let one = manage(&s);
    assert!(!s.has("Remove") && !s.has("Keep this version"), "in its menu, not on the page");
    for out in [Some(Key::Escape), Some(Key::LeftArrow), None] {
        s.press(Key::Return);
        assert!(s.tv_on("Keep this version"), "its first row, on {:?}", s.focused());
        s.press(Key::Return);
        assert!(!s.store().get_held(), "the second press of a double one is not for it");
        s.press(Key::UpArrow);
        assert!(s.tv_on("Keep this version"), "Up does not leave it");
        s.tv_down_to("Remove");
        s.press(Key::Return);
        assert!(s.tv_on("Press OK again to remove Tidewave from this TV"));
        match out {
            Some(key) => s.press(key),
            None => {
                let (position, button) = (slint::LogicalPosition::new(20.0, 20.0), PointerEventButton::Left);
                s.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
                s.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
            }
        }
        assert!(s.tv_on("Manage") && !s.has("Remove"), "on {:?}", s.focused());
        assert!(!s.has("Press OK again to remove Tidewave from this TV"));
        assert!(s.store().get_details_open(), "and not off the page");
    }
    s.press(Key::Return);
    s.tv_down_to("Remove");
    s.press(Key::Return);
    assert_eq!(s.saved().shared.library.len(), 1, "asked from the start");
    s.press(Key::Escape);
    // While something of its is coming down the buttons are that download's, and there is
    // a tab for it meanwhile.
    s.store().set_install_state(1);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    assert!(s.has("Pause") && s.has("Cancel"));
    assert_eq!(manage(&s), one, "one of them");
    s.activate("Manage");
    assert!(s.has("Keep this version") && s.has("Remove") && s.has("Overview"), "under the tab");
}

/// What only changes something leaves the menu of Manage open, the remote on its row,
/// also where that takes the update away and with it a button from beside Manage.
#[test]
fn a_tv_keeps_a_version_in_the_menu_of_manage_and_sees_it_kept() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.tv_on("Keep this version"), "on {:?}", s.focused());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    s.press(Key::Return);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.store().get_held());
    assert!(s.tv_on("Get updates again"), "on {:?}", s.focused());
    // As an update that ends does it: Open is the main button, and Manage beside it.
    s.store().set_installed_version(s.store().get_app().version);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    assert!(s.tv_on("Get updates again"), "on {:?}", s.focused());
    s.press(Key::Return);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(!s.store().get_held() && s.tv_on("Keep this version"), "on {:?}", s.focused());
    s.press(Key::Escape);
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
}

/// On a TV, what changes by itself never puts Remove under the remote, nor takes an OK
/// meant for something else: rows that come and go in the menu of Manage, an update that
/// ends with the remote on Open, a download that ends with it on the Remove under its tab.
#[test]
fn a_tv_never_puts_remove_under_the_remote_by_itself() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Open"), "on {:?}", s.focused());
    // The update is over, brought by something else: this version is the newest.
    s.store().set_installed_version(s.store().get_app().version);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.tv_on("Open"), "the main button, on {:?}", s.focused());
    assert!(s.has("Manage") && !s.has("Update"));
    s.press(Key::RightArrow);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    // In the menu, on the log of the last install, above Remove: it goes.
    s.store().set_install_log("Done".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.press(Key::Return);
    s.tv_down_to("The last install's log");
    s.store().set_install_log(Default::default());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.press(Key::Return);
    assert!(!s.has("Press OK again to remove Tidewave from this TV"), "an OK meant for the log asks nothing");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    // Remove asks, and a row comes above it: the remote is on Remove still, and it asks still.
    s.tv_down_to("Remove");
    s.press(Key::Return);
    s.store().set_install_log("Done".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.tv_on("Press OK again to remove Tidewave from this TV"), "on {:?}", s.focused());
    // Something starts coming down: the menu goes with its button, and a press is for neither.
    s.store().set_install_state(1);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    s.press(Key::Return);
    assert_eq!(s.saved().shared.library.len(), 1);
    assert!(!s.has("Press OK again to remove Tidewave from this TV"));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    // Remove is under the tab meanwhile. The download ends with the remote on it: the tab
    // goes, the remote is on the tabs, and an OK on its way removes nothing.
    s.activate("Manage");
    s.tv_down_to("Remove");
    s.press(Key::Return);
    s.store().set_install_state(0);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    assert!(s.tv_on("Overview"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert_eq!(s.saved().shared.library.len(), 1);
    assert!(s.store().get_details_open() && !s.has("Remove"));
    // The next download does not take the page back to that tab.
    s.store().set_install_state(1);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    assert!(s.has("Manage") && !s.has("Remove"), "Overview still");
}

/// An update found, or a download begun, while the remote is on Manage: the remote goes with
/// Manage where it goes, and an OK already on its way is not for Open or for Pause.
#[test]
fn a_tv_keeps_the_remote_on_manage_when_an_update_turns_up() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.4.0","file":"Tidewave-3.4.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.press(Key::RightArrow);
    assert!(s.tv_on("Manage") && !s.has("Update"), "on {:?}", s.focused());
    s.store().set_installed_version("v3.3.0".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.has("Update"));
    assert!(s.tv_on("Manage"), "on {:?}", s.focused());
    let paused = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = paused.clone();
    s.store().on_pause_install(move || seen.set(seen.get() + 1));
    s.store().set_install_state(1);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.has("Pause") && !s.tv_on("Manage"));
    s.press(Key::Return);
    assert_eq!(paused.get(), 0, "an OK meant for Manage");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1000));
    s.press(Key::Return);
    assert_eq!(paused.get(), 1, "and then OK works again, on {:?}", s.focused());
}

/// By finger, pointer or a screen reader's press, Remove asks at the first press as well, and
/// a second one at once does not answer.
#[test]
fn a_tv_asks_before_removing_when_its_menu_is_touched() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.activate("Manage");
    s.activate("Remove");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    assert!(s.tv_on("Press OK again to remove Tidewave from this TV"), "on {:?}", s.focused());
    s.activate("Press OK again to remove Tidewave from this TV");
    assert_eq!(s.saved().shared.library.len(), 1, "too soon to be an answer");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    s.activate("Press OK again to remove Tidewave from this TV");
    assert!(s.saved().shared.library.is_empty());
}

/// What Remove asked under its tab is not answered by the first touch after another tab was
/// open. ("Sign out", under the tab "Plugin", asks in the same way: a touch meant for the one
/// was the answer to the other.)
#[test]
fn a_tv_asks_again_after_another_tab_was_touched() {
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
      "version":"v3.3.0","file":"Tidewave-3.3.0-x86_64.AppImage","path":"{root}/Applications/Tidewave.AppImage","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    std::fs::create_dir_all(&s.dirs.applications).unwrap();
    std::fs::write(s.dirs.applications.join("Tidewave.AppImage"), "x").unwrap();
    s.app.open(&s.ui, "github:tidewave/tidewave");
    // Something is coming down: Remove is under a tab of its own meanwhile.
    s.store().set_install_state(1);
    let a_while = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
    let asks = "Press OK again to remove Tidewave from this TV";
    a_while();
    s.activate("Manage");
    a_while();
    s.activate("Remove");
    a_while();
    assert!(s.has(asks), "on {:?}", s.focused());
    s.activate("Overview");
    a_while();
    s.activate("Manage");
    a_while();
    assert!(!s.has(asks));
    s.activate("Remove");
    a_while();
    assert_eq!(s.saved().shared.library.len(), 1, "it has only asked");
    assert!(s.has(asks));
}

/// The words for what kind of thing an app is, over the rows: those that fit are shown
/// whole, and none runs under the figures beside them. (On a Steam Deck's screen
/// "Tactical" ran under "Top this week".)
#[test]
fn the_kinds_over_the_rows_never_run_under_the_figures() {
    let s = start("steam-deck", Shell::Tv);
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    s.press(Key::DownArrow);
    let store = s.store();
    let kinds = ["Strategy", "Rundenbasierte Strategie", "Entscheidungen zählen", "Taktisch"];
    store.set_preview_figures(slint::ModelRc::new(slint::VecModel::from(vec![crumpet_market::PreviewFigure {
        value: "#3".into(),
        label: "Top this week".into(),
        ..Default::default()
    }])));
    store.set_preview_tags(slint::ModelRc::new(slint::VecModel::from(kinds.map(slint::SharedString::from).to_vec())));
    let figure = s.labelled("#3 Top this week");
    let figure = figure.first().expect("the figure is beside them").absolute_position().x;
    let shown: Vec<f32> = kinds
        .iter()
        .flat_map(|kind| s.labelled(&format!("Search for {kind}")))
        .map(|e| e.absolute_position().x + e.size().width)
        .collect();
    assert!(!shown.is_empty() && shown.len() < kinds.len(), "some fit, not all: {shown:?}");
    assert!(shown.iter().all(|end| *end <= figure), "{shown:?} end before {figure}");
}

/// A handheld's desktop shows this layout too, and has a trackpad and a touch screen: the
/// top bar can be pressed, from an app's page as well (there was no way off it there).
#[test]
fn the_top_bar_can_be_pressed_with_a_pointer() {
    let s = start("steam-deck-desktop", Shell::Tv);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let store = s.store();
    assert!(store.get_details_open());
    for (label, page) in [("Settings", 3), ("This handheld", 4), ("Library", 2), ("Home", 0)] {
        s.click(label);
        assert_eq!((store.get_page(), store.get_details_open()), (page, false), "{label}");
    }
    // With the keyboard on the screen up, it is put away: the arrows are the page's again.
    s.click("Search for apps and games");
    assert!(s.has("Pick letters, then choose search"));
    s.click("Settings");
    assert_eq!(store.get_page(), 3);
    assert!(!s.has("Pick letters, then choose search"));
    // An app opened beside it puts it away too: the arrows move on the app's page.
    s.click("Home");
    s.click("Search for apps and games");
    s.app.open(&s.ui, "github:tidewave/tidewave");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    s.press(Key::Escape);
    assert!(!store.get_details_open(), "Back leaves the page, not a keyboard over it");
}

/// The wheel (or trackpad) and a finger move through it as a remote's arrows do, and a
/// drag that starts on an app does not open it.
#[test]
fn the_wheel_and_a_finger_move_through_the_page() {
    let two_down = {
        let s = start("steam-deck-desktop", Shell::Tv);
        s.press(Key::DownArrow);
        s.press(Key::DownArrow);
        s.press(Key::Return);
        s.store().get_app().id
    };
    let at = |x: f32, y: f32| slint::LogicalPosition::new(x, y);
    let send = |s: &Session, event| {
        s.ui.window().dispatch_event(event);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    };

    let s = start("steam-deck-desktop", Shell::Tv);
    // (Down three and back up one.)
    for y in [-60.0, -60.0, -60.0, 60.0] {
        send(&s, WindowEvent::PointerScrolled { position: at(300.0, 420.0), delta_x: 0.0, delta_y: y });
    }
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, two_down);

    let s = start("steam-deck-desktop", Shell::Tv);
    let size = s.ui.window().size().to_logical(s.ui.window().scale_factor());
    let (x, bottom, stretch) = (size.width * 0.2, size.height * 0.8, size.height / 8.0);
    let button = PointerEventButton::Left;
    // A press on nothing that trembles is not the start of a drag.
    send(&s, WindowEvent::PointerPressed { position: at(4.0, size.height - 4.0), button });
    send(&s, WindowEvent::PointerMoved { position: at(5.0, size.height - 5.0) });
    send(&s, WindowEvent::PointerReleased { position: at(5.0, size.height - 5.0), button });
    send(&s, WindowEvent::PointerMoved { position: at(x, bottom) });
    send(&s, WindowEvent::PointerPressed { position: at(x, bottom), button });
    for part in 1..=9 {
        send(&s, WindowEvent::PointerMoved { position: at(x, bottom - stretch * 0.25 * part as f32) });
    }
    send(&s, WindowEvent::PointerReleased { position: at(x, bottom - stretch * 2.25), button });
    assert!(!s.store().get_details_open(), "a drag is not a press");
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, two_down);
}

/// The list of what leaves the device is longer than a TV's screen: the remote stops at
/// each line of it, or its middle could never be read, and OK there does nothing.
#[test]
fn a_remote_can_read_every_line_of_what_leaves_the_device() {
    let s = start("android-arm64", Shell::Tv);
    s.store().set_page(3);
    s.press(Key::DownArrow);
    s.tv_down_to("What leaves this device");
    s.press(Key::RightArrow);
    for line in [
        "Searching, opening or resting on an app: The stores switched on for this device, or that app's own",
        "Setting up a Windows game on Linux: The database of umu, which runs Windows games: the game's number at its store",
        "Signing in: Only the store signed in to",
    ] {
        s.tv_down_to(line);
    }
    s.press(Key::Escape);
    assert!(s.tv_on("What leaves this device"), "Back goes back to the list");
    s.tv_down_to("Sign in to GitHub for more searches an hour");
}

/// The focus stays with the page while the remote's highlight moves over it, so a
/// screen reader heard nothing. It is told of what the highlight is on, wherever it is.
#[test]
fn a_screen_reader_is_told_what_the_remotes_highlight_is_on() {
    let s = start("linux-tv", Shell::Tv);
    let on = || s.focused().unwrap_or_default();
    // Home: the picks, a row of cards, the search bar, the names of the pages.
    let row = s.store().get_tv_rows().row_data(1).unwrap().apps;
    let name = |at: usize| row.row_data(at).unwrap().name.to_string();
    s.press(Key::DownArrow);
    assert!(on().contains(&name(0)), "{}", on());
    s.press(Key::RightArrow);
    assert!(on().contains(&name(1)), "{}", on());
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    assert!(on().starts_with("Search"), "{}", on());
    s.press(Key::UpArrow);
    assert_eq!(on(), "Home");
    s.press(Key::RightArrow);
    assert_eq!(on(), "Library");
    // The tab the page belongs to is told apart from the one the highlight is on.
    let chosen = |name: &str| {
        s.labelled(name).iter().any(|tab| {
            tab.accessible_role() == Some(slint::private_unstable_api::re_exports::AccessibleRole::Tab)
                && tab.accessible_item_selected() == Some(true)
        })
    };
    assert!(chosen("Home") && !chosen("Library"));
    // An app's page: its main button, then what is beside it.
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open());
    let main = on();
    assert!(!main.is_empty() && main != "Home", "{main}");
    s.press(Key::RightArrow);
    assert!(!on().is_empty() && on() != main, "{} then {}", main, on());
}

/// The same for the keys drawn on the screen and for a PIN's digits, which can be
/// pressed by whoever does not use the remote's arrows as well.
#[test]
fn a_screen_reader_is_told_of_the_keys_on_the_screen_and_can_press_them() {
    let s = start("linux-tv", Shell::Tv);
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert!(s.has("On-screen keyboard"));
    let first = s.focused().unwrap();
    s.press(Key::RightArrow);
    let next = s.focused().unwrap();
    assert!(!first.is_empty() && first != next, "{first} then {next}");
    s.activate("q");
    assert_eq!(s.store().get_query(), "q");
    s.press(Key::Escape);
    s.store().set_query("".into());
    s.store().invoke_set_pin();
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    assert_eq!(s.focused().as_deref(), Some("Digit 2"));
    s.activate("Digit 2");
    assert!(s.has("1 of 4 digits"));
}

/// The TV's home screen starts Crumpet Market again for one of its pages ("More to
/// find"): it goes there from wherever it was left, the keyboard and an app's page put
/// away, and again when the same page is asked for twice.
#[test]
fn a_later_start_goes_to_the_page_it_was_asked_for() {
    let s = start("linux-tv", Shell::Tv);
    let store = s.store();
    // (What the page does about it comes with its next moment, as on a screen.)
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    // Left on an app's page.
    s.press(Key::DownArrow);
    s.press(Key::Return);
    assert!(store.get_details_open());
    s.app.go_to_page(&s.ui, 0);
    settle();
    assert_eq!((store.get_page(), store.get_details_open()), (0, false));
    // The remote is where Home begins: OK opens an app, not an entry of the bar.
    s.press(Key::Return);
    assert!(store.get_details_open(), "the remote is on Home's first row");
    s.app.go_to_page(&s.ui, 2);
    settle();
    assert_eq!((store.get_page(), store.get_details_open()), (2, false));
    s.app.go_to_page(&s.ui, 3);
    settle();
    assert_eq!(store.get_page(), 3);
    // Back in the Library, its heading speaks of what the remote is on there.
    store.set_preview_for("github:kestrel-sh/kestrel".into());
    s.app.go_to_page(&s.ui, 2);
    settle();
    let first = store.get_tv_library_rows().row_data(0).unwrap().apps.row_data(0).unwrap();
    assert_eq!(store.get_preview_for(), first.id);
    s.app.go_to_page(&s.ui, 3);
    settle();
    // Settings, and back to Home twice over, a search open the second time.
    for _ in 0..2 {
        s.app.go_to_page(&s.ui, 0);
        settle();
        assert_eq!(store.get_page(), 0);
        store.set_query("kestrel".into());
        s.app.search(&s.ui, "kestrel");
    }
    s.app.go_to_page(&s.ui, 0);
    settle();
    assert_eq!((store.get_page(), store.get_query().as_str()), (0, ""));
    // The search: with the keyboard up, as its entry in the bar brings it.
    s.app.go_to_page(&s.ui, 1);
    settle();
    assert!(!s.labelled("On-screen keyboard").is_empty());
    s.app.go_to_page(&s.ui, 2);
    settle();
    assert!(s.labelled("On-screen keyboard").is_empty(), "put away with the page it was for");
    // A question that is being asked is answered first.
    store.set_gate(1);
    s.app.go_to_page(&s.ui, 0);
    settle();
    assert_eq!(store.get_page(), 2);
}

/// The same on a desk, which has no remote to put anywhere.
#[test]
fn a_later_start_goes_to_its_page_on_a_desk_too() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let store = s.store();
    s.app.open_named(&s.ui, "github:kestrel-sh/kestrel");
    assert!(store.get_details_open());
    s.app.go_to_page(&s.ui, 3);
    assert_eq!((store.get_page(), store.get_details_open()), (3, false));
    s.app.go_to_page(&s.ui, 0);
    assert_eq!(store.get_page(), 0);
}

/// How one of the things known of an app is told, in the list of them.
fn said_of(check: &crumpet_market::Check) -> String {
    let mark = match check.mark {
        0 => "Good: ",
        2 | 4 => "Caution: ",
        3 => "Problem: ",
        _ => "",
    };
    let note = if check.note.is_empty() { String::new() } else { format!(". {}", check.note) };
    format!("{mark}{}{note}", check.title)
}

/// Found by Crumpet OS's audience: "All 8 things" opened a list of seven, with no word of the
/// eighth. The remote's own is always whole, from the first to the last, and back.
#[test]
fn the_list_of_everything_known_of_an_app_is_gone_through_to_its_end() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let rows: Vec<crumpet_market::Check> = (1..=20)
        .map(|at| crumpet_market::Check {
            title: format!("Thing {at}").into(),
            note: "Said".into(),
            mark: 1,
            ..Default::default()
        })
        .collect();
    s.store().set_glance_all(slint::ModelRc::new(slint::VecModel::from(rows)));
    for _ in 0..3 {
        s.press(Key::RightArrow);
    }
    s.press(Key::Return);
    let whole = |at: usize| {
        // (The head of the page is lower once the remote is down the list, and the tabs higher.)
        let tabs = s.labelled("Safety").pop().unwrap();
        let tabs = tabs.absolute_position().y + tabs.size().height;
        let name = format!("Thing {at}. Said");
        assert!(s.tv_on(&name), "{at}");
        let row = s.labelled(&name).pop().unwrap();
        let top = row.absolute_position().y;
        assert!(top >= tabs, "{at} is cut off under the tabs: {top}, {tabs}");
        assert!(top + row.size().height <= 1080.0 - 54.0, "{at} is cut off at the end of the page: {top}");
    };
    whole(1);
    for at in 2..=20 {
        s.press(Key::DownArrow);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        whole(at);
    }
    for at in (1..=19).rev() {
        s.press(Key::UpArrow);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        whole(at);
    }
}

/// Where nothing may move, the chosen card shows a long name on two lines: what the app does
/// is then left out of the card, not drawn across where it is from.
#[test]
fn a_chosen_card_with_a_long_name_draws_nothing_over_anything() {
    let s = start_with("crumpet-os-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.ui.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    s.app.search(&s.ui, "weather channel");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    let card = s.labelled("The Weather Channel").into_iter().next().unwrap();
    let top = card.absolute_position().y;
    // (Both are also said above the cards, of the one the remote is on.)
    let on_card = |label: &str| {
        s.labelled(label).into_iter().filter(|text| text.absolute_position().y >= top).collect::<Vec<_>>()
    };
    let from = on_card("weather.com");
    assert!(!from.is_empty(), "where it is from is on the card");
    for about in on_card("Forecasts and radar.") {
        let end = about.absolute_position().y + about.size().height;
        assert!(end <= from[0].absolute_position().y, "{end}");
    }
}

/// The boxes at the top of Home are of the app itself: whatever the remote is on, what it
/// costs stands under its name and never in a box, and no two boxes say the same.
#[test]
fn the_boxes_at_the_top_of_home_never_say_what_it_costs() {
    let s = tv();
    let store = s.store();
    let mut sold = 0;
    for row in store.get_tv_rows().iter() {
        for (place, card) in row.apps.iter().enumerate() {
            store.invoke_preview(card.clone(), row.title.clone(), place as i32);
            let figures: Vec<_> = store.get_preview_figures().iter().collect();
            assert!(figures.len() <= 4);
            for figure in &figures {
                assert!(!figure.value.is_empty() && !figure.label.is_empty(), "{}: {figure:?}", card.id);
                assert!(card.price.is_empty() || figure.value != card.price, "{}: {figure:?}", card.id);
                assert_eq!(figures.iter().filter(|other| other.value == figure.value).count(), 1, "{figure:?}");
            }
            let priced = !card.price.is_empty() && !card.installed && !card.id.starts_with("tip:");
            if priced {
                sold += 1;
                let said = store.get_preview_prices().iter().any(|chip| chip.text.starts_with(card.price.as_str()));
                assert!(said, "{} costs {}", card.id, card.price);
            }
        }
    }
    assert!(sold > 0, "nothing here is sold: this tries nothing");
}

/// Whether the computer is strong enough for a game is known a while after its page opened,
/// and goes in by how much it matters: the remote stays on the line it was on, and so does
/// what is being read.
#[test]
fn the_remote_stays_on_what_it_was_on_as_more_becomes_known() {
    use crumpet_fetch::computer::Computer;
    use crumpet_fetch::platform::{Os, Platform};
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.app.open(&s.ui, "steam:4100020");
    let store = s.store();
    let id = store.get_app().id.to_string();
    // (Too little memory: among the first things to know.)
    let list = "<ul><li>Memory: 64 GB RAM</li></ul>";
    let here = Computer { memory: Some(8 << 30), ..Computer::unknown(&Platform::preset("linux-x64-arch").unwrap()) };
    let answer = crumpet_fetch::needs::read(Os::Linux, list, "").unwrap().on(&here);
    let show = |answer| {
        s.app.show_can_run(&store, &id, answer);
        settle();
        store.get_glance_all().iter().map(|check| check.title.to_string()).collect::<Vec<_>>()
    };
    let new = "This computer is not enough for it";
    let before = show(None);
    let last = before.last().unwrap().clone();
    let after = show(Some(answer.clone()));
    let (was, now) = (before.len() - 1, after.len() - 1);
    assert!(before.len() > 1 && now == was + 1 && after.last() == Some(&last), "{before:?} {after:?}");
    show(None);

    let on = |title: &str| s.focused().is_some_and(|name| name.contains(title));
    s.activate("Safety");
    for _ in 0..12 {
        if on(&last) {
            break;
        }
        s.press(Key::DownArrow);
    }
    assert!(on(&last), "on the last one: {last}");
    show(Some(answer.clone()));
    assert!(on(&last), "still on it, one place further down");
    // Being read, too, as it moves up and down again.
    s.press(Key::Return);
    let row = store.get_glance_all().row_data(now).unwrap();
    // (In the list it is "Good: ...", so its bare title begins only what is being read.)
    assert_eq!(row.mark, 0, "{row:?}");
    let whole = format!("{last}. {}", if row.more.is_empty() { &row.note } else { &row.more });
    let read = |whole: &str| s.has("OK or Back to close.") && s.has(whole);
    assert!(read(&whole), "{whole}");
    show(None);
    assert!(read(&whole), "{whole}");
    show(Some(answer));
    assert!(read(&whole), "{whole}");
    s.press(Key::Escape);
    // The line itself is taken away while it is read: nothing else is opened in its stead.
    for _ in 0..12 {
        if on(new) {
            break;
        }
        s.press(Key::UpArrow);
    }
    assert!(on(new));
    s.press(Key::Return);
    assert!(s.has("OK or Back to close."));
    show(None);
    assert!(!s.has("OK or Back to close."));
}

/// No ratings are shown of an app on Google Play, so its Reviews tab has only the box to write
/// one in: from the left edge on, not beside an empty space.
#[test]
fn the_box_for_a_review_has_the_whole_width_where_no_store_is_beside_it() {
    let s = start("android-arm64", Shell::Tv);
    let netflix = "play:com.netflix.mediaclient";
    s.app.open(&s.ui, netflix);
    let phone = crumpet_fetch::Platform::preset("android-arm64").unwrap();
    let place = crumpet_fetch::reviewing::store_place(&AppId::parse(netflix).unwrap(), "", &phone).unwrap();
    s.app.offer_review_at(&s.ui, vec![place]);
    assert_eq!(s.store().get_review_stores().row_count(), 0);
    s.activate("Reviews");
    let across = |label: &str| {
        let element = s.labelled(label).into_iter().next().unwrap_or_else(|| panic!("no {label:?}"));
        (element.absolute_position().x, element.size().width)
    };
    let window = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    let (left, width) = across("Write a review");
    assert!(left < window * 0.1 && width > window * 0.8, "{left} and {width} of {window}");
}
