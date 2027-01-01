//! What goes on while the window is gone and the program is not.
//!
//! On Android a download outlives its window: Crumpet Market is swiped away from the
//! recent apps, or Android makes the window anew (the device's language is changed), and
//! the program goes on for as long as its notification stays. Whoever pressed Install
//! wants the app, so the download is finished, and the app is written into the library
//! by whoever fetched it, not only once a window hears of it. The next window
//! takes up what is still under way, with its progress, its Cancel and its Pause, and
//! says how it ended.
//!
//! On a computer the program ends with its window (or stays in the tray with it), and
//! nothing here is used.

use crate::activity::{is_there, InstallEvent};
use crate::music::End;
use crate::text::l;
use crate::{App, AppWindow, Store, Waiting};
use crumpet_fetch::library::{now_unix, Library, Opened};
use crumpet_fetch::{Error, Result};
use crumpet_fetch_install::install::{self, finish, Outcome};
use slint::ComponentHandle;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// What one window leaves for the next: one for the whole program (`Options::carried`).
#[derive(Default)]
pub struct Carried {
    held: Mutex<Held>,
    /// How far the download under way is, in hundredths.
    percent: AtomicU32,
    /// What an earlier run of the program left behind has been cleared away.
    swept: AtomicBool,
}

#[derive(Default)]
struct Held {
    underway: Option<(Waiting, Arc<AtomicBool>)>,
    ended: Option<(Waiting, Result<End>)>,
    queued: VecDeque<Waiting>,
    paused: Vec<Waiting>,
}

impl Carried {
    /// Is this the first window of this run? What an earlier run left is cleared by that
    /// one alone: a later one would throw away what is being fetched.
    pub(crate) fn first(&self) -> bool {
        !self.swept.swap(true, Ordering::SeqCst)
    }

    /// An install begins: known to whichever window comes next, with its Cancel.
    pub(crate) fn begins(&self, waiting: &Waiting, cancel: &Arc<AtomicBool>) {
        self.percent.store(0, Ordering::SeqCst);
        self.held.lock().unwrap().underway = Some((waiting.clone(), cancel.clone()));
    }
}

/// How an install ended, until a window has heard of it; and whether there still is one.
#[derive(Default)]
pub(crate) struct Unheard {
    gone: bool,
    ended: Option<(Waiting, Result<Outcome>)>,
}

impl App {
    /// The download under way has got this far (called where it is fetched).
    pub(crate) fn carried_so_far(&self, name: &str, percent: u32) {
        self.carried.percent.store(percent, Ordering::SeqCst);
        // With no window to say it, the notification is told from here.
        if self.unheard.lock().unwrap().gone {
            #[cfg(target_os = "android")]
            crate::android::working(name, &l(format!("Downloading…  {percent}%")), percent as i32);
            let _ = name;
        }
    }

    /// An install has ended (called where it was done): kept for the window to take
    /// ([`App::take_ended`]), or, where that is gone, finished without one.
    pub(crate) fn install_ended(&self, waiting: Waiting, result: Result<Outcome>) {
        let mut unheard = self.unheard.lock().unwrap();
        if unheard.gone {
            drop(unheard);
            self.finish_unseen(waiting, result);
        } else {
            unheard.ended = Some((waiting, result));
        }
    }

    /// The window hears how the install ended, once: from here on it is the one to see
    /// to it.
    pub(crate) fn take_ended(&self) -> Option<Result<Outcome>> {
        let (_, result) = self.unheard.lock().unwrap().ended.take()?;
        self.carried.held.lock().unwrap().underway = None;
        Some(result)
    }

    /// The window is gone for good, and whatever is under way goes on without it.
    pub fn window_gone(&self) {
        let ended = {
            let mut unheard = self.unheard.lock().unwrap();
            unheard.gone = true;
            unheard.ended.take()
        };
        {
            let mut held = self.carried.held.lock().unwrap();
            held.queued.extend(self.download_queue.lock().unwrap().drain(..));
            held.paused.append(&mut self.paused.lock().unwrap());
        }
        if let Some((waiting, result)) = ended {
            self.finish_unseen(waiting, result);
        }
    }

    /// An install that ended with nobody there: the app is written into the library, and
    /// how it went is kept for the next window.
    fn finish_unseen(&self, waiting: Waiting, result: Result<Outcome>) {
        let result = result.and_then(|outcome| {
            self.record_unseen(&waiting, &outcome)?;
            Ok(is_there(&waiting.option.plan.action, waiting.details.summary.id.source, &outcome))
        });
        #[cfg(target_os = "android")]
        crate::android::work_done();
        let mut held = self.carried.held.lock().unwrap();
        held.underway = None;
        held.ended = Some((waiting, result));
    }

    /// Straight into the library's own file, beside whatever a newer window has written
    /// there: the state this window had may be long out of date.
    fn record_unseen(&self, waiting: &Waiting, outcome: &Outcome) -> Result<()> {
        let summary = &waiting.details.summary;
        if !matches!(
            finish::keeper_after(&waiting.option.plan.action, summary.id.source, outcome),
            finish::Keeper::Library
        ) {
            return Ok(());
        }
        let (mut library, opened) = Library::open(&self.state_path.library);
        if let Opened::Unreadable(why) = opened {
            return Err(Error::Unsupported(why));
        }
        let mut was = library.clone();
        let id = summary.id.to_string();
        let finished = finish::finish(finish::Done {
            summary,
            name: &waiting.name,
            version: &waiting.version,
            label: &waiting.option.label(),
            file_name: &waiting.option.asset.name,
            outcome,
            before: was.installed(&id),
            is_bilby: crate::updates::is_own(self.store_app.as_ref(), &id),
            kept_at: None,
            seen: waiting.seen.clone(),
            offered: waiting.details.release.as_ref().map(|release| {
                let label = release.options.first().map(|o| o.label()).unwrap_or_default();
                (release.version.as_str(), label)
            }),
            now: now_unix(),
        });
        #[allow(unused_mut)]
        let mut entry = finished.entry;
        #[cfg(target_os = "android")]
        if let Some(package) = crate::android::take_installed_package() {
            entry.package = format!("android:{package}"); // (not shown)
        }
        library.record_install(entry);
        library.save_beside(&self.state_path.library, &mut was)?;
        Ok(())
    }

    /// A window opens on what an earlier one left under way: it is this one's now.
    pub(crate) fn take_over(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut held = self.carried.held.lock().unwrap();
            self.download_queue.lock().unwrap().extend(held.queued.drain(..));
            self.paused.lock().unwrap().append(&mut held.paused);
            let (waiting, cancel) = match (&held.underway, &held.ended) {
                (Some((waiting, cancel)), _) => (waiting, cancel.clone()),
                // Over already: said at the first look (see `watch_carried`).
                (None, Some((waiting, _))) => (waiting, Arc::default()),
                (None, None) => return,
            };
            *self.installing.lock().unwrap() = Some((waiting.details.summary.id.to_string(), waiting.name.clone()));
            *self.cancel_install.lock().unwrap() = cancel;
            *self.install_started.lock().unwrap() = Some(std::time::Instant::now());
        }
        self.show_activity(ui);
    }

    /// Looked at twice a second: how far an install an earlier window began has got, and,
    /// once it is over, how it went.
    pub fn watch_carried(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let (waiting, result) = {
            let mut held = self.carried.held.lock().unwrap();
            match held.ended.take() {
                Some(ended) => ended,
                None => {
                    let going = held.underway.is_some();
                    drop(held);
                    let so_far = self.carried.percent.load(Ordering::SeqCst) as f32 / 100.0;
                    if going && store.get_install_progress() != so_far {
                        store.set_install_progress(so_far);
                        crate::activity::tick(ui);
                    }
                    return;
                }
            }
        };
        let id = waiting.details.summary.id.to_string();
        let name = waiting.name.clone();
        let on_page = store.get_details_open() && store.get_app().id.as_str().eq_ignore_ascii_case(&id);
        *self.installing.lock().unwrap() = None;
        if on_page {
            store.set_install_state(0);
        }
        match result {
            Ok(how) => {
                self.look_at_library(ui);
                self.updates.lock().unwrap().insert(id.clone(), crumpet_fetch::catalog::UpdateStatus::UpToDate);
                let said = format!("{name} is in your library");
                self.install_event(ui, &id, &name, InstallEvent::Ended { said: &said, how });
                self.toast(ui, &said, false);
                self.refresh(ui);
            }
            Err(Error::Cancelled) if self.pausing.swap(false, Ordering::SeqCst) => {
                self.paused.lock().unwrap().push(waiting);
                if on_page {
                    store.set_install_index(0);
                    store.set_install_state(4);
                    store.set_install_message(l("Paused. Resume carries on from where it stopped."));
                }
                self.toast(ui, &format!("{name} paused"), false);
            }
            Err(Error::Cancelled) => {
                let dirs = self.dirs_with(waiting.folder.clone());
                install::discard_unfinished(&waiting.option.plan, &waiting.option.asset, &dirs);
                self.toast(ui, "Download cancelled", false);
            }
            Err(e) => {
                let told = e.told(&name);
                let event = InstallEvent::Ended { said: &told.summary, how: End::Failed };
                self.install_event(ui, &id, &name, event);
                self.failed_away.lock().unwrap().insert(id.to_lowercase(), told);
                self.toast_about(ui, &format!("{name} could not be installed."), &id);
            }
        }
        self.show_activity(ui);
        self.next_in_line(ui);
    }
}
