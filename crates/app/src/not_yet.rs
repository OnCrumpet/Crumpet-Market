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
