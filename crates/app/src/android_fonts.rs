//! Which of Android's own fonts is for which script.
//!
//! Slint does not find most of them: what it uses (fontique 0.12) knows a script's font
//! only where `fonts.xml` gives its PostScript name, which Android 10 never does, and
//! never for Japan's syllabaries or Korean. Such letters were empty boxes in Crumpet
//! Games, whose cure this is; the font Crumpet Market carries (see main.slint) has only
//! the characters of its own texts, not those of an app's name.
//! [Not yet seen on a device with Crumpet Market itself.]

use slint::fontique_012::fontique::{self, Collection};

/// Tell Slint of them. (Once there is a window.)
#[cfg(target_os = "android")]
pub(crate) fn carry() {
    name(&mut slint::fontique_012::shared_collection());
}

/// The first that is there of those named goes before whatever Slint had found.
fn name(fonts: &mut Collection) {
    for (script, names) in ANDROIDS {
        let Some(named) = names.iter().find_map(|name| fonts.family_id(name)) else { continue };
        let key = fontique::FallbackKey::new(fontique::Script::from_bytes(*script), None);
        let found: Vec<fontique::FamilyId> = fonts.fallback_families(key).filter(|family| *family != named).collect();
        fonts.set_fallbacks(key, std::iter::once(named).chain(found));
    }
}

/// The scripts of Crumpet Market's own languages, and those of the other fonts Android has
/// long come with, for the names of apps. A maker's phone may have others: what is not
/// there is passed over. (One made for "UI" is less tall, and fits its line.)
const ANDROIDS: [(&[u8; 4], &[&str]); 19] = [
    (b"Hani", &["Noto Sans CJK SC", "Noto Sans CJK JP"]), // (not shown)
    (b"Hira", &["Noto Sans CJK JP"]),                     // (not shown)
    (b"Kana", &["Noto Sans CJK JP"]),                     // (not shown)
    (b"Hang", &["Noto Sans CJK KR", "Noto Sans CJK JP"]), // (not shown)
    (b"Arab", &["Noto Naskh Arabic UI", "Noto Naskh Arabic"]), // (not shown)
    (b"Deva", &["Noto Sans Devanagari UI", "Noto Sans Devanagari"]), // (not shown)
    (b"Thai", &["Noto Sans Thai UI", "Noto Sans Thai"]),  // (not shown)
    (b"Hebr", &["Noto Sans Hebrew"]),                     // (not shown)
    (b"Beng", &["Noto Sans Bengali UI", "Noto Sans Bengali"]), // (not shown)
    (b"Taml", &["Noto Sans Tamil UI", "Noto Sans Tamil"]), // (not shown)
    (b"Telu", &["Noto Sans Telugu UI", "Noto Sans Telugu"]), // (not shown)
    (b"Gujr", &["Noto Sans Gujarati UI", "Noto Sans Gujarati"]), // (not shown)
    (b"Guru", &["Noto Sans Gurmukhi UI", "Noto Sans Gurmukhi"]), // (not shown)
    (b"Knda", &["Noto Sans Kannada UI", "Noto Sans Kannada"]), // (not shown)
    (b"Mlym", &["Noto Sans Malayalam UI", "Noto Sans Malayalam"]), // (not shown)
    (b"Geor", &["Noto Sans Georgian"]),                   // (not shown)
    (b"Armn", &["Noto Sans Armenian"]),                   // (not shown)
    (b"Khmr", &["Noto Sans Khmer UI", "Noto Sans Khmer"]), // (not shown)
    (b"Sinh", &["Noto Sans Sinhala UI", "Noto Sans Sinhala"]), // (not shown)
];

#[cfg(test)]
mod tests {
    use super::*;
    use fontique::{Blob, CollectionOptions, FallbackKey, Script};

    /// The font carried stands for Android's own here: it has the same name.
    #[test]
    fn androids_fonts_are_asked_for_the_scripts_they_are_for() {
        static CARRIED: &[u8] = include_bytes!("../ui/fonts/NotoSansCJK-Regular-subset.otf");
        let mut system = Collection::new(CollectionOptions { shared: false, system_fonts: false });
        system.register_fonts(Blob::new(std::sync::Arc::new(CARRIED)), None);
        name(&mut system);
        let mut asked = |script: &[u8; 4]| -> Vec<_> {
            system.fallback_families(FallbackKey::new(Script::from_bytes(*script), None)).collect()
        };
        let (chinese, arabic) = (asked(b"Hani"), asked(b"Arab"));
        assert_eq!(chinese.len(), 1);
        assert_eq!(system.family_name(chinese[0]), Some("Noto Sans CJK SC"));
        assert!(arabic.is_empty(), "a font that is not there is not named");
    }
}
