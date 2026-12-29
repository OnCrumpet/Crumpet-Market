use super::*;
use crumpet_fetch::meta::wikidata::{AgeRating, Identity, OtherIds, Score, MODES};
use crumpet_fetch::meta::wikipedia::About;
use crumpet_fetch::meta::{Candidate, Matched};

fn credit(source: &str, link: &str, matched: Matched) -> meta::Credit {
    meta::Credit {
        source: source.to_string(),
        link: link.to_string(),
        licence: "CC0 1.0".to_string(),
        licence_link: "https://creativecommons.org/publicdomain/zero/1.0/".to_string(),
        matched,
        by: String::new(),
    }
}

/// Hades, as Wikidata has it (Q57711434), trimmed to what About shows.
fn hades(matched: Matched) -> Identity {
    Identity {
        item: "Q57711434".to_string(),
        name: "Hades".to_string(),
        description: "2020 video game".to_string(),
        developers: vec!["Supergiant Games".to_string()],
        publishers: vec!["Supergiant Games".to_string(), "Private Division".to_string()],
        released: "2020-09-17".to_string(),
        series: vec!["Hades".to_string()],
        website: String::new(),
        ratings: vec![
            AgeRating { board: "PEGI".to_string(), rating: "PEGI 12".to_string(), age: Some(12) },
            AgeRating { board: "ESRB".to_string(), rating: "Teen".to_string(), age: Some(13) },
        ],
        genres: vec!["roguelike".to_string(), "action game".to_string()],
        modes: vec!["Single-player".to_string()],
        score: Some(Score { score: 93, by: "OpenCritic".to_string(), reviews: Some(164) }),
        how_long_to_beat: "https://howlongtobeat.com/game/62941".to_string(),
        ids: OtherIds::default(),
        wikipedia: Default::default(),
        game: true,
        credit: credit("Wikidata", "https://www.wikidata.org/wiki/Q57711434", matched),
    }
}

fn found(matched: Matched) -> Meta {
    Meta {
        identity: Some(hades(matched)),
        about: Some(About {
            text: "Hades is a roguelike action game.".to_string(),
            title: "Hades (video game)".to_string(),
            language: "en".to_string(),
            credit: meta::Credit {
                licence: "CC BY-SA 4.0".to_string(),
                ..credit("Wikipedia", "https://en.wikipedia.org/wiki/Hades_(video_game)", Matched::Wikidata)
            },
        }),
        ..Meta::default()
    }
}

/// Who made it is left out where its store says the same, which the page shows
/// already; each fact names Wikidata; the store's word on cloud saves names the store.
#[test]
fn facts_say_what_the_page_does_not_and_each_says_where_from() {
    let page = "https://store.steampowered.com/app/1145360/".to_string();
    let facts = facts_of(&found(Matched::SteamId), "Supergiant Games", "", Some((SourceKind::Steam, page.clone())));
    let rows: Vec<(String, String)> = facts.iter().map(|f| (f.name.to_string(), f.value.to_string())).collect();
    assert_eq!(
        rows,
        [
            ("Publisher", "Supergiant Games, Private Division"),
            ("Series", "Hades"),
            ("Genre", "Roguelike, action game"),
            ("Ways to play", "Single-player"),
            ("First released", "2020-09-17"),
            ("Critics' score", "93/100  ·  OpenCritic  ·  164 reviews"),
            ("PEGI", "PEGI 12"),
            ("ESRB", "Teen"),
            ("How long to beat", "HowLongToBeat"),
            ("Cloud saves", "Kept on Steam"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );
    assert!(facts[..9].iter().all(|f| f.credit.source == "Wikidata" && f.credit.how == "By its Steam app id"));
    assert_eq!(facts[8].link, "https://howlongtobeat.com/game/62941");
    assert_eq!((facts[9].credit.source.as_str(), facts[9].credit.link.as_str()), ("Steam", page.as_str()));
    // A store that names another maker: Wikidata's is said; a store's own date stands.
    let facts = facts_of(&found(Matched::SteamId), "Someone Else", "2020-09-17", None);
    assert_eq!(facts[0].name, "Developer");
    assert!(!facts.iter().any(|f| f.name == "First released" || f.name == "Cloud saves"));
}

/// The ways to play a game come from Crumpet Fetch as English words, said in the person's
/// language: each has to be among the words that are translated.
#[test]
fn every_way_to_play_has_its_words_in_each_language() {
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/i18n")).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_some_and(|kind| kind == "json") {
            let words = std::fs::read_to_string(&file).unwrap();
            for (_, mode) in MODES {
                assert!(words.contains(&format!("\"{mode}\"")), "{mode} in {}", file.display());
            }
        }
    }
}

/// The credits name each place once, Wikipedia's text first.
#[test]
fn credits_name_each_place_once() {
    let credits = credits_of(&found(Matched::SteamId));
    let named: Vec<&str> = credits.iter().map(|c| c.source.as_str()).collect();
    assert_eq!(named, ["Wikipedia", "Wikidata"]);
    assert_eq!(credits[0].licence, "CC BY-SA 4.0");
    assert!(credits_of(&Meta::default()).is_empty());
}

/// Matched by an id, there is nothing to ask; by its name, the one shown is offered
/// to be told it is not that; matched to nothing, the candidates are.
#[test]
fn which_of_these_is_it_offers_only_what_is_unsure() {
    assert!(choices_of(&found(Matched::SteamId)).is_empty());
    let by_name = choices_of(&found(Matched::NameAndYear));
    assert_eq!(by_name.len(), 1);
    assert!(by_name[0].shown && by_name[0].name == "Hades");
    assert_eq!(items_of(&found(Matched::NameAndYear)), ["Q57711434"]);
    let unsure = Meta {
        candidates: vec![
            Candidate {
                item: "Q1".to_string(),
                name: "Hades".to_string(),
                description: "2020 video game".to_string(),
                year: Some(2020),
                link: "https://www.wikidata.org/wiki/Q1".to_string(),
            },
            Candidate {
                item: "Q2".to_string(),
                name: "Hades".to_string(),
                description: "1997 video game".to_string(),
                year: Some(1997),
                link: "https://www.wikidata.org/wiki/Q2".to_string(),
            },
        ],
        ..Meta::default()
    };
    let choices = choices_of(&unsure);
    assert_eq!(choices.len(), 2);
    assert!(!choices[0].shown);
    assert_eq!(items_of(&unsure), ["Q1", "Q2"]);
}

/// Known vulnerabilities are said with how bad the worst is and what fixes them all;
/// Scorecard by its three weakest checks, in words; its end of support and each
/// anti-feature as a note; every place in the credits once.
#[test]
fn what_others_know_of_its_safety_is_said_plainly_and_credited() {
    let found = made_up_safety();
    let security = found.security.as_ref().unwrap();
    assert_eq!(vulnerable_line(security), "The worst is high. Version 1.4.3 fixes them all.");
    let mut unfixed = security.clone();
    unfixed.advisories[1].fixed.clear();
    assert_eq!(vulnerable_line(&unfixed), "The worst is high. Not all of them are fixed in a version yet.");
    let weak: Vec<(String, String, i32)> = weakest(found.scorecard.as_ref().unwrap())
        .iter()
        .map(|n| (n.title.to_string(), n.text.to_string(), n.mark))
        .collect();
    assert_eq!(
        weak,
        [
            ("Signing of releases".to_string(), "0 out of 10".to_string(), 2),
            ("Review of changes by a second person".to_string(), "2 out of 10".to_string(), 2),
            ("Instructions for reporting a security problem".to_string(), "4 out of 10".to_string(), 1),
        ]
    );
    let notes: Vec<(String, String)> =
        safety_notes(&found).iter().map(|n| (n.title.to_string(), n.text.to_string())).collect();
    // (Support that has ended is said among the things beside the button, not again.)
    assert!(!notes.iter().any(|(title, _)| title == "No longer supported"));
    assert_eq!(notes[0].0, "Tracks or reports your activity, even if that can be turned off");
    let named: Vec<String> = credits_of(&found).iter().map(|c| c.source.to_string()).collect();
    assert_eq!(named, ["OSV.dev", "OpenSSF Scorecard", "endoflife.date", "F-Droid"]);
}

/// A page's date that is its newest version's (VLC's, this year) does not hide when
/// the app first came out.
#[test]
fn the_first_release_is_said_where_it_is_older_than_the_pages_date() {
    let facts = facts_of(&found(Matched::SteamId), "Supergiant Games", "2026-09-17", None);
    assert!(facts.iter().any(|f| f.name == "First released" && f.value == "2020-09-17"));
}
