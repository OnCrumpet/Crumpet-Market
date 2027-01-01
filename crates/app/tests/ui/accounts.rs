//! Signing in to GitHub, Steam and GOG.

use super::*;
use crumpet_fetch_accounts::window::session_kept;

#[test]
fn a_steam_sign_in_in_the_browser_is_asked_again_about_once_a_day_unseen() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.steam_on_its_page();
    assert_eq!(s.saved().shared.steam.unwrap().owned, [10, 440, 620]);
    let toast = s.store().get_toast();
    // Just signed in: not asked again yet.
    s.app.refresh_steam_quietly(&s.ui);
    assert_eq!(s.saved().shared.steam.unwrap().owned, [10, 440, 620]);
    // A day later: what was bought since, and the hours, without a word on screen.
    let noted = s.dirs.config.join("steam-refreshed");
    std::fs::write(&noted, "1 ok").unwrap();
    s.app.refresh_steam_quietly(&s.ui);
    assert_eq!(s.saved().shared.steam.unwrap().owned, [10, 440, 620, 730]);
    assert_eq!(s.store().get_steam_summary(), "4 games and tools");
    assert_eq!(s.store().get_toast(), toast, "nothing is said");
    s.app.open(&s.ui, "steam:730");
    assert!(s.store().get_played().starts_with("1 h 30 min played"), "{}", s.store().get_played());
    s.store().set_details_open(false);
    s.store().set_page(3);
    assert_eq!(s.store().get_steam_note(), "");
    // Asked again and given no times: the hours there were stay.
    std::fs::write(&noted, "1 ok").unwrap();
    std::fs::write(s.dirs.config.join("steam-session").join("no-times"), "").unwrap();
    s.app.refresh_steam_quietly(&s.ui);
    std::fs::remove_file(s.dirs.config.join("steam-session").join("no-times")).unwrap();
    s.app.open(&s.ui, "steam:730");
    assert!(s.store().get_played().starts_with("1 h 30 min played"), "the hours were lost");
    s.store().set_details_open(false);
    s.store().set_page(3);
    // No answer at all (no network, Steam away): nothing is said, and it is not
    // taken for "signed out".
    std::fs::write(&noted, "1 ok").unwrap();
    std::fs::write(s.dirs.config.join("steam-session").join("no-answer"), "").unwrap();
    s.app.refresh_steam_quietly(&s.ui);
    std::fs::remove_file(s.dirs.config.join("steam-session").join("no-answer")).unwrap();
    assert_eq!(s.store().get_steam_note(), "");
    assert!(std::fs::read_to_string(&noted).unwrap().ends_with("asked"));
    // Steam no longer knows the sign-in: Settings says so, and nothing is lost.
    std::fs::write(&noted, "1 ok").unwrap();
    std::fs::write(s.dirs.config.join("steam-session").join("signed-out"), "").unwrap();
    s.app.refresh_steam_quietly(&s.ui);
    assert!(s.store().get_steam_signed_in() && s.saved().shared.steam.unwrap().owned.len() == 4);
    assert_eq!(s.store().get_steam_note(), "Sign in to Steam again to update your hours.");
    assert!(s.has(s.store().get_steam_note().as_str()));
    let steam = s.store().get_account_plugins().iter().find(|row| row.id == "steam").unwrap();
    assert_eq!((steam.account, steam.mark), (1, 2), "and so does its plugin, with the way in");
    // Signing in again is offered there, and takes the note away.
    std::fs::remove_file(s.dirs.config.join("steam-session").join("signed-out")).unwrap();
    s.steam_on_its_page();
    assert_eq!(s.store().get_steam_note(), "");
    s.click("Sign out of Steam");
    s.click("Confirm signing out of Steam");
    assert!(!noted.exists(), "what was noted goes with the sign-in");
}

#[test]
fn a_gog_games_saves_are_kept_in_step_with_gogs_cloud_and_never_overwritten_unasked() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.click("Sign in to GOG");
    // Starfall Tactics, set up here through Proton, with a save of its own.
    let folder = crumpet_fetch_install::winrun::folder_for(
        &s.dirs,
        &crumpet_fetch_install::install::gog::name_of(1207658924, "windows"),
    );
    let game = folder.join("prefix").join("drive_c").join("GOG Games").join("Starfall Tactics");
    std::fs::create_dir_all(game.join("Saves")).unwrap();
    std::fs::write(game.join("goggame-1207658924.info"), "{}").unwrap();
    std::fs::write(game.join("Saves").join("slot1.sav"), "played here").unwrap();
    // Its page says how they stand, without moving anything.
    s.app.open(&s.ui, "gog:1207658924");
    assert!(
        s.store().get_cloud_saves().contains("goes to GOG's cloud the next time you play"),
        "{}",
        s.store().get_cloud_saves()
    );
    assert_eq!(crumpet_fetch::demo::demo_cloud_get("saves/slot1.sav"), None, "looking sends nothing");
    // Brought into step: sent.
    s.store().invoke_cloud_saves_sync(0);
    assert_eq!(s.store().get_cloud_saves(), "1 saved file sent to GOG's cloud.");
    assert_eq!(crumpet_fetch::demo::demo_cloud_get("saves/slot1.sav").as_deref(), Some(&b"played here"[..]));
    s.store().invoke_cloud_saves_look();
    assert_eq!(s.store().get_cloud_saves(), "In step with GOG's cloud: 1 saved file.");
    // Played on another device, and here too: nothing moves, and the person chooses.
    crumpet_fetch::demo::demo_cloud_put("saves/slot1.sav", b"played elsewhere");
    std::fs::write(game.join("Saves").join("slot1.sav"), "played here again").unwrap();
    s.store().invoke_cloud_saves_sync(0);
    assert!(s.store().get_cloud_saves_differ(), "{}", s.store().get_cloud_saves());
    s.click("Manage");
    assert!(s.has("Keep this device's saves") && s.has("Keep the cloud's saves"));
    assert_eq!(std::fs::read_to_string(game.join("Saves").join("slot1.sav")).unwrap(), "played here again");
    // The cloud's kept: brought here, and this device's put aside first.
    s.click("Keep the cloud's saves");
    assert!(!s.store().get_cloud_saves_differ());
    assert!(s.store().get_cloud_saves().contains("kept on this device"), "{}", s.store().get_cloud_saves());
    assert_eq!(std::fs::read_to_string(game.join("Saves").join("slot1.sav")).unwrap(), "played elsewhere");
    let aside = s.dirs.config.join("cloud-saves").join("1207658924").join("aside");
    let copy = std::fs::read_dir(&aside).unwrap().next().unwrap().unwrap().path();
    assert_eq!(
        std::fs::read_to_string(copy.join("here").join("saves").join("slot1.sav")).unwrap(),
        "played here again"
    );
    // A game that is not set up through Proton says nothing of saves.
    s.app.open(&s.ui, "gog:1495134320");
    assert_eq!(s.store().get_cloud_saves(), "");
}

#[test]
fn a_steam_web_api_key_is_had_on_the_persons_word_and_kept_only_in_the_keyring() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.steam_on_its_page();
    // Offered once, after a sign-in in Crumpet Market's own window.
    assert_eq!(s.store().get_steam_key_state(), 1);
    // Yes: the account has no key yet, so Steam's terms are shown to accept first.
    s.click("Keep them up to date");
    assert_eq!(s.store().get_steam_key_state(), 2);
    let session = s.dirs.config.join("steam-session");
    assert!(session.join("asked-read").exists() && !session.join("asked-make").exists(), "nothing made unasked");
    assert!(s.has("Read Steam's terms") && s.has("Accept and ask Steam"));
    // Accepted: Steam is asked, the person approves on their phone, and the key is kept.
    s.click("Accept and ask Steam");
    assert_eq!(s.store().get_steam_key_state(), 4, "{}", s.store().get_steam_key_note());
    let vault = std::fs::read_to_string(s.dirs.config.join("secrets.json")).unwrap();
    assert!(vault.contains("0123456789ABCDEF0123456789ABCDEF"), "kept where sign-ins are kept");
    let on_disk = std::fs::read_to_string(&s.state_file).unwrap();
    assert!(!on_disk.contains("0123456789ABCDEF"), "never in the settings");
    // And used at once: what was bought since, and its hours.
    assert_eq!(s.saved().shared.steam.unwrap().owned, [10, 440, 620, 732]);
    s.app.open(&s.ui, "steam:732");
    assert!(s.store().get_played().starts_with("45 min played"), "{}", s.store().get_played());
    s.store().set_details_open(false);
    s.store().set_page(3);
    // The daily look uses the key, not the window.
    std::fs::write(s.dirs.config.join("steam-refreshed"), "1 ok").unwrap();
    let _ = std::fs::remove_file(session.join("asked-refresh"));
    s.app.refresh_steam_quietly(&s.ui);
    assert!(s.store().get_steam_note().is_empty());
    // Signing out takes it away on Steam (Crumpet Market made it), and forgets it here.
    s.click("Sign out of Steam");
    s.click("Confirm signing out of Steam");
    assert!(!std::fs::read_to_string(s.dirs.config.join("secrets.json"))
        .unwrap_or_default()
        .contains("0123456789ABCDEF"));
    assert!(!s.dirs.config.join("steam-key").exists());
    // Signed in again, with a key of the person's own already on Steam: read, and
    // never taken away on Steam when removed (Crumpet Market did not make it).
    s.steam_on_its_page();
    std::fs::write(s.dirs.config.join("steam-session").join("has-a-key"), "").unwrap();
    s.click("Keep them up to date");
    assert_eq!(s.store().get_steam_key_state(), 4);
    s.click("Remove the key");
    assert_eq!(s.store().get_steam_key_state(), 0);
    assert!(
        !s.dirs.config.join("steam-session").join("asked-revoke").exists(),
        "the person's own key is left on Steam"
    );
    // Removed: not offered again unasked.
    s.app.offer_steam_key(&s.ui);
    assert_eq!(s.store().get_steam_key_state(), 0);
    // Where the key is in a file (no keyring here, as in these tests), Settings says so.
    let _ = std::fs::remove_file(s.dirs.config.join("steam-key-declined"));
    let _ = std::fs::remove_file(s.dirs.config.join("steam-session").join("has-a-key"));
    s.store().invoke_steam_key_answer(1);
    s.click("Accept and ask Steam");
    assert!(s.store().get_steam_key_note().contains("file only you can read"), "{}", s.store().get_steam_key_note());
    // Steam does not confirm the key is gone: not taken for done. Said, and asked
    // again at the next start.
    std::fs::write(s.dirs.config.join("steam-session").join("refuse-revoke"), "").unwrap();
    s.click("Remove the key");
    assert_eq!(s.store().get_steam_key_state(), 5);
    assert!(s.store().get_steam_key_note().contains("could not be taken away"), "{}", s.store().get_steam_key_note());
    assert!(s.dirs.config.join("steam-key-revoke-owed").exists());
    std::fs::remove_file(s.dirs.config.join("steam-session").join("refuse-revoke")).unwrap();
    s.app.settle_owed_revoke(&s.ui);
    assert!(!s.dirs.config.join("steam-key-revoke-owed").exists(), "asked again, and done");
}

/// Has Steam make a key, for whoever is signed in.
fn with_a_key_made() -> Session {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.steam_on_its_page();
    s.click("Keep them up to date");
    s.click("Accept and ask Steam");
    assert_eq!(s.store().get_steam_key_state(), 4);
    s
}

#[test]
fn signed_out_with_a_key_steam_did_not_take_away_the_person_is_told_and_nothing_is_owed() {
    let s = with_a_key_made();
    let session = s.dirs.config.join("steam-session");
    std::fs::write(session.join("refuse-revoke"), "").unwrap();
    s.app.steam_signout(&s.ui);
    assert!(!session_kept(&session), "signed out all the same");
    // (The last word is the signing out's own; what is owed is what the next start reads.)
    assert!(!s.dirs.config.join("steam-key-revoke-owed").exists(), "nothing is left to ask with");
    assert!(!s.dirs.config.join("steam-key").exists());
}

#[test]
fn a_key_is_never_taken_away_from_another_account() {
    let s = with_a_key_made();
    let session = s.dirs.config.join("steam-session");
    std::fs::write(session.join("refuse-revoke"), "").unwrap();
    s.click("Remove the key");
    assert!(s.dirs.config.join("steam-key-revoke-owed").exists());
    std::fs::remove_file(session.join("refuse-revoke")).unwrap();
    std::fs::remove_file(session.join("asked-revoke")).unwrap();
    // Somebody else is signed in by the next start.
    let mut other = s.saved().shared.steam.unwrap();
    other.steamid = "76561198000000002".into();
    s.app.steam_signed_in(&s.ui, other);
    s.app.settle_owed_revoke(&s.ui);
    assert!(!session.join("asked-revoke").exists(), "their key is left alone");
    assert!(s.store().get_toast().contains("may still be on your Steam account"), "{}", s.store().get_toast());
    assert!(!s.dirs.config.join("steam-key-revoke-owed").exists(), "said once");
}

#[test]
fn a_steam_key_is_never_used_for_another_account() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.steam_on_its_page();
    s.click("Keep them up to date");
    s.click("Accept and ask Steam");
    assert_eq!(s.store().get_steam_key_state(), 4);
    // Signed in as someone else (by the code, say): the key is the other account's,
    // and is forgotten here; the person is told it may still be on that account.
    let mut other = s.saved().shared.steam.unwrap();
    other.steamid = "76561198000000002".into();
    s.app.steam_signed_in(&s.ui, other);
    assert!(!s.dirs.config.join("steam-key").exists());
    assert!(s.store().get_steam_key_note().contains("forgotten here"), "{}", s.store().get_steam_key_note());
}

#[test]
fn signing_in_to_gog_keeps_the_list_in_the_settings_and_gogs_key_where_sign_ins_are_kept() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    assert!(!s.store().get_gog_signed_in());
    s.store().set_gog_reading_behind(true);
    s.click("Sign in to GOG");
    assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
    assert!(!s.store().get_gog_reading_behind(), "the library being read was shown");
    assert_eq!(s.store().get_gog_summary(), "2 games");
    assert_eq!(s.saved().shared.gog.unwrap().owned, [1207658924, 1495134320]);
    let kept = std::fs::read_to_string(&s.state_file).unwrap();
    assert!(
        !kept.contains("demo-gog-key") && !kept.contains("one-time-code") && !kept.contains("demo-gog-lasting-key")
    );
    // The key that lasts is where sign-ins are kept (a test's own file, here), so that
    // the account's games can be fetched later; never in the settings.
    let vault = s.dirs.config.join("secrets.json");
    assert!(std::fs::read_to_string(&vault).unwrap().contains("demo-gog-lasting-key"));
    assert!(s.app.owns(&AppId::parse("gog:1207658924").unwrap()));
    assert!(!s.app.owns(&AppId::parse("gog:7").unwrap()));
    // What the account owns and is not installed is in the Library by name, in the
    // order of the names, each leading to its page. Asked without the person's key.
    let shelf = s.ui.global::<crumpet_market::Shelf>();
    shelf.invoke_choose(2);
    let yours: Vec<(String, String)> =
        shelf.get_games().iter().map(|game| (game.id.to_string(), game.name.to_string())).collect();
    let named = |id: &str, name: &str| (id.to_string(), name.to_string());
    assert_eq!(yours, [named("gog:1495134320", "Lanternlight"), named("gog:1207658924", "Starfall Tactics")]);
    s.store().set_page(2);
    assert!(s.has("GOG, 2 games") && s.has("Lanternlight"), "the Library has no page of them");
    assert!(s.dirs.cache.join("gog-owned.json").is_file());
    // And they lead Home's row of what is the person's and not on this device.
    let home = s.store().get_sections();
    let row = home
        .iter()
        .find(|row| row.title == "Yours, not on this device")
        .unwrap_or_else(|| panic!("not on Home: {:?}", home.iter().map(|r| r.title.to_string()).collect::<Vec<_>>()));
    assert_eq!(row.apps.row_count(), 2);
    assert_eq!(row.apps.row_data(0).unwrap().price, "Owned");
    s.store().set_page(3);

    // On a game's page: how long the account has played it, as GOG has it. GOG
    // says how long and not when. Of a game it has no time for, nothing is said.
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_played(), "2 h 5 min played");
    s.app.open(&s.ui, "gog:1495134320");
    assert_eq!(s.store().get_played(), "");
    // Opened again, and again: still said. (Asked once; what was learnt is kept.)
    for _ in 0..3 {
        s.app.open(&s.ui, "gog:1207658924");
        assert_eq!(s.store().get_played(), "2 h 5 min played");
    }
    s.store().set_details_open(false);
    s.store().set_page(3);

    s.click("Sign out of GOG");
    assert!(s.store().get_gog_signed_in(), "one press only asks");
    s.click("Confirm signing out of GOG");
    assert!(!s.store().get_gog_signed_in() && s.saved().shared.gog.is_none());
    assert!(!session_kept(&s.dirs.config.join("gog-session")), "the sign-in window's own data goes too");
    assert!(!vault.exists(), "and so does GOG's key");
    assert_eq!(shelf.get_games().row_count(), 0, "what it owned is no longer listed");
    assert_eq!((shelf.get_tabs().row_count(), shelf.get_tab()), (0, 0));
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_played(), "", "nor what GOG said of its playing");
    assert!(!s.dirs.cache.join("gog-owned.json").exists());
    assert!(!s.app.owns(&AppId::parse("gog:1207658924").unwrap()));
}

#[test]
fn signing_in_to_github_shows_a_code_and_keeps_the_token_it_is_given() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    assert!(!s.store().get_has_token());
    // The demo's GitHub says yes the first time it is asked.
    // (The GitHub card is far down the Settings page, so it is pressed through its action.)
    s.store().invoke_github_signin();
    assert!(s.store().get_has_token());
    assert_eq!(s.saved().shared.sign_ins.github_token, "demo-token");
    assert_eq!((s.store().get_signin_state(), s.store().get_signin_code().as_str()), (0, ""));
    assert_eq!(s.store().get_toast(), "Signed in to GitHub");
    assert!(s.store().get_has_token(), "nothing to sign in to twice");

    s.store().invoke_save_token("".into());
    assert!(!s.store().get_has_token() && s.saved().shared.sign_ins.github_token.is_empty());
    assert!(!s.store().get_has_token());

    // On a TV it is under Accounts on the Settings tab, reached with the remote.
    let tv = start("linux-tv", Shell::Tv);
    tv.tv_tab("Settings");
    tv.tv_down_to("Sign in to GitHub for more searches an hour");
    tv.press(Key::Return);
    assert!(tv.store().get_has_token(), "OK on the GitHub row signs in");
    tv.press(Key::Return);
    assert!(tv.store().get_has_token(), "OK on it again only asks");
    tv.press(Key::Return);
    assert!(!tv.store().get_has_token(), "and a second OK signs out");
}

#[test]
fn signing_in_to_steam_in_the_stores_window_records_what_the_account_owns() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    // One button, and the two ways on the step after it.
    assert!(s.has("Sign in to Steam"));
    assert!(!s.has("Sign in to Steam in a browser") && !s.has("Sign in to Steam with a QR code"));
    assert!(!s.has("With the Steam app") && !s.has("Open Steam's page"));
    s.store().set_steam_state(3);
    crate::remote::settle();
    assert!(s.has("With the Steam app") && s.has("QR code to scan with the Steam app") && s.has("On this device"));
    assert!(s.has("Stop waiting for Steam") && !s.store().get_steam_signed_in());
    s.steam_on_its_page();
    assert!(s.store().get_steam_signed_in());
    assert_eq!(s.store().get_steam_summary(), "3 games and tools");
    assert!(s.store().get_toast().contains("3 games and tools"), "{}", s.store().get_toast());
    let saved = s.saved().shared.steam.expect("kept for next time");
    assert_eq!((saved.steamid.as_str(), saved.owned.as_slice()), ("76561198000000001", &[10, 440, 620][..]));
    assert!(s.app.owns(&AppId::parse("steam:440").unwrap()) && !s.app.owns(&AppId::parse("steam:570").unwrap()));
    assert!(!s.app.owns(&AppId::parse("flathub:440").unwrap()), "only Steam's own ids");
    // Only the list is kept by the store: nothing that could act as the account.
    let on_disk = std::fs::read_to_string(&s.state_file).unwrap();
    assert!(!on_disk.contains("token") || on_disk.contains("github_token"), "{on_disk}");

    // Signing out forgets the list and the window's own data.
    assert!(s.dirs.config.join("steam-session").join("cookies").exists());
    s.click("Sign out of Steam");
    assert!(s.store().get_steam_signed_in(), "one press only asks");
    s.click("Confirm signing out of Steam");
    assert!(!s.store().get_steam_signed_in() && s.saved().shared.steam.is_none());
    assert!(!session_kept(&s.dirs.config.join("steam-session")));
    assert!(!s.app.owns(&AppId::parse("steam:440").unwrap()));
}

#[test]
fn signing_in_to_steam_with_a_code_shows_it_and_keeps_only_the_list() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    // The demo's Steam swaps the code once and approves the second time it is asked.
    s.click("Sign in to Steam");
    assert!(s.store().get_steam_signed_in() && s.store().get_steam_state() == 0);
    assert_eq!(s.saved().shared.steam.unwrap().owned, [440, 620]);
    let on_disk = std::fs::read_to_string(&s.state_file).unwrap();
    assert!(!on_disk.contains("demo.") && !on_disk.contains("refresh"), "no key from Steam is kept: {on_disk}");
    assert_eq!(s.store().get_steam_qr().size().width, 0, "the code is taken down afterwards");
    assert!(!session_kept(&s.dirs.config.join("steam-session")), "and no browser was involved");
    // The same answer said how long each game was played: on its page, whether or
    // not the game is here. Kept in a file of its own, not with the settings.
    s.app.open(&s.ui, "steam:620");
    assert!(s.store().get_played().starts_with("12 h 34 min played  ·  Last played "), "{}", s.store().get_played());
    s.app.open(&s.ui, "steam:440");
    assert_eq!(s.store().get_played(), "", "never played");
    assert!(s.dirs.config.join("steam-played.json").is_file() && !on_disk.contains("754"));
    s.store().set_details_open(false);

    // A TV offers the same two ways, the code first.
    let tv = start("linux-tv", Shell::Tv);
    tv.store().invoke_steam_signin_qr();
    assert!(tv.store().get_steam_signed_in());
}

#[test]
fn two_listings_are_reported_as_one_app_without_leaving_bilby() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.store().invoke_search("kestrel".into());
    let first = s.store().get_results().row_data(0).expect("the demo has Kestrel");
    s.store().invoke_open(first.id.clone());
    assert!(!s.store().get_same_open() && s.store().get_same_state() == 0);

    // Another listing is looked for by name. This one and those already shown with it are not offered.
    s.store().set_same_open(true);
    s.store().invoke_same_search("kestrel".into());
    let found: Vec<_> = s.store().get_same_found().iter().collect();
    assert!(!found.is_empty(), "the demo has Kestrel in two places");
    assert!(found.iter().all(|row| row.id != first.id));
    s.store().invoke_same_pick(found[0].id.clone());
    assert_eq!(s.store().get_same_picked().id, found[0].id);

    // Not signed in to GitHub with leave to write: sending asks for that, and sends nothing.
    s.store().invoke_same_send();
    assert_eq!(s.store().get_same_state(), 1);
    assert!(s.saved().settings.reported_same.is_empty());
    // Allowed (the demo's GitHub says yes at once), it is sent without another press.
    s.store().invoke_same_allow();
    let saved = s.saved().settings;
    assert!(saved.github_writes && s.saved().sign_ins.github_token == "demo-token");
    assert_eq!(s.store().get_same_state(), 3, "{}", s.store().get_toast());
    assert_eq!(s.store().get_toast(), "Sent to Crumpet Market's makers under your GitHub name. Thank you.");
    assert_eq!(saved.reported_same.len(), 1);

    // Said again, nothing is sent twice; and on another page the panel starts afresh.
    s.store().invoke_same_send();
    assert_eq!(s.saved().settings.reported_same.len(), 1);
    s.store().invoke_open(found[0].id.clone());
    assert!(!s.store().get_same_open() && s.store().get_same_state() == 0 && s.store().get_same_picked().id.is_empty());

    // A token typed in by hand is not counted on to write: Crumpet Market asks first.
    s.store().invoke_save_token("typed".into());
    assert!(!s.saved().settings.github_writes);
}

#[test]
#[cfg(unix)]
fn a_windows_program_shows_its_run_recipes_and_takes_the_persons_choice_and_word() {
    // The demo's list has two recipes for Winspect: one that seven of eight people
    // on Arch say works, and one hardly anyone has spoken of.
    let s = start("linux-x64-arch+windows", Shell::Desktop);
    s.store().invoke_open("github:winspect/winspect".into());
    let rows = |s: &Session| s.store().get_recipes().iter().collect::<Vec<_>>();
    let listed = rows(&s);
    assert_eq!(listed.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["winspect", "winspect-ge", ""]);
    // The one with weight on this kind of system is used without asking.
    assert!(listed[0].chosen && listed[0].usual && !listed[1].chosen && !listed[2].chosen);
    assert_eq!(s.store().get_recipe_name(), "Winspect");
    assert_eq!(listed[0].said, "Works for 7 of 8 who tried it on systems like yours  ·  2026-11-20");
    assert_eq!(listed[1].said, "Works for 1 of 2 who tried it, none of them on a system like yours");
    assert_eq!(s.store().get_vote_state(), 0, "nothing to ask of a program that is not installed");
    // The other, or none, is the person's to choose, and stays chosen.
    s.store().invoke_choose_recipe("".into());
    assert_eq!(s.store().get_recipe_name(), "No recipe");
    assert!(rows(&s)[2].chosen && rows(&s)[0].usual);
    s.store().invoke_choose_recipe("winspect-ge".into());
    assert_eq!(s.store().get_recipe_name(), "Winspect on GE-Proton");
    s.store().invoke_open("github:kestrel-sh/kestrel".into());
    assert!(rows(&s).is_empty(), "a program made for Linux has none");
    s.store().invoke_open("github:winspect/winspect".into());
    assert_eq!(s.store().get_recipe_name(), "Winspect on GE-Proton");
    // One they chose that is not on the list any more: it stays in sight, said to be
    // gone, and another or none can be chosen in its place.
    s.store().invoke_choose_recipe("winspect-old".into());
    let listed = rows(&s);
    let ids: Vec<_> = listed.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["winspect", "winspect-ge", "winspect-old", ""]);
    assert!(listed[2].chosen && listed.iter().filter(|row| row.chosen).count() == 1);
    assert_eq!(listed[2].said, "It is not on the list any more, or the list could not be read.");
    s.store().invoke_choose_recipe("".into());
    assert_eq!(rows(&s).len(), 3);
    // A recipe that names the program to start, or what it is told, says so.
    let own = s.dirs.config.join("run-recipes");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(
        own.join("my-winspect.json"),
        r#"{"format":1,"id":"my-winspect","name":"Mine","installers":["WinspectSetup*.exe"],
          "program":"drive_c/Winspect/winspect.exe","arguments":["--no-splash"]}"#,
    )
    .unwrap();
    s.store().invoke_open("github:winspect/winspect".into());
    let mine = rows(&s).into_iter().find(|row| row.id == "my-winspect").expect("the person's own is offered");
    assert_eq!(mine.starts, "Starts: drive_c/Winspect/winspect.exe --no-splash");
    // On Debian nobody has given the first enough weight: none is used unasked.
    let debian = start("linux-x64-debian+windows", Shell::Desktop);
    debian.store().invoke_open("github:winspect/winspect".into());
    assert_eq!(debian.store().get_recipe_name(), "No recipe");
    assert!(rows(&debian)[2].usual);

    // Installed with the shared recipe: the person is asked, once, whether it worked.
    let seed = r#"{"settings":{"welcomed":true},"library":[{"id":"github:winspect/winspect","name":"Winspect",
      "author":"winspect","summary":"","version":"v0.77","label":"Installer (.exe)","file":"WinspectSetup-0.77-x64.exe",
      "path":"{root}/Applications/Windows/github.com-winspect-winspect/run","store_managed":true,"installed_at":1700000000}]}"#;
    let s = start_with("linux-x64-arch+windows", Shell::Desktop, Some(seed));
    let folder = s.dirs.applications.join("Windows/github.com-winspect-winspect");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("run"), "#!/bin/sh\n").unwrap();
    std::fs::write(
        folder.join("recipe"),
        "# Written by Crumpet Market from the run recipe \"winspect\". Rewritten on every install.\n",
    )
    .unwrap();
    s.store().invoke_open("github:winspect/winspect".into());
    assert_eq!((s.store().get_vote_state(), s.store().get_vote_issue()), (1, 3));
    // Without leave to write at GitHub the answer waits for it, and goes when it is given.
    s.store().invoke_vote(true);
    assert_eq!(s.store().get_vote_state(), 2);
    assert!(s.saved().settings.recipe_votes.is_empty());
    s.store().invoke_same_allow();
    assert_eq!(s.store().get_vote_state(), 4, "{}", s.store().get_toast());
    assert_eq!(s.saved().settings.recipe_votes, ["winspect"]);
    // Asked once: the page does not ask again.
    s.store().invoke_open("github:winspect/winspect".into());
    assert_eq!(s.store().get_vote_state(), 0);
    // Choosing another for a program that is installed changes what it is set up with.
    s.store().invoke_choose_recipe("winspect-ge".into());
    assert!(std::fs::read_to_string(folder.join("recipe")).unwrap().contains("PROTONPATH='GE-Proton'"));
    s.store().invoke_choose_recipe("".into());
    assert!(!folder.join("recipe").exists());
    // One that starts another program holds in full only once it is installed again:
    let own = s.dirs.config.join("run-recipes");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(
        own.join("my-winspect.json"),
        r#"{"format":1,"id":"my-winspect","name":"Mine","installers":["WinspectSetup*.exe"],
          "program":"drive_c/Winspect/other.exe"}"#,
    )
    .unwrap();
    s.store().invoke_choose_recipe("my-winspect".into());
    // That is done at once, asking first about the licences it would accept.
    assert_eq!(s.store().get_gate_title(), "Licences you accept", "{}", s.store().get_toast());
}

#[test]
#[cfg(unix)]
fn licences_an_install_accepts_are_shown_asked_about_once_and_kept_to_read() {
    let s = start("linux-x64-arch+windows", Shell::Desktop);
    s.store().invoke_open("github:winspect/winspect".into());
    // On its page, always: its own licence, and that of the fonts its recipe puts in.
    let on_page: Vec<(String, String)> =
        s.store().get_app_agreements().iter().map(|row| (row.label.to_string(), row.url.to_string())).collect();
    assert_eq!(on_page.len(), 2, "{on_page:?}");
    assert!(on_page[0].0.starts_with("Winspect's licence"), "{on_page:?}");
    assert_eq!(
        on_page[1],
        ("Microsoft's core fonts licence (corefonts)".into(), "https://corefonts.sourceforge.net/eula.htm".into())
    );
    s.click("Safety");
    assert!(s.has("Read Microsoft's core fonts licence (corefonts)"));
    // Install: asked first, with each to read; Cancel accepts nothing.
    s.store().invoke_install(0);
    assert_eq!((s.store().get_gate(), s.store().get_gate_title().as_str()), (1, "Licences you accept"));
    assert_eq!(s.store().get_gate_links().row_count(), 2);
    s.store().invoke_gate_answer(false);
    assert!(s.saved().shared.accepted.is_empty() && s.store().get_install_state() == 0);
    // Accepted: kept with the day, listed in Settings, and the install goes ahead.
    s.store().invoke_install(0);
    s.store().invoke_gate_answer(true);
    let accepted = s.saved().shared.accepted;
    assert_eq!(accepted.len(), 2);
    assert!(accepted.iter().all(|done| done.on.len() == 10));
    assert_eq!(s.store().get_accepted_agreements().row_count(), 2);
    assert_ne!(s.store().get_install_state(), 0, "it went on to install");
    // Never asked again for what was accepted.
    let again = start_with(
        "linux-x64-arch+windows",
        Shell::Desktop,
        Some(&serde_json::json!({"settings": {"welcomed": true}, "accepted": accepted}).to_string()),
    );
    again.store().invoke_open("github:winspect/winspect".into());
    again.store().invoke_install(0);
    assert_ne!(again.store().get_gate_title().as_str(), "Licences you accept");
    again.app.close_details(&again.ui);
    again.store().set_page(3);
    again.store().set_settings_section(3);
    assert!(again.has("Licences you accepted"));
    assert!(again.has(&format!("Read Microsoft's core fonts licence (corefonts), accepted {}", accepted[1].on)));
}

/// A keyring that takes nothing.
struct Refusing;

impl crumpet_fetch_accounts::secrets::Vault for Refusing {
    fn place(&self) -> crumpet_fetch_accounts::secrets::Place {
        crumpet_fetch_accounts::secrets::Place::Keyring
    }
    fn get(&self, _: &str) -> crumpet_fetch::Result<Option<String>> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> crumpet_fetch::Result<()> {
        Err(crumpet_fetch::Error::Unsupported("The keyring is full.".into()))
    }
    fn forget(&self, _: &str) -> crumpet_fetch::Result<()> {
        Ok(())
    }
}

/// GOG's key could not be kept: the person is not signed in, and is told. Signed in
/// without the key, Crumpet Market would say it can fetch their games and not be able to.
#[test]
fn a_gog_key_that_cannot_be_kept_is_not_a_sign_in() {
    init_backend();
    let dirs = dirs_in(&temp_root());
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-x64-debian").unwrap()),
        dirs: Some(dirs.clone()),
        vault: Some(Arc::new(Refusing)),
        signin: Some(Arc::new(|_site: &str, _session: &std::path::Path| {
            Ok(Some(r#"{"code":"one-time-code-1"}"#.to_string()))
        })),
        ..Default::default()
    };
    let (ui, _app) = build(&options).unwrap();
    let store = ui.global::<Store>();
    store.invoke_gog_signin();
    assert!(!store.get_gog_signed_in(), "{}", store.get_toast());
    assert!(store.get_toast().starts_with("Could not sign in to GOG:"), "{}", store.get_toast());
    assert!(State::load(&crumpet_market::state::Files::of(&dirs.config, "market", true)).shared.gog.is_none());
}

#[test]
fn a_steam_games_page_shows_which_achievements_the_person_has() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    // Without a key kept: nothing is asked.
    s.steam_on_its_page();
    s.app.open(&s.ui, "steam:620");
    assert_eq!(s.store().get_achievements_summary(), "");
    s.store().set_details_open(false);
    s.store().set_page(3);
    s.click("Keep them up to date");
    s.click("Accept and ask Steam");
    assert_eq!(s.store().get_steam_key_state(), 4);

    s.app.open(&s.ui, "steam:620");
    assert_eq!(s.store().get_achievements_summary(), "Achievements earned: 1 of 3");
    let rows: Vec<_> = s.store().get_achievements().iter().collect();
    // Earned first; the hidden one not earned is counted, not shown.
    assert_eq!(rows.len(), 2);
    assert!(rows[0].earned && rows[0].name == "First Steps" && rows[0].when.starts_with("Earned"));
    assert_eq!(rows[0].rarity, "92% of players have it");
    assert!(!rows[1].earned && rows[1].rarity == "4.3% of players have it", "{}", rows[1].rarity);
    assert_eq!(s.store().get_achievements_hidden(), "1 hidden achievement is left to find.");
    // Each row is read out whole: what earns it, and how rare it is.
    s.click("Achievements");
    assert!(s.has("Better Together. Finish a chamber with a friend. Not earned yet. 4.3% of players have it"));

    // A game the account does not own: nothing asked, nothing left over.
    s.app.open(&s.ui, "steam:999");
    assert_eq!(s.store().get_achievements_summary(), "");
    assert_eq!(s.store().get_achievements().row_count(), 0);

    // Signed out with the page open: what was shown goes with the sign-in; signing
    // out of another store leaves it.
    s.app.open(&s.ui, "steam:620");
    assert_eq!(s.store().get_achievements().row_count(), 2);
    s.app.gog_signout(&s.ui);
    assert_eq!(s.store().get_achievements().row_count(), 2);
    s.app.steam_signout(&s.ui);
    assert_eq!(s.store().get_achievements_summary(), "");
    assert_eq!(s.store().get_achievements().row_count(), 0);
}

#[test]
fn a_gog_games_page_shows_the_achievements_gog_keeps() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_achievements_summary(), "", "not signed in, so owning nothing: nothing asked");
    s.store().set_details_open(false);
    s.store().set_page(3);
    s.click("Sign in to GOG");
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_achievements_summary(), "Achievements earned: 1 of 2");
    let rows: Vec<_> = s.store().get_achievements().iter().collect();
    assert!(rows[0].earned && rows[0].name == "First Victory" && rows[0].rarity == "61% of players have it");
    assert!(!rows[1].earned && rows[1].rarity == "8.5% of players have it");
    // A game GOG lists no build of: nothing, and nothing left over.
    s.app.open(&s.ui, "gog:1495134320");
    assert_eq!(s.store().get_achievements_summary(), "");
    // Signed out with the page open: what was shown goes.
    s.app.open(&s.ui, "gog:1207658924");
    assert_eq!(s.store().get_achievements().row_count(), 2);
    s.app.gog_signout(&s.ui);
    assert_eq!(s.store().get_achievements().row_count(), 0);
}

/// What the Steam account owns and is not on this device is among the person's own
/// on Home, by the names Steam's store gives them (the account says only numbers).
#[test]
fn games_the_steam_account_owns_are_on_home_by_name() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(3);
    s.steam_on_its_page();
    // The account owns a game Steam's store describes, and one it says nothing of.
    let mut account = s.saved().shared.steam.unwrap();
    account.owned = vec![10, 4_100_010];
    s.app.steam_signed_in(&s.ui, account);
    s.app.load_pictures(&s.ui);
    let row = s
        .store()
        .get_sections()
        .iter()
        .find(|row| row.title == "Yours, not on this device")
        .expect("no row of the person's own");
    let steam: Vec<(String, String)> = row
        .apps
        .iter()
        .filter(|card| card.id.starts_with("steam:"))
        .map(|card| (card.id.to_string(), card.name.to_string()))
        .collect();
    // Known by the name its store page gives; the other waits for one, unseen.
    assert_eq!(steam, [("steam:4100010".to_string(), "Hollow Peaks".to_string())]);
}

/// Home shows each source in use in its colour, with what it does for the person:
/// how many the account owns once signed in, or that it is not.
#[test]
fn home_says_where_the_persons_apps_come_from() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let tile = |name: &str| s.store().get_home_sources().iter().find(|tile| tile.name == name);
    let row = s.store().get_sections().iter().find(|row| row.look == 8).expect("no panel of sources");
    assert_eq!(row.title, "Where your apps come from");
    assert!(row.note.ends_with("  ·  Everything shown works here"), "{}", row.note);
    assert!(tile("Flathub").is_some_and(|tile| tile.hue > 0 && tile.status == "On"));
    assert_eq!(tile("Steam").unwrap().status, "Not signed in");
    s.store().set_page(3);
    s.steam_on_its_page();
    let owned = s.saved().shared.steam.unwrap().owned.len();
    assert_eq!(tile("Steam").unwrap().status, format!("{owned} owned"));
    // A TV has no empty row for it: its own row of sources is where they are.
    let tv = start("linux-x64-debian", Shell::Tv);
    assert!(tv.store().get_tv_rows().iter().all(|row| row.apps.row_count() > 0));
}

#[test]
fn a_game_here_from_steam_and_owned_on_gog_is_one_card_in_the_library() {
    // On the device from Steam, under the name Steam prints it by.
    let seed = r#"{"library":[{"id":"steam:990001","name":"Lanternlight: Definitive Edition","version":"1"}]}"#;
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start_with("linux-x64-debian", shell, Some(seed));
        s.app.gog_signin(&s.ui);
        assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
        // The one card's page knows of both stores, before GOG's own page was opened.
        let sources: Vec<String> =
            crumpet_fetch::merge::sources_of("steam:990001").into_iter().map(|member| member.id).collect();
        assert!(sources.iter().any(|id| id == "gog:1495134320"), "{sources:?}");
        // On GOG's page it is marked as installed, as it is here; the other is not.
        let shelf = s.ui.global::<crumpet_market::Shelf>();
        shelf.invoke_choose(2);
        let yours: Vec<(String, bool)> =
            shelf.get_games().iter().map(|game| (game.name.to_string(), game.here)).collect();
        assert_eq!(yours, [("Lanternlight".to_string(), true), ("Starfall Tactics".to_string(), false)], "{shell:?}");
    }
}

/// A stand-in for Legendary where Crumpet Fetch keeps the real one: it signs in, lists two
/// games, and puts one on the device, in the words the real one uses. It needs Python, as
/// the real one does here: whether there is one.
#[cfg(target_os = "linux")]
pub(crate) fn legendary_for(dirs: &crumpet_fetch::dirs::Dirs) -> bool {
    let python = std::env::var_os("PATH")
        .and_then(|path| std::env::split_paths(&path).map(|dir| dir.join("python3")).find(|file| file.is_file()));
    let Some(python) = python else { return false };
    const SAYS: &str = r#"
import json, os, sys
home = os.environ["LEGENDARY_CONFIG_PATH"]
user = os.path.join(home, "user.json")
words = [w for w in sys.argv[1:] if w != "-y"]
if words[0] != "auth" and not os.path.exists(user):
    sys.exit(1)
json.dump({"access_token": "a", "refresh_token": "epic-lasting-key", "account_id": "7", "displayName": "Ada",
           "expires_at": "2099-01-01T00:00:00.000Z"}, open(user, "w"))
def game(app, title, key):
    return {"app_name": app, "app_title": title, "asset_infos": {"Windows": {"build_version": "1.2"}},
            "metadata": {"namespace": key}, "dlcs": []}
if words[0] == "list":
    # (It notes each thing it is told of, and is a while at it.)
    import time
    notes = os.path.join(home, "metadata")
    os.makedirs(notes, exist_ok=True)
    for app in ("Salt", "Gone"):
        open(os.path.join(notes, app + ".json"), "w").write("{}")
    time.sleep(1.5)
    print(json.dumps([game("Salt", "Saltmarsh Couriers", "d1f00000000000000000000000000001"),
                      game("Gone", "No Longer Sold", "d1f000000000000000000000000000ff")]))
elif words[0] == "launch":
    print(json.dumps({"egl_parameters": ["-AUTH_PASSWORD=once"]}))
elif words[0] == "install":
    folder = os.path.join(words[words.index("--base-path") + 1], words[words.index("--game-folder") + 1])
    os.makedirs(folder, exist_ok=True)
    open(os.path.join(folder, "salt.exe"), "w").write("MZ")
    json.dump({"Salt": {"install_path": folder, "executable": "salt.exe", "launch_parameters": "", "version": "1.2"}},
              open(os.path.join(home, "installed.json"), "w"))
    print("[DLManager] INFO: All done! Download manager quitting...", file=sys.stderr)
    print("[cli] INFO: Finished installation process in 1.00 seconds.", file=sys.stderr)
"#;
    let home = crumpet_fetch_install::legendary::home(dirs);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(format!("legendary-{}", crumpet_fetch_install::legendary::VERSION)), SAYS).unwrap();
    std::fs::create_dir_all(&dirs.programs[0]).unwrap();
    std::os::unix::fs::symlink(&python, dirs.programs[0].join("python3")).unwrap();
    true
}

#[cfg(target_os = "linux")]
#[test]
fn the_games_an_epic_account_owns_have_their_pictures_and_the_list_stays_in_place() {
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    if !legendary_for(&s.dirs) {
        return;
    }
    // One fetched on an earlier visit.
    let own = AppId::parse("epic:d1f00000000000000000000000000001").unwrap();
    let icons = s.dirs.cache.join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    let picture = image::RgbaImage::from_pixel(64, 36, image::Rgba([40, 90, 200, 255]));
    picture.save(icons.join(format!("{}.png", crumpet_fetch::icons::app_key(&own)))).unwrap();
    s.app.epic_signin(&s.ui);
    s.app.load_pictures(&s.ui);
    let shelf = s.ui.global::<crumpet_market::Shelf>();
    s.store().set_page(2);
    shelf.invoke_choose(3);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    s.app.load_pictures(&s.ui);
    let list = shelf.get_games();
    let game = list.iter().find(|game| game.id == own.to_string().as_str()).unwrap();
    assert!(game.icon.size().width > 0);
    // Whatever is worked out again leaves the list there is, and what the person does in it.
    s.app.refresh(&s.ui);
    assert!(shelf.get_games() == list);
}

#[cfg(target_os = "linux")]
#[test]
fn an_epic_library_is_signed_in_to_installed_from_started_and_signed_out_of() {
    use std::os::unix::fs::PermissionsExt;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-debian+windows", shell);
        let proton = s.dirs.applications.join("Windows").join(".runner");
        std::fs::create_dir_all(&proton).unwrap();
        std::fs::write(proton.join("umu-run"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(proton.join("umu-run"), std::fs::Permissions::from_mode(0o755)).unwrap();
        if !legendary_for(&s.dirs) {
            return;
        }
        s.store().set_settings_section(4);
        s.store().set_page(3);
        // (The TV's row is pressed with the remote in `tv`, a phone's card is further down
        // than the page draws.)
        match shell {
            Shell::Desktop => s.click("Sign in to Epic"),
            _ => s.app.epic_signin(&s.ui),
        }
        assert!(s.store().get_epic_signed_in(), "{shell:?}: {}", s.store().get_toast());
        assert_eq!(s.store().get_epic_summary(), "2 games");
        // The list is kept with the library, the key only where sign-ins are.
        let kept = std::fs::read_to_string(&s.state_file).unwrap();
        assert!(!kept.contains("epic-lasting-key"));
        assert_eq!(s.saved().shared.epic.unwrap().owned.len(), 2);
        let vault = s.dirs.config.join("secrets.json");
        assert!(std::fs::read_to_string(&vault).unwrap().contains("epic-lasting-key"));
        let shelf = s.ui.global::<crumpet_market::Shelf>();
        shelf.invoke_choose(3);
        let yours: Vec<String> = shelf.get_games().iter().map(|game| game.name.to_string()).collect();
        assert_eq!(yours, ["No Longer Sold", "Saltmarsh Couriers"], "{shell:?}");

        // In Family mode none is listed: nothing here says for whom each is, and its page
        // asks Epic.
        let member = |id: &str| crumpet_fetch::merge::Member {
            id: id.to_string(),
            label: "Saltmarsh".to_string(),
            named_by: Vec::new(),
        };
        let (steam, own) = ("steam:990017", "epic:d1f00000000000000000000000000001");
        crumpet_fetch::merge::restore(vec![vec![member(steam), member(own)]]);
        assert_eq!(s.app.lead_of(steam), own, "a page opens on the copy the person owns");
        s.store().invoke_set_family_mode(true);
        assert_eq!((shelf.get_tabs().row_count(), shelf.get_games().row_count()), (0, 0));
        s.store().invoke_set_family_age(12);
        assert_eq!(s.app.lead_of(steam), steam, "nor led to: it may be for older people there");
        s.store().invoke_set_family_mode(false);
        shelf.invoke_choose(3);
        assert_eq!(shelf.get_games().row_count(), 2);

        // One that Epic sells is installed from its page, and started with who is playing.
        let id = "epic:d1f00000000000000000000000000001";
        assert!(s.app.owns(&AppId::parse(id).unwrap()));
        s.app.open(&s.ui, id);
        s.app.install(&s.ui, 0);
        assert!(s.saved().shared.installed(id).is_some(), "{shell:?}: {}", s.store().get_install_problem().summary);
        let here: Vec<bool> = shelf.get_games().iter().map(|game| game.here).collect();
        assert_eq!(here, [true, false], "it is here now, and comes first");
        let program = PathBuf::from(s.saved().shared.installed(id).unwrap().path.clone().unwrap());
        assert_eq!(s.app.epic_words(id, &program), ["-AUTH_PASSWORD=once"]);
        assert!(s.app.epic_words("gog:7", &program).is_empty());
        // One it no longer sells has its page all the same.
        s.app.open(&s.ui, "epic:d1f000000000000000000000000000ff");
        assert_eq!(s.store().get_app().name, "No Longer Sold");
        s.store().set_details_open(false);

        s.app.epic_signout(&s.ui);
        assert!(!s.store().get_epic_signed_in() && s.saved().shared.epic.is_none());
        assert!(!vault.exists(), "and so does Epic's key");
        assert_eq!(shelf.get_games().row_count(), 0);
        assert!(s.saved().shared.installed(id).is_some(), "the game stays");
    }
}

/// Crumpet signs in to Amazon no longer. A sign-in from an earlier version is forgotten, and a
/// game it installed stays: it is started and removed from its page as before. (Asking Amazon
/// itself is tested in Crumpet Fetch; here is nothing to ask it with.)
#[test]
fn a_sign_in_to_amazon_from_before_is_forgotten_and_its_games_stay() {
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["amazon","xcloud"]}}"#;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start_with("linux-x64-debian+windows", shell, Some(seed));
        std::fs::create_dir_all(&s.dirs.applications).unwrap();
        let game = s.dirs.applications.join("tide.sh");
        std::fs::write(&game, "#!/bin/sh\n").unwrap();
        let library = s.dirs.config.join("demo-library.json");
        let as_kept = serde_json::json!({
            "amazon": { "name": "Ada", "owned": [
                { "key": "tide-1", "title": "Tidewater Lanterns" }, { "key": "moss-2", "title": "Mossgate" },
            ] },
            "library": [{ "id": "amazon:tide-1", "name": "Tidewater Lanterns", "version": "latest",
                "store_managed": true, "path": game }],
        });
        std::fs::write(&library, as_kept.to_string()).unwrap();
        s.app.look_at_library(&s.ui);
        assert!(s.app.state().shared.amazon.is_some());
        let vault = s.dirs.config.join("secrets.json");
        std::fs::write(&vault, r#"{"amazon":"{\"key\":\"made-up\"}","gog":"another"}"#).unwrap();
        s.app.forget_amazon();
        let key = || std::fs::read_to_string(&vault).is_ok_and(|text| text.contains("made-up"));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let known = || std::fs::read_to_string(&library).unwrap().contains("Ada");
        while (key() || known()) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!key() && !known(), "{shell:?}");
        assert!(std::fs::read_to_string(&vault).unwrap().contains("another"), "GOG's stays");

        let id = "amazon:tide-1";
        // Nobody looks whether it is the newest, so it is not said to be, by itself or among all.
        let no_more = "Crumpet no longer updates this game.";
        s.app.check_updates(&s.ui, true);
        assert_eq!(s.store().get_last_checked(), "", "nothing was looked at");
        let row = s.store().get_library().iter().find(|row| row.card.id == id).unwrap();
        assert_eq!((row.status, row.status_text.as_str(), row.detail.as_str()), (0, no_more, ""), "{shell:?}");
        s.app.open(&s.ui, id);
        let store = s.store();
        assert_eq!((store.get_app().name.as_str(), store.get_details_error().as_str()), ("Tidewater Lanterns", ""));
        assert_eq!(store.get_about(), no_more);
        // "latest" is no version, and no download is checked where there is none.
        assert_eq!(store.get_installed_version(), "installed");
        let glance: Vec<String> = store.get_glance_all().iter().map(|fact| format!("{fact:?}")).collect();
        assert!(!glance.iter().any(|fact| fact.contains("Download checked") || fact.contains("latest")), "{glance:?}");
        let updates = store.get_safety().iter().find(|fact| fact.text == no_more).expect("among the security details");
        assert_ne!(updates.mark, 0, "it is nothing good");
        // There is nothing to choose about its updates.
        match shell {
            Shell::Tv => s.activate("Manage"),
            _ => s.click("Manage"),
        }
        assert!(s.has(no_more) && !s.has("Updates by itself"), "{shell:?}");
        assert!(!s.has("Keep this version") && !s.has("Keep Tidewater Lanterns at this version"), "{shell:?}");
        // What Amazon's own pages say of it is not read, so it is not said that they say nothing.
        assert!(!s.has("Amazon Games keeps no ratings or download counts."), "{shell:?}");
        assert!(store.get_review_stores().row_count() == 0 && !s.has("Reviews"), "{shell:?}");
        assert!(store.get_can_open() && store.get_unavailable().is_empty(), "{shell:?}");
        // There is no such source to switch on or off.
        assert!(!store.get_sources().iter().any(|source| ["amazon", "xcloud"].contains(&source.id.as_str())));
        s.app.remove_from_library(&s.ui, id);
        assert!(s.saved().shared.installed(id).is_none());
        assert!(!known(), "{shell:?}: what is saved next writes the account back");
        // One that was owned and not installed is not to be had here.
        s.app.open(&s.ui, "amazon:moss-2");
        assert!(s.store().get_details_error().contains("Amazon's own app"), "{}", s.store().get_details_error());
    }
}

/// A library of an app that is updated and of two games that Crumpet installed from Amazon.
fn with_games_from_amazon(shell: Shell, set: serde_json::Value) -> Session {
    let entry = |id: &str, name: &str| serde_json::json!({ "id": id, "name": name, "version": "latest" });
    let mut moss = entry("amazon:moss-2", "Mossgate");
    moss["adult"] = true.into();
    let current = serde_json::json!({ "id": "github:tidewave/tidewave", "name": "Tidewave", "version": "v99.0.0" });
    let library = serde_json::json!([entry("amazon:tide-1", "Tidewater Lanterns"), moss, current]);
    let mut settings = serde_json::json!({ "welcomed": true });
    settings.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
    let seed = serde_json::json!({ "settings": settings, "library": library }).to_string();
    start_with(if shell == Shell::Tv { "linux-tv" } else { "linux-x64-debian+windows" }, shell, Some(&seed))
}

/// Opens the menu of Manage on a TV's page of an app.
fn open_manage_on_a_tv(s: &Session) {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    s.activate("Manage");
    // (The menu's own pause after it opens begins with the next look at the clock.)
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
}

/// What a page says of an app's updates is its own, whichever page was open before and
/// however often: an app's "Keep this version" was gone after a look at a game of Amazon's,
/// and such a game had one after a look at another app.
#[test]
fn the_choice_of_updates_is_never_that_of_the_page_before() {
    let (game, app) = ("amazon:tide-1", "github:tidewave/tidewave");
    let no_more = "Crumpet no longer updates this game.";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = with_games_from_amazon(shell, serde_json::json!({}));
        for (turn, id) in [game, app, game, app, app, game].into_iter().enumerate() {
            let of_amazon = id == game;
            let page = format!("{shell:?}, page {turn}, {id}");
            s.app.open(&s.ui, id);
            assert!(s.store().get_details_error().is_empty(), "{}", s.store().get_details_error());
            match shell {
                Shell::Tv => open_manage_on_a_tv(&s),
                _ => s.click("Manage"),
            }
            // As the page opens, and again once the pages are drawn anew with it open. The
            // running app does that at the first page only, as its lists arrive, so that what
            // was said there was right and stayed for the next one.
            for drawn_anew in [false, true] {
                if drawn_anew {
                    s.app.refresh(&s.ui);
                }
                if shell == Shell::Tv {
                    // Down over every row: each says what it is.
                    let mut rows = Vec::new();
                    for key in [Key::DownArrow; 6].into_iter().chain([Key::UpArrow; 6]) {
                        s.press(key);
                        rows.extend(s.focused());
                    }
                    assert!(!rows.iter().any(|row| row.trim().is_empty()), "{page}: a blank row in {rows:?}");
                    assert!(rows.iter().any(|row| row == "Remove"), "{page}: {rows:?}");
                    let of_updates = if of_amazon { no_more } else { "Keep this version" };
                    assert!(rows.iter().any(|row| row == of_updates), "{page}: {rows:?}");
                    assert_eq!(s.has("Keep this version"), !of_amazon, "{page}");
                }
                assert_eq!(s.store().get_without_updates(), of_amazon, "{page}");
                assert_eq!(s.has(no_more), of_amazon, "{page}");
                assert_eq!(s.has("Updates by itself"), !of_amazon, "{page}");
            }
        }
    }
}

/// A game from Amazon is gone for good once it is removed: said before, and its open page
/// says afterwards why nothing is offered, and no longer speaks of a game that is here.
#[test]
fn a_game_from_amazon_is_said_to_be_gone_for_good_before_and_after() {
    let id = "amazon:tide-1";
    let for_good = "Crumpet can't install it again.";
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = with_games_from_amazon(shell, serde_json::json!({}));
        let row = |id: &str| s.store().get_library().iter().find(|row| row.card.id == id).unwrap().removal.to_string();
        assert!(row(id).ends_with(&format!(" {for_good}")), "{}", row(id));
        assert!(!row("github:tidewave/tidewave").contains(for_good));
        s.app.open(&s.ui, id);
        match shell {
            Shell::Tv => {
                open_manage_on_a_tv(&s);
                assert!(!s.has(for_good), "said with the question, not before");
                s.tv_down_to("Remove");
                s.press(Key::Return);
                assert!(s.has("Press OK again to remove Tidewater Lanterns from this TV") && s.has(for_good));
                // (A second press at once has not read the question, and does nothing.)
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
                s.press(Key::Return);
            }
            _ => {
                s.click("Manage");
                // (There is no more to tell than that.)
                assert!(s.has(for_good) && !s.has("More info"), "{shell:?}");
                s.click("Uninstall Tidewater Lanterns");
                s.click("Confirm uninstalling Tidewater Lanterns");
            }
        }
        assert!(s.saved().shared.installed(id).is_none(), "{shell:?}");
        let store = s.store();
        assert!(store.get_details_open() && store.get_app().id == id, "{shell:?}: its page stays");
        assert!(!store.get_about().contains("no longer updates") && !s.has("Crumpet no longer updates this game."));
        let why = store.get_unavailable();
        assert!(!why.is_empty() && s.has(&why), "{shell:?}: {why:?}");
        assert_eq!(store.get_uninstall_note(), "", "{shell:?}");
    }
}

/// That a game is for adults is known from its entry alone, and stays known when it is only
/// marked: also of one marked from its page after it was removed.
#[test]
fn a_marked_game_from_amazon_stays_one_for_adults_after_it_is_removed() {
    let id = "amazon:moss-2";
    let of_age = serde_json::json!({ "adult_confirmed": true, "adult_uncovered": true });
    let marked = |s: &Session| s.saved().shared.favourites.iter().map(|one| one.adult).collect::<Vec<_>>();
    let s = with_games_from_amazon(Shell::Desktop, of_age.clone());
    s.app.open(&s.ui, id);
    s.app.toggle_favourite(&s.ui);
    s.app.remove_from_library(&s.ui, id);
    assert_eq!(marked(&s), [true]);
    let s = with_games_from_amazon(Shell::Desktop, of_age);
    s.app.open(&s.ui, id);
    s.app.remove_from_library(&s.ui, id);
    s.app.toggle_favourite(&s.ui);
    assert_eq!(marked(&s), [true]);
}

#[test]
fn an_epic_sign_in_that_comes_to_nothing_leaves_nobody_half_signed_in() {
    use crumpet_fetch_accounts::{epic_account::Kept, window};
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    let session = s.dirs.config.join("epic-session");
    // (On a Mac it takes the real window to clear it.)
    let cleared = || cfg!(target_os = "macos") || !session.exists();
    let half = || {
        std::fs::create_dir_all(&session).unwrap();
        std::fs::write(session.join("cookies"), "stand-in").unwrap();
    };

    // The window was closed after Epic's page knew who it is.
    half();
    std::fs::write(session.join("closed-early"), "").unwrap();
    s.app.epic_signin(&s.ui);
    assert!(!s.store().get_epic_signed_in() && s.store().get_epic_state() == 0);
    assert!(cleared());

    // Legendary cannot be fetched here: said, and nothing stays either.
    // (On a Mac the window is this very program, which in a test clears nothing: what the
    // first sign-in left is put away by hand, and the last word is that it was not cleared.)
    let _ = std::fs::remove_file(session.join("closed-early"));
    s.store().set_toast("".into());
    s.app.epic_signin(&s.ui);
    let why = if cfg!(target_os = "macos") {
        "The earlier sign-in could not be cleared"
    } else {
        "Could not sign in to Epic"
    };
    assert!(s.store().get_toast().starts_with(why), "{}", s.store().get_toast());
    assert!(cleared() && s.app.session().unwrap().is_none());

    // At the next start, after one that Crumpet Market was closed in the middle of. While
    // another sign-in is under way, here or in another Crumpet app, that one clears up.
    half();
    s.store().set_epic_state(1);
    s.app.settle_epic_sign_in(&s.ui);
    assert!(session.join("cookies").exists());
    s.store().set_epic_state(0);
    let theirs = window::signing_in(&session);
    s.app.settle_epic_sign_in(&s.ui);
    assert!(session.join("cookies").exists());
    drop(theirs);
    s.app.settle_epic_sign_in(&s.ui);
    assert!(cleared());

    // Another Crumpet app was signed in meanwhile: the session is that one's.
    half();
    let library = s.dirs.config.join("demo-library.json");
    let mut theirs: serde_json::Value = std::fs::read_to_string(&library)
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or_else(|_| serde_json::json!({}));
    theirs["epic"] = serde_json::json!({ "name": "Ada", "owned": [] });
    std::fs::write(&library, theirs.to_string()).unwrap();
    s.app.settle_epic_sign_in(&s.ui);
    assert!(session.join("cookies").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn an_epic_sign_in_that_cannot_be_written_down_is_none() {
    use crumpet_fetch_accounts::epic_account::Kept;
    let s = start("linux-x64-debian+windows", Shell::Desktop);
    if !legendary_for(&s.dirs) {
        return;
    }
    // (A folder where the library's file goes: it cannot be written, by root either.)
    let library = s.dirs.config.join("demo-library.json");
    let _ = std::fs::remove_file(&library);
    std::fs::create_dir_all(library.join("in the way")).unwrap();
    s.app.epic_signin(&s.ui);
    assert!(!s.store().get_epic_signed_in());
    assert!(!s.store().get_toast().starts_with("Signed in"), "{}", s.store().get_toast());
    assert_eq!(s.app.session().unwrap(), None);
}
/// What an app's page asks for, where nobody is signed in to the store the game is from.
fn ask_to_install(store: &str) -> String {
    format!("Already own it on {store}? Sign in to see if you can install it here.")
}

/// A game's page at Epic says that the person may have it already, with the way to sign in.
/// Signed in there and then, the page stays, and what they own can be installed.
#[cfg(target_os = "linux")]
#[test]
fn a_games_page_asks_to_sign_in_to_its_store_and_then_offers_what_is_owned() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian+windows", shell);
        if !legendary_for(&s.dirs) {
            return;
        }
        let (owned, other) = ("epic:d1f00000000000000000000000000001", "epic:d1f00000000000000000000000000002");
        s.app.open(&s.ui, owned);
        assert!(s.has(&ask_to_install("Epic")), "{shell:?}: {}", s.store().get_details_error());
        assert!(s.store().get_handoff_only(), "all there is, is Epic's page");
        // Above the tabs, where it is seen without going down the page.
        let top = |label: &str| s.labelled(label).first().unwrap().absolute_position().y;
        assert!(top(&ask_to_install("Epic")) < top("Overview"), "{shell:?}");
        // While Epic's window is open: how to stop.
        s.store().set_epic_state(1);
        assert!(!s.has(&ask_to_install("Epic")));
        s.click("Stop waiting for Epic");
        assert_eq!(s.store().get_epic_state(), 0);
        double_press_is_over();
        s.click("Sign in to Epic");
        assert!(s.store().get_epic_signed_in(), "{shell:?}: {}", s.store().get_toast());
        assert!(s.store().get_details_open() && s.store().get_app().id == owned, "the page stays");
        assert!(!s.has(&ask_to_install("Epic")) && !s.store().get_handoff_only(), "{shell:?}: still only Epic's page");
        // One the account does not own is still to be bought, and nothing is asked.
        s.app.open(&s.ui, other);
        assert!(s.store().get_handoff_only() && !s.has(&ask_to_install("Epic")));
        // Out again, it is asked again.
        s.app.epic_signout(&s.ui);
        s.app.open(&s.ui, owned);
        assert!(s.has(&ask_to_install("Epic")));
    }
}

/// Which pages ask, and for which account. (The demo's stores have no page of a GOG game: one
/// of Epic's stands in for it, under GOG's name.)
#[test]
fn a_page_asks_for_a_sign_in_only_where_it_would_change_something() {
    let epic = AppId::parse("epic:d1f00000000000000000000000000001").unwrap();
    let asked = |preset: &str, id: &AppId, price: Option<&str>, change: fn(&Session)| {
        let s = start(preset, Shell::Desktop);
        change(&s);
        let mut platform = Platform::preset("linux-x64-debian").unwrap();
        platform.linux.as_mut().unwrap().windows = true;
        let demo = crumpet_fetch::Catalog::demo(platform);
        let mut details = demo.details(&epic).unwrap();
        details.summary.id = id.clone();
        details.summary.price = price.map(str::to_string);
        s.app.sign_in_for(&s.store(), &details)
    };
    let linux = "linux-x64-debian+windows";
    let gog = AppId::parse("gog:1207658924").unwrap();
    assert_eq!(asked(linux, &gog, Some("$8.99"), |_| ()), 4);
    assert_eq!(asked(linux, &epic, Some("$8.99"), |_| ()), 5);
    assert_eq!(asked(linux, &gog, Some("Free"), |_| ()), 4, "one that is free is installed with the sign-in too");
    assert_eq!(asked(linux, &gog, Some("$8.99"), |s| s.app.gog_signin(&s.ui)), 0, "signed in: known");
    assert_eq!(asked(linux, &gog, Some("$8.99"), |s| s.store().set_installed_version("1.0".into())), 0, "it is here");
    assert_eq!(asked(linux, &gog, Some("$8.99"), |s| s.store().set_can_open(true)), 0, "here from another store");
    assert_eq!(asked("android-arm64", &gog, Some("$8.99"), |_| ()), 0, "no GOG game runs there");
    let app = AppId::parse("github:lumen-labs/lumen").unwrap();
    assert_eq!(asked(linux, &app, None, |_| ()), 0, "nothing to sign in to");
    // Steam is here, and only what costs money is known to be owned by the sign-in.
    let steam = AppId::parse("steam:4100010").unwrap();
    let library = temp_root().join("steamapps");
    std::fs::create_dir_all(&library).unwrap();
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![library]));
    assert_eq!(asked(linux, &steam, Some("$8.99"), |_| ()), 3);
    assert_eq!(asked(linux, &steam, Some("Free"), |_| ()), 0, "whoever asks installs it");
    // Nothing of it runs here: owned or not, there is nothing to install.
    let s = start(linux, Shell::Desktop);
    STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
    let mut details =
        crumpet_fetch::Catalog::demo(Platform::preset("linux-x64-debian").unwrap()).details(&epic).unwrap();
    if let Some(release) = details.release.as_mut() {
        release.options.clear();
    }
    assert_eq!(s.app.sign_in_for(&s.store(), &details), 0, "it does not run here");
}

/// Long enough for a press to be one of its own.
fn double_press_is_over() {
    std::thread::sleep(std::time::Duration::from_millis(800));
}

/// Whichever store it is: while its sign-in is waited for, the same button stops it, and
/// does not start another. The second press of a double one does neither.
#[test]
fn the_button_on_a_games_page_stops_the_sign_in_it_started() {
    type Set = fn(&Store<'_>, i32);
    type Get = fn(&Store<'_>) -> (i32, bool);
    let stores: [(i32, Set, Get); 3] = [
        (3, |s, state| s.set_steam_state(state), |s| (s.get_steam_state(), s.get_steam_signed_in())),
        (4, |s, state| s.set_gog_state(state), |s| (s.get_gog_state(), s.get_gog_signed_in())),
        (5, |s, state| s.set_epic_state(state), |s| (s.get_epic_state(), s.get_epic_signed_in())),
    ];
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        for (page, set, get) in stores {
            if page == 3 && shell != Shell::Tv {
                continue; // (Settings has Steam's two ways, and its own button to stop.)
            }
            let s = start("linux-x64-debian+windows", shell);
            s.store().set_page_sign_in(page);
            set(&s.store(), 1);
            s.store().invoke_page_sign_in_press();
            assert_eq!(get(&s.store()), (0, false), "{shell:?}, {page}: stopped, and not begun again");
        }
    }
    // A second press that comes at once was for what the button said before.
    let s = start("linux-x64-debian", Shell::Desktop);
    let waited_for = |wait: bool| {
        s.store().set_page_sign_in(4);
        s.store().set_gog_state(i32::from(wait));
        s.store().invoke_page_sign_in_press();
        (s.store().get_gog_state(), s.store().get_gog_signed_in())
    };
    assert_eq!(waited_for(true), (0, false), "stopped");
    assert_eq!(waited_for(false), (0, false), "and not begun again");
    double_press_is_over();
    // Begun on the screen a TV fills with the codes, which goes from over the page.
    s.store().invoke_sign_in_here();
    assert_eq!(waited_for(true), (1, false), "still waited for");
    double_press_is_over();
    assert_eq!(waited_for(true), (0, false));
    double_press_is_over();
    assert_eq!(waited_for(false), (0, true));
}

/// The same words on a desk and a phone, in Settings and on a game's page.
#[test]
fn a_library_being_read_is_said_on_a_desk_and_a_phone_too() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-debian+windows", shell);
        s.store().set_page(3);
        s.store().set_settings_section(4);
        s.store().set_reading_count(412);
        s.store().set_epic_state(4);
        crate::remote::settle();
        let said = "Reading your Epic library…  Read so far: 412";
        let more = "A large library takes a few minutes. You can carry on: it goes on by itself, and you are told when it is done. Keep Crumpet Market open until then.";
        assert!(s.has(&format!("{said}\n{more}")), "{shell:?}");
        assert!(!s.has("Sign in on Epic's page in the window that opened. Close it to stop."), "{shell:?}");
        s.app.open(&s.ui, "epic:d1f00000000000000000000000000001");
        // (Without the count for a screen reader, which would say each new one.)
        assert!(s.has("Reading your Epic library…"), "{shell:?}: on the game's page");
    }
}

/// Asked to sign in again while the library is read (an install that failed for want of a
/// sign-in says so with a button): what is being read is not thrown away for it.
#[test]
fn a_library_being_read_is_not_thrown_away_for_another_sign_in() {
    use crumpet_fetch::model::SourceKind;
    for shell in [Shell::Tv, Shell::Desktop] {
        let s = start("linux-x64-debian+windows", shell);
        let store = s.store();
        store.set_gog_state(4);
        store.set_gog_reading_behind(true);
        s.app.sign_in_to(&s.ui, SourceKind::Gog);
        assert_eq!((store.get_gog_state(), store.get_gog_reading_behind()), (4, false), "{shell:?}");
        store.set_gog_state(0);
        store.set_epic_state(4);
        store.set_epic_reading_behind(true);
        s.app.sign_in_to(&s.ui, SourceKind::Epic);
        assert_eq!((store.get_epic_state(), store.get_epic_reading_behind()), (4, false), "{shell:?}");
        // Where that is said: the whole screen on a TV, the accounts in Settings elsewhere.
        crate::remote::settle();
        let store = s.store();
        let shown = match shell {
            Shell::Tv => s.has("Carry on meanwhile"),
            _ => (store.get_page(), store.get_settings_section()) == (3, 4),
        };
        assert!(shown, "{shell:?}");
    }
}

/// Steam's, away from a TV: Settings has its two ways, and what each reads.
#[test]
fn a_steam_games_page_leads_to_the_two_ways_to_sign_in_to_steam() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let library = temp_root().join("steamapps");
        std::fs::create_dir_all(&library).unwrap();
        STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = Some(vec![library]));
        let s = start("linux-x64-arch", shell);
        STEAM_LIBRARY.with(|libraries| *libraries.borrow_mut() = None);
        s.app.open(&s.ui, "steam:4100010");
        assert!(s.has(&ask_to_install("Steam")), "{shell:?}");
        s.click("Sign in to Steam");
        assert_eq!((s.store().get_page(), s.store().get_settings_section()), (3, 4), "{shell:?}");
        // Both are there at once, with no second "Sign in" to press. (The demo's Steam says
        // yes to the code at once.)
        assert!(s.store().get_steam_signed_in(), "{shell:?}: {}", s.store().get_toast());
        s.store().set_steam_signed_in(false);
        s.store().set_steam_state(3);
        crate::remote::settle();
        assert!(s.has("With the Steam app") && s.has("QR code to scan with the Steam app"), "{shell:?}");
        assert!(s.has("On this device") && s.has("Open Steam's page"), "{shell:?}");
    }
}

/// However narrow the window, nothing lies over the code to scan, and the other way is whole.
#[test]
fn steams_two_ways_to_sign_in_never_cover_each_other() {
    for width in [700.0, 760.0, 900.0, 1000.0, 1280.0] {
        let s = start("linux-x64-debian", Shell::Desktop);
        s.ui.window().set_size(slint::LogicalSize::new(width, 3000.0));
        s.store().set_page(3);
        s.store().set_settings_section(4);
        s.store().set_steam_state(3);
        crate::remote::settle();
        let place = |label: &str| {
            let it = &s.labelled(label)[0];
            let (at, size) = (it.absolute_position(), it.size());
            (at.x, at.y, at.x + size.width, at.y + size.height)
        };
        let (code, other, button) =
            (place("QR code to scan with the Steam app"), place("On this device"), place("Open Steam's page"));
        let apart = code.2 <= other.0 || code.3 <= other.1;
        assert!(apart, "{width}: {code:?} {other:?}");
        // (In the narrowest the settings' own column is narrower than some buttons are.)
        assert!(width < 760.0 || button.2 <= other.2, "{width}: {button:?} {other:?}");
        assert!(code.2 <= width && other.2 <= width, "{width}: {code:?} {other:?}");
    }
}

/// Steam gives no code: that is said where the code would be, and its own page is still
/// one press away, on every layout.
#[test]
fn without_a_code_from_steam_its_page_can_still_be_opened() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = crate::switching::watched(shell);
        let store = s.store();
        store.set_page(3);
        store.set_settings_section(4);
        store.invoke_steam_signin_qr();
        crate::remote::settle();
        assert_eq!(store.get_steam_state(), 3, "{shell:?}: {}", store.get_toast());
        let why = store.get_steam_qr_problem();
        // (Said in passing as well, which is not what is looked for.)
        store.set_toast("".into());
        assert!(!why.is_empty() && s.has(&why), "{shell:?}: {why}");
        if shell == Shell::Tv {
            assert!(s.tv_on("Sign in on this TV"), "{:?}", s.focused());
            continue;
        }
        assert!(!s.has("QR code to scan with the Steam app") && s.has("Try again"), "{shell:?}");
        s.click("Open Steam's page");
        assert!(store.get_steam_signed_in(), "{shell:?}: {}", store.get_toast());
    }
}

/// Where the sign-in is asked for on Steam's own page among the plugins, its two ways are
/// there, and the person is not taken to Settings.
#[test]
fn steams_plugin_page_keeps_the_person_who_signs_in_there() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(6);
    s.store().invoke_plugin_sign_in("steam".into());
    assert_eq!(s.store().get_page(), 6, "not taken to Settings");
    assert!(s.store().get_steam_signed_in(), "{}", s.store().get_toast());
}

/// While GOG is asked what the person owns, that is what the screen says.
#[test]
fn gogs_library_is_said_to_be_read_while_it_is() {
    let s = crate::switching::watched(Shell::Desktop);
    let seen: std::rc::Rc<std::cell::RefCell<Vec<i32>>> = Default::default();
    let (ui, into) = (s.ui.as_weak(), seen.clone());
    let look: crate::switching::Look = std::rc::Rc::new(move |_: &str| {
        if let Some(ui) = ui.upgrade() {
            into.borrow_mut().push(ui.global::<Store>().get_gog_state());
        }
    });
    crate::switching::LOOK.with(|held| *held.borrow_mut() = Some(look));
    s.app.gog_signin(&s.ui);
    crate::switching::LOOK.with(|held| *held.borrow_mut() = None);
    assert!(seen.borrow().contains(&4), "{:?} {}", seen.borrow(), s.store().get_toast());
    assert_eq!(s.store().get_gog_state(), 0, "and no longer after it");
}

/// The address to type at GitHub is a line of its own, on a desk and a phone; a TV has it
/// with its other addresses.
#[test]
fn githubs_address_stands_by_itself() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-debian", shell);
        if shell != Shell::Tv {
            s.ui.window()
                .set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 412.0 } else { 1280.0 }, 3000.0));
        }
        s.store().set_page(3);
        s.store().set_settings_section(4);
        s.store().set_signin_code("AB12-CD34".into());
        s.store().set_signin_state(2);
        crate::remote::settle();
        assert!(s.has("github.com/login/device"), "{shell:?}");
    }
}

/// A sign-in to GOG from the page of one of its games: asked for in GOG's name, and the page
/// is looked up again after it.
#[test]
fn signing_in_to_gog_from_a_games_page_looks_the_page_up_again() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, "gog:1207658924");
    // (As the page of a real one stands: the demo has none of GOG's.)
    let none = s.store().get_details_error();
    assert!(!none.is_empty());
    s.store().set_details_error("".into());
    s.store().set_page_sign_in(4);
    assert!(s.has(&ask_to_install("GOG")));
    s.click("Sign in to GOG");
    assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
    assert!(s.store().get_details_open() && s.store().get_page_sign_in() == 0);
    assert_eq!(s.store().get_details_error(), none, "it was asked for again");
}

/// Signed in while another of the page's sources is being asked: the one just left is not
/// gone back to, and the one chosen, asked while nobody was signed in, is asked again.
#[test]
fn signing_in_while_a_source_is_being_changed_keeps_to_the_one_chosen() {
    let (gog, steam) = ("gog:1207658924", "steam:4100010");
    // From GOG's page to another source.
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, gog);
    s.store().set_details_error("".into());
    s.store().set_page_sign_in(4);
    s.store().set_switching_to(steam.into());
    // (Its question is of the source that was left: pressed now, nobody is signed in.)
    s.store().invoke_page_sign_in_press();
    assert!(!s.store().get_gog_signed_in(), "asked for by a page that is going");
    s.store().invoke_gog_signin();
    assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
    assert_eq!(s.store().get_switching_to(), steam, "what was chosen is still on its way");
    assert_eq!(s.store().get_details_error(), "", "GOG was not asked again");
    // And from another source to GOG's.
    let s = start("linux-x64-debian", Shell::Desktop);
    s.app.open(&s.ui, steam);
    s.store().set_page_sign_in(0);
    s.store().set_switching_to(gog.into());
    s.store().invoke_gog_signin();
    assert!(s.store().get_gog_signed_in(), "{}", s.store().get_toast());
    assert_eq!(s.store().get_app().id, gog, "asked again, as whoever signed in");
}
