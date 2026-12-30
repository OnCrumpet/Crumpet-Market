//! AI models: their page says how one fits this device, and one press puts it in the app
//! that runs it, that app included. A model is put in place on Linux alone here: elsewhere
//! Jan is looked for where the system has its programs, and not in the test's own folders.

use super::*;
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;

const SMALL: &str = "hf:heronmark/Heron-1.2B-Instruct-GGUF";
const LARGE: &str = "hf:heronmark/Heron-8B-Instruct-GGUF";
#[cfg(target_os = "linux")]
const OWN_TERMS: &str = "hf:heronmark/Heron-3B-Instruct-GGUF";
const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];

fn known_of(s: &Session) -> Vec<(String, String)> {
    s.store().get_glance_all().iter().map(|c| (c.title.to_string(), c.note.to_string())).collect()
}

/// What installs a package: it puts a Jan of the test's own in place.
#[cfg(target_os = "linux")]
fn a_package_brings_jan(s: &Session) {
    let jan = s.dirs.programs[0].join("Jan-Desktop");
    let folder = &s.dirs.programs[0];
    let script = format!("#!/bin/sh\nmkdir -p '{}'\nprintf '#!/bin/sh\\n' > '{}'\n", folder.display(), jan.display());
    std::fs::write(&s.dirs.elevate, script).unwrap();
    std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(target_os = "linux")]
fn models_of(s: &Session) -> std::path::PathBuf {
    s.dirs.menu.parent().unwrap().join("Jan/data/llamacpp/models/heronmark")
}

/// The models in the test's Jan.
#[cfg(target_os = "linux")]
fn in_jan(s: &Session) -> Vec<String> {
    let Ok(folders) = std::fs::read_dir(models_of(s)) else { return Vec::new() };
    folders
        .flatten()
        .filter(|f| f.path().join("model.yml").is_file())
        .map(|f| f.file_name().into_string().unwrap())
        .collect()
}

/// How it fits this device, in numbers; and that a large one is slow without a graphics
/// card. Nothing is said to be "maintained": a model is trained once.
#[test]
fn a_models_page_says_how_it_fits_this_device() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+16-gb", shell);
        s.app.open(&s.ui, LARGE);
        let known = known_of(&s);
        let has = |title: &str, note: &str| known.contains(&(title.into(), note.into()));
        assert!(has("Fits this device", "Takes about 7 of its 16 GB of memory"), "{shell:?}: {known:?}");
        assert!(has("Answers slowly here", "A smaller model is quicker"), "{shell:?}: {known:?}");
        assert!(has("Needs Jan", "This installs it first"), "{shell:?}: {known:?}");
        assert!(!known.iter().any(|(title, _)| title.contains("maintained")), "{shell:?}: {known:?}");
        // A small one is quick enough on any processor.
        s.app.open(&s.ui, SMALL);
        let known = known_of(&s);
        assert!(known.iter().any(|(title, _)| title == "Fits this device"), "{shell:?}: {known:?}");
        assert!(!known.iter().any(|(title, _)| title == "Answers slowly here"), "{shell:?}: {known:?}");
        // And nothing of the kind is said of an app.
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(!known_of(&s).iter().any(|(title, _)| title == "Fits this device"), "{shell:?}");
    }
}

/// One too large for the device has no Install button, and says what it needs.
#[test]
fn a_model_too_large_for_the_device_says_what_it_needs() {
    let s = start("linux-x64-debian+4-gb", Shell::Desktop);
    s.app.open(&s.ui, LARGE);
    assert_eq!(s.store().get_options().row_count(), 0);
    let said = s.store().get_unavailable();
    assert!(said.contains("GB of memory"), "{said}");
}

/// On Android another app fetches the file: nothing here says that it was checked.
#[test]
fn on_a_phone_the_model_is_got_in_pocketpal() {
    let s = start("android-arm64+8-gb", Shell::Mobile);
    s.app.open(&s.ui, SMALL);
    assert_eq!(s.store().get_options().row_data(0).unwrap().verb, "Get it in PocketPal AI");
    let known = known_of(&s);
    assert!(known.iter().any(|(title, _)| title == "Fits this device"), "{known:?}");
    assert!(!known.iter().any(|(title, _)| title == "Download checked"), "{known:?}");
}

/// One press puts Jan in, and then the model in Jan; removed, it is gone from there.
#[test]
#[cfg(target_os = "linux")]
fn one_press_installs_jan_and_then_the_model() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+16-gb", shell);
        s.app.stand_in("Jan", "apt:pinecone");
        a_package_brings_jan(&s);
        s.app.open(&s.ui, SMALL);
        assert_eq!(in_jan(&s), Vec::<String>::new());
        s.store().invoke_install(0);
        assert_eq!(s.store().get_install_problem().summary, "", "{shell:?}");
        assert_eq!(in_jan(&s).len(), 1, "{shell:?}: {}", s.store().get_install_message());
        assert_eq!(s.store().get_app().id, SMALL, "{shell:?}: the page stays");
        let saved = s.saved();
        assert!(saved.shared.library.iter().any(|app| app.id.eq_ignore_ascii_case(SMALL)), "{shell:?}");
        assert!(s.store().get_can_open(), "{shell:?}: Jan opens it");

        // One that would not go (Windows keeps a file that is open: here a folder in its
        // place) stays in the library, and that is said.
        let own = models_of(&s).join(&in_jan(&s)[0]).join("model.gguf");
        let aside = own.with_file_name("aside");
        std::fs::rename(&own, &aside).unwrap();
        std::fs::create_dir(&own).unwrap();
        s.store().invoke_remove_from_library(SMALL.into());
        assert!(s.store().get_toast().contains("could not be removed"), "{shell:?}: {}", s.store().get_toast());
        assert_eq!(s.saved().shared.library.len(), 1, "{shell:?}");
        std::fs::remove_dir(&own).unwrap();
        std::fs::rename(&aside, &own).unwrap();
        s.store().invoke_remove_from_library(SMALL.into());
        assert_eq!(in_jan(&s), Vec::<String>::new(), "{shell:?}");
        assert!(s.saved().shared.library.is_empty() && !s.store().get_can_open(), "{shell:?}");
        assert!(s.store().get_toast().contains("uninstalled"), "{shell:?}: {}", s.store().get_toast());
    }
}

/// Jan may have been updated since Crumpet Market started: how old the one is that is here is
/// read again as a model's page opens.
#[test]
#[cfg(target_os = "linux")]
fn an_older_jan_is_told_from_the_one_it_was_updated_to() {
    let s = start("linux-x64-debian+16-gb", Shell::Desktop);
    std::fs::create_dir_all(&s.dirs.programs[0]).unwrap();
    let jan = s.dirs.programs[0].join("Jan-Desktop");
    std::fs::write(&jan, "").unwrap();
    // (The demo's models were made on 14 June 2026.)
    let made = |secs| {
        let day = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        std::fs::File::options().write(true).open(&jan).unwrap().set_modified(day).unwrap();
        s.app.open(&s.ui, SMALL);
    };
    made(1_780_000_000); // 28 May
    assert_eq!(s.store().get_options().row_count(), 0);
    let hidden: Vec<_> = s.store().get_hidden().iter().map(|row| row.reason.to_string()).collect();
    assert!(!hidden.is_empty() && hidden.iter().all(|reason| reason.contains("newer than Jan")), "{hidden:?}");
    made(1_790_000_000); // 21 September
    assert!(s.store().get_options().row_count() > 0, "{}", s.store().get_unavailable());
}

/// One the person got in Jan themselves is known here too, opened from here, and theirs.
#[test]
#[cfg(target_os = "linux")]
fn a_model_got_in_jan_is_opened_and_only_forgotten() {
    let s = start("linux-x64-debian+16-gb", Shell::Desktop);
    s.app.stand_in("Jan", "apt:pinecone");
    a_package_brings_jan(&s);
    s.app.open(&s.ui, SMALL);
    s.store().invoke_install(0);
    // As if Jan had made it: without the mark of what Crumpet Market put there.
    let folder = models_of(&s).join(&in_jan(&s)[0]);
    std::fs::remove_file(folder.join(".crumpet")).unwrap();
    let named = std::fs::read_dir(&folder).unwrap().count();
    s.app.open(&s.ui, SMALL);
    assert!(s.store().get_can_open());
    s.store().invoke_remove_from_library(SMALL.into());
    assert!(s.saved().shared.library.is_empty());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), named, "nothing of it was touched");
}

/// What a model takes of the disk is the model, and not the line that names it.
#[test]
fn home_says_how_much_room_a_model_takes() {
    let folder = std::env::temp_dir().join(format!("crumpet-model-room-{}", std::process::id()));
    let model = folder.join("llamacpp/models/heronmark/Heron");
    std::fs::create_dir_all(&model).unwrap();
    std::fs::write(model.join("model.gguf"), vec![0u8; 3 * 1024 * 1024]).unwrap();
    std::fs::write(model.join("model.yml"), "name: Heron").unwrap();
    let seed = format!(
        r#"{{"settings":{{"welcomed":true}},"library":[
            {{"id":"{SMALL}","name":"Heron","version":"1","path":{:?},"store_managed":true}}]}}"#,
        model.join("model.yml").to_string_lossy()
    );
    let s = start_with("linux-x64-debian", Shell::Desktop, Some(&seed));
    let row = s.store().get_sections().iter().find(|row| row.title == "Room on this device").expect("no room row");
    assert!(row.note.contains("Your apps take 3.0 MB"), "{}", row.note);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A file too large for the device is no use anywhere else either: it is not offered to be
/// downloaded all the same.
#[test]
fn a_model_that_does_not_fit_is_not_downloaded_anyway() {
    let s = start("linux-x64-debian+4-gb", Shell::Desktop);
    s.app.open(&s.ui, LARGE);
    let hidden: Vec<_> = s.store().get_hidden().iter().collect();
    assert!(!hidden.is_empty() && hidden.iter().all(|row| !row.fetchable));
    s.store().invoke_download_hidden(0);
    assert_eq!(s.store().get_install_state(), 0);
    // An app's file for another device still is.
    s.app.open(&s.ui, "github:tidewave/tidewave");
    let hidden: Vec<_> = s.store().get_hidden().iter().collect();
    assert!(!hidden.is_empty() && hidden.iter().all(|row| row.fetchable));
}

/// A model with terms of its maker's own asks once whether they are agreed to.
#[test]
#[cfg(target_os = "linux")]
fn a_models_own_terms_are_asked_about_first() {
    for shell in SHELLS {
        let s = start("linux-x64-debian+16-gb", shell);
        s.app.stand_in("Jan", "apt:pinecone");
        a_package_brings_jan(&s);
        s.app.open(&s.ui, OWN_TERMS);
        let named: Vec<String> = s.store().get_app_agreements().iter().map(|row| row.label.to_string()).collect();
        assert!(named.iter().any(|label| label.contains("Heron Community License")), "{shell:?}: {named:?}");
        s.store().invoke_install(0);
        assert_eq!(in_jan(&s), Vec::<String>::new(), "{shell:?}: nothing before the person agrees");
        assert_eq!(s.store().get_gate(), 1, "{shell:?}");
        s.store().invoke_gate_answer(true);
        assert_eq!(in_jan(&s).len(), 1, "{shell:?}: {}", s.store().get_install_message());
    }
}
