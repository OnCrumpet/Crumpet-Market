use super::*;
use crumpet_fetch::elsewhere::Launcher;

fn copy(source: SourceKind, key: &str, installed: bool, last: u64) -> Copy {
    let mut copy = Copy::new(source, key, key);
    (copy.installed, copy.last) = (installed, last);
    copy
}

fn game(copies: Vec<Copy>) -> Game {
    Game { copies }
}

/// A list that could not be read is said once for each launcher, by its name; and a folder that
/// is not there now stays, and is said.
#[test]
fn what_may_be_missing_is_said() {
    let mut all = Everything::default();
    assert!(games_notes(&all).is_empty());
    all.unread = vec![(Launcher::Heroic, "/a".into()), (Launcher::Heroic, "/b".into())];
    all.own.missing = vec!["/run/media/ada/Drive".into()];
    let said = games_notes(&all);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("Heroic") && said[1].contains("/run/media/ada/Drive"), "{said:?}");
}

#[test]
fn what_is_here_leads_and_the_last_played_is_first() {
    let all = [
        game(vec![copy(SourceKind::Gog, "Owned", false, 900)]),
        game(vec![copy(SourceKind::Steam, "Long ago", true, 10)]),
        game(vec![copy(SourceKind::Steam, "Never", true, 0)]),
        game(vec![copy(SourceKind::Steam, "Yesterday", true, 500)]),
    ];
    let order: Vec<&str> = in_order(&all, Place::All).iter().map(|game| game.name()).collect();
    assert_eq!(order, ["Yesterday", "Long ago", "Never", "Owned"]);
    assert_eq!(in_order(&all, Place::Store(SourceKind::Gog)).len(), 1);
}

/// "Installed" is a choice only where it leaves something out.
#[test]
fn only_places_with_games_are_to_be_chosen() {
    let here = game(vec![copy(SourceKind::Steam, "Here", true, 0)]);
    assert_eq!(places_of(std::slice::from_ref(&here)), [Place::All, Place::Store(SourceKind::Steam)]);
    let owned = game(vec![copy(SourceKind::Epic, "Owned", false, 0)]);
    let steam_and_epic = [Place::Store(SourceKind::Steam), Place::Store(SourceKind::Epic)];
    assert_eq!(places_of(&[here, owned]), [&[Place::All, Place::Installed][..], &steam_and_epic].concat());
}
