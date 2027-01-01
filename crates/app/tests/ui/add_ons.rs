//! What adds to a game: found in a search under the game itself, and on its page as cards
//! that say what each is.

use super::*;
use crumpet_market::AppCard;
use slint::{LogicalSize, ModelRc, VecModel};

fn names(cards: ModelRc<AppCard>) -> Vec<String> {
    cards.iter().map(|card| card.name.to_string()).collect()
}

/// The demonstration's Steam sells one add-on, to Small Orchard. A search for the add-on has
/// the game first, though nothing in its name or its description was searched for.
#[test]
fn a_search_shows_an_add_on_under_its_game() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.search(&s.ui, "lantern season");
        let store = s.store();
        let results: Vec<AppCard> = store.get_results().iter().collect();
        let at = results.iter().position(|card| card.name == "Lantern Season").expect("it is found");
        assert!(at > 0, "{shell:?}: {:?}", names(store.get_results()));
        assert_eq!(results[at - 1].name, "Small Orchard", "{shell:?}");
        assert!(results[at].under && !results[at - 1].under, "{shell:?}");
        assert_eq!((results[at].adds_as.as_str(), results[at].adds_to.as_str()), ("Add-on", "Small Orchard"));
        if shell == Shell::Tv {
            // A TV has them in a row of their own, just under the one the game is first in.
            let rows: Vec<String> = store.get_tv_rows().iter().map(|row| row.title.to_string()).collect();
            let row = rows.iter().position(|title| title == "Add-ons for Small Orchard");
            assert_eq!(row, Some(1), "{rows:?}");
            assert_eq!(names(store.get_tv_rows().row_data(1).unwrap().apps), ["Lantern Season"]);
            assert_eq!(names(store.get_tv_rows().row_data(0).unwrap().apps)[0], "Small Orchard");
        }
    }
}

/// On the game's page each add-on is a card with its description, its day and its price, and
/// opens a page of its own.
#[test]
fn an_add_on_is_a_card_with_what_is_known_of_it_and_has_a_page() {
    for (shell, width, height) in
        [(Shell::Desktop, 1280.0, 3000.0), (Shell::Mobile, 412.0, 3000.0), (Shell::Tv, 1920.0, 1080.0)]
    {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(LogicalSize::new(width, height));
        s.app.open(&s.ui, "steam:4100040");
        assert_eq!(names(s.store().get_add_ons()), ["Lantern Season"], "{shell:?}");
        s.activate("Add-ons");
        if shell == Shell::Tv {
            // (The remote on it brings the whole card into view.)
            s.press(Key::DownArrow);
        }
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        let released = s.store().get_add_ons().row_data(0).unwrap().released;
        for said in ["Lantern Season", "$4.99", &format!("Came out {released}")] {
            assert!(!released.is_empty() && s.has(said), "{shell:?} does not say {said:?}");
        }
        assert!(s.has("Night work among the apple trees, by lamplight. (Fictional add-on.)"), "{shell:?}");
        assert_fits(&s, &format!("{shell:?}, a game's add-ons"));
        s.activate("Open Lantern Season");
        assert_eq!(s.store().get_app().id, "steam:4100041", "{shell:?}");
    }
}

/// What other people made for it comes after what is sold, and says that its makers had no
/// part in it. A long list begins with some of it.
#[test]
fn what_other_people_made_is_apart_from_what_its_makers_sell() {
    let one = |at: usize| AppCard {
        id: format!("steam:41000{at}0").into(),
        name: format!("Mod {at}").into(),
        price: "Free".into(),
        ..Default::default()
    };
    let made: Vec<AppCard> = (1..=14).map(one).collect();
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(LogicalSize::new(if shell == Shell::Mobile { 412.0 } else { 1280.0 }, 8000.0));
        s.app.open(&s.ui, "steam:4100040");
        s.store().set_made_for_it(ModelRc::new(VecModel::from(made.clone())));
        s.store().set_made_for_it_more("Not all of it.".into());
        s.activate("Add-ons");
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        let theirs = "Free, to add to Small Orchard. The makers of Small Orchard didn't make or check these.";
        assert!(s.has("Made by other people") && s.has(theirs), "{shell:?}");
        assert!(s.has("Lantern Season") && s.has("Mod 12") && !s.has("Mod 13"), "{shell:?}");
        // That the list is not all there is, is said at its end.
        assert!(!s.has("Not all of it."), "{shell:?}");
        s.activate("Show all 14");
        assert!(s.has("Mod 14") && s.has("Not all of it."), "{shell:?}");
        // The next page begins with some of its own again.
        s.app.open(&s.ui, "steam:4100010");
        assert_eq!(s.store().get_made_for_it().row_count(), 0, "{shell:?}");
    }
    // On a TV the remote goes from the one list into the other, and OK opens what it is on.
    let s = start("linux-tv", Shell::Tv);
    s.app.open(&s.ui, "steam:4100040");
    s.store().set_made_for_it(ModelRc::new(VecModel::from(vec![one(1), one(2)])));
    s.activate("Add-ons");
    let down = || {
        s.press(Key::DownArrow);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
    };
    down();
    assert!(s.has("From its makers") && s.has("Lantern Season"));
    down();
    assert!(s.has("Made by other people") && s.has("Mod 2"));
    s.press(Key::RightArrow);
    s.press(Key::Return);
    assert_eq!(s.store().get_app().id, "steam:4100020", "the second of the second list");
}
