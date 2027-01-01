//! Everything the store is doing, in one list: what is being installed, what waits
//! its turn, the system's update, the downloads still arriving, and how the last
//! few installs ended. Shown at the top of the Library, with what is under way
//! in a corner of every page, so that work started on one page is not lost from
//! view on the next.

use crate::cards::SYSTEM_CARD;
use crate::music::End;
use crate::text::l;
use crate::{ActivityRow, App, AppWindow, Store};
use crumpet_fetch::model::SourceKind;
use crumpet_fetch_install::install::finish::{keeper_after, Keeper};
use crumpet_fetch_install::install::{Action, Outcome};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

/// How an install ended: whose it was, and what was said of it.
#[derive(Debug, Clone)]
pub(crate) struct Ended {
    pub id: String,
    pub name: String,
    pub said: String,
    pub failed: bool,
}

/// What happened to an install, told in one place ([`App::install_event`]): the
/// Activity list, the corner of every page and the music all hear of it from there.
pub(crate) enum InstallEvent<'a> {
    Started,
    /// (`Stopped`: it went on in another store or a torrent client, and nothing is
    /// installed yet.)
    Ended {
        said: &'a str,
        how: End,
    },
}

/// Is what an install brought there now, for the music to mark? Not where another store or
/// a torrent client has taken over, or where a file was only saved or opened for the person
/// to go on with (GOG's own installer as well, which is then the one file it names).
pub(crate) fn is_there(action: &Action, source: SourceKind, outcome: &Outcome) -> End {
    let opened = match action {
        Action::OpenFile | Action::Reveal => true,
        // (An archive with no program in it to start is shown in its folder.)
        Action::PlaceArchive => !outcome.store_managed,
        Action::GogGame => outcome.file.is_some() && !outcome.store_managed,
        _ => false,
    };
    if opened || keeper_after(action, source, outcome) == Keeper::Nobody {
        End::Stopped
    } else {
        End::Finished
    }
}

/// How many endings are kept: the last few of this sitting.
const KEPT: usize = 8;

/// The install under way has moved on: say so in its row, which is the first
/// (see [`App::show_activity`]). Called from where its progress arrives, which
/// has the window but not the store's own state.
pub(crate) fn tick(ui: &AppWindow) {
    let store = ui.global::<Store>();
    let rows = store.get_activity();
    let Some(mut row) = rows.row_data(0).filter(|row| row.state == 0 && row.id != SYSTEM_CARD) else {
        return;
    };
    let progress = store.get_install_progress();
    row.progress = progress;
    let step = store.get_install_step();
    if !step.is_empty() {
        row.status = step;
    } else if progress > 0.01 {
        row.status = l(format!("Downloading…  {}%", (progress * 100.0).round() as u32));
    }
    // And the corner, which shows the same install.
    if store.get_corner_id() == row.id && !store.get_corner_failed() {
        store.set_corner_progress(row.progress);
        store.set_corner_status(row.status.clone());
    }
    rows.set_row_data(0, row);
}

/// The same for the system's own update, which has a row wherever others are listed
/// before it. (It stood at whatever it said when the list was last put together.)
pub(crate) fn tick_system(ui: &AppWindow) {
    let store = ui.global::<Store>();
    let rows = store.get_activity();
    let Some(at) = rows.iter().position(|row| row.state == 0 && row.id == SYSTEM_CARD) else { return };
    let Some(mut row) = rows.row_data(at) else { return };
    row.progress = store.get_system_progress();
    let step = store.get_system_step();
    if !step.is_empty() {
        row.status = step;
    }
    rows.set_row_data(at, row);
}

/// What the install under way is waiting on, said in the Activity list and the corner
/// in place of how far it has got ("" goes back to that).
#[cfg(target_os = "android")]
pub(crate) fn say(ui: &AppWindow, status: &slint::SharedString) {
    if status.is_empty() {
        return tick(ui);
    }
    let store = ui.global::<Store>();
    let rows = store.get_activity();
    let Some(mut row) = rows.row_data(0).filter(|row| row.state == 0 && row.id != SYSTEM_CARD) else {
        return;
    };
    row.status = status.clone();
    if store.get_corner_id() == row.id && !store.get_corner_failed() {
        store.set_corner_status(row.status.clone());
    }
    rows.set_row_data(0, row);
}

impl App {
    /// An install started or ended. Everything that tells the person of it hears it
    /// here: the Activity list, and the corner of every page, which keeps a failure
    /// that happened away from its page until that page is opened. The
    /// music hears it here as well (its bells, and the chime they end with).
    pub(crate) fn install_event(&self, ui: &AppWindow, id: &str, name: &str, event: InstallEvent) {
        let store = ui.global::<Store>();
        let on_page = store.get_details_open()
            && !crate::installing::left_already(&store)
            && store.get_app().id.as_str().eq_ignore_ascii_case(id);
        match event {
            InstallEvent::Started => {
                self.music_install_started(id);
                let _ = self.corner_failed.lock().unwrap().take_if(|(failed, _, _)| failed.eq_ignore_ascii_case(id));
            }
            InstallEvent::Ended { said, how } => {
                let failed = how == End::Failed;
                self.music_install_ended(id, how);
                self.note_ended(id, name, said, failed);
                if failed && !on_page {
                    *self.corner_failed.lock().unwrap() = Some((id.to_string(), name.to_string(), said.to_string()));
                }
            }
        }
        self.show_activity(ui);
    }

    /// The page of an app is open: a failure the corner kept for it has been seen.
    pub(crate) fn corner_seen(&self, ui: &AppWindow, id: &str) {
        let seen = self.corner_failed.lock().unwrap().take_if(|(failed, _, _)| failed.eq_ignore_ascii_case(id));
        if seen.is_some() {
            self.show_activity(ui);
        }
    }

    /// Keep how an install ended, newest first, for the Activity list.
    pub(crate) fn note_ended(&self, id: &str, name: &str, said: &str, failed: bool) {
        let mut ended = self.ended.lock().unwrap();
        ended.retain(|earlier| !earlier.id.eq_ignore_ascii_case(id));
        ended.push_front(Ended { id: id.to_string(), name: name.to_string(), said: said.to_string(), failed });
        ended.truncate(KEPT);
    }

    /// Put away everything that has finished. What is under way stays.
    pub fn clear_activity(self: &std::sync::Arc<Self>, ui: &AppWindow) {
        self.ended.lock().unwrap().clear();
        // A download that is all here is taken off the list too: what it brought
        // stays in its folder.
        if let Some(client) = &self.torrents {
            let store = ui.global::<Store>();
            for download in store.get_downloads().iter().filter(|download| !download.place.is_empty()) {
                client.forget(download.id.as_str());
            }
            self.show_downloads(ui);
        }
        self.show_activity(ui);
    }

    /// Put the list together from what the store knows right now.
    pub(crate) fn show_activity(&self, ui: &AppWindow) {
        // Whatever is listed here is what the device must stay on for.
        self.keep_awake(ui);
        let store = ui.global::<Store>();
        let mut rows: Vec<ActivityRow> = Vec::new();
        // The install under way: one at a time.
        if let Some((id, name)) = self.installing.lock().unwrap().clone() {
            let progress = store.get_install_progress();
            let step = store.get_install_step();
            let status = if !step.is_empty() {
                step
            } else if progress > 0.01 {
                l(format!("Downloading…  {}%", (progress * 100.0).round() as u32))
            } else {
                l("Starting…")
            };
            rows.push(ActivityRow {
                id: id.into(),
                name: name.into(),
                status,
                progress,
                state: 0,
                kind: 0,
                sharing: 0,
                place: Default::default(),
            });
        }
        // Games Steam is installing, as its own records say.
        for coming in self.steam_coming.lock().unwrap().iter() {
            rows.push(ActivityRow {
                id: coming.id.as_str().into(),
                name: coming.name.as_str().into(),
                status: l(coming.status()),
                progress: coming.progress,
                state: 0,
                kind: 0,
                sharing: 0,
                place: Default::default(),
            });
        }
        // The system's own update.
        if store.get_system_state() == 4 {
            let step = store.get_system_step();
            rows.push(ActivityRow {
                id: SYSTEM_CARD.into(),
                name: store.get_system_name(),
                status: if step.is_empty() { l("Installing updates…") } else { step },
                progress: store.get_system_progress(),
                state: 0,
                kind: 1,
                sharing: 0,
                place: Default::default(),
            });
        }
        // Torrents still arriving.
        let downloads: Vec<crate::Download> = store.get_downloads().iter().collect();
        for download in downloads.iter().filter(|download| download.place.is_empty()) {
            rows.push(ActivityRow {
                id: download.id.clone(),
                name: download.name.clone(),
                status: download.status.clone(),
                progress: download.progress,
                state: 0,
                kind: 2,
                sharing: download.sharing,
                place: Default::default(),
            });
        }
        // Paused partway through: to be resumed, or let go.
        for paused in self.paused.lock().unwrap().iter() {
            rows.push(ActivityRow {
                id: paused.details.summary.id.to_string().into(),
                name: paused.name.as_str().into(),
                status: l("Paused"),
                progress: -1.0,
                state: 4,
                kind: 0,
                sharing: 0,
                place: Default::default(),
            });
        }
        // What waits its turn behind the install under way.
        for waiting in self.download_queue.lock().unwrap().iter() {
            rows.push(ActivityRow {
                id: waiting.details.summary.id.to_string().into(),
                name: waiting.name.as_str().into(),
                status: l("Waiting its turn"),
                progress: -1.0,
                state: 1,
                kind: 0,
                sharing: 0,
                place: Default::default(),
            });
        }
        let under_way = rows.len() as i32;
        // The downloads that are all here: where each is, until it is cleared.
        for download in downloads.into_iter().filter(|download| !download.place.is_empty()) {
            rows.push(ActivityRow {
                id: download.id,
                name: download.name,
                status: download.status,
                progress: -1.0,
                state: 2,
                kind: 2,
                sharing: download.sharing,
                place: download.place,
            });
        }
        // And how the last few installs ended.
        for ended in self.ended.lock().unwrap().iter() {
            // (Not one that has since been started again.)
            if rows.iter().any(|row| row.id.as_str().eq_ignore_ascii_case(&ended.id)) {
                continue;
            }
            rows.push(ActivityRow {
                id: ended.id.as_str().into(),
                name: ended.name.as_str().into(),
                status: l(ended.said.as_str()),
                progress: -1.0,
                state: if ended.failed { 3 } else { 2 },
                kind: 0,
                sharing: 0,
                place: Default::default(),
            });
        }
        // The corner of every page: the first app under way, or else the install that
        // failed while its page was not open. (The system's update has its own card.)
        let first = rows.iter().take(under_way as usize).find(|row| row.kind == 0);
        let failed = self.corner_failed.lock().unwrap().clone();
        match (first, failed) {
            (Some(row), _) => {
                store.set_corner_id(row.id.clone());
                store.set_corner_name(row.name.clone());
                store.set_corner_status(row.status.clone());
                store.set_corner_progress(row.progress);
                store.set_corner_failed(false);
            }
            (None, Some((id, _, said))) => {
                store.set_corner_id(id.as_str().into());
                store.set_corner_name(l(said.as_str()));
                store.set_corner_status(l("Open its page to see why."));
                store.set_corner_progress(-1.0);
                store.set_corner_failed(true);
            }
            (None, None) => {
                store.set_corner_id(Default::default());
                store.set_corner_failed(false);
            }
        }
        store.set_activity_install(self.installing.lock().unwrap().is_some());
        store.set_activity_running(under_way);
        let beside = rows.iter().filter(|row| row.kind != 1 || !store.get_system_supported()).count();
        store.set_activity_listed(beside as i32);
        store.set_activity(ModelRc::new(VecModel::from(rows)));
    }
}
