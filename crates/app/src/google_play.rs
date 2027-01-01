//! Google Play and microG on a Linux, in the Android that runs there (see Crumpet Fetch's
//! `teacake`, which does the work): the question before the first app from Google Play, the
//! apps that come from there later, and microG, in Plugins.

use crate::cards::MICROG_CARD;
use crate::gate::Guarded;
use crate::i18n::tr;
use crate::state::now_unix;
use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::teacake::{before_a_fresh_android, before_google_play, googles_terms, PlayHere, STARTS_OVER};
use crumpet_fetch_install::install::{Action, ForApp};
use crumpet_fetch_install::teacake::{self, MicroG, With};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often to look whether an app has come from Google Play: soon after the person went
/// there, then less and less. (Each look starts Teacake.)
const SOON: Duration = Duration::from_secs(10);
const SELDOM: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(crate) struct Play {
    /// The person said yes to setting it up, for the install of this app that is about to happen.
    accepted: Mutex<Option<String>>,
    /// And to an Android that starts empty for it.
    starts_over: Mutex<Option<String>>,
    /// When to look for apps from there next, and how long to wait after that.
    next_look: Mutex<Option<(Instant, Duration)>>,
    microg: Mutex<MicroG>,
}

/// `Store.microg` (ui/types.slint).
mod microg {
    pub const NOT_OFFERED: i32 = 0;
    pub const CAN_BE_ADDED: i32 = 1;
    pub const BEING_ADDED: i32 = 2;
    pub const HERE: i32 = 3;
}

/// Each sentence in the person's language, as paragraphs.
fn paragraphs(said: &[&str]) -> String {
    said.iter().map(|line| tr(line)).collect::<Vec<_>>().join("\n\n")
}

impl App {
    /// Before the first app from Google Play, which has to be put on this computer for it:
    /// what that means, in one question. True when it was asked (the install waits).
    pub(crate) fn asks_to_set_up_play(&self, ui: &AppWindow, index: i32, here: &str) -> bool {
        let sets_up = {
            let current = self.current.lock().unwrap();
            let option = current.release().and_then(|release| release.options.get(index.max(0) as usize));
            option.is_some_and(|option| option.plan.action == Action::SetUpGooglePlay)
        };
        let platform = self.platform.read().unwrap().clone();
        // (Set up for another app since this page was read, there is nothing to ask. Nor where
        // the install will only say that the app is here already, from elsewhere.)
        let refused = sets_up && {
            let state = self.state();
            let app = ForApp { id: here, here: state.installed(here) };
            let package = here.rsplit(':').next().unwrap_or_default();
            teacake::not_from_elsewhere(&self.dirs, Some(app), package).is_err()
        };
        if !sets_up || refused || platform.google_play_here() == PlayHere::Ready {
            return false;
        }
        if self.answered(&self.play.accepted, here) {
            let fresh = platform.google_play_here() == PlayHere::StartsOver;
            return fresh && !self.answered(&self.play.starts_over, here) && self.ask_for_a_fresh_android(ui, index);
        }
        let for_microg = *self.play.microg.lock().unwrap() == MicroG::Here && teacake::droidloom_is_here(&self.dirs);
        let text = paragraphs(&before_google_play(&platform, for_microg));
        self.ask(ui, 1, "Set up Google Play?", &text, Guarded::SetsUpPlay(index));
        let store = ui.global::<Store>();
        let terms = crate::agreements::link_row(&googles_terms());
        store.set_gate_links(ModelRc::new(VecModel::from(vec![terms])));
        store.set_gate_no(l("Not now"));
        store.set_gate_yes(l("Set up and install"));
        true
    }

    /// Android has apps already, and takes Google Play in only when it starts empty: a question
    /// of its own, in which Yes is not the button that stands out.
    fn ask_for_a_fresh_android(&self, ui: &AppWindow, index: i32) -> bool {
        self.ask(
            ui,
            1,
            "Start with an empty Android?",
            &paragraphs(&before_a_fresh_android()),
            Guarded::StartsOver(index),
        );
        let store = ui.global::<Store>();
        store.set_gate_careful(true);
        store.set_gate_no(l("Keep my Android apps"));
        store.set_gate_yes(l("Start empty and install"));
        true
    }

    pub(crate) fn fresh_android_answered(self: &Arc<Self>, ui: &AppWindow, index: i32, yes: bool) {
        if !yes {
            return self.forget_answers();
        }
        *self.play.starts_over.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
        self.install(ui, index);
    }

    /// What the install of this app may do beside what is agreed to for good.
    pub(crate) fn play_allows(&self, here: &str) -> Option<String> {
        self.answered(&self.play.starts_over, here).then(|| STARTS_OVER.to_string())
    }

    /// The person removed this app inside Android: the library and its page follow.
    pub(crate) fn gone_from_android(self: &Arc<Self>, ui: &AppWindow, id: &str, name: &str) {
        self.update_state(ui, |state| {
            state.remove(id);
        });
        let store = ui.global::<Store>();
        if store.get_app().id.as_str().eq_ignore_ascii_case(id) && store.get_install_state() != 1 {
            store.set_install_state(0);
            store.set_installed_version(Default::default());
        }
        self.tell_of_android_apps();
        self.refresh(ui);
        self.toast(ui, &format!("{name} isn't in Android any more. Install it again to use it."), true);
    }

    /// The answer to it.
    pub(crate) fn play_answered(self: &Arc<Self>, ui: &AppWindow, index: i32, yes: bool) {
        if !yes {
            return;
        }
        self.accept(ui, vec![googles_terms()]);
        // For this install only: one that did not go through is asked about again.
        *self.play.accepted.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
        self.install(ui, index);
    }

    pub(crate) fn forget_play_answer(&self) {
        *self.play.accepted.lock().unwrap() = None;
        *self.play.starts_over.lock().unwrap() = None;
    }

    /// Find out what Google Play is here, for the catalog to offer its apps by. (Another
    /// device than this one is as it was described.)
    pub(crate) fn know_google_play(&self) {
        if self.real_device && self.platform.read().unwrap().runs_android() {
            let is = teacake::google_play_here(&self.dirs);
            self.platform.write().unwrap().know_google_play(is);
        }
    }

    /// An install by way of Google Play has ended, whichever way: what is here may have
    /// changed, and the app may still come.
    pub(crate) fn play_install_ended(self: &Arc<Self>, ui: &AppWindow, action: &Action) {
        if !matches!(action, Action::GooglePlay | Action::SetUpGooglePlay) {
            return;
        }
        *self.play.next_look.lock().unwrap() = Some((Instant::now() + SOON, SOON));
        if *action == Action::SetUpGooglePlay {
            self.know_google_play();
            self.rebuild_catalog();
            // (It may have taken microG's place.)
            self.look_at_microg(ui);
        }
    }

    /// Put the apps that have come from Google Play since the person went there into the
    /// library. (While one is being waited for, its own install looks.)
    pub(crate) fn look_for_play(self: &Arc<Self>) {
        if !self.platform.read().unwrap().runs_android() || self.installing.lock().unwrap().is_some() {
            return;
        }
        {
            let mut next = self.play.next_look.lock().unwrap();
            let wait = match *next {
                Some((at, _)) if Instant::now() < at => return,
                Some((_, wait)) => (wait * 2).min(SELDOM),
                // (As Crumpet Market starts.)
                None => SOON,
            };
            *next = Some((Instant::now() + wait, wait));
        }
        self.job(
            |app| {
                // (As it is saved: what is only remembered here could still be lost.)
                let saved = app.library_on_disk.lock().unwrap().clone();
                teacake::kept_from_play(&app.dirs, &saved)
            },
            |app, ui, came| {
                if came.is_empty() {
                    return;
                }
                let store = ui.global::<Store>();
                for app_here in came {
                    let entry = app_here.entry(now_unix());
                    let on_its_page = store.get_app().id.as_str().eq_ignore_ascii_case(&entry.id);
                    if on_its_page && store.get_install_state() != 1 {
                        store.set_install_state(0);
                        store.set_installed_version(crate::details::version_on_page(Some(&entry)));
                    }
                    if app.state().installed(&entry.id).is_none() {
                        app.toast(ui, &format!("{} is in your library", entry.name), false);
                    }
                    app.update_state(ui, |state| state.record_install(entry));
                }
                app.tell_of_android_apps();
                app.refresh(ui);
            },
        );
    }

    fn on_a_tv(&self) -> bool {
        self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Tv
    }

    /// Find out whether microG is here or could be, for Plugins.
    pub(crate) fn look_at_microg(self: &Arc<Self>, ui: &AppWindow) {
        if !self.real_device || !self.platform.read().unwrap().runs_android() {
            return self.show_microg(&ui.global::<Store>());
        }
        self.job(
            |app| *app.play.microg.lock().unwrap() = teacake::microg_here(&app.dirs, app.on_a_tv()),
            |app, ui, ()| app.show_microg(&ui.global::<Store>()),
        );
    }

    pub(crate) fn show_microg(&self, store: &Store) {
        if store.get_microg() == microg::BEING_ADDED {
            return;
        }
        let offered = self.android_offered.load(Ordering::SeqCst);
        // (In Droidloom it has no settings of its own in the app menu.)
        store.set_microg_settings(!teacake::droidloom_is_here(&self.dirs));
        store.set_microg(match *self.play.microg.lock().unwrap() {
            _ if !offered => microg::NOT_OFFERED,
            MicroG::NotOffered => microg::NOT_OFFERED,
            MicroG::CanBeAdded => microg::CAN_BE_ADDED,
            MicroG::Here => microg::HERE,
        });
    }

    /// For tests and pictures: what would be found out about microG.
    #[doc(hidden)]
    pub fn pretend_microg(&self, ui: &AppWindow, is: MicroG) {
        *self.play.microg.lock().unwrap() = is;
        self.show_microg(&ui.global::<Store>());
    }

    /// "Add microG" was pressed: a question first where the system is changed for it.
    pub(crate) fn add_microg(self: &Arc<Self>, ui: &AppWindow) {
        // (On a TV its row is there to press also once it is added.)
        if ui.global::<Store>().get_microg() != microg::CAN_BE_ADDED {
            return;
        }
        let said = teacake::before_microg(&self.dirs, &self.platform.read().unwrap());
        if said.is_empty() {
            return self.microg_wanted(ui);
        }
        self.ask(ui, 1, "Add microG?", &paragraphs(&said), Guarded::AddsMicroG);
        let store = ui.global::<Store>();
        store.set_gate_no(l("Not now"));
        store.set_gate_yes(l("Add microG"));
    }

    pub(crate) fn microg_wanted(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        if store.get_microg() != microg::CAN_BE_ADDED {
            return;
        }
        if self.working(ui) {
            return self.toast(ui, "Something is still being installed. Try again when it has finished.", true);
        }
        self.microg_begins(ui);
        self.job(
            |app| {
                let done = teacake::set_up(app.catalog().http().as_ref(), &app.dirs, With::MicroG, &mut |_, _| true);
                if app.real_device {
                    *app.play.microg.lock().unwrap() = teacake::microg_here(&app.dirs, app.on_a_tv());
                }
                done
            },
            |app, ui, done| app.microg_ended(ui, done),
        );
    }

    /// An install under way like any other: what is pressed meanwhile waits its turn, and it is
    /// let finish, since the system may be at work.
    #[doc(hidden)]
    pub fn microg_begins(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_microg(microg::BEING_ADDED);
        *self.installing.lock().unwrap() = Some((MICROG_CARD.to_string(), "microG".to_string()));
        self.install_changes_system.store(true, Ordering::SeqCst);
        store.set_install_progress(0.0);
        store.set_install_step(l("Adding microG…"));
        self.show_activity(ui);
    }

    /// What came of it (`true`: after a restart). What waited goes on.
    #[doc(hidden)]
    pub fn microg_ended(self: &Arc<Self>, ui: &AppWindow, done: crumpet_fetch::Result<bool>) {
        let app = self;
        let store = ui.global::<Store>();
        store.set_microg(microg::CAN_BE_ADDED);
        app.show_microg(&store);
        *app.installing.lock().unwrap() = None;
        app.install_changes_system.store(false, Ordering::SeqCst);
        store.set_install_step(Default::default());
        match done {
            Ok(false) => app.toast(ui, "microG is added.", false),
            Ok(true) => app.toast(ui, "microG is added. It starts working after you restart this computer.", false),
            Err(crumpet_fetch::Error::Cancelled) => app.toast(ui, "microG was not added.", false),
            Err(e) => {
                let told = e.told("microG");
                let why = match told.detail.is_empty() {
                    true => tr(&told.summary),
                    false => format!("{} {}", tr(&told.summary), tr(&told.detail)),
                };
                app.toast(ui, &why, true);
            }
        }
        app.show_activity(ui);
        app.next_in_line(ui);
        app.when_idle(ui);
    }
}
