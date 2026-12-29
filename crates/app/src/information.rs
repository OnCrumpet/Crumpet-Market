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
use crumpet_fetch::platform::{Os, Platform};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::Arc;

/// What tells their rows from the sources', whose id is their short name.
pub(crate) const INFORMATION: &str = "info:"; // (not shown)

pub(crate) const PROTONDB: &str = "protondb"; // (not shown)
pub(crate) const RATINGS: &str = "ratings"; // (not shown)
pub(crate) const ANTICHEAT: &str = "anticheat"; // (not shown)
pub(crate) const STEAMGRIDDB: &str = "steamgriddb"; // (not shown)
pub(crate) const ISTHEREANYDEAL: &str = "isthereanydeal"; // (not shown)
pub(crate) const OWN_TESTS: &str = "tests"; // (not shown)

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

/// Of the app, then of its safety, then of games, then of what people say.
const PLACES: [Place; 13] = [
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
        section: Some(Section::About),
        ..place("wikipedia", "Wikipedia", "A few lines about an app", "https://www.wikipedia.org/")
    },
    Place {
        section: Some(Section::Security),
        asked: "OSV.dev, GitHub",
        ..place("osv", "OSV.dev", "Known security holes in an app", "https://osv.dev/")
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

/// Is this one of those asked app by app?
fn by_app(id: &str) -> bool {
    PLACES.iter().any(|place| place.id == id && place.section.is_some())
}

impl Settings {
    /// Is this place asked?
    pub(crate) fn asks(&self, id: &str) -> bool {
        match id {
            RATINGS => !self.hide_ratings,
            OWN_TESTS => !self.hide_own_tests,
            _ if self.off_together() && by_app(id) => false,
            _ => !self.not_asked.iter().any(|off| off == id),
        }
    }

    /// Were the places asked app by app switched off as one, before each had a switch?
    fn off_together(&self) -> bool {
        self.no_look_ups && !self.not_asked.iter().any(|off| by_app(off))
    }

    pub(crate) fn set_asks(&mut self, id: &str, on: bool) {
        match id {
            RATINGS => self.hide_ratings = !on,
            OWN_TESTS => self.hide_own_tests = !on,
            _ => {
                // From here on each is off by itself, but for the one switched on.
                if self.off_together() {
                    self.not_asked.extend(PLACES.iter().filter(|p| p.section.is_some()).map(|p| p.id.to_string()));
                }
                self.not_asked.push(id.to_string());
                self.not_asked.sort();
                self.not_asked.dedup();
                self.not_asked.retain(|off| !on || off != id);
                // (An older Crumpet Market knows only this one: gone back to, it asks none
                // of them rather than one that is off.)
                self.no_look_ups = self.not_asked.iter().any(|off| by_app(off));
            }
        }
    }

    /// The parts of an app's facts that are not asked for.
    pub(crate) fn left_out(&self) -> Vec<Section> {
        PLACES.iter().filter(|place| !self.asks(place.id)).filter_map(|place| place.section).collect()
    }
}

impl App {
    /// Those that have something to say on this device.
    fn places_here(&self) -> Vec<&'static Place> {
        let linux = self.platform.read().unwrap().os == Os::Linux;
        let fdroid = self.sources_here().contains(&SourceKind::FDroid);
        let here = |place: &&Place| match (place.id, place.section) {
            (PROTONDB | ANTICHEAT, _) => linux,
            (_, Some(Section::AntiFeatures)) => fdroid,
            _ => true,
        };
        PLACES.iter().filter(here).collect()
    }

    /// Their rows on "Yours", and the names of those asked, for the list of what leaves
    /// this device.
    pub(crate) fn information_rows(&self, store: &Store) -> Vec<PluginRow> {
        let settings = self.state().settings;
        let places = self.places_here();
        let asked: Vec<String> = places
            .iter()
            .filter(|place| place.section.is_some_and(|section| !matches!(section, Section::Art | Section::Prices)))
            .filter(|place| settings.asks(place.id))
            .map(|place| tr(place.asked))
            .collect();
        store.set_places_asked(asked.join(", ").into());
        store.set_asks_protondb(settings.asks(PROTONDB));
        store.set_asks_anticheat(settings.asks(ANTICHEAT));
        store.set_asks_tests(settings.asks(OWN_TESTS));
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
            ANTICHEAT | PROTONDB => {
                self.rebuild_catalog();
                self.load_anticheat(ui);
            }
            _ => {}
        }
        self.refresh_settings(ui);
        self.refresh(ui);
        self.plugin_details_changed(ui);
        let store = ui.global::<Store>();
        let query = store.get_query().to_string();
        if id == OWN_TESTS && store.get_page() == 1 && !query.trim().is_empty() {
            self.search(ui, &query);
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
    fn places_that_were_off_together_stay_off_until_each_is_switched_on() {
        let mut settings = Settings { no_look_ups: true, ..Settings::default() };
        assert_eq!(settings.left_out().len(), Section::ALL.len(), "each part has its place");
        assert!(settings.asks(RATINGS) && settings.asks(OWN_TESTS) && settings.asks(ANTICHEAT), "those never were");
        settings.set_asks("wikipedia", true);
        assert!(settings.asks("wikipedia") && !settings.asks("wikidata"));
        assert_eq!(settings.left_out().len(), Section::ALL.len() - 1);
        assert!(settings.no_look_ups, "an older Crumpet Market asks none of them");
        // One by one, and each once.
        settings.set_asks("wikidata", false);
        assert_eq!(settings.not_asked.iter().filter(|id| *id == "wikidata").count(), 1);
        for place in &PLACES {
            settings.set_asks(place.id, true);
        }
        assert!(settings.not_asked.is_empty() && settings.left_out().is_empty() && !settings.no_look_ups);
        settings.set_asks(ANTICHEAT, false);
        assert!(!settings.asks(ANTICHEAT) && !settings.no_look_ups && settings.left_out().is_empty());
        settings.set_asks(ANTICHEAT, true);
        settings.set_asks(RATINGS, false);
        settings.set_asks(OWN_TESTS, false);
        assert!(settings.hide_ratings && settings.hide_own_tests && settings.not_asked.is_empty());
    }
}
