//! Adult content, Family mode and the PIN.

use super::*;

#[test]
fn adult_things_have_a_covered_section_and_ask_before_opening() {
    let s = start("linux-tv", Shell::Tv);
    let site = adult_site();
    let id = format!("web:{}", site.host);
    s.app.search(&s.ui, &site.name);

    // In the results it is last, covered: the card as it is, but for its logo and
    // what it says about itself.
    let card = s.store().get_results().iter().find(|c| c.id == id.as_str()).expect("it is found, not hidden");
    assert!(card.adult);
    assert_eq!(
        (card.name.as_str(), card.summary.as_str(), card.author.as_str()),
        (site.name.as_str(), "Adult content. Select to view", site.host.as_str())
    );
    assert!(card.initials == "A" && card.icon.size().width == 0, "no logo, and no letters of its own");
    let last = s.store().get_results().iter().last().unwrap();
    assert!(last.adult, "after everything else");
    // On the TV it has a row of its own, named plainly, and is in no other row.
    let rows: Vec<(String, Vec<String>)> = s
        .store()
        .get_tv_rows()
        .iter()
        .map(|row| (row.title.to_string(), row.apps.iter().map(|c| c.id.to_string()).collect()))
        .collect();
    assert_eq!(rows.last().unwrap().0, "Adult");
    assert!(rows.iter().filter(|(title, _)| title != "Adult").all(|(_, ids)| !ids.contains(&id)), "{rows:?}");
    // Nothing for adults is on the home page unless asked for.
    assert!(!s.store().get_adult_on_home());

    // Choosing it asks first. No is the highlighted answer; it changes nothing.
    s.app.open(&s.ui, &id);
    assert_eq!(s.store().get_gate(), 1);
    assert!(s.store().get_gate_text().contains("18 or over") && !s.store().get_details_open());
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 0);
    assert!(!s.store().get_details_open() && !s.saved().settings.adult_confirmed);

    // Yes opens it, as itself, and the question is not asked again.
    s.app.open(&s.ui, &id);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert!(s.store().get_details_open() && s.saved().settings.adult_confirmed);
    assert_eq!(s.store().get_app().name, site.name.as_str());
    s.store().set_details_open(false);
    s.app.open(&s.ui, &id);
    assert_eq!(s.store().get_gate(), 0);
    assert!(s.store().get_details_open());
    // The tile in the list stays covered all the same.
    assert!(s
        .store()
        .get_results()
        .iter()
        .any(|c| c.id == id.as_str() && c.adult && c.summary == "Adult content. Select to view"));

    // For those who want no cover at all: shown as itself, among everything else.
    s.store().set_details_open(false);
    s.store().invoke_set_adult_uncovered(true);
    assert!(s.saved().settings.adult_uncovered && s.store().get_gate() == 0, "already confirmed an adult");
    s.app.search(&s.ui, &site.name);
    let card = s.store().get_results().iter().find(|c| c.id == id.as_str()).unwrap();
    assert_eq!(card.name, site.name.as_str());
    assert!(!card.adult && !s.store().get_tv_rows().iter().any(|row| row.title == "Adult"));
    s.app.open(&s.ui, &id);
    assert!(s.store().get_details_open() && s.store().get_gate() == 0);
    // Family mode still overrides it.
    s.store().set_details_open(false);
    s.store().invoke_set_family_mode(true);
    s.app.search(&s.ui, &site.name);
    assert!(!s.store().get_results().iter().any(|c| c.id == id.as_str()));
}

#[test]
fn a_site_nobody_listed_by_hand_is_still_recognised_as_adult() {
    let s = start("linux-tv", Shell::Tv);
    // A language edition of a listed site: on no hand-written list, typed as an address.
    let typed = format!("fr.{}", adult_site().host);
    s.app.search(&s.ui, &typed);
    let card =
        s.store().get_results().iter().find(|c| c.id == format!("web:{typed}").as_str()).expect("offered as typed");
    assert!(card.adult && card.summary == "Adult content. Select to view");
    s.store().invoke_set_family_mode(true);
    s.app.search(&s.ui, &typed);
    assert!(!s.store().get_results().iter().any(|c| c.id.contains(typed.as_str())), "and gone in Family mode");
}

#[test]
fn family_mode_takes_adult_things_out_altogether() {
    let s = start("linux-tv", Shell::Tv);
    let site = adult_site();
    let id = format!("web:{}", site.host);
    s.store().invoke_set_family_mode(true);
    assert!(s.store().get_family_mode() && s.saved().settings.family_mode, "anyone may switch it on");

    for query in [site.name.as_str(), site.host.as_str()] {
        s.app.search(&s.ui, query);
        assert!(!s.store().get_results().iter().any(|c| c.adult || c.id == id.as_str()), "{query}: not even covered");
        assert!(!s.store().get_tv_rows().iter().any(|row| row.title == "Adult"));
        assert!(!s.store().get_search_note().to_lowercase().contains("adult"), "and no word of it");
    }
    // By its link: refused, with no question to say yes to.
    s.app.open(&s.ui, &id);
    assert_eq!(s.store().get_gate(), 0);
    assert!(!s.store().get_details_open());
    assert!(s.store().get_toast().contains("Family mode"), "{}", s.store().get_toast());
    // Adult things on the home page cannot be asked for while it is on.
    assert!(!s.store().get_adult_on_home());
}

#[test]
fn a_pin_guards_the_settings_adult_content_and_installs() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    assert!(s.has("Set a PIN") && !s.store().get_has_pin());

    // Choosing a PIN: four digits, twice. Two that differ start over.
    let enter = |pin: &str| s.store().invoke_gate_pin(pin.into());
    s.click("Set a PIN");
    assert_eq!(s.store().get_gate(), 3);
    enter("2580");
    assert_eq!(s.store().get_gate(), 4);
    enter("2581");
    assert_eq!(s.store().get_gate(), 3, "not the same: choose again");
    enter("2580");
    enter("2580");
    assert_eq!(s.store().get_gate(), 0);
    assert!(s.store().get_has_pin());
    let saved = s.saved().settings;
    assert_eq!(saved.pin_hash.len(), 64);
    // (As a value of its own: the hash is sixty-four hex digits, which now and then
    // have "2580" among them by chance.)
    assert!(!std::fs::read_to_string(&s.state_file).unwrap().contains("\"2580\""), "the PIN itself is not kept");

    // Family mode goes on without the PIN, and comes off only with it.
    s.store().invoke_set_family_mode(true);
    assert!(s.saved().settings.family_mode && s.store().get_gate() == 0);
    s.store().invoke_set_family_mode(false);
    assert_eq!(s.store().get_gate(), 2);
    assert!(s.saved().settings.family_mode, "still on until the PIN is given");
    enter("0000");
    assert!(s.store().get_gate() == 2 && s.store().get_gate_error().contains("not the PIN"));
    assert!(s.saved().settings.family_mode);
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.family_mode, "stepping back changes nothing");
    s.store().invoke_set_family_mode(false);
    enter("2580");
    assert!(!s.saved().settings.family_mode && s.store().get_gate() == 0);

    // With a PIN, adult content asks for it rather than whether you are an adult.
    let id = format!("web:{}", adult_site().host);
    s.app.open(&s.ui, &id);
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(!s.store().get_details_open());

    // Installs and removals ask for it too, once that is switched on.
    s.store().invoke_set_pin_for_installs(true);
    assert!(s.saved().settings.pin_for_installs, "stricter: no PIN needed to switch it on");
    s.app.open(&s.ui, "github:lumen-labs/lumen");
    s.store().invoke_install(0);
    assert_eq!(s.store().get_gate(), 2);
    assert_eq!(s.store().get_install_state(), 0, "nothing starts until the PIN is given");
    enter("2580");
    assert_ne!(s.store().get_install_state(), 0, "then it goes ahead");
    assert!(s.saved().shared.library.iter().any(|a| a.id == "github:lumen-labs/lumen"));

    // Whatever lets new programs or apps in needs it as well: a source switched on,
    // a search plugin, a list on somebody's server, a torrent client or indexer.
    s.store().invoke_set_source("GitHub".into(), false);
    assert!(s.store().get_gate() == 0 && s.saved().settings.disabled_sources.contains(&"GitHub".to_string()));
    s.store().invoke_set_source("GitHub".into(), true);
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.disabled_sources.contains(&"GitHub".to_string()), "still off without the PIN");
    s.store().invoke_set_source("GitHub".into(), true);
    enter("2580");
    assert!(!s.saved().settings.disabled_sources.contains(&"GitHub".to_string()));
    s.store().invoke_add_store("https://lists.example/apps.json".into());
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    s.store().invoke_add_torrent_plugin("https://plugins.example/made_up.py".into());
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    s.store().invoke_connect_qbittorrent("http://127.0.0.1:1".into(), "admin".into(), "secret".into());
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.qbittorrent_address.is_empty(), "nothing kept without the PIN");
    s.store().invoke_connect_indexers("http://127.0.0.1:1".into(), "key".into());
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.indexers_address.is_empty());
    s.store().invoke_set_archive_search(false, false);
    assert_eq!(s.store().get_gate(), 0, "switching the Internet Archive off needs no PIN");
    s.store().invoke_set_archive_search(true, false);
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.archive_off);

    // Removing the PIN needs the PIN, and takes the install lock with it.
    s.store().invoke_remove_pin();
    assert_eq!(s.store().get_gate(), 2);
    enter("2580");
    let saved = s.saved().settings;
    assert!(saved.pin_hash.is_empty() && !saved.pin_for_installs && !s.store().get_has_pin());
}

#[test]
fn family_mode_also_takes_out_gambling_and_piracy_sites() {
    let s = start("linux-tv", Shell::Tv);
    let betting =
        ["bet365.com", "pokerstars.com"].into_iter().find(|h| crumpet_fetch::source::web::restricted_host(h)).unwrap();
    let id = format!("web:{betting}");
    // Ordinarily it is found like any other site, uncovered: it is not adult content.
    s.app.search(&s.ui, betting);
    let card = s.store().get_results().iter().find(|c| c.id == id.as_str()).expect("found when searched for");
    assert!(!card.adult);
    // It is never on the home page.
    s.app.search(&s.ui, "");
    assert!(!s.store().get_sections().iter().any(|row| row.apps.iter().any(|c| c.id == id.as_str())));
    // In Family mode it is gone, and will not open.
    s.store().invoke_set_family_mode(true);
    s.app.search(&s.ui, betting);
    assert!(!s.store().get_results().iter().any(|c| c.id == id.as_str()));
    s.app.open(&s.ui, &id);
    assert!(
        s.store().get_details_error().contains("Family mode") || !s.store().get_details_open(),
        "{}",
        s.store().get_details_error()
    );
    assert_eq!(s.store().get_options().row_count(), 0);
}

/// A yes-or-no question on the desktop is answered from the keyboard: it starts on
/// "No", so Return alone never says yes; Tab moves to the other answer; Y and N say
/// which; and the page behind it does not hear the keys.
#[test]
fn a_question_is_answered_from_the_keyboard_and_starts_on_no() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let ask = || s.store().invoke_set_adult_uncovered(true);
    ask();
    assert_eq!(s.store().get_gate(), 1);
    s.press(Key::Return);
    assert_eq!(s.store().get_gate(), 0);
    assert!(!s.saved().settings.adult_uncovered, "Return alone answered no");
    ask();
    s.press(Key::Tab);
    s.press(Key::Return);
    assert!(s.saved().settings.adult_uncovered, "Tab, then Return, answered yes");
    // (Answered yes, it is not asked again: a new start for the rest.)
    let s = start("linux-x64-arch", Shell::Desktop);
    let ask = || s.store().invoke_set_adult_uncovered(true);
    ask();
    s.press("n");
    assert!(s.store().get_gate() == 0 && !s.saved().settings.adult_uncovered);
    ask();
    s.press("y");
    assert!(s.store().get_gate() == 0 && s.saved().settings.adult_uncovered);
}

/// After three wrong PINs in a row, the next is not even looked at for a while:
/// four digits cannot be tried one after another.
#[test]
fn wrong_pins_in_a_row_make_the_next_wait() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let enter = |pin: &str| s.store().invoke_gate_pin(pin.into());
    s.store().invoke_set_pin();
    enter("2580");
    enter("2580");
    s.store().invoke_set_family_mode(true);
    s.store().invoke_set_family_mode(false);
    assert_eq!(s.store().get_gate(), 2);
    for wrong in ["0000", "1111", "2222"] {
        enter(wrong);
        assert!(s.store().get_gate_error().contains("not the PIN"), "{}", s.store().get_gate_error());
    }
    enter("2580");
    assert!(
        s.store().get_gate_error().starts_with("Too many wrong tries. Try again in "),
        "{}",
        s.store().get_gate_error()
    );
    assert!(s.saved().settings.family_mode, "the right PIN is not taken while waiting");
}

/// Family mode with an age: what is rated for older children is left out too, here as
/// everywhere on the page; choosing a younger age needs no PIN, an older one does.
#[test]
fn family_mode_for_an_age_leaves_out_what_is_rated_older() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let reel = "flathub:org.reelstudio.Reel";
    s.app.open(&s.ui, reel);
    assert!(s.store().get_details_open(), "rated Teen, and no age chosen");
    s.store().invoke_close_details();
    s.store().invoke_set_family_mode(true);
    s.store().set_page(3);
    s.store().set_settings_section(6);
    assert!(s.has("Any age") && s.has("Up to 12"));
    s.store().invoke_set_family_age(12);
    assert_eq!(s.store().get_family_age(), 12);
    assert_eq!(s.saved().settings.family_age, Some(12));
    s.app.open(&s.ui, reel);
    // Teen is older than twelve: the page says it is not available, and nothing more.
    let said = s.store().get_details_error();
    assert!(said.contains("Family mode"), "{said:?} {}", s.store().get_app().name);
    assert_eq!(s.store().get_options().row_count(), 0, "nothing to install");
    s.store().invoke_close_details();
    s.store().invoke_set_family_age(16);
    s.app.open(&s.ui, reel);
    assert!(s.store().get_details_open() && s.store().get_details_error().is_empty(), "and younger than sixteen");
    s.store().invoke_close_details();

    // With a PIN, a younger age is anyone's to choose; an older one, or none, asks.
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_set_family_age(7);
    assert_eq!((s.store().get_gate(), s.saved().settings.family_age), (0, Some(7)));
    s.store().invoke_set_family_age(0);
    assert_eq!(s.store().get_gate(), 2, "the PIN is asked for");
    assert_eq!(s.saved().settings.family_age, Some(7));
}

/// A row of Home shown in full goes by it too: what is rated older is gone from it when an age
/// is chosen, also on the way back from a search begun there.
#[test]
fn family_mode_for_an_age_goes_for_a_row_shown_in_full() {
    for (shell, title) in [(Shell::Desktop, "Popular on Flathub"), (Shell::Mobile, "Utilities")] {
        for searched in [true, false] {
            let s = start("linux-x64-arch", shell);
            let shown = || -> Vec<String> {
                let row = s.store().get_sections().iter().find(|row| row.title == title);
                row.map(|row| row.apps.iter().map(|card| card.id.to_string()).collect()).unwrap_or_default()
            };
            let show = |title: &str| {
                s.store().set_category(title.into());
                s.store().invoke_browse_category(title.into());
            };
            show(title);
            let all = shown();
            if searched {
                s.store().invoke_search("relay".into());
                assert_eq!(s.store().get_page(), 1);
            }
            s.store().invoke_set_family_mode(true);
            s.store().invoke_set_family_age(12);
            if searched {
                s.press(Key::Escape);
            }
            assert_eq!((s.store().get_page(), s.store().get_category().as_str()), (0, title));
            let now = shown();
            // What somebody finds who opens the row only now.
            show("");
            show(title);
            let allowed = shown();
            assert!(!allowed.is_empty() && allowed.len() < all.len(), "{all:?} {allowed:?}");
            assert_eq!(now, allowed, "{shell:?}, {title}, searched: {searched}");
        }
    }
}

/// And so does the search page: a category, a source or a search that is open there is fetched
/// again for whoever is looking at it, and put away where the age is chosen from elsewhere.
#[test]
fn family_mode_for_an_age_goes_for_what_the_search_page_holds() {
    what_the_search_page_holds("linux-x64-arch", Shell::Desktop);
}

#[test]
fn family_mode_for_an_age_goes_for_what_a_phones_search_page_holds() {
    what_the_search_page_holds("linux-x64-arch", Shell::Mobile);
}

#[test]
fn family_mode_for_an_age_goes_for_what_a_tvs_search_page_holds() {
    what_the_search_page_holds("linux-tv", Shell::Tv);
}

fn what_the_search_page_holds(preset: &str, shell: Shell) {
    type Open = fn(&Session);
    let pages: [(&str, Open); 3] = [
        ("a category", |s| s.store().invoke_open("category:Utilities".into())),
        ("a source", |s| s.app.browse_source(&s.ui, "flathub")),
        ("a search", |s| s.store().invoke_search("reel".into())),
    ];
    for (what, open) in pages {
        for looking in [true, false] {
            let told = format!("{shell:?}, {what}, looking at it: {looking}");
            let s = start(preset, shell);
            let shown = || -> Vec<String> {
                let rows = s.store().get_tv_rows();
                let rows =
                    rows.iter().filter(|_| shell == Shell::Tv).flat_map(|row| row.apps.iter().collect::<Vec<_>>());
                let found = s.store().get_results();
                let cards = found.iter().chain(rows).map(|card| card.id.to_string());
                // (Not the tiles of the sources themselves, which Home shows too.)
                cards.filter(|id| !id.starts_with("source:")).collect()
            };
            let state = || (s.store().get_page(), s.store().get_query(), s.store().get_browsed().id);
            open(&s);
            assert_eq!(s.store().get_page(), 1, "{told}");
            let before = shown();
            if !looking {
                s.store().set_page(3);
            }
            s.store().invoke_set_family_mode(true);
            s.store().invoke_set_family_age(12);
            assert!(!s.store().get_searching(), "{told}");
            let (now, stands) = (shown(), state());
            if !looking {
                assert_eq!(stands, (3, "".into(), "".into()), "{told}: left where they are");
                assert_eq!(s.store().get_results().row_count(), 0, "{told}");
            }
            // What somebody finds who opens it only now.
            open(&s);
            let allowed = shown();
            let gone: Vec<&String> = before.iter().filter(|id| !allowed.contains(id)).collect();
            assert!(!gone.is_empty(), "{told}: {before:?} {allowed:?}");
            assert!(!now.iter().any(|id| gone.contains(&id)), "{told}: {gone:?} {now:?}");
            if looking {
                assert_eq!((stands, now), (state(), allowed), "{told}");
            }
        }
    }
}

/// GitHub says of nothing for whom it is: with an age chosen, its apps are not offered. One
/// that is installed already keeps its page and its updates.
#[test]
fn family_mode_for_an_age_offers_no_unrated_app_of_a_code_host() {
    let kestrel = "github:kestrel-sh/kestrel";
    let page = |s: &Session| {
        s.store().invoke_set_family_mode(true);
        s.store().invoke_set_family_age(12);
        s.app.open(&s.ui, kestrel);
        s.store().get_details_error().to_string()
    };
    let new = start("linux-x64-debian", Shell::Desktop);
    assert!(page(&new).contains("Family mode"));
    let here = start_with("linux-x64-debian", Shell::Desktop, Some(OLD_KESTREL));
    assert_eq!(page(&here), "", "installed");
    assert!(here.store().get_details_open());
}

/// On a TV, the row under Family mode steps through the ages, with the remote.
#[test]
fn a_tv_steps_through_family_modes_ages() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    // To Settings, as the TV's own test of its settings goes there.
    s.tv_tab("Settings");
    assert_eq!(s.store().get_page(), 3);
    s.tv_down_to("Family mode: nothing for adults is shown anywhere");
    s.press(Key::Return);
    assert!(s.saved().settings.family_mode);
    s.press(Key::DownArrow);
    assert!(s.tv_on("For ages: what is rated for older children is left out too"));
    for age in [7, 12, 16, 0] {
        s.press(Key::Return);
        assert_eq!(s.store().get_family_age(), age);
    }
    assert_eq!(s.saved().settings.family_age, None);
}

/// Family mode and the PIN are one choice for the device, not one for each Crumpet app:
/// what another app changes is gone by here at once, and a change made here does not
/// undo it.
#[test]
fn family_mode_and_the_pin_are_shared_with_other_crumpet_apps() {
    use crumpet_fetch::parental::Family;
    let s = start("linux-x64-debian", Shell::Desktop);
    let file = s.dirs.config.join("demo-family.json");
    assert!(!file.exists(), "nothing chosen yet");
    // Another app sets a PIN and Family mode while this one is open.
    let mut theirs = Family { family_mode: true, ..Family::default() };
    theirs.set_pin("2580");
    theirs.save_beside(&file, &mut Family::default()).unwrap();
    s.app.look_at_library(&s.ui);
    assert!(s.store().get_family_mode() && s.store().get_has_pin());
    s.store().invoke_set_family_mode(false);
    assert_eq!(s.store().get_gate(), 2, "its PIN is this app's too");
    s.store().invoke_gate_pin("2580".into());
    assert!(!s.store().get_family_mode());
    // Which the other app finds, with the PIN still set.
    assert!(theirs.take_in(&file, &mut theirs.clone()));
    assert!(!theirs.family_mode && theirs.is_the_pin("2580"));
}

/// Nor does an app's page that is open here stay as it was: with an age chosen in another
/// app, one rated older has no pictures and nothing to install any more, and one for adults
/// is closed. What may be shown is still there.
#[test]
fn an_age_chosen_in_another_crumpet_app_goes_for_the_page_that_is_open() {
    use crumpet_fetch::parental::Family;
    let adult = format!("web:{}", adult_site().host);
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        for (id, open, installs) in [
            ("flathub:org.reelstudio.Reel", true, false),
            (&adult, false, false),
            ("flathub:org.sundial.Sundial", true, true),
        ] {
            let seed = r#"{"settings":{"welcomed":true,"adult_confirmed":true}}"#;
            let s = start_with("linux-x64-arch", shell, Some(seed));
            s.app.open(&s.ui, id);
            assert!(s.store().get_details_open() && s.store().get_options().row_count() > 0, "{shell:?}, {id}");
            let mut theirs = Family { family_mode: true, family_age: Some(12), ..Family::default() };
            theirs.save_beside(&s.dirs.config.join("demo-family.json"), &mut Family::default()).unwrap();
            s.app.look_at_library(&s.ui);
            assert_eq!(s.store().get_details_open(), open, "{shell:?}, {id}");
            if open {
                assert_eq!(s.store().get_app().id, id, "{shell:?}");
                assert_eq!(s.store().get_options().row_count() > 0, installs, "{shell:?}, {id}");
                assert_eq!(s.store().get_details_error().contains("Family mode"), !installs, "{shell:?}, {id}");
                assert!(installs || s.store().get_screenshots().row_count() == 0, "{shell:?}, {id}");
            }
        }
    }
}

/// The wait after wrong PINs outlasts the program: closed and opened again, it goes on.
#[test]
fn the_wait_after_wrong_pins_goes_on_after_a_restart() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    assert_eq!(s.store().get_toast(), "The PIN is set. Remember it: it cannot be shown again.");
    s.store().invoke_set_family_mode(true);
    s.store().invoke_set_family_mode(false);
    for wrong in ["0000", "1111", "2222"] {
        s.store().invoke_gate_pin(wrong.into());
    }
    let mut kept: serde_json::Value = serde_json::from_slice(&std::fs::read(&s.state_file).unwrap()).unwrap();
    let opened_with = |kept: &serde_json::Value| {
        let again = start_with("linux-x64-arch", Shell::Desktop, Some(&kept.to_string()));
        again.store().invoke_set_family_mode(false);
        assert_eq!(again.store().get_gate(), 2);
        again.store().invoke_gate_pin("2580".into());
        again
    };
    let again = opened_with(&kept);
    assert!(
        again.store().get_gate_error().starts_with("Too many wrong tries. Try again in "),
        "{}",
        again.store().get_gate_error()
    );
    assert!(again.saved().settings.family_mode);
    // Once it is over the right PIN is taken, and the count begins anew.
    kept["settings"]["pin_wait_until"] = 1.into();
    let after = opened_with(&kept);
    assert!(!after.saved().settings.family_mode, "{}", after.store().get_gate_error());
    assert_eq!(after.saved().settings.pin_misses, 0);
}

/// Which country's board rates a game depends on the country: with an age chosen, another
/// is chosen with the PIN, and stepping on through the list right after asks no more.
#[test]
fn with_an_age_chosen_another_country_needs_the_pin() {
    let seed = |more: &str| {
        format!(r#"{{"settings":{{"welcomed":true,"country":"CA","pin_hash":"00","pin_salt":"00"{more}}}}}"#)
    };
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(&seed("")));
    s.store().invoke_set_country("FR".into());
    assert_eq!((s.store().get_gate(), s.saved().settings.country.as_str()), (0, "FR"), "no age: prices only");

    let s = start("linux-x64-arch", Shell::Tv);
    s.store().invoke_set_country("CA".into());
    s.store().invoke_set_family_mode(true);
    s.store().invoke_set_family_age(12);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_step_country(true);
    assert_eq!((s.store().get_gate(), s.saved().settings.country.as_str()), (2, "CA"));
    s.store().invoke_gate_pin("2580".into());
    let first = s.saved().settings.country;
    assert!(s.store().get_gate() == 0 && first != "CA");
    s.store().invoke_step_country(true);
    assert_eq!(s.store().get_gate(), 0);
    assert_ne!(s.saved().settings.country, first);
}

/// What is shown only because apps for other devices are goes by Family mode too.
#[test]
fn an_app_for_another_device_is_kept_out_by_family_mode_as_well() {
    let seed =
        |age: &str| format!(r#"{{"settings":{{"welcomed":true,"show_everything":true,"family_mode":true{age}}}}}"#);
    let open = |age: &str| {
        let s = start_with("windows-x64", Shell::Desktop, Some(&seed(age)));
        s.app.open(&s.ui, "flathub:org.reelstudio.Reel");
        s.store().get_details_error().to_string()
    };
    assert_eq!(open(""), "");
    assert!(open(r#","family_age":12"#).contains("Family mode"));
}

/// The same device, started anew on `platform`.
fn started_again(s: &Session, platform: Platform) -> (AppWindow, Arc<App>) {
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(platform),
        shell: Some(Shell::Desktop),
        dirs: Some(s.dirs.clone()),
        opener: Some(Arc::new(|_: &std::path::Path| Ok(()))),
        ..Default::default()
    };
    build(&options).unwrap()
}

/// Setting up Flatpak brings Flathub's apps with it: a place apps come from, which the
/// PIN guards like the others.
#[test]
#[cfg(target_os = "linux")]
fn setting_up_flatpak_asks_for_the_pin_once() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_set_pin_for_installs(true);
    let mut platform = Platform::preset("linux-x64-arch").unwrap();
    platform.linux.as_mut().unwrap().flatpak = false;
    let (ui, _app) = started_again(&s, platform);
    let store = ui.global::<Store>();
    store.invoke_set_up("flatpak".into());
    let ran = || std::fs::read_to_string(s.dirs.elevate.with_extension("log")).unwrap_or_default();
    assert_eq!((store.get_gate(), ran().as_str()), (2, ""), "nothing before the PIN");
    store.invoke_gate_pin("2580".into());
    assert_eq!(store.get_gate(), 0, "and it is asked for once");
    assert!(ran().contains("flatpak"), "{}", ran());
}

/// The file with Family mode and the PIN damaged: Family mode is on until somebody says
/// otherwise, and that is said. (Crumpet Market's own copy, which stands in on a real
/// device, does not for the demonstration: Crumpet Fetch's own tests have that.)
#[test]
fn a_family_file_that_cannot_be_read_is_said_and_leaves_family_mode_on() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    assert!(!s.saved().settings.family_mode);
    std::fs::write(s.dirs.config.join("demo-family.json"), "{ not what").unwrap();
    let (ui, _app) = started_again(&s, Platform::preset("linux-x64-debian").unwrap());
    let store = ui.global::<Store>();
    assert!(store.get_family_mode() && !store.get_has_pin());
    assert!(store.get_toast().contains("there is no PIN"), "{}", store.get_toast());
    // The next start finds it written down, and has nothing to say.
    let (ui, _app) = started_again(&s, Platform::preset("linux-x64-debian").unwrap());
    let store = ui.global::<Store>();
    assert!(store.get_family_mode() && !store.get_toast().contains("Family mode"), "{}", store.get_toast());
}

/// A PIN that could not be written down is not called set.
#[test]
fn a_pin_that_was_not_saved_is_not_said_to_be_set() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    // A folder where the file belongs: it cannot be written.
    let file = s.dirs.config.join("demo-family.json");
    let _ = std::fs::remove_file(&file);
    std::fs::create_dir_all(file.join("in the way")).unwrap();
    s.store().invoke_gate_pin("2580".into());
    assert!(s.store().get_toast().starts_with("Couldn't save your settings"), "{}", s.store().get_toast());
}

/// Windows programs on a Linux are one more place apps come from: the PIN lets them in, on
/// every layout, pressed as the person presses it.
#[test]
fn the_pin_guards_offering_windows_apps() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = match shell {
            Shell::Tv => start("linux-tv+windows", shell),
            _ => start("linux-x64-arch+windows", shell),
        };
        let offered = |s: &Session| {
            let on = s.store().get_windows_apps();
            assert_eq!(on, !s.saved().settings.hide_windows_apps, "{shell:?}: what is shown is what is kept");
            on
        };
        s.store().invoke_set_pin();
        s.store().invoke_gate_pin("2580".into());
        s.store().invoke_gate_pin("2580".into());
        if shell == Shell::Tv {
            s.tv_tab("Plugins");
            assert_eq!(s.store().get_page(), 6);
            s.press(Key::DownArrow);
            s.tv_down_to("Offer Windows apps, set up to run here through Proton");
        } else {
            s.store().set_page(6);
            s.app.open_plugin(&s.ui, "run:proton");
        }
        let press = || match shell {
            Shell::Tv => s.press(Key::Return),
            _ => s.click("Use Proton"),
        };
        assert!(offered(&s), "{shell:?}: on, as it is at first");
        press();
        assert!(s.store().get_gate() == 0 && !offered(&s), "{shell:?}: off is stricter");
        press();
        assert_eq!(s.store().get_gate(), 2, "{shell:?}: on asks for the PIN");
        assert!(!offered(&s), "{shell:?}: and waits for it");
        s.store().invoke_gate_pin("0000".into());
        assert!(s.store().get_gate() == 2 && !offered(&s), "{shell:?}: a wrong one lets nothing in");
        s.store().invoke_gate_cancel();
        assert!(!offered(&s), "{shell:?}: nor does stepping back");
        press();
        s.store().invoke_gate_pin("2580".into());
        assert!(s.store().get_gate() == 0 && offered(&s), "{shell:?}: the PIN does");
    }

    // What a search finds goes by it.
    let s = start("linux-x64-arch+windows", Shell::Desktop);
    let found = |s: &Session| {
        s.app.search(&s.ui, "winspect");
        s.store().get_results().iter().any(|card| card.id == "github:winspect/winspect")
    };
    assert!(found(&s));
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_set_windows_apps(false);
    assert!(!found(&s));
    s.store().invoke_set_windows_apps(true);
    s.store().invoke_gate_cancel();
    assert!(!found(&s), "not without the PIN");
    s.store().invoke_set_windows_apps(true);
    s.store().invoke_gate_pin("2580".into());
    assert!(found(&s));

    // Switched off, it is off at the next start too.
    let seed = r#"{"settings":{"welcomed":true,"hide_windows_apps":true}}"#;
    let s = start_with("linux-x64-arch+windows", Shell::Desktop, Some(seed));
    assert!(!s.store().get_windows_apps() && !found(&s));
}

/// Android apps on a Linux are one more place apps come from: the PIN lets them in.
#[test]
fn the_pin_guards_offering_android_games() {
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_set_android_apps(false);
    assert!(s.store().get_gate() == 0 && !s.store().get_android_apps(), "off is stricter");
    s.store().invoke_set_android_apps(true);
    assert_eq!(s.store().get_gate(), 2);
    s.store().invoke_gate_cancel();
    assert!(!s.store().get_android_apps() && !s.saved().settings.show_android_apps, "still off without the PIN");
    s.store().invoke_set_android_apps(true);
    s.store().invoke_gate_pin("2580".into());
    assert!(s.store().get_android_apps() && s.saved().settings.show_android_apps);
}
