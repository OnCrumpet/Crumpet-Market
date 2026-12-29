//! One piece of software, one card: a game sold at two stores is shown once on a
//! page, and its page offers both (see `crumpet_fetch::merge`, which keeps what
//! has been found to be the same thing).

use crate::{App, AppCard};
use crumpet_fetch::merge;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use std::collections::{HashMap, HashSet};

/// What a page already shows, so that the same thing from another source is not
/// shown beside it. Made for a page as it is put together, and asked about each
/// app in the order the page would show them: the first of a thing stays.
///
/// Told by what is cheap to tell for hundreds of apps at every redraw: the same id,
/// a source already known to be of the same thing, or the same game at the other
/// game store (its name without its edition). The slower comparing of names a
/// search does between catalogs is left to the search.
#[derive(Default)]
pub(crate) struct Shown {
    ids: HashSet<String>,
    games: HashMap<String, AppSummary>,
}

impl Shown {
    /// Is this the first of its kind on the page? Says no for one already shown
    /// from another source, and remembers the two as one thing, so that the card
    /// that stays says it has another source and its page offers it.
    pub(crate) fn first(&mut self, app: &AppSummary) -> bool {
        let id = app.id.to_string().to_lowercase();
        if !self.ids.insert(id.clone()) {
            return false;
        }
        let known = merge::sources_of(&id);
        if known
            .iter()
            .any(|member| !member.id.eq_ignore_ascii_case(&id) && self.ids.contains(&member.id.to_lowercase()))
        {
            return false;
        }
        if let Some(key) = merge::game_key(app) {
            match self.games.get(&key) {
                Some(shown) if shown.id.source != app.id.source => {
                    merge::remember([shown, app]);
                    return false;
                }
                // Two of one store's with one name are two things of that store's.
                Some(_) => {}
                None => {
                    self.games.insert(key, app.clone());
                }
            }
        }
        true
    }
}

/// Cards of a list, one per piece of software: the first of each stays.
pub(crate) fn once_each(cards: Vec<AppCard>) -> Vec<AppCard> {
    let mut shown = Shown::default();
    cards
        .into_iter()
        .filter(|card| match AppId::parse(card.id.as_str()) {
            Some(id) => shown.first(&AppSummary::new(id, card.name.to_string())),
            // A tile that is not an app (a button of the list's own).
            None => true,
        })
        .collect()
}

/// What a source is called, with what sets one of its packages apart in the language in use:
/// "AUR · prebuilt". The names in it stay as they are.
fn in_our_words(label: &str) -> String {
    let words = |part: &str| match merge::PACKAGE_WORDS.contains(&part) {
        true => crate::i18n::tr(part),
        false => part.to_string(),
    };
    label.split(" · ").map(words).collect::<Vec<_>>().join(" · ")
}

impl App {
    /// Which of the sources `app` is known at its page would call Best here (see
    /// `safety::best_here`): the one it is installed from, then one the person owns,
    /// then what is made for this system over a Windows version, and so on. `None`
    /// where that is `app` itself or nothing else is known. So that a card leads
    /// with what its page leads with: a tile said "winget +1" for RetroArch, whose
    /// page then picked Ubuntu's own package; Firefox from the snap was shown as
    /// "Flathub · Installed".
    pub(crate) fn best_known_source(&self, app: &AppSummary) -> Option<AppId> {
        let own = app.id.to_string();
        let members: Vec<AppId> = merge::sources_of(&own).iter().filter_map(|m| AppId::parse(&m.id)).collect();
        if members.len() < 2 {
            return None;
        }
        let os = self.platform.read().unwrap().os;
        let unusable = self.unusable.lock().unwrap().clone();
        let kept = self.source_facts.lock().unwrap().clone();
        let lowest_price = self.state.lock().unwrap().settings.best_lowest_price;
        let candidates: Vec<crumpet_fetch::safety::Candidate> = members
            .iter()
            .map(|id| {
                let text = id.to_string();
                let lower = text.to_lowercase();
                crumpet_fetch::safety::Candidate {
                    kind: Some(id.source),
                    installed: self.state.lock().unwrap().installed(&text).is_some()
                        || self.elsewhere.read().unwrap().ids.contains(&lower)
                        || (lower == own.to_lowercase() && app.installed_version.is_some()),
                    owned: self.owns(id),
                    unusable: unusable.contains(&lower)
                        || crate::safety::only_to_look_at(id.source, &self.platform.read().unwrap()),
                    through_proton: crate::safety::for_another_system(id.source, os).is_some(),
                    picked: false,
                    price: kept.get(&lower).map(|(price, _)| price.clone()).unwrap_or_default(),
                    official: false,
                    // (Its repository is not known from here.)
                    third_party: false,
                }
            })
            .collect();
        let image = self.platform.read().unwrap().linux.as_ref().is_some_and(|linux| linux.image);
        let (at, _) = crumpet_fetch::safety::best_here_on(&candidates, lowest_price, image)?;
        if !candidates[at].installed && self.has_age_limit() {
            return None;
        }
        let best = members.get(at)?;
        (!best.to_string().eq_ignore_ascii_case(&own)).then(|| best.clone())
    }

    /// Has Family mode an age limit? What is remembered of an app's other sources does not
    /// say how old each store takes it to be for: under a limit nobody is led from a page
    /// they may see to one that may be refused. (What is installed is still led with.)
    pub(crate) fn has_age_limit(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.settings.family_mode && state.settings.family_age.is_some()
    }

    /// Where what was found to be one app is kept between runs.
    fn known_sources_file(&self) -> std::path::PathBuf {
        self.dirs.cache.join("known-sources.json")
    }

    /// Take back what earlier runs found to be one app (see `merge::restore`): a page
    /// opened from the Library before any search still has every source it was
    /// found at. (A demonstration keeps nothing.)
    pub(crate) fn restore_known_sources(&self) {
        if !self.real_device {
            return;
        }
        let kept = std::fs::read_to_string(self.known_sources_file()).ok();
        if let Some(groups) = kept.and_then(|text| serde_json::from_str::<Vec<Vec<merge::Member>>>(&text).ok()) {
            merge::restore(groups);
        }
    }

    /// Keep what has been found to be one app so far, for the next run.
    pub(crate) fn keep_known_sources(&self) {
        if !self.real_device {
            return;
        }
        let Ok(text) = serde_json::to_string(&merge::known()) else { return };
        let file = self.known_sources_file();
        let fresh = file.with_extension("json.new");
        if std::fs::write(&fresh, text).is_ok() {
            let _ = std::fs::rename(&fresh, &file);
        }
    }

    /// Every source the same software is known at, as `(id, what to call it)`; empty
    /// where there is only the one.
    pub(crate) fn sources_of(&self, id: &str) -> Vec<(String, String)> {
        let members = match AppId::parse(id) {
            Some(id) => self.catalog().sources_of(&id),
            None => merge::sources_of(id),
        };
        members.into_iter().map(|member| (member.id, in_our_words(&member.label))).collect()
    }

    /// Is this package of the AUR's on this computer?
    pub(crate) fn built_here(&self, id: &AppId) -> bool {
        id.source == SourceKind::Aur && self.aur.lock().unwrap().installed.iter().any(|(name, _)| *name == id.key)
    }

    /// The Arch packages on this computer, from the AUR or the system's repositories, that
    /// are of the same app as `id`, one of the AUR's: `id` may take the place of some. None
    /// where `id` itself is here.
    pub(crate) fn others_here(&self, id: &str) -> Vec<String> {
        let Some(name) = id.strip_prefix("aur:") else { return Vec::new() };
        let catalog = self.catalog();
        let built: Vec<String> = self.aur.lock().unwrap().installed.iter().map(|(name, _)| name.clone()).collect();
        let here = |kind: SourceKind, name: &str| {
            built.iter().any(|one| one == name)
                || (kind == SourceKind::Pacman && catalog.package_on_device(&AppId::new(kind, name)).is_some())
        };
        if here(SourceKind::Pacman, name) {
            return Vec::new();
        }
        let members = merge::sources_of(id).into_iter().filter_map(|member| AppId::parse(&member.id));
        let mut others: Vec<String> = members
            .filter(|other| matches!(other.source, SourceKind::Aur | SourceKind::Pacman))
            .filter(|other| here(other.source, &other.key))
            .map(|other| other.key)
            .collect();
        others.sort();
        others.dedup();
        others
    }

    /// Which source of a thing its page opens on, when it was not asked for by
    /// source: the one that is installed, else one the person's account owns, else
    /// the one asked for, unless it is known to have nothing for this device and
    /// another source is not (then that one). Somebody who has the game on GOG and presses its Steam
    /// card on the home page gets the page with their own copy's Play button, and
    /// the other store one press away.
    pub fn lead_of(&self, id: &str) -> String {
        let members = self.sources_of(id);
        // Installed, by Crumpet Market or any other way (pacman's Firefox, where the
        // card was Flathub's): the copy that is here, as the cards say.
        let state = self.state.lock().unwrap();
        let elsewhere = self.elsewhere.read().unwrap();
        let here = |member: &str| state.installed(member).is_some() || elsewhere.ids.contains(&member.to_lowercase());
        // (The one asked for, where two of them are here: each is opened, updated and taken
        // off on its own page.)
        let asked = members.iter().find(|(member, _)| member.eq_ignore_ascii_case(id) && here(member));
        let installed = asked.or_else(|| members.iter().find(|(member, _)| here(member)));
        drop(state);
        drop(elsewhere);
        let owned = || members.iter().find(|(member, _)| AppId::parse(member).is_some_and(|member| self.owns(&member)));
        // Not one known to have nothing for this device, where another may have it.
        let unusable = self.unusable.lock().unwrap().clone();
        let usable = || {
            unusable
                .contains(&id.to_lowercase())
                .then(|| members.iter().find(|(member, _)| !unusable.contains(&member.to_lowercase())))
                .flatten()
        };
        // A Windows version run through Proton, or an Android one through Teacake, leads
        // only where it is the only way: on a Linux, what is made for it comes first.
        let os = self.platform.read().unwrap().os;
        let borrowed = |member: &str| {
            AppId::parse(member).is_some_and(|id| crate::safety::for_another_system(id.source, os).is_some())
        };
        let made_here = || {
            borrowed(id)
                .then(|| {
                    members.iter().find(|(member, _)| {
                        !borrowed(member)
                            && !unusable.contains(&member.to_lowercase())
                            && AppId::parse(member).is_some_and(|m| {
                                !matches!(
                                    m.source,
                                    SourceKind::Web
                                        | SourceKind::Torrent
                                        | SourceKind::Steam
                                        | SourceKind::Gog
                                        | SourceKind::Epic
                                        | SourceKind::Amazon
                                        | SourceKind::Launchers
                                        | SourceKind::XboxCloud
                                )
                            })
                    })
                })
                .flatten()
        };
        if installed.is_none() && self.has_age_limit() {
            return id.to_string();
        }
        installed
            .or_else(owned)
            .or_else(usable)
            .or_else(made_here)
            .map(|(member, _)| member.clone())
            .unwrap_or_else(|| id.to_string())
    }
}
