//! What Crumpet Fetch can find or ask and Crumpet Market has no page, button or switch for
//! yet. It stays off, so that nothing is offered that cannot be installed from here, and no
//! place is asked that Settings does not name. Whoever builds the interface for one takes its
//! line out.

use crumpet_fetch::meta::Section;
use crumpet_fetch::model::SourceKind;
use crumpet_fetch::platform::Os;

/// The sources of `os` that are left out: not searched, and not in the lists to choose from.
pub(crate) fn sources(os: Os) -> Vec<SourceKind> {
    let mut all = vec![
        // What players and others made for a game or an app.
        SourceKind::AddOns,
        SourceKind::Extensions,
        // Apps for a home server.
        SourceKind::Server,
        // AI models.
        SourceKind::HuggingFace,
        // More places for apps, and fonts.
        SourceKind::Scoop,
        SourceKind::AppImageHub,
        SourceKind::DebGet,
        SourceKind::Obtainium,
        SourceKind::Fonts,
        SourceKind::Sparkle,
    ];
    // (On a Mac it has been here all along; its programs for Linux are new.)
    if os == Os::Linux {
        all.push(SourceKind::Homebrew);
    }
    all
}

/// Is this one of them, on `os`?
pub(crate) fn is(kind: SourceKind, os: Os) -> bool {
    sources(os).contains(&kind)
}

/// What is not asked about an app: nothing here shows what these say.
pub(crate) const PLACES: [Section; 10] = [
    // How it runs on Macs with Apple's chips.
    Section::AppleChips,
    // Where it takes donations, and how much it is read about.
    Section::Funding,
    Section::Views,
    // Its safety: leaks, terms, accounts, attacks, builds made again, trackers.
    Section::Breaches,
    Section::Terms,
    Section::TwoStep,
    Section::Leaving,
    Section::Attacked,
    Section::Rebuilt,
    Section::Trackers,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::platform::{Platform, PRESETS};
    use crumpet_fetch_install::install::Dirs;

    /// Of the sources a real device has, none of these is asked. Homebrew stays on a Mac.
    #[test]
    fn none_of_them_is_asked_on_any_device() {
        let root = std::env::temp_dir().join(format!("crumpet-not-yet-{}", std::process::id()));
        let dirs = Dirs {
            downloads: root.join("downloads"),
            applications: root.join("applications"),
            menu: root.join("menu"),
            flatpak: root.join("flatpak"),
            elevate: root.join("elevate"),
            terminal: None,
            flatpak_roots: Vec::new(),
            programs: Vec::new(),
            cache: root.join("cache"),
            config: root.join("config"),
            desktop: None,
        };
        let mut held_back = 0;
        for preset in PRESETS {
            let Some(platform) = Platform::preset(preset) else { continue };
            let catalog = crate::settings::make_catalog(&platform, false, false, &Default::default(), "", &dirs);
            let asked = catalog.active_sources();
            assert!(!asked.iter().any(|kind| is(*kind, platform.os)), "{preset}: {asked:?}");
            assert_eq!(asked.contains(&SourceKind::Homebrew), platform.os == Os::MacOs, "{preset}");
            held_back += catalog.available_sources().iter().filter(|kind| is(**kind, platform.os)).count();
        }
        assert!(held_back > 0, "there is something to hold back");
        let _ = std::fs::remove_dir_all(root);
    }
}
