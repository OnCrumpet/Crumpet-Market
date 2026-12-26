use super::*;
use crumpet_fetch_install::install::Outcome;

#[test]
fn a_steam_install_not_begun_after_a_while_says_steam_waits_in_its_own_window() {
    let coming = |ago: u64| SteamComing {
        id: "steam:620".to_string(),
        name: "Portal 2".to_string(),
        progress: -1.0,
        since: std::time::Instant::now().checked_sub(std::time::Duration::from_secs(ago)).unwrap(),
    };
    assert_eq!(coming(0).status(), "Waiting for Steam to start it…");
    assert!(coming(25).status().starts_with("Steam is waiting for you in its own window"));
    let going = SteamComing { progress: 0.42, ..coming(25) };
    assert_eq!(going.status(), "Steam is downloading it  ·  42%");
}

/// The chime is for what is there, not for what was handed on or only opened.
#[test]
fn only_what_is_installed_has_the_chime() {
    use crate::activity::is_there;
    use crate::music::End;
    let kept = |store_managed| Outcome { file: Some("setup".into()), store_managed, ..Default::default() };
    let nothing = Outcome::default();
    for (action, outcome, how) in [
        (Action::OpenFile, kept(false), End::Stopped),
        (Action::Reveal, kept(false), End::Stopped),
        (Action::Torrent, nothing.clone(), End::Stopped),
        (Action::OpenStore, nothing.clone(), End::Stopped),
        (Action::GogGame, kept(false), End::Stopped),
        (Action::GogGame, kept(true), End::Finished),
        (Action::GogGame, nothing.clone(), End::Finished),
        (Action::PlaceAppImage, kept(true), End::Finished),
        (Action::RunCommand, nothing.clone(), End::Finished),
        (Action::Flatpak, nothing.clone(), End::Finished),
    ] {
        assert_eq!(is_there(&action, SourceKind::GitHub, &outcome), how, "{action:?}");
    }
}
