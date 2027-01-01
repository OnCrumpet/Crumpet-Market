//! The places Crumpet Market asks what an app is beside the store it is from: Wikipedia,
//! ProtonDB, the ratings service and the rest. Each is a plugin the person can switch off
//! by itself, under "Information about apps". Switched off, a place is not asked, and
//! what it said before is no longer shown.

use crate::cards::tint_for;
use crate::i18n::{self, tr};
use crate::state::Settings;
use crate::text::{initials, l};
use crate::{App, AppWindow, PluginRow, Store};
use crumpet_fetch::anticheat;
use crumpet_fetch::meta::Section;
use crumpet_fetch::model::{AppId, SourceKind};
use crumpet_fetch::platform::{Arch, Os, Platform};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::Arc;

/// What tells their rows from the sources', whose id is their short name.
pub(crate) const INFORMATION: &str = "info:"; // (not shown)

pub(crate) use crumpet_fetch::switches::{
    ANTICHEAT, DOES_IT_ARM, FUNDING, ISTHEREANYDEAL, OWN_TESTS, PROTONDB, RATINGS, STEAMGRIDDB,
};
use crumpet_fetch::switches::{ATTACKED, BREACHES, LEAVING, REBUILT, TERMS, TRACKERS, TWO_STEP};

/// Where a system package's own pictures are: its distribution's server, or GitHub.
pub(crate) const PACKAGE_PICTURES: &str = "package-pictures"; // (not shown)

struct Place {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    page: &'static str,
    /// The part of an app's facts that Crumpet Fetch asks it for, where it is asked
    /// app by app.
    section: Option<Section>,
    /// Who is asked for it, as the list of what leaves this device names them.
    asked: &'static str,
}

const fn place(id: &'static str, name: &'static str, about: &'static str, page: &'static str) -> Place {
    Place { id, name, about, page, section: None, asked: name }
}

/// Of the app, then of its safety and its service, then of games, then of what people say.
const PLACES: [Place; 23] = [
    Place {
        section: Some(Section::Identity),
        ..place(
            "wikidata", // (not shown)
            "Wikidata",
            "Who made an app, its series and its age ratings",
            "https://www.wikidata.org/",
        )
    },
    Place {
        // (And how often its article is read, which the foundation behind it counts.)
        section: Some(Section::About),
        asked: "Wikipedia, Wikimedia",
        ..place(
            "wikipedia", // (not shown)
            "Wikipedia",
            "A few lines about an app, and how often people read about it",
            "https://www.wikipedia.org/",
        )
    },
    Place {
        section: Some(Section::AppleChips),
        ..place(DOES_IT_ARM, "Does It ARM", "How apps and games run on Apple's chips", "https://doesitarm.com/")
    },
    Place {
        section: Some(Section::Security),
        asked: "OSV.dev, GitHub",
        ..place("osv", "OSV.dev", "Known security holes in an app", "https://osv.dev/")
    },
    Place {
        section: Some(Section::Funding),
        asked: "GitHub",
        ..place(
            FUNDING,
            "Donation links",
            "Where an app's makers take donations, as they say at GitHub",
            "https://docs.github.com/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/displaying-a-sponsor-button-in-your-repository",
        )
    },
    Place {
        section: Some(Section::Scorecard),
        ..place(
            "scorecard", // (not shown)
            "OpenSSF Scorecard",
            "How carefully an open source app is looked after",
            "https://scorecard.dev/",
        )
    },
    Place {
        section: Some(Section::Support),
        ..place("endoflife", "endoflife.date", "How long a version still gets fixes", "https://endoflife.date/")
    },
    Place {
        section: Some(Section::Newest),
        ..place("repology", "Repology", "Whether a package is out of date", "https://repology.org/")
    },
    Place {
        section: Some(Section::AntiFeatures),
        asked: "F-Droid's records at GitLab",
        ..place(
            "fdroid", // (not shown)
            "F-Droid's notes",
            "Ads, tracking and the like that F-Droid warns of",
            "https://f-droid.org/docs/Anti-Features/",
        )
    },
    Place {
        section: Some(Section::Attacked),
        ..place(
            ATTACKED,
            "CISA",
            "Security holes that attackers are known to have used",
            "https://www.cisa.gov/known-exploited-vulnerabilities-catalog",
        )
    },
    Place {
        section: Some(Section::Rebuilt),
        asked: "IzzyOnDroid's records at Codeberg",
        ..place(
            REBUILT,
            "IzzyOnDroid's rebuilds",
            "Whether an Android app matches its published code",
            "https://codeberg.org/IzzyOnDroid/rbtlog",
        )
    },
    Place {
        section: Some(Section::Trackers),
        ..place(
            TRACKERS,
            "Trackers in Android apps",
            "Known trackers in the file an app's source offers",
            "https://reports.exodus-privacy.eu.org/trackers/",
        )
    },
    Place {
        section: Some(Section::Breaches),
        ..place(BREACHES, "Have I Been Pwned", "Leaks of accounts at an app's service", "https://haveibeenpwned.com/")
    },
    Place {
        section: Some(Section::Terms),
        ..place(TERMS, "ToS;DR", "How the terms of an app's service are graded", "https://tosdr.org/")
    },
    Place {
        section: Some(Section::TwoStep),
        ..place(TWO_STEP, "2FA Directory", "Which services offer a second step at sign-in", "https://2fa.directory/")
    },
    Place {
        section: Some(Section::Leaving),
        asked: "JustDeleteMe's list at GitHub",
        ..place(LEAVING, "JustDeleteMe", "How to delete an account at an app's service", "https://justdeleteme.xyz/")
    },
    Place {
        section: Some(Section::Proton),
        ..place(PROTONDB, "ProtonDB", "How well Windows games run on Linux", "https://www.protondb.com/")
    },
    place(
        ANTICHEAT,
        "Are We Anti-Cheat Yet?",
        "Games whose anti-cheat keeps them off Linux",
        "https://areweanticheatyet.com/",
    ),
    Place {
        section: Some(Section::Art),
        ..place(STEAMGRIDDB, "SteamGridDB", "Artwork for games that have none", "https://www.steamgriddb.com/")
    },
    Place {
        section: Some(Section::Prices),
        ..place(
            ISTHEREANYDEAL,
            "IsThereAnyDeal",
            "What a game costs at every authorised store",
            "https://isthereanydeal.com/",
        )
    },
    Place {
        asked: "your distribution's picture server",
        ..place(
            PACKAGE_PICTURES,
            "Pictures of system packages",
            "From your distribution's picture server, or GitHub",
            "https://www.freedesktop.org/software/appstream/docs/",
        )
    },
    place(
        RATINGS,
        "Open Desktop Ratings",
        "Star ratings and reviews, shared with the GNOME and KDE app stores",
        "https://odrs.gnome.org/",
    ),
    place(
        OWN_TESTS,
        "Crumpet's own tests",
        "How apps did when Crumpet's testers tried them",
        "https://github.com/OnCrumpet/Crumpet-Market",
    ),
];

/// Is this asked by fetching a whole list, the same for everyone, that is then searched on
/// this device?
fn by_list(section: Section) -> bool {
    matches!(section, Section::Attacked | Section::Breaches | Section::TwoStep | Section::Leaving)
}

impl Settings {
    /// Is this place asked?
    pub(crate) fn asks(&self, id: &str) -> bool {
        self.switches().asks(id)
    }

    pub(crate) fn set_asks(&mut self, id: &str, on: bool) {
        let mut switches = self.switches();
        switches.set_asks(id, on);
        self.set_switches(&switches);
    }

    /// The parts of an app's facts that are not asked for: those whose place is switched off.
    pub(crate) fn left_out(&self) -> Vec<Section> {
        self.switches().left_out()
    }
}

impl App {
    /// Is this a Mac with one of Apple's chips? On any other device, how apps run on them
    /// is neither asked nor shown.
    pub(crate) fn on_apples_chips(&self) -> bool {
        let platform = self.platform.read().unwrap();
        platform.os == Os::MacOs && platform.arch == Arch::Aarch64
    }

    /// Those that have something to say on this device.
    fn places_here(&self) -> Vec<&'static Place> {
        let linux = self.platform.read().unwrap().os == Os::Linux;
        let apples_chips = self.on_apples_chips();
        let sources = self.sources_here();
        let fdroid = sources.contains(&SourceKind::FDroid);
        let packages = sources.into_iter().any(crate::pictures::are_the_systems);
        let here = |place: &&Place| match (place.id, place.section) {
            (PROTONDB | ANTICHEAT, _) => linux,
            (PACKAGE_PICTURES, _) => packages,
            // (All three are of Android apps.)
            (_, Some(Section::AntiFeatures | Section::Rebuilt | Section::Trackers)) => fdroid,
            (_, Some(Section::AppleChips)) => apples_chips,
            _ => true,
        };
        PLACES.iter().filter(here).collect()
    }

    /// Their rows on "Yours", and the names of those asked, for the list of what leaves
    /// this device.
    pub(crate) fn information_rows(&self, store: &Store) -> Vec<PluginRow> {
        let settings = self.state().settings;
        let places = self.places_here();
        // (Trackers are looked for in a part of the app's own file: nobody but its source,
        // which the page comes from, is asked for it.)
        let mut asked: Vec<String> = places
            .iter()
            .filter(|place| match place.section {
                // (Does It ARM's is a list, the same for everyone: it is named with those.)
                Some(section) => {
                    !matches!(section, Section::Art | Section::Prices | Section::Trackers | Section::AppleChips)
                        && !by_list(section)
                }
                None => place.id == PACKAGE_PICTURES,
            })
            .filter(|place| settings.asks(place.id))
            .flat_map(|place| place.asked.split(", ").map(tr))
            .fold(Vec::new(), |mut names: Vec<String>, name| {
                // (Two of them may ask at one place.)
                if !names.contains(&name) {
                    names.push(name);
                }
                names
            });
        // (Some of a distribution's pictures are there.)
        let github = "GitHub"; // (not shown)
        if settings.asks(PACKAGE_PICTURES)
            && places.iter().any(|place| place.id == PACKAGE_PICTURES)
            && !asked.iter().any(|name| name.contains(github))
        {
            asked.push(github.to_string());
        }
        store.set_places_asked(asked.join(", ").into());
        let lists = places.iter().filter(|place| place.section.is_some_and(by_list) && settings.asks(place.id));
        store.set_lists_asked(lists.map(|place| tr(place.asked)).collect::<Vec<_>>().join(", ").into());
        store.set_asks_protondb(settings.asks(PROTONDB));
        store.set_asks_anticheat(settings.asks(ANTICHEAT));
        store.set_asks_tests(settings.asks(OWN_TESTS));
        store.set_asks_apples_chips(self.on_apples_chips() && settings.asks(DOES_IT_ARM));
        let keys = places.iter().filter(|place| [STEAMGRIDDB, ISTHEREANYDEAL].contains(&place.id));
        let keys: Vec<&str> = keys.filter(|place| settings.asks(place.id)).map(|place| place.name).collect();
        store.set_keys_asked(keys.join(", ").into());
        let rows: Vec<PluginRow> = places
            .into_iter()
            .map(|place| {
                let on = settings.asks(place.id);
                let key = match place.id {
                    STEAMGRIDDB => Some(store.get_has_steamgriddb_key()),
                    ISTHEREANYDEAL => Some(store.get_has_itad_key()),
                    _ => None,
                };
                let (status, mark) = match key {
                    // (Which article is the app's is known from Wikidata alone.)
                    _ if place.section == Some(Section::About) && on && !settings.asks("wikidata") => {
                        (l("Needs Wikidata, which is off"), 2)
                    }
                    Some(true) => (l("Your key is saved"), 1),
                    Some(false) => (l("Needs a key of your own"), 0),
                    None => Default::default(),
                };
                let mut row = PluginRow {
                    id: format!("{INFORMATION}{}", place.id).into(),
                    name: l(place.name),
                    about: l(place.about),
                    letters: initials(place.name).into(),
                    tint: tint_for(&format!("x:{}", place.name)), // (not shown)
                    status,
                    mark,
                    on,
                    kind: 4,
                    ..Default::default()
                };
                self.dress(&mut row);
                row
            })
            .collect();
        store.set_information(ModelRc::new(VecModel::from(rows.clone())));
        rows
    }

    /// The game's anti-cheat keeps it from being played there, as far as that is asked.
    pub(crate) fn kept_away(&self, id: &AppId, name: &str, device: &Platform) -> Option<anticheat::Blocked> {
        let asked = self.state.lock().unwrap().settings.asks(ANTICHEAT);
        asked.then(|| anticheat::of(id, name, device)).flatten()
    }

    /// Ask one of them from now on, or no longer.
    pub(crate) fn ask_place(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        if !PLACES.iter().any(|place| place.id == id) {
            return;
        }
        self.update_state(ui, |state| state.settings.set_asks(id, on));
        self.place_switched(ui, id, on);
        self.refresh_settings(ui);
        self.refresh(ui);
        self.plugin_details_changed(ui);
        let store = ui.global::<Store>();
        let query = store.get_query().to_string();
        if id == OWN_TESTS && store.get_page() == 1 && !query.trim().is_empty() {
            self.search(ui, &query);
        }
    }

    /// One of them is asked from now on, or no longer: what follows from it at once.
    pub(crate) fn place_switched(self: &Arc<Self>, ui: &AppWindow, id: &str, on: bool) {
        match id {
            RATINGS if on => self.load_ratings(ui),
            RATINGS => {
                self.catalog().drop_ratings();
                *self.home_review.lock().unwrap() = None;
            }
            // A search counts them, and every tile shows them.
            OWN_TESTS => {
                self.rebuild_catalog();
                self.load_own_tests();
            }
            PACKAGE_PICTURES => crate::pictures::look_again(),
            ANTICHEAT | PROTONDB => {
                self.rebuild_catalog();
                self.load_anticheat(ui);
            }
            _ => {}
        }
    }
}

/// The website of one of them.
pub(crate) fn information_page(id: &str) -> &'static str {
    PLACES.iter().find(|place| place.id == id).map_or("", |place| place.page)
}

/// What the group is called.
pub(crate) fn title() -> slint::SharedString {
    i18n::tr("Information about apps").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_goes_by_the_name_every_crumpet_app_has_for_it() {
        for place in &PLACES {
            assert!(place.section.is_none_or(|section| crumpet_fetch::switches::place_of(section) == place.id));
        }
    }

    #[test]
    fn places_that_were_off_together_stay_off_until_each_is_switched_on() {
        let mut settings = Settings { no_look_ups: true, ..Settings::default() };
        assert_eq!(settings.left_out().len(), Section::ALL.len(), "each part has its place");
        assert!(settings.asks(RATINGS) && settings.asks(OWN_TESTS) && settings.asks(ANTICHEAT), "those never were");
        settings.set_asks("wikipedia", true);
        assert!(settings.asks("wikipedia") && !settings.asks("wikidata"));
        assert_eq!(settings.left_out().len(), Section::ALL.len() - 2, "its lines, and how often it is read");
        assert!(settings.no_look_ups, "an older Crumpet Market asks none of them");
        // One by one, and each once.
        settings.set_asks("wikidata", false);
        assert_eq!(settings.not_asked.iter().filter(|id| *id == "wikidata").count(), 1);
        for place in &PLACES {
            settings.set_asks(place.id, true);
        }
        assert!(settings.not_asked.is_empty() && settings.left_out().is_empty());

        let mut settings = Settings::default();
        assert!(settings.left_out().is_empty());
        settings.set_asks(ANTICHEAT, false);
        assert!(!settings.asks(ANTICHEAT) && !settings.no_look_ups);
        assert!(settings.left_out().is_empty());
        settings.set_asks(ANTICHEAT, true);
        settings.set_asks(RATINGS, false);
        settings.set_asks(OWN_TESTS, false);
        assert!(settings.hide_ratings && settings.hide_own_tests && settings.not_asked.is_empty());
    }

    /// One place switched off says nothing of the pictures of system packages, which have a
    /// switch of their own; all of them off at once, as it was before each had one, does.
    #[test]
    fn the_pictures_of_system_packages_go_by_their_own_switch() {
        let mut settings = Settings::default();
        settings.set_asks(STEAMGRIDDB, false);
        assert!(settings.no_look_ups && settings.asks(PACKAGE_PICTURES));
        let mut settings = Settings { no_look_ups: true, ..Settings::default() };
        assert!(!settings.asks(PACKAGE_PICTURES));
        settings.set_asks(PACKAGE_PICTURES, true);
        assert!(settings.asks(PACKAGE_PICTURES) && !settings.asks("wikidata"));
    }

    /// No place is asked about an app that has no row, and so no switch, in Plugins.
    #[test]
    fn every_place_that_is_asked_has_a_row() {
        for part in Section::ALL {
            let place = crumpet_fetch::switches::place_of(part);
            assert!(PLACES.iter().any(|row| row.id == place), "{place}");
        }
    }
}
