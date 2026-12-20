use super::*;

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
