//! What Crumpet Fetch can find and Crumpet Market has no page, button or switch for yet. It
//! stays off, so that nothing is offered that cannot be installed from here. Whoever builds
//! the interface for one takes its line out.

use crumpet_fetch::model::SourceKind;
use crumpet_fetch::platform::Os;

/// The sources of `os` that are left out: not searched, and not in the lists to choose from.
pub(crate) fn sources(os: Os) -> Vec<SourceKind> {
    let mut all = vec![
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

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::platform::{Platform, PRESETS};
    use crumpet_fetch_install::install::Dirs;

    fn dirs_under(root: &std::path::Path) -> Dirs {
        Dirs {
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
        }
    }

    /// What Market has pages for is asked where it can be used.
    #[test]
    fn what_has_its_page_is_asked() {
        let root = std::env::temp_dir().join(format!("crumpet-by-now-{}", std::process::id()));
        let platform = Platform::preset("linux-x64-arch").unwrap();
        let catalog =
            crate::settings::make_catalog(&platform, false, false, &Default::default(), "", &dirs_under(&root));
        let asked = catalog.active_sources();
        for kind in [SourceKind::AddOns, SourceKind::Extensions] {
            assert!(asked.contains(&kind), "{kind:?}: {asked:?}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// Of the sources a real device has, none of these is asked. Homebrew stays on a Mac.
    #[test]
    fn none_of_them_is_asked_on_any_device() {
        let root = std::env::temp_dir().join(format!("crumpet-not-yet-{}", std::process::id()));
        let dirs = dirs_under(&root);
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
