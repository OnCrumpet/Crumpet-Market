//! What a plugin's own page holds, and its tile: the places asked for information about
//! apps, signing in, a picture of its own, and the page of one that is an app as well.

use super::*;
use crate::remote::settle;
use crumpet_market::PluginRow;

const PLACES: &str = "Information about apps";

fn rows(s: &Session, group: &str) -> Vec<PluginRow> {
    let groups = s.store().get_plugin_groups();
    let found = groups.iter().find(|of| of.title == group);
    found.unwrap_or_else(|| panic!("no group {group:?}")).rows.iter().collect()
}

fn row(s: &Session, id: &str) -> PluginRow {
    let groups = s.store().get_plugin_groups();
    let all = groups.iter().flat_map(|group| group.rows.iter().collect::<Vec<_>>());
    all.into_iter().find(|row| row.id == id).unwrap_or_else(|| panic!("no plugin {id:?}"))
}

#[test]
fn each_place_asked_about_apps_is_a_plugin_with_a_switch_of_its_own() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        tall(&s);
        s.click("Plugins");
        let places: Vec<String> = rows(&s, PLACES).iter().map(|row| row.name.to_string()).collect();
        for name in ["Wikidata", "Wikipedia", "ProtonDB", "Open Desktop Ratings", "Crumpet's own tests"] {
            assert_eq!(places.iter().filter(|place| *place == name).count(), 1, "{shell:?}: {name}");
        }
        assert!(rows(&s, PLACES).iter().all(|row| row.on), "{shell:?}: on to begin with");
        s.click_further_down("Use Wikidata");
        assert_eq!(s.saved().settings.not_asked, ["wikidata"], "{shell:?}");
        assert!(!row(&s, "info:wikidata").on && row(&s, "info:osv").on);
        // Wikipedia is asked for the article Wikidata names.
        assert_eq!(row(&s, "info:wikipedia").status, "Needs Wikidata, which is off");
        s.click("Use Wikidata");
        assert!(s.saved().settings.not_asked.is_empty());
        assert_eq!(row(&s, "info:wikipedia").status, "");
        // Its page: what it is sent, and its website.
        s.click_further_down("Wikipedia. A few lines about an app, and how often people read about it");
        assert_eq!((s.store().get_plugins_view(), s.store().get_plugin().id.as_str()), (2, "info:wikipedia"));
        assert!(s.has("What it is sent") && !s.has("How safe is it?"));
        assert_eq!(s.store().get_plugin_site(), "https://www.wikipedia.org/");
        s.click("Use Wikipedia");
        assert_eq!(s.saved().settings.not_asked, ["wikipedia"]);
    }
    // Anti-cheat and Proton are about playing on Linux.
    let s = start("windows-x64", Shell::Desktop);
    s.click("Plugins");
    assert!(rows(&s, PLACES).iter().all(|row| row.id != "info:protondb" && row.id != "info:anticheat"));
}

/// How apps run on Apple's chips is a question on a Mac with one, and nowhere else: only there
/// it has a row, and is named among the lists that are the same for everyone.
#[test]
fn does_it_arm_is_a_plugin_on_a_mac_with_apples_chips() {
    const LIST_SENT: &str = "Crumpet Market fetches a list that is the same for everyone, from GitHub. Which app you are looking at is not told. Switched off, the list is not fetched, and nothing from it is shown.";
    let s = start("macos-arm64", Shell::Desktop);
    s.click("Plugins");
    assert_eq!(row(&s, "info:doesitarm").name, "Does It ARM");
    assert!(row(&s, "info:doesitarm").on && s.store().get_asks_apples_chips());
    // (Those named there are told which app it is. This one is not.)
    assert!(!s.store().get_places_asked().contains("ARM"), "{}", s.store().get_places_asked());
    s.open_plugin("info:doesitarm");
    assert!(s.has("What it is sent") && !s.labelled(LIST_SENT).is_empty());
    assert_eq!(s.store().get_plugin_site(), "https://doesitarm.com/");
    s.click("Use Does It ARM");
    assert_eq!(s.saved().settings.not_asked, ["doesitarm"]);
    assert!(!row(&s, "info:doesitarm").on && !s.store().get_asks_apples_chips());
    // What leaves this device says so, as long as it is asked.
    const LISTS: &str = "GitHub: how to set apps up, which websites suit a TV and, if you added a plugin from Community, which plugins were reported. Which app you are looking at is not told.\nGitHub, for which apps Crumpet's testers tried\nCISA, Have I Been Pwned, 2FA Directory, JustDeleteMe's list at GitHub: whole lists about safety and accounts, about once a day. Which app you are looking at is not told.\nGitHub, for which games' anti-cheat stops them on Linux";
    let with_it = format!("{LISTS}\nGitHub, for which apps run on Apple's chips");
    tall(&s);
    s.click("Settings");
    assert!(s.has(LISTS) && !s.has(&with_it));
    s.store().invoke_switch_plugin("info:doesitarm".into(), true);
    assert!(s.has(&with_it) && !s.has(LISTS));

    for device in ["macos-x64", "linux-arm64-debian", "windows-arm64"] {
        let s = start(device, Shell::Desktop);
        s.click("Plugins");
        assert!(rows(&s, PLACES).iter().all(|row| row.id != "info:doesitarm"), "{device}");
        assert!(!s.store().get_asks_apples_chips(), "{device}");
    }
}

/// The pictures of a distribution's packages are fetched from a place of their own: it has a
/// switch, is named among what leaves this device, and says what it is sent.
#[test]
fn the_pictures_of_system_packages_are_a_plugin_where_there_are_such_packages() {
    const PICTURES_SENT: &str = "When a system package's page opens, or it is shown among others, its pictures are fetched from your distribution's picture server or GitHub, which can tell from them which app it is. Like any website, they see this device's network address. Switched off, these pictures are not fetched.";
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Plugins");
    let server = "your distribution's picture server";
    for place in rows(&s, PLACES).iter().filter(|row| row.id != "info:package-pictures") {
        s.store().invoke_switch_plugin(place.id.clone(), false);
    }
    assert_eq!(s.store().get_places_asked(), format!("{server}, GitHub"), "the only one that is still asked");
    s.open_plugin("info:package-pictures");
    assert!(s.has("What it is sent") && !s.labelled(PICTURES_SENT).is_empty());
    s.store().invoke_switch_plugin("info:package-pictures".into(), false);
    assert_eq!(s.store().get_places_asked(), "");
    assert!(s.saved().settings.not_asked.iter().any(|id| id == "package-pictures"));

    let s = start("windows-x64", Shell::Desktop);
    s.click("Plugins");
    assert!(rows(&s, PLACES).iter().all(|row| row.id != "info:package-pictures"));
    assert!(!s.store().get_places_asked().contains(server));
}

/// Where makers take donations is asked of GitHub, and how often an article is read of
/// Wikimedia: each is named among what leaves this device, once, for as long as it is asked.
#[test]
fn donation_links_have_a_switch_and_github_is_named_once() {
    use crumpet_fetch::meta::Section;
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        let place = row(&s, "info:funding");
        assert!(place.on && place.name == "Donation links", "{shell:?}");
        let named = |name: &str| s.store().get_places_asked().split(", ").filter(|asked| *asked == name).count();
        let switch = |id: &str, on: bool| s.store().invoke_switch_plugin(id.into(), on);
        assert_eq!((named("GitHub"), named("Wikimedia")), (1, 1), "{shell:?}");
        // (These two may ask it as well.)
        switch("info:osv", false);
        switch("info:package-pictures", false);
        assert_eq!(named("GitHub"), 1, "{shell:?}: for the donations alone");
        switch("info:funding", false);
        assert_eq!(named("GitHub"), 0, "{shell:?}");
        assert!(s.saved().settings.not_asked.iter().any(|id| id == "funding"), "{shell:?}");
        let left_out = || s.saved().settings.switches().left_out();
        assert!(left_out().contains(&Section::Funding) && !left_out().contains(&Section::Views), "{shell:?}");
        switch("info:wikipedia", false);
        assert_eq!(named("Wikimedia"), 0, "{shell:?}");
        assert!(left_out().contains(&Section::Views), "{shell:?}: the readers go with the article");
    }
}

#[test]
fn settings_leads_to_the_places_asked() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Settings");
    s.click("Choose in Plugins");
    assert_eq!((s.store().get_page(), s.store().get_plugins_view()), (6, 0));

    let tv = start_with("linux-tv", Shell::Tv, Some(r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#));
    tv.tv_tab("Settings");
    tv.tv_down_to("More about an app");
    tv.press(Key::Return);
    assert_eq!(tv.store().get_page(), 6);
    settle();
    let first = rows(&tv, PLACES)[0].name.to_string();
    assert!(tv.tv_on(&first), "on {:?}, not {first:?}", tv.focused());
    tv.press(Key::Return);
    assert!(!rows(&tv, PLACES)[0].on, "OK switches it off");
    assert_eq!(tv.saved().settings.not_asked.len(), 1);
}

/// A computer with Epic's helper on it, which the demo signs in with; none without Python.
#[cfg(target_os = "linux")]
fn with_epic(preset: &str, shell: Shell) -> Option<Session> {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let s = start_with(preset, shell, Some(seed));
    crate::accounts::legendary_for(&s.dirs).then_some(s)
}

#[cfg(target_os = "linux")]
#[test]
fn a_plugin_is_signed_in_to_from_its_tile() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let Some(s) = with_epic("linux-x64-debian+windows", shell) else { return };
        s.click("Plugins");
        assert_eq!((row(&s, "epic").account, row(&s, "flathub").account), (1, 0));
        s.click_further_down("Sign in to Epic Games");
        assert!(s.store().get_epic_signed_in(), "{shell:?}: {}", s.store().get_toast());
        assert_eq!((row(&s, "epic").account, row(&s, "epic").status.as_str()), (2, "Signed in"));
        // It went on on its page, which has the way out again; so has Settings.
        assert_eq!(s.store().get_plugin().id, "epic");
        assert!(s.has("Sign out of Epic"), "{shell:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_tv_signs_in_and_out_from_the_rows_of_plugins() {
    let Some(s) = with_epic("linux-tv+windows", Shell::Tv) else { return };
    s.tv_tab("Plugins");
    s.tv_down_to("Sign in to Epic Games");
    // OK brings up the screen with the codes (here at once: nobody scans them), and OK
    // there is "Sign in on this TV".
    s.store().set_epic_state(3);
    settle();
    assert!(s.has("Sign in on this TV"));
    s.press(Key::Return);
    assert!(s.store().get_epic_signed_in(), "{}", s.store().get_toast());
    assert!(s.tv_on("Signed in to Epic Games"), "on {:?}", s.focused());
    s.press(Key::Return);
    assert!(s.store().get_epic_signed_in(), "one press only asks");
    s.press(Key::Return);
    assert!(!s.store().get_epic_signed_in());
}

/// Steam is an app too: what there is to choose of it as a plugin is on the app's page.
#[test]
fn a_plugin_that_is_an_app_has_its_switch_on_the_apps_own_page() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.click("Plugins");
        let steam = row(&s, "steam");
        assert_eq!(steam.app, "flathub:com.valvesoftware.Steam");
        s.click_further_down(&format!("Steam. {}. {}", steam.about, steam.status));
        assert!(s.store().get_details_open(), "{shell:?}");
        assert_eq!((s.store().get_app().id, s.store().get_page_plugin().as_str()), (steam.app, "steam"));
        s.click("Use Steam");
        assert_eq!(s.saved().settings.disabled_sources, ["steam"], "{shell:?}");
        s.click("Use Steam");
        assert!(s.saved().settings.disabled_sources.is_empty());
        // Back is Plugins again.
        s.press(Key::Escape);
        assert_eq!((s.store().get_details_open(), s.store().get_page()), (false, 6), "{shell:?}");
        // Another app is no plugin.
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert_eq!(s.store().get_page_plugin(), "");
        assert!(!s.has("Plugin"), "{shell:?}");
    }
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let tv = start_with("linux-tv", Shell::Tv, Some(seed));
    tv.tv_tab("Plugins");
    tv.tv_down_to("Steam is an app too");
    tv.press(Key::Return);
    assert_eq!((tv.store().get_details_open(), tv.store().get_page_plugin().as_str()), (true, "steam"));
    tv.tv_down_to("Use Steam");
    tv.press(Key::Return);
    assert_eq!(tv.saved().settings.disabled_sources, ["steam"]);
    // What is found of the app later stands before these rows, and moves the remote off none.
    let link = tv.store().get_links().iter().next().unwrap_or_default();
    let more: Vec<_> = tv.store().get_links().iter().chain([link.clone(), link]).collect();
    tv.store().set_links(slint::ModelRc::new(slint::VecModel::from(more)));
    settle();
    assert!(tv.tv_on("Use Steam"), "on {:?}", tv.focused());
}

/// A picture that was fetched stands in place of the letters, wherever the plugin is
/// shown; one that is off has the one kept from before, and is asked once it is on.
#[test]
fn a_plugin_shows_its_own_picture() {
    let dirs = dirs_in(&temp_root());
    let icons = dirs.cache.join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    let picture = image::RgbaImage::from_pixel(128, 128, image::Rgba([200, 30, 30, 255]));
    picture.save(icons.join("app-plugin-flathub.png")).unwrap();
    let s = start_as_store_in(dirs, "linux-x64-arch", "OnCrumpet/Crumpet-Market", r#"{"settings":{"welcomed":true}}"#);
    assert_eq!(row(&s, "flathub").icon.size().width, 0, "not before Plugins is gone to");
    s.click("Plugins");
    assert_eq!(row(&s, "flathub").icon.size().width, 128);
    assert_eq!(row(&s, "info:osv").icon.size().width, 0, "its letters, where there is none");
    assert!(row(&s, "web").drawing > 0 && row(&s, "info:tests").icon.size().width > 0, "Crumpet Market's own");
    s.open_plugin("flathub");
    assert_eq!(s.store().get_plugin().icon.size().width, 128);
}

#[test]
fn a_plugin_that_is_off_is_asked_for_its_picture_once_it_is_on() {
    let dirs = dirs_in(&temp_root());
    let icons = dirs.cache.join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    let picture = image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]));
    // (Else those of GitHub's people would be dropped at the start, to be had larger.)
    std::fs::write(icons.join("larger-pictures"), "").unwrap();
    // (What a person shares on GitHub is kept under their name.)
    picture.save(icons.join("mona.png")).unwrap();
    picture.save(icons.join("app-plugin-codeberg.png")).unwrap();
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["flathub","codeberg"],
        "themes":[{"id":"mona/dusk","name":"Dusk","about":"","colours":"","on":false}]}}"#;
    let s = start_as_store_in(dirs, "linux-x64-arch", "OnCrumpet/Crumpet-Market", seed);
    let wide = |id: &str| row(&s, id).icon.size().width;
    s.click("Plugins");
    assert_eq!((wide("codeberg"), wide("theme:mona/dusk"), wide("flathub")), (64, 64, 0));
    // It is there to be had by now, and the PIN is asked for first.
    picture.save(icons.join("app-plugin-flathub.png")).unwrap();
    s.click("Settings");
    s.store().set_settings_section(6);
    s.click("Set a PIN");
    let enter = |pin: &str| s.store().invoke_gate_pin(pin.into());
    enter("2580");
    enter("2580");
    s.click("Plugins");
    s.store().invoke_switch_plugin("flathub".into(), true);
    assert_eq!((s.store().get_gate(), wide("flathub")), (2, 0));
    enter("2580");
    s.app.load_pictures(&s.ui);
    assert!(row(&s, "flathub").on);
    assert_eq!(wide("flathub"), 64);
}

/// Where what is known of an app's safety and its service comes from: a row each, that says
/// what the place learns. The ones whose whole list is fetched are not named among those
/// told which app is looked at.
#[test]
fn the_places_that_know_of_an_apps_safety_are_plugins_too() {
    const LIST: &str = "Crumpet Market fetches its whole list, about once a day, and searches it on this device. Which app you are looking at is not told. Switched off, the list is not fetched, and nothing from it is shown.";
    const SITE: &str = "When you open the page of an app that has a website, it is told that website. Like any website it sees this device's network address. Switched off, it is not asked, and nothing from it is shown.";
    const FILE: &str = "When you open an Android app's page, Crumpet Market fetches a small part of its file from where the app is downloaded, and looks in it for known trackers on this device. Nobody else is asked. Switched off, trackers are not looked for there, but that part may still be fetched to see which app it is or whether it suits a TV. A file you download is still looked through, on this device.";
    let android = ["info:izzyondroid-rebuilt", "info:trackers"];
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.click("Plugins");
        assert!(rows(&s, PLACES).iter().all(|row| !android.contains(&row.id.as_str())), "{shell:?}: no Android apps");
        let asked = s.store().get_places_asked();
        assert!(asked.contains("ToS;DR") && !asked.contains("CISA") && !asked.contains("Pwned"), "{shell:?}: {asked}");
        let lists = "CISA, Have I Been Pwned, 2FA Directory, JustDeleteMe's list at GitHub";
        assert_eq!(s.store().get_lists_asked(), lists, "{shell:?}");
        for id in ["cisa", "haveibeenpwned", "2fa-directory", "justdeleteme"] {
            s.open_plugin(&format!("info:{id}"));
            assert!(!s.labelled(LIST).is_empty(), "{shell:?}: {id}");
            s.store().invoke_switch_plugin(format!("info:{id}").into(), false);
        }
        assert_eq!(s.store().get_lists_asked(), "", "{shell:?}");
        s.open_plugin("info:tosdr");
        assert!(!s.labelled(SITE).is_empty(), "{shell:?}");
        s.store().invoke_switch_plugin("info:tosdr".into(), false);
        assert!(!s.store().get_places_asked().contains("ToS;DR"), "{shell:?}");
    }
    let s = start("android-arm64", Shell::Mobile);
    s.click("Plugins");
    for id in android {
        assert!(row(&s, id).on, "{id}");
    }
    let asked = s.store().get_places_asked();
    assert!(asked.contains("IzzyOnDroid's records at Codeberg") && !asked.contains("Trackers"), "{asked}");
    s.open_plugin("info:trackers");
    assert!(!s.labelled(FILE).is_empty());
}

/// Switched off, what the ratings service said goes from Home as well.
#[test]
fn home_shows_no_review_once_the_ratings_service_is_off() {
    let s = start("linux-x64-debian", Shell::Desktop);
    let there = |s: &Session| s.store().get_sections().iter().any(|row| row.title == "What people say");
    assert!(there(&s));
    s.store().invoke_switch_plugin("info:ratings".into(), false);
    assert!(!there(&s));
}

/// What leaves this device names the places that are asked, and no other.
#[test]
fn what_leaves_this_device_follows_the_switches() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let store = s.store();
    assert!(store.get_asks_anticheat() && store.get_asks_tests() && store.get_asks_protondb());
    assert_eq!(store.get_keys_asked(), "SteamGridDB, IsThereAnyDeal");
    for place in ["anticheat", "tests", "protondb", "steamgriddb"] {
        store.invoke_switch_plugin(format!("info:{place}").into(), false);
    }
    assert!(!store.get_asks_anticheat() && !store.get_asks_tests() && !store.get_asks_protondb());
    assert_eq!(store.get_keys_asked(), "IsThereAnyDeal");
    assert!(!store.get_places_asked().contains("ProtonDB"), "{}", store.get_places_asked());
}

const RUNNERS: &str = "Apps made for other systems";
const OFFER: &str = "Offer Windows apps, set up to run here through Proton";

/// Only what is in view can be found: a window with room for the whole page.
pub(crate) fn tall(s: &Session) {
    let width = s.ui.window().size().to_logical(s.ui.window().scale_factor()).width;
    s.ui.window().set_size(slint::LogicalSize::new(width, 4000.0));
}

/// Proton is a plugin where it can run Windows apps, with all there is to choose of it on
/// its page and none of it in Settings.
#[test]
fn proton_is_a_plugin_with_its_choices_on_its_page() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch+windows", shell);
        tall(&s);
        s.click("Settings");
        assert!(!s.has("Windows apps"), "{shell:?}: no section of Settings");
        s.click("Plugins");
        assert_eq!(rows(&s, RUNNERS).iter().map(|row| row.name.to_string()).collect::<Vec<_>>(), ["Proton"]);
        assert!(row(&s, "run:proton").on);
        s.click_further_down("Proton. Runs apps and games made for Windows on this computer");
        assert_eq!((s.store().get_plugins_view(), s.store().get_plugin().id.as_str()), (2, "run:proton"));
        assert_eq!(s.store().get_plugin_site(), "https://github.com/ValveSoftware/Proton");
        assert!(s.has("What it is sent") && !s.has("How safe is it?"), "{shell:?}");
        s.click_further_down("GE-Proton");
        assert_eq!(s.store().get_windows_proton(), 1, "{shell:?}");
        let kept = std::fs::read_to_string(crumpet_fetch_install::winrun::general_choices(&s.dirs)).unwrap();
        assert!(kept.contains("export PROTONPATH=GE-Proton"), "{kept}");
        s.click_further_down("Proton-CachyOS");
        assert!(s.store().get_windows_proton() == 2 && crumpet_fetch_install::protons::is_chosen(&s.dirs), "{shell:?}");
        // How far its download is, is said under the choice for as long as it lasts.
        assert!(!s.has("Downloading Proton-CachyOS  ·  40%"));
        s.store().set_proton_step("Downloading Proton-CachyOS  ·  40%".into());
        assert!(s.has("Downloading Proton-CachyOS  ·  40%"), "{shell:?}");
        s.store().set_proton_step("".into());
        // What a switch needs is put in by the switch: nobody is told to install it.
        for (switch, here) in [
            ("Use GameMode", s.store().get_gamemode_here()),
            ("Show performance figures", s.store().get_mangohud_here()),
        ] {
            assert!(!here && s.has(switch), "{shell:?}: {switch}");
        }
        assert!(s.has("Asks the system for its full speed while a Windows app runs. Turning this on installs it."));
        // Off, with no Windows app here, there is nothing to choose of it.
        // (And a Proton-CachyOS on its way is let go of, though it stays the choice.)
        s.store().invoke_set_windows_proton(2);
        s.store().set_proton_step("Downloading Proton-CachyOS".into());
        s.app.switch_plugin(&s.ui, "run:proton", false);
        assert!(s.saved().settings.hide_windows_apps && !row(&s, "run:proton").on);
        assert!(!s.has("GE-Proton") && s.has("Use Proton"), "{shell:?}");
        assert_eq!((s.store().get_proton_step().as_str(), s.store().get_windows_proton()), ("", 2), "{shell:?}");
    }
    let s = start("windows-x64", Shell::Desktop);
    s.click("Plugins");
    assert!(s.store().get_plugin_groups().iter().all(|group| group.title != RUNNERS), "none on Windows itself");
}

/// On a TV the same are rows of Plugins, which come and go with the switch above them.
#[test]
fn a_tv_has_proton_and_its_choices_in_plugins() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;
    let tv = start_with("linux-tv+windows", Shell::Tv, Some(seed));
    tv.tv_tab("Settings");
    assert!(!tv.has(OFFER) && !tv.has("Windows apps"));
    // Family is reached along the sections: none is offered that leads nowhere.
    tv.press(Key::LeftArrow);
    for _ in 0..4 {
        tv.press(Key::DownArrow);
    }
    tv.press(Key::RightArrow);
    assert!(tv.tv_on("Family mode: nothing for adults is shown anywhere"), "{:?}", tv.focused());

    let tv = start_with("linux-tv+windows", Shell::Tv, Some(seed));
    tv.tv_tab("Plugins");
    tv.press(Key::DownArrow);
    tv.tv_down_to(OFFER);
    tv.press(Key::DownArrow);
    assert!(tv.tv_on("Proton version for Windows apps"), "{:?}", tv.focused());
    tv.press(Key::Return);
    assert_eq!(tv.store().get_windows_proton(), 1);
    tv.press(Key::Return);
    assert_eq!(tv.store().get_windows_proton(), 2);
    // (The words beside the list are the highlighted row's.)
    tv.store().set_proton_step("Downloading Proton-CachyOS  ·  40%".into());
    settle();
    assert!(tv.has("Downloading Proton-CachyOS  ·  40%"));
    tv.store().set_proton_step("".into());
    tv.press(Key::Return);
    assert_eq!(tv.store().get_windows_proton(), 0);
    // Switched off from a phone, say, while the remote is further down: it stays there.
    tv.tv_down_to("Plugins other people share");
    let before = tv.focused();
    tv.app.switch_plugin(&tv.ui, "run:proton", false);
    settle();
    assert!(!tv.has("Proton version for Windows apps"));
    assert_eq!(tv.focused(), before, "the remote stays on its row");
    tv.app.switch_plugin(&tv.ui, "run:proton", true);
    settle();
    assert_eq!(tv.focused(), before, "and as they come back");
    // Up from there is the switch again, and OK works it.
    for _ in 0..40 {
        if tv.tv_on(OFFER) {
            break;
        }
        tv.press(Key::UpArrow);
    }
    tv.press(Key::Return);
    assert!(tv.saved().settings.hide_windows_apps && tv.tv_on(OFFER));
}

/// Switching Proton off only stops offering more: the Windows apps here still run, so what
/// is chosen for them stays within reach.
#[test]
fn windows_apps_already_here_keep_their_choices_with_proton_off() {
    let seed = r#"{"settings":{"welcomed":true,"reduce_motion":true,"hide_windows_apps":true},"library":[{
      "id":"github:winspect/winspect","name":"Winspect","author":"winspect","summary":"","version":"v0.77",
      "label":"Installer (.exe)","file":"WinspectSetup-0.77-x64.exe","store_managed":true,"installed_at":1700000000,
      "path":"{root}/Applications/Windows/github.com-winspect-winspect/run"}]}"#;
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start_with("linux-x64-arch+windows", shell, Some(seed));
        tall(&s);
        s.click("Plugins");
        assert!(!row(&s, "run:proton").on);
        s.click_further_down("Proton. Runs apps and games made for Windows on this computer");
        assert!(s.has("GE-Proton") && s.has("Your Windows apps"), "{shell:?}");
    }
    let tv = start_with("linux-tv+windows", Shell::Tv, Some(seed));
    tv.tv_tab("Plugins");
    tv.press(Key::DownArrow);
    tv.tv_down_to(OFFER);
    tv.press(Key::DownArrow);
    assert!(tv.tv_on("Proton version for Windows apps"), "{:?}", tv.focused());
}

/// What is switched on and off is one choice for the device, not one for each Crumpet app:
/// what another app switches is so here at once, and a change made here does not undo it.
#[test]
fn switches_are_shared_with_other_crumpet_apps() {
    use crumpet_fetch::switches::Switches;
    let s = start("linux-x64-arch+windows+android", Shell::Desktop);
    tall(&s);
    let file = s.dirs.config.join("demo-switches.json");
    assert!(!file.exists(), "nothing chosen yet");
    s.click("Plugins");
    let mut theirs = Switches::default();
    let mut was = theirs.clone();
    theirs.set_source(crumpet_fetch::model::SourceKind::Flathub, false);
    theirs.set_asks("wikipedia", false);
    theirs.windows_apps = false;
    theirs.save_beside(&file, &mut was).unwrap();
    s.app.look_at_library(&s.ui);
    for id in ["flathub", "info:wikipedia", "run:proton"] {
        assert!(!row(&s, id).on, "{id}");
    }
    assert!(!s.store().get_windows_apps());
    // A switch worked here, with theirs changed meanwhile: both hold, and this page says so.
    theirs.set_asks("wikipedia", true);
    theirs.android_apps = !theirs.android_apps;
    theirs.save_beside(&file, &mut was).unwrap();
    s.click("Use ProtonDB");
    s.app.look_at_library(&s.ui);
    // (What follows from it, and not only the switch.)
    assert_eq!(s.store().get_android_apps(), theirs.android_apps);
    assert!(row(&s, "info:wikipedia").on && !row(&s, "info:protondb").on && !row(&s, "flathub").on);
    assert!(theirs.take_in(&file, &mut was));
    assert!(theirs.asks("wikipedia") && !theirs.asks("protondb") && !theirs.windows_apps);
}

/// The first start after an older Crumpet Market, with no shared file yet: what another app
/// switches back on then is on here too, and stays so when something is saved here.
#[test]
fn what_another_app_switches_back_on_before_the_first_save_stays_on() {
    use crumpet_fetch::switches::Switches;
    let seed = r#"{"settings":{"welcomed":true,"disabled_sources":["flathub"]}}"#;
    let s = start_with("linux-x64-arch", Shell::Desktop, Some(seed));
    tall(&s);
    s.click("Plugins");
    assert!(!row(&s, "flathub").on);
    let file = s.dirs.config.join("demo-switches.json");
    std::fs::write(&file, serde_json::to_string(&Switches::default()).unwrap()).unwrap();
    s.app.look_at_library(&s.ui);
    assert!(row(&s, "flathub").on);
    s.click("Use ProtonDB");
    let shared = Switches::read(&file).unwrap();
    assert!(shared.sources_off.is_empty() && !shared.asks("protondb"));
}

/// The source of apps from their makers' own websites is called Direct, wherever it is named.
#[test]
fn apps_from_their_makers_websites_are_named_direct() {
    let s = start("linux-x64-arch", Shell::Desktop);
    s.click("Plugins");
    assert_eq!(row(&s, "recipe").name, "Direct");
    assert_eq!(row(&s, "recipe").about, "Apps fetched from the websites of those who make them");
}
