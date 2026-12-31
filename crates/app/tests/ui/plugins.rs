//! Plugins: the places apps come from, each with a page and a switch, and what other
//! people share on GitHub. (The demo's GitHub has ten repositories under the topic.)

use super::*;
use crumpet_market::{CommunityRow, PluginRow};

fn another_app_sets_family_mode(s: &Session, on: bool) {
    use crumpet_fetch::parental::Family;
    let mut before = Family { family_mode: !on, ..Family::default() };
    let mut theirs = Family { family_mode: on, ..Family::default() };
    theirs.save_beside(&s.dirs.config.join("demo-family.json"), &mut before).unwrap();
    s.app.look_at_library(&s.ui);
}

fn groups(s: &Session) -> Vec<(String, Vec<PluginRow>)> {
    let groups = s.store().get_plugin_groups();
    groups.iter().map(|group| (group.title.to_string(), group.rows.iter().collect())).collect()
}

fn row(s: &Session, name: &str) -> Option<PluginRow> {
    groups(s).into_iter().flat_map(|(_, rows)| rows).find(|row| row.name == name)
}

fn community(s: &Session) -> Vec<String> {
    s.store().get_community().iter().map(|row| row.name.to_string()).collect()
}

fn shared(s: &Session, name: &str) -> CommunityRow {
    s.store().get_community().iter().find(|row| row.name == name).unwrap_or_else(|| panic!("{name} is listed"))
}

fn found(s: &Session, words: &str, id: &str) -> bool {
    s.app.search(&s.ui, words);
    s.store().get_results().iter().any(|card| card.id == id)
}

const WORKSHOP: &str = r#"{"settings":{"welcomed":true,"own_sources":[
    {"name":"Workshop apps","url":"https://workshop.example/apps/index.json"}]}}"#;

#[test]
fn plugins_is_in_the_menu_and_holds_every_source_in_its_group() {
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(WORKSHOP));
    s.click("Plugins");
    assert_eq!((s.store().get_page(), s.store().get_plugins_view()), (6, 0));
    let shown = groups(&s);
    let titles: Vec<&str> = shown.iter().map(|(title, _)| title.as_str()).collect();
    let sources = ["Sources: apps", "Sources: open source", "Sources: games", "Added by you"];
    assert_eq!((&titles[..4], &titles[4..]), (&sources[..], &["Radio and podcasts", "Information about apps"][..]));
    // Every source with a switch is there once, and so is what the person added.
    let ids: Vec<String> = shown.iter().flat_map(|(_, rows)| rows).map(|row| row.id.to_string()).collect();
    for source in s.store().get_sources().iter() {
        assert_eq!(ids.iter().filter(|id| **id == source.id.as_str()).count(), 1, "{}", source.id);
    }
    assert_eq!(shown[3].1.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Workshop apps"]);

    // Settings has no page of them any more.
    s.click("Settings");
    assert!(!s.has("Sources"));
}

#[test]
fn a_source_is_switched_off_on_its_card_and_on_its_page() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Plugins");
    let flathub = row(&s, "Flathub").unwrap();
    assert!(flathub.on);
    s.click("Use Flathub");
    assert!(!row(&s, "Flathub").unwrap().on);
    assert_eq!(s.saved().settings.disabled_sources, [flathub.id.to_string()]);
    // Its page says the same, and what it is told.
    s.click(&format!("Flathub. {}", flathub.about));
    assert_eq!((s.store().get_plugins_view(), s.store().get_plugin().on), (2, false));
    assert_eq!(s.store().get_plugin_facts().row_count(), 5);
    assert!(s.has("What it is sent"));
    s.click("Use Flathub");
    assert!(s.saved().settings.disabled_sources.is_empty());
    // One Escape is one step back.
    s.press(Key::Escape);
    assert_eq!((s.store().get_page(), s.store().get_plugins_view()), (6, 0));
}

#[test]
fn an_added_store_is_switched_off_alone_and_kept() {
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(WORKSHOP));
    let gauge = "own:workshop-apps/gauge";
    assert!(found(&s, "gauge", gauge));
    let id = row(&s, "Workshop apps").unwrap().id;
    s.store().invoke_switch_plugin(id.clone(), false);
    assert!(!row(&s, "Workshop apps").unwrap().on);
    assert!(s.saved().settings.own_sources[0].off, "kept, and off");
    assert!(!found(&s, "gauge", gauge));
    // An app of it still opens by its link.
    s.app.open(&s.ui, gauge);
    assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
    s.store().set_details_open(false);
    s.store().invoke_switch_plugin(id.clone(), true);
    assert!(found(&s, "gauge", gauge));

    // Taken away on its own page, which then has nothing to show.
    s.open_plugin(&id);
    s.click("Remove Workshop apps");
    assert_eq!(s.saved().settings.own_sources.len(), 1, "one press only asks");
    s.click("Confirm removing Workshop apps");
    assert!(s.saved().settings.own_sources.is_empty());
    assert_eq!(s.store().get_plugins_view(), 0);
}

/// Before each store had a switch there was one for them all: it is still off for
/// whoever had it off, and switching one on leaves the others as they were.
#[test]
fn stores_that_were_off_together_stay_off_until_each_is_switched_on() {
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["own"],"own_sources":[
        {"name":"Workshop apps","url":"https://workshop.example/apps/index.json"},
        {"name":"Another","url":"https://another.example/apps.json"}]}}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    s.click("Plugins");
    assert!(!row(&s, "Workshop apps").unwrap().on && !row(&s, "Another").unwrap().on);
    s.store().invoke_switch_plugin(row(&s, "Workshop apps").unwrap().id, true);
    assert!(row(&s, "Workshop apps").unwrap().on && !row(&s, "Another").unwrap().on);
    let kept = s.saved().settings;
    assert!(kept.disabled_sources.is_empty() && !kept.own_sources[0].off && kept.own_sources[1].off);
}

#[test]
fn community_lists_what_people_share_and_why_the_rest_is_hidden() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.store().set_page(6);
        assert_eq!(s.store().get_community_state(), 0, "GitHub is not asked before the person looks");
        s.click("Community");
        assert_eq!((s.store().get_plugins_view(), s.store().get_community_state()), (1, 2));
        // Lately updated first; by stars or name only when asked.
        assert_eq!(
            community(&s),
            ["Small makers", "Meadow", "Straight from the maker", "Workshop tools", "Plain ink", "Harbor apps"]
        );
        s.store().invoke_order_community(1);
        assert_eq!(community(&s)[0], "Harbor apps");
        s.store().invoke_order_community(2);
        assert_eq!(
            community(&s),
            ["Harbor apps", "Meadow", "Plain ink", "Small makers", "Straight from the maker", "Workshop tools"]
        );
        // Every one left out is named, with its reason.
        let hidden: Vec<(String, String)> =
            s.store().get_community_hidden().iter().map(|row| (row.name.to_string(), row.why.to_string())).collect();
        let why = |name: &str| hidden.iter().find(|(of, _)| of.contains(name)).map(|(_, why)| why.as_str());
        assert_eq!(hidden.len(), 4, "{hidden:?}");
        assert_eq!(why("Pocket apps"), Some("Its apps are for iOS, not for this device."));
        assert_eq!(why("Sea shanties"), Some("It needs a newer Crumpet Market."));
        assert_eq!(why("Pale mist"), Some("Its colours make some text hard to read."));
        assert_eq!(why("quick-tools"), Some("It was reported for harmful apps."));
    }
}

#[test]
fn a_plugin_of_recipes_names_its_websites_before_and_after_it_is_added() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Plugins");
    s.click("Community");
    let one = shared(&s, "Straight from the maker");
    assert_eq!(one.kind, "Recipes");
    s.store().invoke_look_at_plugin(one.id);
    let risks: Vec<String> = s.store().get_shared_risks().iter().map(|fact| fact.text.to_string()).collect();
    let said = |start: &str| risks.iter().any(|text| text.starts_with(start));
    assert!(said("Its apps are downloaded from lantern.example, thimble.example."), "{risks:?}");
    assert!(said("Firefox is left out: "), "{risks:?}");
    assert_eq!((s.store().get_shared_here(), s.store().get_shared_all()), (1, 2));
    s.click("Add Straight from the maker");
    let kept = s.saved().settings.own_sources[0].clone();
    assert_eq!(kept.for_fetch().plugin, Some(crumpet_fetch::plugins::Kind::Recipes));
    assert!(found(&s, "lantern", "own:straight-from-the-maker/lantern"));
    // The app's own page says where it is fetched from, as a thing to know and no praise.
    s.store().invoke_open("own:straight-from-the-maker/lantern".into());
    let facts: Vec<(i32, String)> =
        s.store().get_safety().iter().map(|fact| (fact.mark, fact.text.to_string())).collect();
    assert!(
        facts.iter().any(|(mark, text)| *mark == 1 && text.ends_with("its recipe names: lantern.example.")),
        "{facts:?}"
    );
}

#[test]
fn a_shared_theme_is_worn_kept_and_taken_off() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let look = || {
        let theme = s.ui.global::<Theme>();
        (theme.get_bg(), theme.get_accent(), theme.get_warn())
    };
    s.ui.global::<Theme>().set_mode(2);
    let own = look();
    s.click("Plugins");
    s.click("Community");
    let id = shared(&s, "Plain ink").id;
    s.store().invoke_look_at_plugin(id.clone());
    assert_eq!(s.store().get_shared_state(), 2, "there is nothing to fetch");
    assert!(s.has("How it looks") && s.has("Light pages") && s.has("Dark pages"));
    assert_eq!(look(), own, "looking changes nothing");
    s.click("Add Plain ink");
    let ink = |c: u32| slint::Color::from_argb_encoded(0xff000000 | c);
    // What a warning is drawn in is no theme's to change.
    assert_eq!(look(), (ink(0x000000), ink(0xe0a8ff), own.2));
    s.ui.global::<Theme>().set_mode(1);
    assert_eq!(look().0, ink(0xf7f7f7));
    s.ui.global::<Theme>().set_mode(2);
    let kept = s.saved().settings;
    assert!(kept.themes.len() == 1 && kept.themes[0].on && kept.plugins.len() == 1);
    assert!(kept.own_sources.is_empty() && shared(&s, "Plain ink").added);

    // Off and on again by its switch; then removed from its page.
    s.click("Use Plain ink");
    assert_eq!(look(), own);
    s.click("Use Plain ink");
    assert_eq!(look().0, ink(0x000000));
    s.store().invoke_open_plugin("theme:example-noor/plain-ink".into());
    assert!(s.has("How it looks") && !s.has("What it is sent"));
    s.click("Remove Plain ink");
    s.click("Confirm removing Plain ink");
    assert_eq!((look(), s.store().get_plugins_view()), (own, 0));
    let kept = s.saved().settings;
    assert!(kept.themes.is_empty() && kept.plugins.is_empty());
}

/// Two are kept and one is worn; and colours changed in the file since are checked again.
#[test]
fn one_theme_is_worn_at_a_time_and_a_spoilt_one_is_not() {
    let colours = |page: &str| {
        format!(
            r##"{{"dark":{{"page":"{page}","card":"#121212","raised":"#1f1f1f","line":"#303030","outline":"#808080",
            "text":"#f5f5f5","quiet-text":"#b0b0b0","accent":"#e0a8ff","on-accent":"#1c0028"}}}}"##
        )
    };
    let saved = format!(
        r#"{{"settings":{{"welcomed":true,"themes":[
        {{"id":"a/night","name":"Night","colours":{},"on":true}},
        {{"id":"b/dusk","name":"Dusk","colours":{}}},
        {{"id":"c/spoilt","name":"Spoilt","colours":{}}}]}}}}"#,
        colours("#000000"),
        colours("#0a0a0a"),
        colours("#f0f0f0")
    );
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(&saved));
    s.ui.global::<Theme>().set_mode(2);
    let page = || s.ui.global::<Theme>().get_bg();
    let grey = |c: u8| slint::Color::from_rgb_u8(c, c, c);
    assert_eq!(page(), grey(0), "worn from the start");
    s.click("Plugins");
    s.click("Use Dusk");
    assert_eq!(page(), grey(10));
    assert!(!row(&s, "Night").unwrap().on && row(&s, "Dusk").unwrap().on);
    s.click("Use Spoilt");
    assert_eq!(row(&s, "Spoilt").unwrap().status, "Its colours make some text hard to read.");
    assert_ne!(page(), grey(240), "Crumpet Market's own colours are used instead");
    // A light page has no colours of these, and stays as it is.
    s.click("Use Night");
    s.ui.global::<Theme>().set_mode(1);
    assert_eq!(page(), slint::Color::from_rgb_u8(0xf4, 0xf5, 0xf8));
}

#[test]
fn a_shared_plugin_is_looked_at_before_it_is_added() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Plugins");
    s.click("Community");
    let id = shared(&s, "Small makers").id;
    s.store().invoke_look_at_plugin(id.clone());
    assert_eq!((s.store().get_plugins_view(), s.store().get_shared_state()), (3, 2));
    assert!(s.saved().settings.own_sources.is_empty(), "looking adds nothing");
    assert!(s.store().get_shared_can().row_count() > 0 && s.store().get_shared_risks().row_count() > 0);
    assert!(s.has("Before you add it") && s.has("Open on GitHub  ↗"));
    // Going back leaves it be.
    s.press(Key::Escape);
    assert_eq!((s.store().get_plugins_view(), s.store().get_shared_state()), (1, 0));

    s.store().invoke_look_at_plugin(id.clone());
    s.click("Add Small makers");
    let kept = s.saved().settings;
    assert_eq!((kept.own_sources.len(), kept.plugins.len()), (1, 1));
    assert_eq!(kept.plugins[0].id, id.as_str());
    assert_eq!(kept.own_sources[0].plugin, "source", "it is held to what it was, and to websites");
    assert_eq!(s.store().get_plugins_view(), 0);
    assert_eq!(row(&s, "Small makers").unwrap().status, "From the community");
    assert!(shared(&s, "Small makers").added);
    assert!(found(&s, "pebble", "own:small-makers/pebble-notes"));

    // Looked at again it says so, and offers no second one.
    s.store().set_page(6);
    s.store().invoke_show_plugins(1);
    s.store().invoke_look_at_plugin(id);
    assert_eq!(s.store().get_shared_state(), 4);
    assert!(!s.has("Add Small makers"));
    // Removed, nothing of it is kept.
    s.store().invoke_remove_plugin(row(&s, "Small makers").unwrap().id);
    let kept = s.saved().settings;
    assert!(kept.own_sources.is_empty() && kept.plugins.is_empty());
    assert!(!shared(&s, "Small makers").added);
}

#[test]
fn with_a_pin_adding_a_shared_plugin_asks_for_it() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    assert!(s.store().get_has_pin());
    s.click("Plugins");
    s.click("Community");
    s.store().invoke_look_at_plugin(shared(&s, "Small makers").id);
    s.click("Add Small makers");
    assert_eq!(s.store().get_gate(), 2, "it asks for the PIN");
    assert!(s.saved().settings.own_sources.is_empty());
    s.store().invoke_gate_cancel();
    assert!(s.saved().settings.own_sources.is_empty());
    s.click("Add Small makers");
    s.store().invoke_gate_pin("2580".into());
    assert_eq!(s.saved().settings.own_sources.len(), 1);
}

/// One the person has is put on the public list of reported ones later: they are told
/// once, its page says why, and it is theirs to switch off.
#[test]
fn a_plugin_reported_after_it_was_added_is_said_once() {
    let seed = r#"{"settings":{"welcomed":true,
        "own_sources":[{"name":"Quick tools","url":"https://workshop.example/apps/index.json"}],
        "plugins":[{"id":"example-lee/quick-tools","address":"https://workshop.example/apps/index.json"}]}}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    assert_eq!(s.store().get_toast(), "The plugin quick-tools was reported. See Plugins.");
    assert!(s.saved().settings.plugins[0].warned);
    let own = row(&s, "Quick tools").unwrap();
    assert_eq!((own.status.as_str(), own.on), ("Reported", true), "it is not switched off for them");
    s.open_plugin(&own.id);
    assert_eq!(s.store().get_plugin_warning(), "It was reported for harmful apps.");
    // (What a TV says under the store's switch.)
    assert_eq!(s.store().get_added_stores().row_data(0).unwrap().warning, "It was reported for harmful apps.");

    let told = seed.replace("\"plugins\":[{", "\"plugins\":[{\"warned\":true,");
    let again = start_with("linux-x64-debian", Shell::Desktop, Some(&told));
    assert_eq!(again.store().get_toast(), "", "once is enough");
    assert_eq!(row(&again, "Quick tools").unwrap().status, "Reported");
}

#[test]
fn a_tv_adds_a_shared_plugin_with_the_remote_alone() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().set_page(6);
    s.press(Key::RightArrow);
    s.tv_down_to("Plugins other people share");
    s.press(Key::Return);
    assert_eq!(s.store().get_community_state(), 2);
    let small = "Small makers  ·  by example-iris";
    s.tv_down_to(small);
    s.press(Key::Return);
    // A TV has no page for it: the question holds what there is to know.
    assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Add Small makers?"));
    assert!(s.store().get_gate_text().contains("Apps for this device: "), "{}", s.store().get_gate_text());
    s.press(Key::Escape);
    assert!(s.store().get_gate() == 0 && s.saved().settings.own_sources.is_empty());
    s.press(Key::Return);
    s.store().invoke_gate_answer(true);
    assert_eq!(s.saved().settings.own_sources.len(), 1);
    // The rows of the new store came in above; the remote is where it was.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    assert!(s.tv_on(small), "{:?}", s.focused());
}

#[test]
fn a_tv_wears_a_shared_theme_and_takes_it_off_with_the_remote_alone() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    let sky = || s.ui.global::<Theme>().get_tv_sky_bottom();
    let own = sky();
    s.store().set_page(6);
    s.press(Key::RightArrow);
    s.tv_down_to("Plugins other people share");
    s.press(Key::Return);
    s.tv_down_to("Plain ink  ·  by example-noor");
    s.press(Key::Return);
    assert!(s.store().get_gate_text().contains("colours, and nothing else"), "{}", s.store().get_gate_text());
    s.store().invoke_gate_answer(true);
    assert_eq!(sky(), slint::Color::from_rgb_u8(0, 0, 0));
    // Its rows came in above: a switch, and one to remove it.
    let up_to = |label: &str| {
        for _ in 0..80 {
            if s.tv_on(label) {
                return;
            }
            s.press(Key::UpArrow);
        }
        panic!("no {label} above: {:?}", s.focused());
    };
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    up_to("Remove Plain ink");
    up_to("Plain ink");
    s.press(Key::Return);
    assert_eq!(sky(), own);
    s.press(Key::Return);
    assert_ne!(sky(), own);
    s.tv_down_to("Remove Plain ink");
    s.press(Key::Return);
    assert_eq!(s.saved().settings.themes.len(), 1, "it asks first");
    s.press(Key::Return);
    assert!(s.saved().settings.themes.is_empty() && sky() == own);
}

#[test]
fn two_plugins_reported_at_once_are_both_told_of() {
    let seed = r#"{"settings":{"welcomed":true,
        "own_sources":[{"name":"Quick tools","url":"https://workshop.example/apps/index.json"},
            {"name":"More tools","url":"https://workshop.example/more.json"}],
        "plugins":[{"id":"example-lee/quick-tools","address":"https://workshop.example/apps/index.json"},
            {"id":"example-lee/quick-tools","address":"https://workshop.example/more.json"}]}}"#;
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(seed));
    assert_eq!(s.store().get_toast(), "2 of your plugins were reported. See Plugins.");
    assert!(s.saved().settings.plugins.iter().all(|plugin| plugin.warned));
    assert_eq!(row(&s, "Quick tools").unwrap().status, "Reported");
    assert_eq!(row(&s, "More tools").unwrap().status, "Reported");
}

/// Names and descriptions there are strangers' own, and nobody says what age they are for.
#[test]
fn family_mode_shows_nothing_of_community() {
    let not_now = "This is not available while Family mode is on.";
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Plugins");
    s.click("Community");
    s.store().invoke_look_at_plugin(shared(&s, "Small makers").id);
    assert_eq!(s.store().get_shared_state(), 2);
    s.store().invoke_set_family_mode(true);
    assert_eq!((s.store().get_plugins_view(), s.store().get_shared_state()), (1, 0), "one that was open is shut");
    assert!(community(&s).is_empty() && s.store().get_community_hidden().row_count() == 0);
    assert!(s.store().get_community_reasons().is_empty());
    assert!(s.has(not_now) && !s.has("Recently updated"));
    s.store().invoke_ask_community();
    s.store().invoke_order_community(1);
    assert!(community(&s).is_empty() && s.store().get_community_state() == 4);
    // Off again, what was read is back.
    s.store().invoke_set_family_mode(false);
    assert!(!community(&s).is_empty() && !s.has(not_now));

    let tv = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"family_mode":true}}"#));
    tv.store().set_page(6);
    tv.press(Key::RightArrow);
    tv.tv_down_to("Plugins other people share");
    tv.press(Key::Return);
    assert!(community(&tv).is_empty() && tv.store().get_community_said() == not_now);
}

/// What could not be added is not remembered as added.
#[test]
fn a_shared_plugin_whose_store_is_not_added_is_not_kept() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.click("Plugins");
    s.click("Community");
    let small = shared(&s, "Small makers");
    s.store().invoke_look_at_plugin(small.id.clone());
    assert_eq!(s.store().get_shared_state(), 2);
    // The same store is added by its address while the page is open.
    s.store().invoke_add_store("https://raw.githubusercontent.com/example-iris/small-makers/HEAD/apps.json".into());
    s.store().invoke_gate_answer(true);
    assert_eq!(s.saved().settings.own_sources.len(), 1);
    s.store().invoke_add_shared_plugin(small.id);
    assert_eq!(s.store().get_toast(), "You already have Small makers.");
    let kept = s.saved().settings;
    assert!(kept.own_sources.len() == 1 && kept.plugins.is_empty());
}

#[test]
fn on_a_tv_a_question_on_screen_is_answered_before_a_shared_plugins() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().set_page(6);
    s.store().invoke_ask_community();
    let small = shared(&s, "Small makers").id;
    let another = || {
        s.store().invoke_add_store("meadow.example".into());
        assert_eq!(s.store().get_gate(), 1);
        s.store().get_gate_title()
    };
    let title = another();
    s.store().invoke_look_at_plugin(small.clone());
    assert_eq!(s.store().get_gate_title(), title, "it waits its turn");
    s.store().invoke_gate_cancel();
    assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Add Small makers?"));
    s.store().invoke_gate_cancel();
    assert_eq!((s.store().get_gate(), s.store().get_shared_state()), (0, 0), "put away, nothing is looked at");

    // Gone from Plugins by then, they are not asked.
    another();
    s.store().invoke_look_at_plugin(small.clone());
    s.store().set_page(0);
    s.store().invoke_gate_cancel();
    assert_eq!((s.store().get_gate(), s.store().get_shared_state()), (0, 0));

    // One they have says so.
    s.store().set_page(6);
    s.store().invoke_look_at_plugin(small.clone());
    s.store().invoke_gate_answer(true);
    s.store().invoke_look_at_plugin(small);
    assert_eq!(s.store().get_gate(), 0);
    assert_eq!(s.store().get_toast(), "You have added this one. It is with your plugins.");
}

/// GitHub may answer when the remote is further down already: it stays on its row, and a
/// first OK there does not count for the row that has its number now.
#[test]
fn on_a_tv_what_people_share_comes_in_without_moving_the_remote() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with("linux-tv", Shell::Tv, Some(seed));
    s.store().set_page(6);
    s.press(Key::RightArrow);
    s.tv_down_to("Plugins other people share");
    s.press(Key::Return);
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    s.store().set_community_state(1);
    settle();
    s.press(Key::DownArrow);
    let below = s.focused();
    assert!(!s.tv_on("Plugins other people share"));
    s.store().set_community_state(2);
    settle();
    assert_eq!(s.focused(), below, "it is on the row it was on");
    // Read again, with more of them: it is on the same one of them still.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    let on = s.focused();
    let mut more: Vec<CommunityRow> = s.store().get_community().iter().collect();
    more.push(more[0].clone());
    s.store().set_community(slint::ModelRc::new(slint::VecModel::from(more)));
    settle();
    assert_eq!(s.focused(), on);
    // The rows go away again under it: it is back where they came from.
    s.press(Key::UpArrow);
    s.press(Key::UpArrow);
    s.store().set_community_state(1);
    settle();
    assert!(s.tv_on("Plugins other people share"), "{:?}", s.focused());
}

/// What waited for a second OK does not hold for the row that has its number now.
#[test]
fn on_a_tv_a_row_that_waits_for_a_second_ok_stops_waiting_as_others_come_in() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().invoke_ask_community();
    let one = shared(&s, "Small makers");
    s.store().set_community(slint::ModelRc::new(slint::VecModel::from(vec![one])));
    s.store().set_community_hidden(Default::default());
    s.store().set_community_state(1);
    let names: Vec<SharedString> = vec!["first".into(), "second".into()];
    s.store().set_torrent_plugins(slint::ModelRc::new(slint::VecModel::from(names)));
    let removed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let told = removed.clone();
    s.store().on_remove_torrent_plugin(move |name| told.borrow_mut().push(name));
    s.store().set_page(6);
    s.press(Key::RightArrow);
    s.tv_down_to("Remove the plugin second");
    s.press(Key::Return);
    let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    settle();
    s.store().set_community_state(2);
    settle();
    assert!(s.tv_on("Remove the plugin second"), "{:?}", s.focused());
    // "first" is where "second" was.
    s.press(Key::UpArrow);
    s.press(Key::Return);
    assert!(removed.borrow().is_empty(), "it asks first");
    s.press(Key::Return);
    assert_eq!(*removed.borrow(), ["first"]);
}

/// Family mode takes them all away at once, also where they were there before the TV
/// layout was, and there may be more of them than there are rows further down.
#[test]
fn on_a_tv_the_remote_stays_on_family_mode_as_it_takes_community_away() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Plugins");
    s.click("Community");
    let family = "Family mode: nothing for adults is shown anywhere";
    for many in [false, true] {
        s.store().set_shell(Shell::Desktop);
        s.store().invoke_set_family_mode(false);
        s.store().set_shell(Shell::Tv);
        let settle = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
        settle();
        if many {
            let rows = vec![shared(&s, "Small makers"); 90];
            s.store().set_community(slint::ModelRc::new(slint::VecModel::from(rows)));
        }
        settle();
        s.store().set_page(3);
        if !many {
            s.press(Key::RightArrow);
        }
        s.tv_down_to(family);
        s.press(Key::Return);
        settle();
        assert!(s.saved().settings.family_mode && community(&s).is_empty());
        assert!(s.tv_on(family), "{many}: {:?}", s.focused());
    }
}

/// Another Crumpet app switched Family mode on, or off, while Community was open here.
#[test]
fn family_mode_from_another_app_ends_the_question_and_brings_community_back() {
    let s = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    s.store().set_page(6);
    s.store().invoke_ask_community();
    s.store().invoke_look_at_plugin(shared(&s, "Small makers").id);
    assert_eq!(s.store().get_gate(), 1);
    another_app_sets_family_mode(&s, true);
    assert!(s.store().get_family_mode() && s.store().get_gate() == 0, "nothing is left to say yes to");

    let s = start("linux-x64-arch", Shell::Desktop);
    another_app_sets_family_mode(&s, true);
    s.click("Plugins");
    s.click("Community");
    assert!(community(&s).is_empty() && s.store().get_community_state() == 4);
    s.store().set_page(3);
    another_app_sets_family_mode(&s, false);
    assert_eq!(s.store().get_community_state(), 0, "GitHub is not asked while the person is somewhere else");
    another_app_sets_family_mode(&s, true);
    s.store().set_page(6);
    another_app_sets_family_mode(&s, false);
    assert!(!community(&s).is_empty(), "it is asked for as the page is open");
}

/// On a desk and a phone alike: Plugins is one press away, shows what one source has, and
/// Back returns to it.
#[test]
fn one_source_is_browsed_from_plugins_and_back_returns_there() {
    for (preset, shell) in [("linux-x64-arch", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start(preset, shell);
        s.click("Plugins");
        assert_eq!((s.store().get_page(), s.store().get_plugins_view()), (6, 0), "{shell:?}");
        s.click("Browse GitHub");
        assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (1, "GitHub"), "{shell:?}");
        s.press(Key::Escape);
        assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (6, ""), "{shell:?}");
        // From the source's own page too.
        s.open_plugin("github");
        s.click("Browse GitHub");
        assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (1, "GitHub"), "{shell:?}");
        s.press(Key::Escape);
        assert_eq!(s.store().get_page(), 6, "{shell:?}");
        // Plugins opened again lets go of the source: they are all there to choose from.
        s.click("Browse GitHub");
        s.store().invoke_search("music".into());
        s.click("Plugins");
        assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (6, ""), "{shell:?}");
        s.click("Browse GitHub");
        assert_eq!((s.store().get_page(), s.store().get_pinned_source().as_str()), (1, "GitHub"), "{shell:?}");
        // (Android's own Back key, on a phone.)
        s.press(if shell == Shell::Mobile { Key::Back } else { Key::Escape });
        assert_eq!(s.store().get_page(), 6, "{shell:?}");
        // Another page gone to in between, a search goes back to Discover.
        s.click("Browse GitHub");
        s.click("Library");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
        s.store().invoke_search("music".into());
        s.press(Key::Escape);
        assert_eq!(s.store().get_page(), 0, "{shell:?}");
        s.click("Plugins");
        // One chosen on Discover goes back to Discover, also when Plugins was where the
        // last one was chosen.
        s.click("Browse GitHub");
        s.click("Discover");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
        s.store().invoke_browse_source("github".into());
        s.press(Key::Escape);
        assert_eq!(s.store().get_page(), 0, "{shell:?}");
    }
}

/// Where Android apps can run on Linux, their sources are there to be found also while they
/// are off, and switching one on there is asking for Android apps.
#[test]
#[cfg(target_os = "linux")]
fn f_droid_and_the_repositories_can_be_switched_on_from_plugins() {
    let off = Some(r#"{"settings":{"welcomed":true,"show_android_apps":false}}"#);
    let both = ["F-Droid", "App repositories"];
    for name in both {
        let s = start_with("linux-x64-arch+android", Shell::Desktop, off);
        s.click("Plugins");
        let named = |name: &str| row(&s, name).unwrap_or_else(|| panic!("{name} is listed"));
        assert!(!named("Teacake").on);
        for one in both {
            assert!(!named(one).on);
            assert_eq!(named(one).status, "Android apps are off");
        }
        assert!(named("App repositories").about.contains("IzzyOnDroid"));
        let order = |s: &Session| s.store().get_sources().iter().map(|source| source.id).collect::<Vec<_>>();
        let before = order(&s);
        // Its page says what comes with it, and lists no repositories that are not in use yet.
        s.app.open_plugin(&s.ui, if name == "F-Droid" { "fdroid" } else { "repo" });
        assert!(s.has("Android apps") && !s.has("Use IzzyOnDroid"));
        s.click(&format!("Use {name}"));
        assert!(s.saved().settings.show_android_apps && s.store().get_android_apps());
        assert!(both.iter().all(|one| named(one).on && named(one).status.is_empty()) && named("Teacake").on);
        assert_eq!(order(&s), before, "no row moves under a remote");
        assert_eq!(s.has("Use IzzyOnDroid"), name == "App repositories");
        assert!(!s.has("Android apps"));
        // Off again, it is that one alone.
        s.click(&format!("Use {name}"));
        let other = if name == "F-Droid" { "App repositories" } else { "F-Droid" };
        assert!(!named(name).on && named(other).on && named("Teacake").on);
    }
    // One that was switched off by itself stays off as the other brings Android apps.
    let repositories_off =
        Some(r#"{"settings":{"welcomed":true,"show_android_apps":false,"disabled_sources":["repo"]}}"#);
    let s = start_with("linux-x64-arch+android", Shell::Mobile, repositories_off);
    s.app.switch_plugin(&s.ui, "fdroid", true);
    assert!(row(&s, "F-Droid").unwrap().on && !row(&s, "App repositories").unwrap().on);
    // Where they cannot run, none of it is there.
    let s = start("linux-x64-arch", Shell::Desktop);
    assert!(["F-Droid", "App repositories", "Teacake"].iter().all(|name| row(&s, name).is_none()));
}

/// The same with a remote, among the switches on a TV's Plugins.
#[test]
#[cfg(target_os = "linux")]
fn f_droid_can_be_switched_on_with_a_remote() {
    let off = Some(r#"{"settings":{"welcomed":true,"show_android_apps":false}}"#);
    let tv = start_with("linux-tv+android", Shell::Tv, off);
    tv.tv_tab("Plugins");
    tv.press(Key::DownArrow);
    tv.tv_down_to("F-Droid");
    tv.press(Key::Return);
    assert!(tv.store().get_android_apps() && tv.store().get_repositories_here());
    assert!(tv.focused().is_some_and(|row| row.starts_with("F-Droid")), "{:?}", tv.focused());
    tv.press(Key::Return);
    assert!(tv.saved().settings.disabled_sources.contains(&"fdroid".to_string()));
}
