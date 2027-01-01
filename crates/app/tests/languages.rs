//! Crumpet Market in other languages: every language says everything, with the same things
//! filled in, and the interface follows the one that is chosen.
//!
//! One test, in a file of its own: the language is one setting for the whole program.

use crumpet_fetch::Platform;
use crumpet_fetch_install::install::Dirs;
use crumpet_market::{build, i18n, Air, Options, Shell, Store};
use i_slint_backend_testing::{ElementHandle, ElementRoot};
use slint::platform::PointerEventButton;
use slint::private_unstable_api::re_exports::AccessibleRole;
use slint::{ComponentHandle, Model};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("i18n")
}

fn read(name: &str) -> serde_json::Value {
    let path = folder().join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A language's translations: Crumpet Market's own, and Crumpet Kit's of what is shared.
fn spoken(code: &str) -> serde_json::Value {
    let mut all: serde_json::Value = serde_json::from_str(crumpet_kit::i18n::shared_words(code)).unwrap();
    let own = read(code);
    all.as_object_mut().unwrap().extend(own.as_object().unwrap().clone());
    all
}

/// How many things are filled in, and whether a number is.
fn gaps(text: &str) -> (usize, bool) {
    let names: Vec<&str> =
        text.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(name, _)| name).collect();
    (names.iter().filter(|name| **name != "n").count(), names.contains(&"n"))
}

fn forms(code: &str) -> usize {
    match code {
        "zh" | "ja" | "ko" => 1,
        "ru" => 3,
        "ar" => 6,
        _ => 2,
    }
}

/// German speaks to the person one way throughout, as "du": "Sie" in one sentence and
/// "du" in the next reads as two apps stitched together. A capital "Sie" or "Ihr"
/// after the start of a sentence can only be the formal "you" ("they" and "its" are
/// written small there).
#[test]
fn german_says_du_throughout() {
    let formal = ["Sie", "Ihr", "Ihre", "Ihren", "Ihrem", "Ihrer", "Ihres", "Ihnen"];
    let mut found = Vec::new();
    let german = spoken("de");
    for (english, said) in german.as_object().unwrap() {
        let forms: Vec<&str> = match said {
            serde_json::Value::Array(forms) => forms.iter().filter_map(|f| f.as_str()).collect(),
            other => other.as_str().into_iter().collect(),
        };
        for text in forms {
            for sentence in text.split(['.', '!', '?', ':', '–']) {
                let words = sentence.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphabetic()));
                if words.skip(1).any(|word| formal.contains(&word)) || sentence.contains("Ihnen") {
                    found.push(format!("{english:?} => {text:?}"));
                    break;
                }
            }
        }
    }
    assert!(found.is_empty(), "German says Sie here:\n{}", found.join("\n"));
}

#[test]
fn every_language_says_everything_and_the_interface_follows_the_one_chosen() {
    // ---- the translations themselves ----
    let english = read("en");
    let list = |name: &str| -> Vec<String> {
        english[name].as_array().unwrap().iter().map(|text| text.as_str().unwrap().to_string()).collect()
    };
    let plain: Vec<String> = list("interface").into_iter().chain(list("messages")).collect();
    let counted: Vec<String> =
        english["counted"].as_array().unwrap().iter().map(|pair| pair[0].as_str().unwrap().to_string()).collect();
    assert!(plain.len() > 900 && counted.len() >= 9, "the English was gathered");

    let codes: Vec<&str> = i18n::languages().into_iter().map(|(code, _)| code).filter(|code| *code != "en").collect();
    assert_eq!(codes, ["es", "fr", "de", "pt", "it", "ru", "zh", "ja", "ko", "hi", "ar"]);
    let mut library = BTreeMap::new();
    for code in &codes {
        let translated = spoken(code);
        let mut same = 0;
        for text in &plain {
            let said = translated[text].as_str().unwrap_or_else(|| panic!("{code}: no translation of {text:?}"));
            assert!(!said.trim().is_empty() || text.trim().is_empty(), "{code}: {text:?} is translated as nothing");
            assert_eq!(gaps(said), gaps(text), "{code}: {text:?} became {said:?}");
            same += usize::from(said == text);
        }
        // Names of things stay as they are; sentences do not.
        assert!(same * 10 < plain.len(), "{code}: {same} of {} are still in English", plain.len());
        for text in &counted {
            let said = translated[text].as_array().unwrap_or_else(|| panic!("{code}: no forms of {text:?}"));
            assert_eq!(said.len(), forms(code), "{code}: {text:?}");
            for form in said {
                assert!(form.as_str().unwrap().contains("{n}"), "{code}: {text:?} lost its number");
            }
        }
        library.insert(*code, translated["Library"].as_str().unwrap().to_string());
        // What Slint reads was written from the same file.
        let po = std::fs::read_to_string(folder().join("po").join(code).join("LC_MESSAGES").join("crumpet-market.po"))
            .unwrap();
        assert!(po.matches("\nmsgid ").count() > 350, "{code}: scripts/i18n.py has not been run");
    }

    // ---- what the code puts on screen ----
    i18n::set_language("fr");
    let in_library = read("fr")["{} is in your library"].as_str().unwrap().replace("{}", "Plex HTPC");
    assert_eq!(i18n::tr("Plex HTPC is in your library"), in_library, "a filled-in message, by its pattern");
    assert_ne!(i18n::tr("Up to date"), "Up to date");
    assert_eq!(i18n::tr("Plex HTPC"), "Plex HTPC", "a name stays a name");
    assert_eq!(
        i18n::trn("{n} update", "{n} updates", 1),
        read("fr")["{n} update"][0].as_str().unwrap().replace("{n}", "1")
    );
    assert_eq!(
        i18n::trn("{n} update", "{n} updates", 5),
        read("fr")["{n} update"][1].as_str().unwrap().replace("{n}", "5")
    );

    // ---- texts with another text inside them ----
    // Nothing of these may stay in English: a word filled in is a word as well.
    i18n::set_language("de");
    assert_eq!(i18n::tr("Direct"), "Direkt", "the source of apps from their makers' own websites");
    for (english, german) in [
        ("installed 3 days ago", "installiert vor 3 Tagen"),
        ("installed today", "installiert heute"),
        (
            "Built for a processor that Android rarely runs on",
            "Für einen Prozessor gebaut, den Android-Geräte selten haben",
        ),
        (
            "Architecture not stated; such files are normally x86-64",
            "Architektur nicht angegeben; solche Dateien sind meist für x86-64",
        ),
        ("winget has no package called “Orbit”.", "winget hat kein Paket namens „Orbit“."),
    ] {
        assert_eq!(i18n::tr(english), german);
    }
    // An app may be called what a word is called: its name stays its name.
    assert!(i18n::tr("Today is in your library").contains("Today"), "an app called Today");
    i18n::set_language("en");
    assert_eq!(i18n::tr("Plex HTPC is in your library"), "Plex HTPC is in your library");
    assert_eq!(i18n::trn("{n} update", "{n} updates", 5), "5 updates");

    // ---- the interface ----
    i_slint_backend_testing::init_no_event_loop();
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("bilby-languages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = Dirs {
        downloads: root.join("downloads"),
        applications: root.join("Applications"),
        menu: root.join("menu"),
        flatpak: root.join("flatpak-program"),
        elevate: root.join("elevate-program"),
        terminal: None,
        flatpak_roots: vec![root.join("flatpak")],
        programs: Vec::new(),
        cache: root.join("cache"),
        config: root.join("config"),
        desktop: None,
    };
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    let state = dirs.config.join("market").join("demo-settings.json");
    std::fs::write(&state, r#"{"settings":{"welcomed":true}}"#).unwrap();
    let start = |language: Option<&str>| {
        let options = Options {
            demo: true,
            inline: true,
            platform: Platform::preset("linux-x64-debian"),
            shell: Some(Shell::Desktop),
            dirs: Some(dirs.clone()),
            opener: Some(Arc::new(|_| Ok(()))),
            language: language.map(str::to_string),
            ..Default::default()
        };
        let (ui, app) = build(&options).unwrap();
        ui.window().set_size(slint::LogicalSize::new(1280.0, 2400.0));
        ui.show().unwrap();
        (ui, app)
    };
    let shows = |ui: &crumpet_market::AppWindow, label: &str| {
        ElementHandle::find_by_accessible_label(ui, label).next().is_some()
    };

    // A preview of another device with nothing chosen is in English.
    let (ui, _app) = start(None);
    assert!(shows(&ui, "Library") && i18n::language() == "en");
    let store = ui.global::<Store>();
    let choices: Vec<String> = store.get_languages().iter().map(|choice| choice.label.to_string()).collect();
    assert_eq!(choices.len(), 13, "the system's own, and twelve by name: {choices:?}");
    assert!(
        choices[0].starts_with("System")
            && choices.contains(&"Français".to_string())
            && choices.contains(&"日本語 · Japanese".to_string())
    );

    // Chosen in Settings: the interface changes at once, and so does what the code says.
    let press = |role: AccessibleRole, label: &str| {
        let found = ui.root_element().query_descendants().match_accessible_role(role).find_all();
        let element = found.iter().find(|e| e.accessible_label().as_deref() == Some(label));
        element.unwrap_or_else(|| panic!("no {label}")).mock_single_click(PointerEventButton::Left);
        // Until the list that drops down has come to rest.
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    };
    store.set_page(3);
    store.set_settings_section(0);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    press(AccessibleRole::Combobox, "Language");
    press(AccessibleRole::ListItem, "Deutsch");
    assert_eq!(i18n::language(), "de");
    // The field says so, and can still be found by who cannot read German.
    let fields = ui.root_element().query_descendants().match_accessible_role(AccessibleRole::Combobox).find_all();
    let field = fields.iter().find(|e| e.accessible_label().unwrap().contains("Language")).expect("still found");
    assert_eq!(field.accessible_value().unwrap(), "Deutsch");
    // The browsers to choose from are said in the new language as well.
    #[cfg(target_os = "linux")]
    assert_ne!(store.get_browsers().row_data(0).unwrap().name, "Your system's browser");
    assert!(shows(&ui, &library["de"]) && !shows(&ui, "Library"), "the sidebar is in German");
    assert_ne!(store.get_system_headline(), "Not checked yet");
    assert!(store.get_languages().iter().any(|choice| choice.id == "de" && choice.on));
    // Only one language's answers are kept, so today's picks were asked about again.
    assert!(store.get_pick_looks().iter().any(|look| !look.about.is_empty()), "asked again");
    assert!(std::fs::read_to_string(&state).unwrap().contains(r#""language": "de""#), "and it is kept");
    drop(ui);

    // The next start is in German without being told; one run can be told otherwise.
    let (ui, _app) = start(None);
    assert!(shows(&ui, &library["de"]));
    drop(ui);
    let (ui, _app) = start(Some("ja"));
    assert!(shows(&ui, &library["ja"]));
    // (With the tab of radio and podcasts open: the shows put first are of the language.)
    let podcast = |title: &str| ui.global::<Air>().get_shows().iter().any(|show| show.name == title);
    ui.global::<Store>().invoke_show_home_tab(4);
    assert!(podcast("朝の一杯") && !podcast("The Long Kettle"));
    // Back to the system's own, which for a preview is English.
    ui.global::<Store>().invoke_set_language("".into());
    assert!(shows(&ui, "Library") && i18n::language() == "en");
    assert!(podcast("The Long Kettle") && !podcast("朝の一杯"), "the English ones, without opening the tab again");
    // A remote steps through them in order.
    ui.global::<Store>().invoke_next_language();
    assert_eq!(i18n::language(), "en", "after the system's own comes English by name");
    ui.global::<Store>().invoke_next_language();
    assert_eq!(i18n::language(), "es");
    assert!(shows(&ui, &library["es"]));
    drop(ui);

    // On a phone, with the longest words there are: a row of Settings that did not fit
    // made the whole page wider than the screen, and the second button of an app's page
    // was pushed off it.
    std::fs::write(
        &state,
        r#"{"settings":{"welcomed":true},"library":[{"id":"github:tidewave/tidewave","name":"Tidewave",
            "version":"v3.3.0","label":"APK · arm64","installed_at":1794000000}]}"#,
    )
    .unwrap();
    for code in ["de", "ru", "fr", "es", "hi", "ar"] {
        let options = Options {
            demo: true,
            inline: true,
            platform: Platform::preset("android-arm64"),
            shell: Some(Shell::Mobile),
            dirs: Some(dirs.clone()),
            opener: Some(Arc::new(|_| Ok(()))),
            language: Some(code.to_string()),
            ..Default::default()
        };
        let (ui, app) = build(&options).unwrap();
        ui.window().set_size(slint::LogicalSize::new(360.0, 740.0));
        ui.show().unwrap();
        app.check_updates(&ui, true);
        let store = ui.global::<Store>();
        let inside = |what: &str, role: AccessibleRole| {
            for element in ui.root_element().query_descendants().match_accessible_role(role).find_all() {
                let right = element.absolute_position().x + element.size().width;
                let label = element.accessible_label().unwrap_or_default();
                assert!(right <= 360.5, "{code}, {what}: “{label}” ends at {right}, of 360");
            }
        };
        if code == "ar" {
            // An update's two versions stay from left to right within the Arabic.
            let installed = store.get_library();
            let said: Vec<String> = installed.iter().map(|row| row.card.version.to_string()).collect();
            assert!(said.iter().any(|v| v.starts_with("\u{2066}v3.3.0 → ") && v.ends_with('\u{2069}')), "{said:?}");
        }
        store.set_page(3);
        for section in 0..=8 {
            store.set_settings_section(section);
            // (The row of sections and that of languages go sideways; no switch does.)
            inside(&format!("section {section} of Settings"), AccessibleRole::Switch);
        }
        app.open(&ui, "github:tidewave/tidewave");
        for wanted in ["Update", "Open", "Uninstall"] {
            for element in ElementHandle::find_by_accessible_label(&ui, &i18n::tr(wanted)) {
                let right = element.absolute_position().x + element.size().width;
                assert!(right <= 360.5, "{code}: {wanted} ends at {right}, of 360");
            }
        }
    }
    // On a TV and a handheld every entry of the top bar is on the screen, with larger text
    // chosen on the TV's home screen too.
    for (code, _) in i18n::languages() {
        for (width, text_size) in [(1920.0, 1.0), (1280.0, 1.0), (1920.0, 1.3), (1280.0, 1.3)] {
            let options = Options {
                demo: true,
                inline: true,
                platform: Platform::preset("linux-tv"),
                shell: Some(Shell::Tv),
                dirs: Some(dirs.clone()),
                opener: Some(Arc::new(|_| Ok(()))),
                language: Some(code.to_string()),
                text_size: Some(text_size),
                ..Default::default()
            };
            let (ui, app) = build(&options).unwrap();
            let height = if width > 1300.0 { 1080.0 } else { 800.0 };
            ui.window().set_size(slint::LogicalSize::new(width, height));
            ui.show().unwrap();
            app.check_updates(&ui, true);
            let tabs: Vec<(String, f32)> = ui
                .root_element()
                .query_descendants()
                .match_accessible_role(AccessibleRole::Tab)
                .find_all()
                .iter()
                .map(|tab| {
                    (tab.accessible_label().unwrap_or_default().into(), tab.absolute_position().x + tab.size().width)
                })
                .collect();
            assert_eq!(tabs.len(), 7, "{code}: {tabs:?}");
            // (As far from the edge as everything else: some TVs do not show the outermost part.)
            let edge = width - 48.0 * height / 540.0 * text_size + 0.5;
            for (label, right) in tabs {
                assert!(right <= edge, "{code}, text ×{text_size}: “{label}” ends at {right}, past {edge}");
            }
        }
    }
    // In Japanese the colon is a wide one, with no space: what stands before it is
    // still the title of a line about how safe an app is.
    let (ui, app) = start(Some("ja"));
    app.open(&ui, "github:tidewave/tidewave");
    let titles: Vec<String> = ui.global::<Store>().get_glance().iter().map(|row| row.title.to_string()).collect();
    assert!(!titles.is_empty() && !titles.iter().any(|title| title.contains('：')), "{titles:?}");
    let _ = std::fs::remove_dir_all(&root);
}
