//! Questions that stand in front of an action: is the person an adult, what is the PIN,
//! restart now or later.

use crate::i18n::trn;
use crate::settings::Change;
use crate::text::l;
use crate::{App, AppWindow, Store};
use slint::{ComponentHandle, SharedString};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Something that may need an answer first: that the person is an adult, or the PIN.
#[derive(Debug, Clone)]
pub(crate) enum Guarded {
    OpenAdult(String),
    Setting(Change),
    /// Installing Crumpet Browser on a TV, for the sign-in page at this address.
    BrowserForSignIn(String),
    Install(i32),
    /// Not a guard: the first install from a source where nobody checks what is
    /// published, and its short name. The question is whether to go on.
    FirstFrom(i32, String),
    /// Not a guard: the person's first torrent download, and the question is whether
    /// what they download is shared with others.
    ShareFirst(i32),
    Remove(String),
    /// Not a guard: a server is to go back to the version before, with its data as it was
    /// then, and the question is whether the person means it. With its id, the computer it is
    /// on, and that version.
    ServerBack(String, String, String),
    /// The same, for deleting what a server that was removed had kept.
    ServerData(String, String),
    /// A row on a server's page or on Sunshine's: the page's id, and the row's key.
    ServerPress(String, String),
    /// A server to open on a TV, by its id and its name: what opens it there has to be
    /// installed first.
    ServerOpen(String, String),
    /// Not a guard: the app changed hands since it was installed, and the question
    /// is whether to install it all the same.
    Changed(i32),
    /// Not a guard: option `.0` is a version of a Mac app that its maker wants chosen, as it
    /// may need a new licence, and the question is whether to put it in.
    Upgrade(i32),
    /// Not a guard: installing option `.0` sets up its maker's own software source,
    /// and the question is whether to go on.
    AddsSource(i32),
    /// Not a guard: the store at an address was fetched and checked, and the question
    /// is whether to add it (the offer is `App::store_offer`).
    AddStore,
    /// Not a guard: the Flatpak file of option `.0` would take the place of the app of
    /// this id, which came from elsewhere, and the question is whether it may.
    Replaces(i32, String),
    /// Not a guard: a plugin somebody shares was looked at, on a TV, and the question is
    /// whether to add it.
    SharedPlugin(String),
    /// Not a guard: FUSE was added and the question is whether to restart now.
    Restart,
    /// Not a guard: translating the review at this place needs a language pack that
    /// is not on the device, and the question is whether to fetch it.
    FetchPacks(i32),
    /// Not a guard: the window was closed for the first time, and the question is
    /// whether Crumpet Market stays in the system tray or closes.
    CloseOrTray,
    /// Not a guard: a newer Crumpet Market is in place and the question is whether to restart
    /// Crumpet Market into it now.
    RestartStore,
    /// Not a guard: these apps were updated while they were open, and the question is
    /// whether to restart them now (see `reopening`).
    Reopen(Vec<crate::reopening::WasOpen>),
    /// Not a guard: updates that need the person are waiting, and the question is
    /// whether to finish them now.
    FinishUpdates,
    /// Not a guard: one app's update comes only with all of the system's, and the
    /// question is whether to install them all now.
    UpdateSystem,
    /// Not a guard: a search plugin, by its name and text, was shown with where it
    /// came from, and the question is whether to keep it.
    AddPlugin(String, String),
    /// Not a guard: the person chose to leave the TV layout for this one, and the
    /// question is whether they mean it.
    Interface(i32),
    /// Not a guard: what the person asked for comes over plain http from the
    /// internet (this address), and the question is whether to fetch it anyway.
    PlainHttp(String, AfterPlainHttp),
    /// Not a guard: installing option `.0` accepts these agreements for the person,
    /// and the question is whether they accept them.
    Accept(i32, Vec<crumpet_fetch::agreements::Agreement>),
    /// The same, for what something needs first (see `App::first_asked`).
    AcceptForFirst(Vec<crumpet_fetch::agreements::Agreement>),
    /// Not a guard: something needed first (this app's id) changed since it was last
    /// installed, and the question is whether to install it all the same.
    ChangedFirst(String),
    /// Not a guard: a store somebody runs needs Flatpak, which brings more apps with it, and
    /// the question is whether to set that up.
    SourceFirst,
    /// winget, which something needed first comes through (see `App::first_asked`).
    WingetFirst,
    /// Not a guard: the question is whether to go back to the system image before
    /// this one.
    RollBack,
    /// This change to what the system is made of: the PIN where one is wanted, then
    /// the question whether to go on.
    ChangeSystem(crumpet_fetch_install::os::Change),
    /// Not a guard: the system's makers posted news about a package in this update
    /// (the newest item's address), and the question is whether to read it first.
    News(crate::device::SystemPart, String),
    /// Installing what something needs first (see `App::first_asked`), once the PIN is given.
    First,
    /// Installing every favourite that is not here, once the PIN is given.
    Favourites,
    /// Turning on a source of apps the system ships switched off, once the PIN is given.
    TurnOn(crumpet_fetch::told::Switched),
    /// Not a guard: what this torrent (by its hash) brought does not match what its
    /// maker published, and the question is whether to delete it.
    DeleteDownload(String),
}

/// What the PIN is given for where a source of apps is turned on.
pub(crate) const TURNING_ON: &str = "turn-on"; // (not shown)

impl Guarded {
    /// Is this about installing what the open page offers? Its answer holds for that page
    /// alone.
    fn is_of_the_page(&self) -> bool {
        matches!(
            self,
            Guarded::Install(_)
                | Guarded::FirstFrom(..)
                | Guarded::ShareFirst(_)
                | Guarded::Changed(_)
                | Guarded::Upgrade(_)
                | Guarded::AddsSource(_)
                | Guarded::Replaces(..)
                | Guarded::Accept(..)
                | Guarded::PlainHttp(_, AfterPlainHttp::Install(_))
        )
    }
}

/// A question that came while another was on screen: how to put it, once that one is
/// answered.
pub(crate) type Later = Box<dyn FnOnce(&Arc<App>, &AppWindow) + Send>;

/// What goes on once the person has said to fetch an address over plain http.
#[derive(Debug, Clone)]
pub(crate) enum AfterPlainHttp {
    /// The install of this option on the open page.
    Install(i32),
    /// Looking at this search plugin.
    Plugin(String),
    /// Looking at the store at this address.
    Store(String),
    /// Playing the station or episode at the address, which is no download: here, or in
    /// another player.
    Listen { elsewhere: bool },
}

/// After three wrong PINs, how long until the next is taken: in seconds under a minute,
/// in whole minutes from there up (it grows to an hour, which nobody counts in seconds).
fn too_many_tries(seconds: u64) -> String {
    match seconds {
        0..60 => trn(
            "Too many wrong tries. Try again in {n} second.",
            "Too many wrong tries. Try again in {n} seconds.",
            seconds as usize,
        ),
        _ => trn(
            "Too many wrong tries. Try again in {n} minute.",
            "Too many wrong tries. Try again in {n} minutes.",
            seconds.div_ceil(60) as usize,
        ),
    }
}

impl App {
    /// What stands between the person and something for adults, right now.
    pub(crate) fn gate_for_adult(&self) -> crumpet_fetch::parental::Gate {
        self.state().settings.family().to_open_adult(self.adult_unlocked.load(Ordering::SeqCst))
    }

    /// Installing and removing ask for the PIN where the person chose that. Entering
    /// it clears exactly one action: `what` (`install:` or `remove:` and the app's
    /// id) must be the one it was entered for.
    pub(crate) fn needs_pin_to_install(&self, what: &str) -> bool {
        let settings = self.state().settings;
        settings.pin_for_installs && !settings.pin_hash.is_empty() && !self.take_answer(&self.install_cleared, what)
    }

    /// Does installing ask for the PIN here, whatever was answered so far?
    pub(crate) fn asks_pin_to_install(&self) -> bool {
        let settings = self.state().settings;
        settings.pin_for_installs && !settings.pin_hash.is_empty()
    }

    /// An answer the person gave for one thing, used up by that thing alone.
    pub(crate) fn take_answer(&self, given: &Mutex<Option<String>>, what: &str) -> bool {
        given.lock().unwrap().take_if(|given_for| given_for.eq_ignore_ascii_case(what)).is_some()
    }

    /// Whether the person gave an answer for this thing, leaving it in place: an
    /// install asks several questions in turn, and an answer to an early one holds
    /// while a later one (the PIN) is asked. [`Self::forget_answers`] ends them.
    pub(crate) fn answered(&self, given: &Mutex<Option<String>>, what: &str) -> bool {
        given.lock().unwrap().as_deref().is_some_and(|given_for| given_for.eq_ignore_ascii_case(what))
    }

    /// Answers given for one action that has not happened: none of them may carry
    /// over to another.
    pub(crate) fn forget_answers(&self) {
        *self.install_cleared.lock().unwrap() = None;
        *self.program_confirmed.lock().unwrap() = None;
        *self.change_accepted.lock().unwrap() = None;
        *self.upgrade_accepted.lock().unwrap() = None;
        *self.source_accepted.lock().unwrap() = None;
        *self.replace_accepted.lock().unwrap() = None;
    }

    /// Something came back that ends in a question (a repository that was looked at, an
    /// install that found a surprise): `ask` puts it now, or once the question on screen
    /// is answered. Put over it, the first one's answer would have gone to the wrong
    /// question, and what it was for would never have happened.
    pub(crate) fn when_answered(
        self: &Arc<Self>,
        ui: &AppWindow,
        ask: impl FnOnce(&Arc<App>, &AppWindow) + Send + 'static,
    ) {
        if ui.global::<Store>().get_gate() != 0 {
            self.later_questions.lock().unwrap().push_back(Box::new(ask));
            return;
        }
        ask(self, ui);
    }

    /// The question on screen is dealt with, and what it led to has asked its own: the
    /// next that waited has its turn.
    fn next_question(self: &Arc<Self>, ui: &AppWindow) {
        while ui.global::<Store>().get_gate() == 0 {
            let Some(ask) = self.later_questions.lock().unwrap().pop_front() else { return };
            ask(self, ui);
        }
    }

    /// Is a question about a plugin somebody shares on screen, or the PIN for adding it?
    pub(crate) fn asking_of_a_shared_plugin(&self) -> bool {
        let pending = self.pending.lock().unwrap();
        matches!(*pending, Some(Guarded::SharedPlugin(_) | Guarded::Setting(Change::SharedPlugin(_))))
    }

    /// Is a question about installing what the open page offers on screen?
    pub(crate) fn asking_of_the_page(&self) -> bool {
        self.pending.lock().unwrap().as_ref().is_some_and(Guarded::is_of_the_page)
    }

    /// The page that is open is another app's now (a link can open one while a question
    /// is up): a question about installing the one before goes with its page. Its answer
    /// would have counted for the app that took its place.
    pub(crate) fn close_the_page_s_question(self: &Arc<Self>, ui: &AppWindow) {
        // (Nor what is asked about the server on it. The updates that wait go on behind that one:
        // no answer to it begins them again.)
        let of_a_server = matches!(
            *self.pending.lock().unwrap(),
            Some(Guarded::ServerBack(..) | Guarded::ServerData(..) | Guarded::ServerPress(..))
        );
        if of_a_server || self.asking_of_the_page() {
            self.gate_cancel(ui);
        }
    }

    /// Put the question on screen: 1 "are you an adult?", 2 the PIN, 3 a new PIN,
    /// 4 the new PIN again. What was being done waits for the answer.
    pub(crate) fn ask(&self, ui: &AppWindow, kind: i32, title: &str, text: &str, waiting: Guarded) {
        *self.pending.lock().unwrap() = Some(waiting);
        let store = ui.global::<Store>();
        store.set_gate_title(l(title));
        store.set_gate_text(l(text));
        store.set_gate_error(SharedString::new());
        store.set_gate_no(l("No"));
        store.set_gate_yes(l("Yes, I am 18 or over"));
        store.set_gate(kind);
    }

    /// It is not what it was when the person installed it (`changes`, a sentence each):
    /// whether to go on all the same.
    pub(crate) fn ask_about_changes(&self, ui: &AppWindow, title: &str, changes: &[String], waiting: Guarded) {
        let said: Vec<String> = changes.iter().map(|change| crate::i18n::tr(change)).collect();
        let text = format!("{} {}", said.join(" "), crate::i18n::tr("Go on only if you trust the change."));
        self.ask(ui, 1, title, &text, waiting);
        let store = ui.global::<Store>();
        store.set_gate_no(l("Not now"));
        store.set_gate_yes(l("Install anyway"));
    }

    /// What the person asked for comes over plain http from the internet: said
    /// plainly, with what a checksum can and cannot do about it, and fetched only on
    /// a yes. `checked` is whether a published checksum will be checked (`None`
    /// where there is none to be had, as for a plugin or a list).
    pub(crate) fn ask_plain_http(
        &self,
        ui: &AppWindow,
        url: &str,
        host: &str,
        checked: Option<bool>,
        then: AfterPlainHttp,
    ) {
        let risk = format!(
            "{host} sends this over plain http, without encryption. Anyone between you and {host}, such as others on the same Wi-Fi or your internet provider, can see what you fetch and swap it for something harmful."
        );
        let check = match checked {
            Some(true) => "Crumpet Market still checks it against the checksum its source publishes, which would catch a swapped file.",
            Some(false) => "Its source publishes no checksum, so Crumpet Market cannot tell whether it was changed. Go on only if you trust the network you are on.",
            None => "Crumpet Market cannot tell whether it was changed on the way. Go on only if you trust the network you are on.",
        };
        let text = format!("{} {}", crate::i18n::tr(&risk), crate::i18n::tr(check));
        self.ask(ui, 1, "This download is not encrypted", "", Guarded::PlainHttp(url.to_string(), then));
        let store = ui.global::<Store>();
        store.set_gate_text(text.into());
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l("Download anyway"));
    }

    /// The window is being closed. The first time, where there is a tray to stay in,
    /// the person is asked what closing should mean: the answer is theirs, and a
    /// program that stays running unasked is a surprise. True when the question was
    /// put (and the window must stay for the answer). Not asked of someone who has
    /// already chosen in Settings, by switching the tray off.
    pub fn ask_about_closing(&self, ui: &AppWindow) -> bool {
        let settings = self.state().settings;
        if settings.asked_about_close || settings.quit_on_close {
            return false;
        }
        let store = ui.global::<Store>();
        // Not in the TV layout, whose Settings have no word of a tray: there closing
        // does what it did before.
        if store.get_shell() == crate::Shell::Tv {
            return false;
        }
        // Another question is on screen and something waits on its answer (an
        // install on its PIN, a restart): that one stands, and the window with it.
        // Putting this one over it would drop what was waiting without a word.
        if store.get_gate() != 0 {
            return true;
        }
        // Closed from the taskbar while minimised: brought up, to be seen.
        ui.window().set_minimized(false);
        self.ask(
            ui,
            1,
            "When you close this window",
            "Crumpet Market can stay in the system tray, where it goes on looking for updates, or close completely. You can change this in Settings.",
            Guarded::CloseOrTray,
        );
        store.set_gate_no(l("Close Crumpet Market"));
        store.set_gate_yes(l("Keep it in the tray"));
        true
    }

    /// What closing the window means from now on, as the person chose it.
    pub(crate) fn choose_on_close(&self, ui: &AppWindow, keep_in_tray: bool) {
        self.update_state(ui, |state| {
            state.settings.quit_on_close = !keep_in_tray;
            state.settings.asked_about_close = true;
        });
        self.refresh_settings(ui);
        crate::tray::show_tray(keep_in_tray);
    }

    /// Close the window, which the person asked for before the question came: into
    /// the tray, or for good. Not for good while something is being installed, which
    /// that would cut off.
    fn close_as_chosen(&self, ui: &AppWindow) {
        if !self.state().settings.quit_on_close {
            self.window_closed_to_tray();
            let _ = ui.hide();
            return;
        }
        if self.working(ui) {
            self.toast(ui, "Something is still being installed. Close Crumpet Market when it has finished.", true);
            return;
        }
        let _ = ui.hide();
        let _ = slint::quit_event_loop();
    }

    /// FUSE has been added and works from the next restart: now, or later? `name` is
    /// the app that needs it.
    pub(crate) fn ask_restart(&self, ui: &AppWindow, name: &str) {
        let title = crate::i18n::tr(&"Restart this device to run {name}.".replace(crumpet_fetch::told::NAME, name));
        self.ask(
            ui,
            1,
            "",
            "Crumpet Market has added FUSE to this system, which this app needs. It starts working after a restart.",
            Guarded::Restart,
        );
        let store = ui.global::<Store>();
        store.set_gate_title(title.into());
        store.set_gate_no(l("Restart later"));
        store.set_gate_yes(l("Restart now"));
    }

    /// One of the things to read under the question: a page, opened where it is
    /// published, or "More info", which stays with the question and opens nothing.
    pub fn gate_read(&self, ui: &AppWindow, at: i32) {
        let store = ui.global::<Store>();
        let Some(link) = slint::Model::row_data(&store.get_gate_links(), at.max(0) as usize) else { return };
        if !link.url.is_empty() {
            return self.open_address(ui, &link.url);
        }
        let more = std::mem::take(&mut *self.gate_more.lock().unwrap());
        store.set_gate_text(more.into());
        store.set_gate_links(slint::ModelRc::default());
    }

    pub(crate) fn close_gate(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_gate(0);
        store.set_gate_error(SharedString::new());
        store.set_gate_links(slint::ModelRc::default());
    }

    /// The person stepped back from the question: nothing happens.
    pub fn gate_cancel(self: &Arc<Self>, ui: &AppWindow) {
        self.stepped_back(ui);
        if self.asking_of_a_shared_plugin() {
            self.look_cancelled(&ui.global::<Store>());
        }
        *self.pending.lock().unwrap() = None;
        self.first_refused(ui);
        self.forget_offer();
        self.forget_answers();
        *self.new_pin.lock().unwrap() = None;
        self.close_gate(ui);
        self.refresh_settings(ui);
        self.next_question(ui);
    }

    /// The person said no to a question about an install. One of several updates: those
    /// after it are not begun either (unless something is still being installed: they go
    /// on behind that).
    fn stepped_back(&self, ui: &AppWindow) {
        if self.asking_of_the_page() {
            if self.installing.lock().unwrap().is_none() {
                self.stop_updates(ui);
            }
            self.stop_aur_updates(ui);
        }
    }

    /// The question on screen is answered.
    pub fn gate_answer(self: &Arc<Self>, ui: &AppWindow, yes: bool) {
        // (Whether to share what is downloaded is no word on the download itself.)
        if !yes && !matches!(*self.pending.lock().unwrap(), Some(Guarded::ShareFirst(_))) {
            self.stepped_back(ui);
        }
        self.take_answer_to_gate(ui, yes);
        self.next_question(ui);
    }

    /// The answer to "are you 18 or over?". A yes is remembered; a no changes nothing.
    /// And that to every other question there is.
    fn take_answer_to_gate(self: &Arc<Self>, ui: &AppWindow, yes: bool) {
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::Restart)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            // Not in the middle of an update: the device going off then can leave
            // the system half changed.
            if yes && self.working(ui) {
                self.toast(ui, "Something is still being installed. Restart when it has finished.", true);
                return;
            }
            match yes.then(|| (self.restart)()) {
                Some(Ok(())) => self.toast(ui, "Restarting…", false),
                Some(Err(e)) => {
                    self.toast(ui, &format!("Couldn't restart from here ({e}). Restart from your system's menu."), true)
                }
                None => self.toast(ui, "It will run after the next restart.", false),
            }
            return;
        }
        let first = match &*self.pending.lock().unwrap() {
            Some(Guarded::FirstFrom(index, source)) => Some((*index, source.clone())),
            _ => None,
        };
        if let Some((index, source)) = first {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                if source == crate::safety::FROM_TORRENT {
                    // Asked again the next time: only this one install goes ahead.
                    *self.program_confirmed.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
                } else {
                    // Said once for each source: it is not news the second time.
                    self.update_state(ui, |state| state.settings.warned_sources.push(source));
                }
                self.install(ui, index);
            }
            return;
        }
        let sharing = match &*self.pending.lock().unwrap() {
            Some(Guarded::ShareFirst(index)) => Some(*index),
            _ => None,
        };
        if let Some(index) = sharing {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            // Either answer is the answer: asked once, and the download goes ahead.
            self.update_state(ui, |state| {
                state.settings.torrent_share = yes;
                state.settings.torrent_share_asked = true;
            });
            if let Some(client) = &self.torrents {
                client.share_by_default(yes);
            }
            self.show_torrent_client(ui);
            self.install(ui, index);
            return;
        }
        let deleting = match &*self.pending.lock().unwrap() {
            Some(Guarded::DeleteDownload(hash)) => Some(hash.clone()),
            _ => None,
        };
        if let Some(hash) = deleting {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.delete_download(ui, &hash);
            }
            return;
        }
        let accepting = match &*self.pending.lock().unwrap() {
            Some(Guarded::Accept(index, owed)) => Some((*index, owed.clone())),
            _ => None,
        };
        if let Some((index, owed)) = accepting {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.accept(ui, owed);
                self.install(ui, index);
            }
            return;
        }
        let of_first = self.pending.lock().unwrap().take_if(|waiting| {
            matches!(waiting, Guarded::AcceptForFirst(_) | Guarded::ChangedFirst(_) | Guarded::SourceFirst)
        });
        if let Some(asked) = of_first {
            self.close_gate(ui);
            match yes {
                true => {
                    match asked {
                        Guarded::AcceptForFirst(owed) => self.accept(ui, owed),
                        Guarded::ChangedFirst(id) => *self.change_accepted.lock().unwrap() = Some(id),
                        _ => self.toast(ui, &format!("Setting up {}…", "Flatpak"), false), // (not shown)
                    }
                    self.first_allowed(ui);
                }
                false => self.first_refused(ui),
            }
            return;
        }
        let changed = match &*self.pending.lock().unwrap() {
            Some(Guarded::Changed(index)) => Some(*index),
            _ => None,
        };
        if let Some(index) = changed {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                // Asked again at the next install, if it is still not what was seen.
                *self.change_accepted.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
                self.install(ui, index);
            }
            return;
        }
        let upgrading = match &*self.pending.lock().unwrap() {
            Some(Guarded::Upgrade(index)) => Some(*index),
            _ => None,
        };
        if let Some(index) = upgrading {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                *self.upgrade_accepted.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
                self.install(ui, index);
            }
            return;
        }
        let sourcing = match &*self.pending.lock().unwrap() {
            Some(Guarded::AddsSource(index)) => Some(*index),
            _ => None,
        };
        if let Some(index) = sourcing {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                // For this install only: asked again the next time.
                *self.source_accepted.lock().unwrap() = Some(self.current.lock().unwrap().id.clone());
                self.install(ui, index);
            }
            return;
        }
        let replacing = match &*self.pending.lock().unwrap() {
            Some(Guarded::Replaces(index, flatpak)) => Some((*index, flatpak.clone())),
            _ => None,
        };
        if let Some((index, flatpak)) = replacing {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                // For this install, and for that app alone.
                let here = self.current.lock().unwrap().id.clone();
                *self.replace_accepted.lock().unwrap() = Some((here, flatpak));
                self.install(ui, index);
            }
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::FinishUpdates)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                // Asked for by the person now: passwords and installers may appear.
                // Not firmware: that is never brought along by a question that came
                // up by itself, only by a button the person went to.
                self.update_all(ui);
                self.update_system(ui);
                self.update_aur_packages(ui);
            } else {
                self.toast(ui, "They wait in your Library until you are ready.", false);
            }
            return;
        }
        let plain = match &*self.pending.lock().unwrap() {
            Some(Guarded::PlainHttp(url, then)) => Some((url.clone(), then.clone())),
            _ => None,
        };
        if let Some((url, then)) = plain {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if let (true, AfterPlainHttp::Listen { elsewhere }) = (yes, &then) {
                self.listen_plainly(ui, &url, *elsewhere);
            } else if yes {
                crumpet_fetch::http::allow_plain_http(&url);
                match then {
                    AfterPlainHttp::Install(index) => self.install(ui, index),
                    AfterPlainHttp::Plugin(from) => self.add_torrent_plugin(ui, &from),
                    AfterPlainHttp::Store(address) => self.look_at_store(ui, &address),
                    AfterPlainHttp::Listen { .. } => {}
                }
            }
            return;
        }
        let layout = match &*self.pending.lock().unwrap() {
            Some(Guarded::Interface(mode)) => Some(*mode),
            _ => None,
        };
        if let Some(mode) = layout {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.apply_interface(ui, mode);
            } else {
                self.refresh_settings(ui);
            }
            return;
        }
        let plugin = match &*self.pending.lock().unwrap() {
            Some(Guarded::AddPlugin(name, text)) => Some((name.clone(), text.clone())),
            _ => None,
        };
        if let Some((name, text)) = plugin {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.keep_torrent_plugin(ui, &name, &text);
            }
            return;
        }
        let shared = match &*self.pending.lock().unwrap() {
            Some(Guarded::SharedPlugin(id)) => Some(id.clone()),
            _ => None,
        };
        if let Some(id) = shared {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            self.answer_look(ui, &id, yes);
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::AddStore)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            self.answer_store(ui, yes);
            return;
        }
        let news = match &*self.pending.lock().unwrap() {
            Some(Guarded::News(part, link)) => Some((*part, link.clone())),
            _ => None,
        };
        if let Some((part, link)) = news {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            self.answer_news(ui, part, &link, yes);
            return;
        }
        let of_a_server = {
            let mut pending = self.pending.lock().unwrap();
            pending.take_if(|one| matches!(one, Guarded::ServerBack(..) | Guarded::ServerData(..)))
        };
        if let Some(asked) = of_a_server {
            self.close_gate(ui);
            match asked {
                Guarded::ServerBack(id, at, before) if yes => self.server_goes_back(ui, &id, &at, before),
                Guarded::ServerData(id, at) if yes => self.server_data_goes(ui, &id, &at),
                _ => {}
            }
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::RollBack)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.roll_back(ui);
            }
            return;
        }
        let changing = match &*self.pending.lock().unwrap() {
            Some(Guarded::ChangeSystem(change)) => Some(change.clone()),
            _ => None,
        };
        if let Some(change) = changing.filter(|_| ui.global::<Store>().get_gate() == 1) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.change_system(ui, change);
            }
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::UpdateSystem)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.update_system(ui);
            }
            return;
        }
        let fetch_for = match &*self.pending.lock().unwrap() {
            Some(Guarded::FetchPacks(index)) => Some(*index),
            _ => None,
        };
        if let Some(index) = fetch_for {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            if yes {
                self.fetch_packs_and_translate(ui, index);
            }
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::CloseOrTray)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            self.choose_on_close(ui, yes);
            self.close_as_chosen(ui);
            return;
        }
        let reopening = match &*self.pending.lock().unwrap() {
            Some(Guarded::Reopen(apps)) => Some(apps.clone()),
            _ => None,
        };
        if let Some(apps) = reopening {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            match yes {
                true => self.reopen(ui, apps),
                false => self.toast(ui, "The new version starts the next time you open the app.", false),
            }
            return;
        }
        if matches!(*self.pending.lock().unwrap(), Some(Guarded::RestartStore)) {
            *self.pending.lock().unwrap() = None;
            self.close_gate(ui);
            match yes {
                true => self.restart_into_new(ui),
                false => self.toast(ui, "The new Crumpet Market starts the next time you open it.", false),
            }
            return;
        }
        if ui.global::<Store>().get_gate() != 1 || !yes {
            self.gate_cancel(ui);
            return;
        }
        self.update_state(ui, |state| state.settings.adult_confirmed = true);
        self.close_gate(ui);
        self.carry_on(ui);
    }

    /// Four digits were entered at the gate.
    pub fn gate_pin(self: &Arc<Self>, ui: &AppWindow, entry: &str) {
        self.take_pin(ui, entry);
        self.next_question(ui);
    }

    fn take_pin(self: &Arc<Self>, ui: &AppWindow, entry: &str) {
        use crumpet_fetch::parental;
        let store = ui.global::<Store>();
        match store.get_gate() {
            2 => {
                // After three wrong in a row, a wait before the next is taken.
                let now = crate::state::now_unix();
                if let Some(seconds) = self.state.lock().unwrap().settings.pin_wait(now) {
                    store.set_gate_error(too_many_tries(seconds).into());
                    return;
                }
                let settings = self.state().settings;
                let right = settings.family().is_the_pin(entry);
                if !right || settings.pin_misses > 0 {
                    self.update_state(ui, |state| state.settings.pin_entered(right, now));
                }
                if right {
                    // Given to open adult content, it holds for the rest of this
                    // sitting; given for anything else, it covers that one thing.
                    if matches!(*self.pending.lock().unwrap(), Some(Guarded::OpenAdult(_))) {
                        self.adult_unlocked.store(true, Ordering::SeqCst);
                    }
                    self.close_gate(ui);
                    self.carry_on(ui);
                } else {
                    store.set_gate_error(l("That is not the PIN. Try again."));
                }
            }
            3 => {
                if parental::valid_pin(entry) {
                    *self.new_pin.lock().unwrap() = Some(entry.to_string());
                    store.set_gate_title(l("Enter the new PIN again"));
                    store.set_gate_text(l("To be sure it is the one you meant."));
                    store.set_gate_error(SharedString::new());
                    store.set_gate(4);
                }
            }
            4 => {
                let first = self.new_pin.lock().unwrap().take();
                if first.as_deref() == Some(entry) && parental::valid_pin(entry) {
                    let saved = self.saved_state(ui, |state| {
                        let mut family = state.settings.family();
                        family.set_pin(entry);
                        state.settings.set_family(family);
                    });
                    *self.pending.lock().unwrap() = None;
                    self.close_gate(ui);
                    self.refresh_settings(ui);
                    // (Not saved, it is asked for until Crumpet Market closes and gone
                    // after that: what went wrong is what is said.)
                    if saved {
                        self.toast(ui, "The PIN is set. Remember it: it cannot be shown again.", false);
                    }
                } else {
                    store.set_gate_title(l("Choose a PIN"));
                    store.set_gate_text(l("Those two were not the same. Choose four digits."));
                    store.set_gate(3);
                }
            }
            _ => {}
        }
    }

    /// Do what was waiting on the answer.
    pub(crate) fn carry_on(self: &Arc<Self>, ui: &AppWindow) {
        let Some(waiting) = self.pending.lock().unwrap().take() else { return };
        match waiting {
            Guarded::OpenAdult(id) => self.open(ui, &id),
            Guarded::Install(index) => {
                let here = self.current.lock().unwrap().id.clone();
                *self.install_cleared.lock().unwrap() = Some(format!("install:{here}"));
                self.install(ui, index);
            }
            Guarded::First => self.first_allowed(ui),
            Guarded::WingetFirst => self.winget_allowed(ui),
            Guarded::BrowserForSignIn(url) => {
                *self.install_cleared.lock().unwrap() = Some("install:browser".to_string());
                self.open_on_tv(ui, url);
            }
            Guarded::Favourites => {
                *self.install_cleared.lock().unwrap() = Some("install:favourites".to_string());
                self.install_favourites(ui);
            }
            Guarded::TurnOn(what) => {
                *self.install_cleared.lock().unwrap() = Some(TURNING_ON.to_string());
                match what {
                    crumpet_fetch::told::Switched::Flathub => self.turn_on_flathub(ui),
                    crumpet_fetch::told::Switched::Multilib => self.turn_on_multilib(ui),
                }
            }
            Guarded::Remove(id) => {
                *self.install_cleared.lock().unwrap() = Some(format!("remove:{id}"));
                self.remove_from_library(ui, &id);
            }
            Guarded::ServerBack(..) | Guarded::ServerData(..) => {}
            Guarded::ServerPress(page, key) => {
                let what = format!("{page}:{key}");
                *self.install_cleared.lock().unwrap() = Some(what.clone());
                self.press_server_after_pin(ui, &page, &key);
                // (Not done after all: the next press asks for the PIN again.)
                self.take_answer(&self.install_cleared, &what);
            }
            Guarded::ServerOpen(id, name) => {
                *self.install_cleared.lock().unwrap() = Some(format!("open:{id}")); // (not shown)
                self.open_server(ui, id, name);
            }
            Guarded::Setting(change) => self.apply_setting(ui, change),
            Guarded::ChangeSystem(change) => {
                *self.install_cleared.lock().unwrap() = Some("system".to_string()); // (not shown)
                self.ask_change(ui, change);
            }
            Guarded::Restart
            | Guarded::FetchPacks(..)
            | Guarded::CloseOrTray
            | Guarded::RestartStore
            | Guarded::Reopen(..)
            | Guarded::FinishUpdates
            | Guarded::UpdateSystem
            | Guarded::News(..)
            | Guarded::RollBack
            | Guarded::AddPlugin(..)
            | Guarded::Interface(..)
            | Guarded::PlainHttp(..)
            | Guarded::Changed(..)
            | Guarded::Upgrade(..)
            | Guarded::AddsSource(..)
            | Guarded::Replaces(..)
            | Guarded::AddStore
            | Guarded::SharedPlugin(..)
            | Guarded::FirstFrom(..)
            | Guarded::ShareFirst(..)
            | Guarded::DeleteDownload(..)
            | Guarded::Accept(..)
            | Guarded::ChangedFirst(..)
            | Guarded::SourceFirst
            | Guarded::AcceptForFirst(..) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_wait_after_wrong_pins_is_said_in_minutes() {
        assert_eq!(super::too_many_tries(1), "Too many wrong tries. Try again in 1 second.");
        assert_eq!(super::too_many_tries(30), "Too many wrong tries. Try again in 30 seconds.");
        assert_eq!(super::too_many_tries(60), "Too many wrong tries. Try again in 1 minute.");
        assert_eq!(super::too_many_tries(3600), "Too many wrong tries. Try again in 60 minutes.");
    }
}
