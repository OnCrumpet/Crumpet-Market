//! Crumpet Market in other languages: its own words, beside those Crumpet Kit has for
//! what it shares. How text is found and put in another language is the kit's.
//!
//! The interface's own text (`@tr(...)` in the `.slint` files) is translated by Slint
//! from the `.po` files under `i18n/po`. What the Rust side puts on screen goes through
//! [`tr`]. Both read the same translations: `i18n/<language>.json`, English text to
//! translated text. `scripts/i18n.py` gathers the English and writes the `.po` files
//! from those.

pub use crumpet_kit::i18n::{exact, for_locale, language, languages, missed, tr, tr_sentences, trn, trn_shown};

static WORDS: crumpet_kit::i18n::Words = crumpet_kit::i18n::Words {
    languages: &[
        ("es", include_str!("../i18n/es.json")),
        ("fr", include_str!("../i18n/fr.json")),
        ("de", include_str!("../i18n/de.json")),
        ("pt", include_str!("../i18n/pt.json")),
        ("it", include_str!("../i18n/it.json")),
        ("ru", include_str!("../i18n/ru.json")),
        ("zh", include_str!("../i18n/zh.json")),
        ("ja", include_str!("../i18n/ja.json")),
        ("ko", include_str!("../i18n/ko.json")),
        ("hi", include_str!("../i18n/hi.json")),
        ("ar", include_str!("../i18n/ar.json")),
    ],
    english: include_str!("../i18n/en.json"),
};

/// Every message the Rust side and Crumpet Fetch can put on screen, in English, with `{}`
/// where something is filled in.
pub(crate) fn sentences() -> &'static [String] {
    static SENTENCES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let all: serde_json::Value = serde_json::from_str(WORDS.english).unwrap_or_default();
        serde_json::from_value(all["messages"].clone()).unwrap_or_default()
    });
    &SENTENCES
}

/// Change language. Unknown codes mean English.
pub fn set_language(code: &str) {
    crumpet_kit::i18n::speak(&WORDS);
    crumpet_kit::i18n::set_language(code);
}
