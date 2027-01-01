//! What Crumpet Fetch can find and Crumpet Market has no page, button or switch for yet. It
//! stays off, so that nothing is offered that cannot be installed from here. Whoever builds
//! the interface for one takes its line out. (Another Crumpet app may have put one in the
//! library they share: it is listed, and neither opened nor asked about.)

use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::{AppId, SourceKind};

/// The sources that are left out: not searched, and not in the lists to choose from.
pub(crate) const SOURCES: [SourceKind; 3] = [
    // Its games need a sign-in of their own.
    SourceKind::Itch,
    // What other launchers on this device installed.
    SourceKind::Elsewhere,
    // Games that cost nothing, each opening its own page on a website.
    SourceKind::FreeToGame,
];

/// Is this one of them?
pub(crate) fn is(kind: SourceKind) -> bool {
    SOURCES.contains(&kind)
}

/// Does nobody here look for newer versions of it, so that nobody says it is up to date? So of
/// what has none any more, and of what the Crumpet app that installed it looks after.
pub(crate) fn unwatched(app: &InstalledApp) -> bool {
    app.without_updates() || AppId::parse(&app.id).is_some_and(|id| is(id.source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::platform::{Platform, PRESETS};
    use crumpet_fetch_install::install::Dirs;

    /// Of the sources a real device has, none of these is asked.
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
            assert!(!asked.iter().any(|kind| is(*kind)), "{preset}: {asked:?}");
            held_back += catalog.available_sources().iter().filter(|kind| is(**kind)).count();
        }
        assert!(held_back > 0, "there is something to hold back");
        let _ = std::fs::remove_dir_all(root);
    }
}
