//! Crumpet Market in German, page by page: nothing on screen is left in English that has a
//! German translation, and nothing the code says goes untranslated. Its own test
//! program, since the language in use is one for the whole program.

use crumpet_fetch::Platform;
use crumpet_fetch_install::install::Dirs;
use crumpet_market::{build, i18n, Options, Shell, Store};
use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::{ComponentHandle, Model};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn read(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("i18n/{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn every_page_is_in_german() {
    i_slint_backend_testing::init_no_event_loop();
    // The demo's downloads take no time here.
    crumpet_fetch::demo::DOWNLOAD_STEP_MS.store(0, std::sync::atomic::Ordering::Relaxed);
    let en = read("en");
    let mut english: BTreeSet<String> = BTreeSet::new();
    for list in ["interface", "messages"] {
        english.extend(en[list].as_array().unwrap().iter().filter_map(|text| text.as_str().map(str::to_string)));
    }
    let de: BTreeMap<String, serde_json::Value> = serde_json::from_value(read("de")).unwrap();
    let german = |text: &str| de.get(text).and_then(|said| said.as_str()).filter(|said| *said != text).is_some();
    // What reads the same in both is German already ("Download", for "download");
    // and a language's own name stays its own.
    let said_in_german: BTreeSet<&str> = de.values().filter_map(|said| said.as_str()).collect();
    let own_names: BTreeSet<&str> = i18n::languages().into_iter().map(|(_, name)| name).collect();

    let root = std::env::temp_dir().join(format!("bilby-german-{}", std::process::id()));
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
    std::fs::create_dir_all(dirs.config.join("store")).unwrap();
    let settings = r#"{"settings":{"welcomed":true}}"#;
    std::fs::write(dirs.config.join("store").join("demo-settings.json"), settings).unwrap();
    let options = Options {
        demo: true,
        inline: true,
        platform: Platform::preset("linux-x64-arch"),
        shell: Some(Shell::Desktop),
        dirs: Some(dirs.clone()),
        opener: Some(Arc::new(|_| Ok(()))),
        language: Some("de".to_string()),
        ..Default::default()
    };
    let (ui, app) = build(&options).unwrap();
    ui.window().set_size(slint::LogicalSize::new(1280.0, 4000.0));
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.invoke_save_server("https://server.example.com".into());

    // What is drawn, wherever it is in English with German to be had, and where.
    let mut left: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut look = |page: &str| {
        for element in ElementQuery::from_root(&ui).match_descendants().find_all() {
            if let Some(label) = element.accessible_label() {
                let label = label.to_string();
                let fine = said_in_german.contains(label.as_str()) || own_names.contains(label.as_str());
                if english.contains(&label) && german(&label) && !fine {
                    let what = format!(
                        "{page}: {}#{}",
                        element.type_name().unwrap_or_default(),
                        element.id().unwrap_or_default()
                    );
                    left.entry(label).or_default().insert(what);
                }
            }
        }
    };
    look("home");
    store.invoke_search("tide".into());
    look("search");
    app.open(&ui, "github:tidewave/tidewave");
    look("app page");
    app.close_details(&ui);
    // An app whose reviews are in English: each says so, and can be translated. The
    // first time that needs a language pack, and the person is asked before one is
    // fetched; a no fetches nothing and leaves the review as it was written.
    app.load_ratings(&ui);
    app.open(&ui, "flathub:io.quillpad.Quillpad");
    look("app page with reviews");
    {
        use slint::Model;
        let reviews = store.get_reviews();
        assert!(
            reviews.row_count() > 0,
            "the demo app has reviews (page: {:?}, rating {:?}, error {:?})",
            store.get_app().name,
            store.get_app().rating,
            store.get_details_error()
        );
        let first = reviews.row_data(0).unwrap();
        assert!(first.translatable && !first.translated, "an English review, read in German");
        assert!(first.meta.contains("English"), "{}", first.meta);
        let written = first.text.to_string();
        store.invoke_translate_review(0);
        assert_eq!(store.get_gate(), 1);
        assert_eq!(store.get_gate_title(), "Ein Sprachpaket herunterladen?");
        look("the question before a language pack");
        store.invoke_gate_answer(false);
        assert_eq!(store.get_gate(), 0);
        let after = store.get_reviews().row_data(0).unwrap();
        assert!(!after.translated && after.text == written.as_str());
        assert_eq!(store.get_language_packs(), "", "nothing was fetched");
        assert!(!dirs.config.join("language-packs").exists());
    }
    app.close_details(&ui);
    // Who streams a game is said in words of Crumpet Kit's, drawn by its parts.
    app.open(&ui, "steam:4100010");
    let named = |label: &str| ElementHandle::find_by_accessible_label(&ui, label).next();
    named("Live").expect("somebody streams it").invoke_accessible_default_action();
    look("who streams a game");
    assert!(named("Jetzt live auf Twitch und Kick").is_some(), "Crumpet Kit's words are in German too");
    let first = named("Lantern Lena auf Twitch ansehen").expect("and what a screen reader is told");
    assert!(first.accessible_description().unwrap().starts_with("Twitch  ·  1.2k Zuschauer. First"));
    // Its makers' videos likewise, and what is asked before the first.
    named("Videos").expect("they have a channel").invoke_accessible_default_action();
    look("before the first videos");
    assert!(named("Nutzungsbedingungen von YouTube").is_some());
    named("Zustimmen und Videos zeigen").expect("to agree").invoke_accessible_default_action();
    look("the makers' videos");
    assert!(named("Vom Kanal Tarn Studio. Jedes öffnet sich auf YouTube.").is_some());
    let first = named("The team plays the new trail, with your questions auf YouTube ansehen").expect("live now");
    assert!(first.accessible_description().unwrap().starts_with("860 Zuschauer"));
    app.close_details(&ui);
    store.set_page(2);
    look("library");
    store.set_page(3);
    for section in 0..9 {
        store.set_settings_section(section);
        look(&format!("settings {section}"));
    }
    store.set_page(4);
    look("this device");
    let _ = std::fs::remove_dir_all(&root);

    // A TV's keyboard has German's own letters, over the others, and begins on the q.
    store.invoke_osk_open();
    let keys: Vec<String> = store.get_osk_keys().iter().map(|key| key.label.to_string()).collect();
    assert_eq!(keys[..5].concat(), "äöüßq");
    assert_eq!((store.get_osk_at(), store.get_osk_rows()), (4, 5));
    store.invoke_osk_tap(1);
    assert_eq!(store.get_query(), "ö");

    // What the code asked to have translated and could not: not names and figures
    // (a number, one word, words that all begin with a capital, text already in
    // German), but anything that reads as English.
    let said: Vec<String> = i18n::missed()
        .into_iter()
        .filter(|text| !text.chars().any(|c| c.is_ascii_digit()) && text.contains(' '))
        // A list of names ("pacman, Flatpak").
        .filter(|text| !text.split(", ").all(|part| !part.contains(' ')))
        .filter(|text| !said_in_german.contains(text.as_str()))
        .filter(|text| text.split_whitespace().any(|word| word.starts_with(|c: char| c.is_lowercase())))
        .collect();
    assert!(
        left.is_empty() && said.is_empty(),
        "left in English on screen: {left:#?}\nsaid by the code without a translation: {said:#?}"
    );
}
