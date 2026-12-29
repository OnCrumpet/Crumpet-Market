//! "Make Crumpet better", its "For you" half: a few things that would make Crumpet
//! Market work better for the person, each with one button that does it. Worked out on
//! the device from what Crumpet Market already knows. Nothing is sent or asked of anyone.
//!
//! [`for_you`] decides, from what was noticed and what the person put away, and can be
//! tested by itself; the rest shows it. (Here and not in Crumpet Fetch: every one of
//! them is about a setting or a page of Crumpet Market's own.)

use crate::i18n;
use crate::state::now_unix;
use crate::text::l;
use crate::{App, AppWindow, Change, Shell, Store, Tip};
use crumpet_fetch::catalog::UpdateStatus;
use crumpet_fetch::model::SourceKind;
use crumpet_fetch::platform::{FormFactor, Os};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, SharedString};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The page's number (see `Store.page`).
pub(crate) const PAGE: i32 = 5;

/// How many are shown at once: a list to act on, not one to read through.
const AT_ONCE: usize = 4;

/// How long "Not now" puts one away, in seconds: 30 days. [Chosen, not measured.]
const AWAY_FOR: u64 = 30 * 24 * 60 * 60;

/// How many times "Not now" is said before it means never.
const FOR_GOOD: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Suggestion {
    GitHub,
    Updates,
    TvLayout,
    Steam,
    Gog,
}

/// What each is kept under in the settings, and pressed by.
const NAMED: [(Suggestion, &str); 5] = [
    (Suggestion::GitHub, "github"),   // (not shown)
    (Suggestion::Updates, "updates"), // (not shown)
    (Suggestion::TvLayout, "tv"),     // (not shown)
    (Suggestion::Steam, "steam"),     // (not shown)
    (Suggestion::Gog, "gog"),         // (not shown)
];

impl Suggestion {
    fn id(self) -> &'static str {
        NAMED.iter().find(|(one, _)| *one == self).map(|(_, id)| *id).unwrap_or_default()
    }

    fn named(id: &str) -> Option<Suggestion> {
        NAMED.iter().find(|(_, known)| *known == id).map(|(one, _)| *one)
    }
}

/// One the person said "Not now" to: when they last did, and how often.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PutAway {
    pub tip: String,
    pub since: u64,
    pub times: u32,
}

impl PutAway {
    /// Still away at `now`? (Put away "in the future", by a clock that was since put
    /// right, is not: it would stay away for as long as the clock had been wrong.)
    fn is_away(&self, now: u64) -> bool {
        self.times >= FOR_GOOD || (self.since <= now && now - self.since < AWAY_FOR)
    }
}

/// What was noticed about this device and its settings.
#[derive(Debug, Clone, Default)]
pub(crate) struct Noticed {
    /// GitHub is searched, and nobody is signed in to it.
    pub github_unsigned: bool,
    /// Few of the hour's requests to it are left.
    pub github_low: bool,
    /// Apps with an update waiting that would install by itself with the setting on. (Not
    /// one the person keeps as it is, or gave a choice of its own.)
    pub updates_by_hand: usize,
    /// A controller is attached to a computer with the desktop layout, and the question
    /// whether this is a TV was neither answered nor is on screen.
    pub controller: bool,
    /// Games of each are on this device or among the favourites, and nobody is signed in.
    pub steam_unsigned: bool,
    pub gog_unsigned: bool,
}

/// What would help, what changes most first.
fn all(noticed: &Noticed) -> Vec<Suggestion> {
    [
        (noticed.github_unsigned && noticed.github_low, Suggestion::GitHub),
        (noticed.updates_by_hand > 0, Suggestion::Updates),
        (noticed.controller, Suggestion::TvLayout),
        (noticed.steam_unsigned, Suggestion::Steam),
        (noticed.gog_unsigned, Suggestion::Gog),
        (noticed.github_unsigned && !noticed.github_low, Suggestion::GitHub),
    ]
    .into_iter()
    .filter_map(|(helps, one)| helps.then_some(one))
    .collect()
}

/// What to show, and how many more would be there had the person not put them away.
/// Those in `on_page` are being looked at: they keep their places, and what comes up
/// meanwhile goes under them, never where somebody is about to press.
pub(crate) fn for_you(noticed: &Noticed, away: &[PutAway], on_page: &[String], now: u64) -> (Vec<Suggestion>, usize) {
    let (hidden, mut shown): (Vec<_>, Vec<_>) =
        all(noticed).into_iter().partition(|one| away.iter().any(|put| put.tip == one.id() && put.is_away(now)));
    shown.sort_by_key(|one| on_page.iter().position(|id| id == one.id()).unwrap_or(usize::MAX));
    shown.truncate(AT_ONCE);
    (shown, hidden.len())
}

/// "Not now" was said to `id`.
fn put_away(away: &mut Vec<PutAway>, id: &str, now: u64) {
    match away.iter_mut().find(|put| put.tip == id) {
        Some(put) => {
            put.times = put.times.saturating_add(1);
            put.since = now;
        }
        None => away.push(PutAway { tip: id.to_string(), since: now, times: 1 }),
    }
}

impl App {
    fn notice(&self, ui: &AppWindow) -> Noticed {
        let store = ui.global::<Store>();
        let updates = self.updates.lock().unwrap().clone();
        let state = self.state.lock().unwrap();
        let settings = &state.settings;
        let used = |kind: SourceKind| !settings.disabled_sources.iter().any(|name| name == kind.prefix());
        let catalog = self.catalog();
        // (A token from the environment is a sign-in too, though none is kept.)
        let github_signed = !state.sign_ins.github_token.trim().is_empty() || catalog.http().github_signed_in();
        let elsewhere = self.elsewhere.read().unwrap();
        let has = |kind: SourceKind, program: &str| {
            let of_it = |id: &str| id.split_once(':').is_some_and(|(from, _)| from.eq_ignore_ascii_case(kind.prefix()));
            state.library.iter().any(|app| of_it(&app.id) || app.name.eq_ignore_ascii_case(program))
                || state.favourites.iter().any(|app| of_it(&app.id))
                || elsewhere.apps.iter().any(|(id, name)| of_it(id) || name.eq_ignore_ascii_case(program))
        };
        let platform = self.platform.read().unwrap();
        // Their libraries are of use where their games run.
        let plays = matches!(platform.os, Os::Windows | Os::MacOs | Os::Linux);
        Noticed {
            github_unsigned: used(SourceKind::GitHub) && !github_signed,
            github_low: catalog.quota().is_some_and(|quota| {
                quota.resets_at > now_unix() && quota.remaining < quota.limit / 3
                // (as Crumpet Fetch has it)
            }),
            updates_by_hand: state
                .library
                .iter()
                .filter(|app| !settings.auto_update && app.auto_update.is_none() && !app.held)
                .filter(|app| matches!(updates.get(&app.id), Some(UpdateStatus::Available { .. })))
                .count(),
            controller: self.controller.load(Ordering::SeqCst)
                && !platform.handheld
                && platform.form_factor == FormFactor::Desktop
                && store.get_shell() != Shell::Tv
                && settings.interface.is_empty()
                && !settings.asked_about_tv
                && !store.get_ask_tv(),
            steam_unsigned: plays
                && used(SourceKind::Steam)
                && self.steam.read().unwrap().is_none()
                && has(SourceKind::Steam, "Steam"), // (not shown)
            gog_unsigned: plays
                && used(SourceKind::Gog)
                && self.gog.read().unwrap().is_none()
                && has(SourceKind::Gog, "GOG GALAXY"), // (not shown)
        }
    }

    /// Put the suggestions on their page, and how many are new since it was last looked
    /// at beside its name. Costs nothing but memory: called wherever what they rest on
    /// may have changed.
    pub(crate) fn show_tips(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let noticed = self.notice(ui);
        let (away, seen) = {
            let state = self.state.lock().unwrap();
            (state.settings.tips_away.clone(), state.settings.tips_seen.clone())
        };
        // While the page is open, what is on it is being looked at.
        let looking = store.get_page() == PAGE && !store.get_details_open();
        let on_page: Vec<String> = match looking {
            true => store.get_tips().iter().map(|tip| tip.id.to_string()).collect(),
            false => Vec::new(),
        };
        let (shown, hidden) = for_you(&noticed, &away, &on_page, now_unix());
        let new = shown.iter().filter(|one| !seen.iter().any(|id| id == one.id())).count();
        store.set_tips_new(if looking { 0 } else { new as i32 });
        store.set_tips_away(hidden as i32);
        let tips: Vec<Tip> = shown.into_iter().map(|one| self.tip(one, &noticed)).collect();
        if let Some(made) = crate::models::put(store.get_tips(), tips) {
            store.set_tips(made);
        }
        if looking {
            self.tips_were_seen(ui);
        }
    }

    fn tip(&self, one: Suggestion, noticed: &Noticed) -> Tip {
        let (title, about, action): (SharedString, SharedString, SharedString) = match one {
            Suggestion::GitHub => {
                let mut about = i18n::tr(
                    "A search then checks up to 20 projects there instead of 5, and GitHub answers 5,000 requests an hour instead of 60. Crumpet Market asks for no access to your account.",
                );
                if let Some(quota) = self.catalog().quota().filter(|_| noticed.github_low) {
                    about = format!("{about} {}", l(quota.describe(now_unix())));
                }
                (l("Sign in to GitHub"), about.into(), l("Sign in"))
            }
            Suggestion::Updates => (
                l("Update apps automatically"),
                l(
                    "Updates are waiting for you. Crumpet Market can install them as it finds them. Those that need your password or open an installer still wait for you in the Library.",
                ),
                l("Switch it on"),
            ),
            Suggestion::TvLayout => (
                l("A controller is connected"),
                l(
                    "There is a layout with large text for the sofa, which works entirely with a controller or a remote. To come back from it, open This TV at the top of its screen.",
                ),
                l("Use the TV layout"),
            ),
            Suggestion::Steam => (
                l("Sign in to Steam"),
                l(
                    "Games you already own are marked as yours instead of showing a price, with how long you have played them. Crumpet Market keeps that list on this device.",
                ),
                l("Sign in"),
            ),
            Suggestion::Gog => (
                l("Sign in to GOG"),
                l(
                    "Games you already own are marked as yours instead of showing a price. Crumpet Market keeps that list on this device.",
                ),
                l("Sign in"),
            ),
        };
        Tip { id: one.id().into(), title, about, action }
    }

    /// The page was opened: look again for a controller (one plugged in after the start),
    /// and note what is on the page as seen.
    pub fn open_tips(&self, ui: &AppWindow) {
        self.close_details(ui);
        self.look_for_controller();
        // Put in order first, and then open: from there on each keeps its place.
        self.show_tips(ui);
        ui.global::<Store>().set_page(PAGE);
        self.show_tips(ui);
    }

    fn tips_were_seen(&self, ui: &AppWindow) {
        let unseen: Vec<String> = {
            let state = self.state.lock().unwrap();
            let seen = &state.settings.tips_seen;
            let on_page = ui.global::<Store>().get_tips();
            on_page.iter().map(|tip| tip.id.to_string()).filter(|id| !seen.contains(id)).collect()
        };
        if !unseen.is_empty() {
            self.update_state(ui, |state| state.settings.tips_seen.extend(unseen));
        }
    }

    fn look_for_controller(&self) {
        let here =
            self.controller_given.unwrap_or_else(|| self.real_device && crumpet_fetch::platform::controller_attached());
        self.controller.store(here, Ordering::SeqCst);
    }

    /// Is this the second half of a double press? Where one is gone the next stands in
    /// its place, and was not what was pressed.
    fn pressed_twice(&self, id: &str) -> bool {
        let mut last = self.tip_pressed.lock().unwrap();
        let twice = last.as_ref().is_some_and(|(was, at)| was != id && at.elapsed().as_millis() < 500);
        if !twice {
            *last = Some((id.to_string(), std::time::Instant::now()));
        }
        twice
    }

    /// The button on one was pressed.
    pub fn take_tip(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        if self.pressed_twice(id) {
            return;
        }
        let on_tv = ui.global::<Store>().get_shell() == Shell::Tv;
        match Suggestion::named(id) {
            // Where the code, the window or what went wrong is shown.
            Some(Suggestion::GitHub) => self.github_signin_shown(ui),
            Some(Suggestion::Steam) => {
                self.show_settings(ui, 4, 9);
                // (One that is under way goes on: a second would put an end to it.)
                match on_tv {
                    _ if ui.global::<Store>().get_steam_state() != 0 => {}
                    true => self.steam_signin_qr(ui),
                    false => self.steam_signin(ui),
                }
            }
            Some(Suggestion::Gog) => {
                self.show_settings(ui, 4, 4);
                match on_tv {
                    _ if ui.global::<Store>().get_gog_state() != 0 => {}
                    true => self.gog_signin_phone(ui),
                    false => self.gog_signin(ui),
                }
            }
            Some(Suggestion::TvLayout) => self.set_interface(ui, 2),
            // (As its switch in Settings does: behind the PIN, where there is one.)
            Some(Suggestion::Updates) => self.request_setting(ui, Change::AutoUpdate(true)),
            None => {}
        }
    }

    /// "Not now": away for a while, and the second time for good.
    pub fn put_tip_away(&self, ui: &AppWindow, id: &str) {
        if Suggestion::named(id).is_none() || self.pressed_twice(id) {
            return;
        }
        self.update_state(ui, |state| {
            put_away(&mut state.settings.tips_away, id, now_unix());
            // Come back, it is new again.
            state.settings.tips_seen.retain(|seen| seen != id);
        });
        self.show_tips(ui);
    }

    /// Bring back all that were put away, also for good.
    pub fn bring_tips_back(&self, ui: &AppWindow) {
        // (No suggestion has an empty name. Its button comes up where the last was put away.)
        if self.pressed_twice("") {
            return;
        }
        self.update_state(ui, |state| state.settings.tips_away.clear());
        // (In their usual order, not under those that were left.)
        ui.global::<Store>().set_tips(Default::default());
        self.show_tips(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everything() -> Noticed {
        Noticed {
            github_unsigned: true,
            github_low: false,
            updates_by_hand: 3,
            controller: true,
            steam_unsigned: true,
            gog_unsigned: true,
        }
    }

    #[test]
    fn at_most_four_and_a_spent_allowance_comes_first() {
        use Suggestion::*;
        assert_eq!(for_you(&Noticed::default(), &[], &[], 0), (vec![], 0));
        assert_eq!(for_you(&everything(), &[], &[], 0).0, [Updates, TvLayout, Steam, Gog]);
        let low = Noticed { github_low: true, ..everything() };
        assert_eq!(for_you(&low, &[], &[], 0).0, [GitHub, Updates, TvLayout, Steam]);
        // An allowance spent by somebody who is signed in is no reason to sign in.
        assert_eq!(for_you(&Noticed { github_low: true, ..Noticed::default() }, &[], &[], 0).0, []);
    }

    #[test]
    fn not_now_is_thirty_days_and_the_second_time_for_good() {
        let noticed = Noticed { github_unsigned: true, ..Noticed::default() };
        let start = 1_800_000_000;
        let mut away = Vec::new();
        put_away(&mut away, "github", start);
        assert_eq!(for_you(&noticed, &away, &[], start), (vec![], 1));
        assert_eq!(for_you(&noticed, &away, &[], start + AWAY_FOR - 1), (vec![], 1));
        assert_eq!(for_you(&noticed, &away, &[], start + AWAY_FOR), (vec![Suggestion::GitHub], 0));
        put_away(&mut away, "github", start + AWAY_FOR);
        assert_eq!(away.len(), 1);
        assert_eq!(for_you(&noticed, &away, &[], start + 100 * AWAY_FOR), (vec![], 1));
        // What was put away and would not be shown anyway is not counted.
        assert_eq!(for_you(&Noticed::default(), &away, &[], start), (vec![], 0));
    }

    #[test]
    fn a_clock_that_was_wrong_does_not_keep_one_away() {
        let noticed = Noticed { github_unsigned: true, ..Noticed::default() };
        let mut away = Vec::new();
        put_away(&mut away, "github", 4_000_000_000);
        assert_eq!(for_you(&noticed, &away, &[], 1_800_000_000).0, [Suggestion::GitHub]);
    }

    #[test]
    fn what_comes_up_while_the_page_is_open_goes_last() {
        use Suggestion::*;
        let on_page = ["steam", "github"].map(String::from);
        let noticed = Noticed { github_unsigned: true, steam_unsigned: true, updates_by_hand: 1, ..Noticed::default() };
        assert_eq!(for_you(&noticed, &[], &[], 0).0, [Updates, Steam, GitHub]);
        assert_eq!(for_you(&noticed, &[], &on_page, 0).0, [Steam, GitHub, Updates]);
        // Four are there already: a fifth, however pressing, takes no one's place.
        let four = ["tv", "steam", "gog", "github"].map(String::from);
        assert_eq!(for_you(&everything(), &[], &four, 0).0, [TvLayout, Steam, Gog, GitHub]);
    }
}
