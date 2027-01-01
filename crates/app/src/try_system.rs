//! "Try it in a window": an operating system's page opens the system in GNOME Boxes, as a
//! virtual machine, with the one in use left as it is. Crumpet Fetch says whether this
//! computer can and finds the image (`crumpet_fetch_install::try_system`). Here one press
//! fetches the image where it is not here yet, has it checked, puts Boxes in where that is
//! missing, and hands the image over. Creating the machine is the person's, in Boxes.

use crate::{App, AppWindow, Store};
use crumpet_fetch::model::AppDetails;
use crumpet_fetch::official::Known;
use crumpet_fetch::torrent;
use crumpet_fetch_install::install::Action;
use crumpet_fetch_install::try_system::{self, Found, Machine, Verdict};
use slint::{ComponentHandle, SharedString};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

/// A system that was asked for.
struct Wish {
    /// What it is called.
    name: String,
    /// Its download was seen under way: gone after that, it failed.
    begun: bool,
    /// What is here is of no use, and makes way once the person has agreed to the download
    /// that takes its place.
    anew: bool,
}

/// What is known of the systems that are being tried.
#[derive(Default)]
pub(crate) struct Tries {
    /// Asked for while it was not all here: opened once it is. By their pages' ids.
    wanted: BTreeMap<String, Wish>,
    /// The torrent that was fetched from a page that is not its own (a recipe's).
    brought: BTreeMap<String, String>,
    /// The torrents whose maker's list is being looked at now.
    looked_for: BTreeSet<String>,
    /// What came of that, and of checking, where it was no plain yes or no. By the torrent.
    found: BTreeMap<String, Found>,
    /// Why not, on the page that is open.
    why_not: Option<(String, &'static str)>,
}

/// `Store::try-state`.
mod state {
    /// Not a system, or not for this kind of device.
    pub const NOTHING: i32 = 0;
    pub const CAN: i32 = 1;
    /// The note says why not.
    pub const CANNOT: i32 = 2;
    /// It opens once it is here.
    pub const WAITS: i32 = 3;
}

const COULD_NOT: &str = "It could not be downloaded, so there is nothing to try.";
const ALTERED: &str = "Its maker's signature doesn't fit its list of checksums, so it was not opened.";
const ELSEWHERE: &str = "To try it here, have Crumpet Market download torrents itself, under Settings.";

/// Is this page an operating system's, given away by its maker? A torrent from anywhere
/// else is not offered: nothing says what is in it.
fn is_system(details: &AppDetails) -> bool {
    let id = details.summary.id.to_string();
    let official = id.strip_prefix("torrent:").and_then(torrent::remembered).is_some_and(|t| !t.official.is_empty());
    official || (id.starts_with("recipe:") && details.summary.categories.contains(&"systems"))
}

impl App {
    /// The torrent a page is about: its own, or the one that was fetched from it.
    pub(crate) fn torrent_of(&self, page: &str) -> Option<String> {
        match page.strip_prefix("torrent:") {
            Some(hash) => Some(hash.to_string()),
            None => self.tries.lock().unwrap().brought.get(page).cloned(),
        }
    }

    /// The page that is open has its details: say whether its system can be tried here.
    pub(crate) fn load_try(self: &Arc<Self>, ui: &AppWindow, generation: u64) {
        let store = ui.global::<Store>();
        store.set_try_state(state::NOTHING);
        store.set_try_note(SharedString::new());
        let platform = self.platform.read().unwrap().clone();
        let page = {
            let current = self.current.lock().unwrap();
            // (What it opens is what its torrent brings: a system fetched another way has none.)
            let by_torrent = current.release().and_then(|release| release.options.first());
            let by_torrent = by_torrent.is_some_and(|option| option.plan.action == Action::Torrent);
            let details = current.details.as_ref().filter(|details| by_torrent && is_system(details));
            details.map(|details| details.summary.id.to_string())
        };
        let Some(page) = page.filter(|_| try_system::is_for(&platform)) else { return };
        // (Without a client of its own on this device there is nothing to open.)
        let Some(client) = &self.torrents else { return };
        let pretends = client.pretends();
        let asked = page.clone();
        self.job(
            move |app| {
                let given = *app.try_machine.lock().unwrap();
                let machine = match (given, pretends) {
                    (Some(given), _) => given,
                    (None, true) => Machine::MADE_UP,
                    (None, false) => Machine::here(&platform, &app.dirs),
                };
                try_system::why_not(&machine, &asked)
            },
            move |app, ui, why_not| {
                if app.details_generation.load(std::sync::atomic::Ordering::SeqCst) != generation {
                    return;
                }
                let why_not = why_not.or(app.own_torrents().is_none().then_some(ELSEWHERE));
                app.tries.lock().unwrap().why_not = why_not.map(|why| (page.clone(), why));
                app.show_try_of(&ui.global::<Store>(), &page);
            },
        );
    }

    /// The same after something about it changed: it is on its way, here, or checked.
    pub(crate) fn show_try(&self, ui: &AppWindow) {
        self.show_try_in(&ui.global::<Store>());
    }

    pub(crate) fn show_try_in(&self, store: &Store) {
        if store.get_try_state() != state::NOTHING {
            self.show_try_of(store, store.get_app().id.as_str());
        }
    }

    fn show_try_of(&self, store: &Store, page: &str) {
        let tries = self.tries.lock().unwrap();
        let why_not = tries.why_not.as_ref().filter(|(of, _)| of == page).map(|(_, why)| *why);
        let hash = page.strip_prefix("torrent:").map(str::to_string).or_else(|| tries.brought.get(page).cloned()); // (not shown)
        let differs =
            hash.as_deref().and_then(torrent::remembered).is_some_and(|found| found.checked == torrent::DIFFERS);
        let altered = hash.is_some_and(|hash| tries.found.get(&hash) == Some(&Found::Altered));
        let (now, said) = match why_not {
            Some(why) => (state::CANNOT, why),
            None if differs => (state::CANNOT, "It doesn't match what its maker published."),
            None if tries.wanted.contains_key(page) => (state::WAITS, "It opens in Boxes once it is downloaded."),
            // (What this page waits for, all else being here, is Boxes.)
            None if store.get_helper_going() => (state::WAITS, "Setting up Boxes, which runs it…"),
            None if altered => (state::CAN, ALTERED),
            None => (state::CAN, "Runs in Boxes, as a virtual machine. The system you use now is left as it is."),
        };
        store.set_try_state(now);
        store.set_try_note(crate::text::l(said));
    }

    /// "Try it in a window" was pressed on the page that is open.
    pub fn try_system(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let (page, name) = (store.get_app().id.to_string(), store.get_app().name.to_string());
        match store.get_try_state() {
            state::CAN => {}
            state::CANNOT => return self.toast(ui, store.get_try_note().as_str(), true),
            _ => return,
        }
        let Some(client) = self.own_torrents() else { return };
        let here = client.progress(&page);
        // Something went wrong with it, its image was deleted, or the page offers a newer
        // one by now: fetched anew. What is left of it is not fetched twice. (So is one whose
        // description has yet to come with nothing under way: what an earlier version left like
        // that never comes by itself.)
        let coming = self.is_coming(&page);
        let of_no_use = |here: &torrent::Progress| here.trouble || (here.waiting && !coming) || !self.still_good(here);
        let anew = here.as_ref().is_some_and(of_no_use);
        {
            let mut tries = self.tries.lock().unwrap();
            tries.wanted.insert(page.clone(), Wish { name, begun: false, anew });
            // (What could not be checked before may be now.)
            tries.found.clear();
        }
        if anew && self.is_queued(&page) {
            // (Agreed to already: it only waits its turn.)
            self.make_way(ui, &page);
        } else if here.is_some() && !anew {
            self.watch_torrent(ui, &page);
        } else if !coming {
            // As a press of Download does it, with every question that asks.
            self.install(ui, 0);
        }
        // (It is looked at now, and again every moment for as long as it is waited for.)
        self.show_downloads(ui);
        self.show_try(ui);
    }

    /// The person agreed to everything, and the download of this page begins: what it takes
    /// the place of goes off the list.
    pub(crate) fn make_way(&self, ui: &AppWindow, page: &str) {
        let mut tries = self.tries.lock().unwrap();
        let Some(wish) = tries.wanted.get_mut(page).filter(|wish| wish.anew) else { return };
        wish.anew = false;
        drop(tries);
        let Some(client) = &self.torrents else { return };
        let hash = self.torrent_of(page).or_else(|| Some(client.progress(page)?.hash.to_ascii_lowercase()));
        client.forget(page);
        if let Some(hash) = hash.filter(|hash| !hash.is_empty()) {
            self.forget_brought(&hash);
            self.unchecked_again(ui, &hash);
            self.show_check(ui);
        }
    }

    /// Is this the release the open page offers, and where it is all here, is its image
    /// still there?
    fn still_good(&self, here: &torrent::Progress) -> bool {
        let platform = self.platform.read().unwrap().clone();
        if here.finished && try_system::image_in(&platform, Path::new(&here.path), &here.files).is_none() {
            return false;
        }
        let current = self.current.lock().unwrap();
        let Some(release) = current.release() else { return true };
        let offered = release.options.first().map(|option| option.asset.name.as_str()).unwrap_or_default();
        let names: Vec<&str> =
            std::iter::once(&here.name).chain(here.files.iter().map(|(name, _)| name)).map(String::as_str).collect();
        !try_system::is_older(&release.version, offered, &names)
    }

    /// Is this page's download being begun, or waiting its turn for that?
    fn is_coming(&self, page: &str) -> bool {
        self.is_queued(page) || self.installing.lock().unwrap().as_ref().is_some_and(|(id, _)| id == page)
    }

    /// The person said no to a question on the way, or a download was not begun, or came to
    /// nothing: what is not on its way opens by itself no more.
    pub(crate) fn no_try_after_all(&self, ui: &AppWindow) {
        let wanted: Vec<(String, bool)> =
            self.tries.lock().unwrap().wanted.iter().map(|(page, wish)| (page.clone(), wish.anew)).collect();
        // (One said no to can lead to the next question, and that one is still to answer.)
        if wanted.is_empty() || ui.global::<Store>().get_gate() != 0 {
            return;
        }
        for (page, anew) in wanted {
            // (What is of no use does not count as here.)
            let here = !anew && self.torrents.as_ref().is_some_and(|client| client.progress(&page).is_some());
            if !here && !self.is_coming(&page) {
                self.tries.lock().unwrap().wanted.remove(&page);
            }
        }
        self.show_try(ui);
    }

    /// The download that was begun last is handed over, or came to nothing. What is waited
    /// for is looked after from here on, also where its page was left.
    pub(crate) fn tries_go_on(self: &Arc<Self>, ui: &AppWindow) {
        self.no_try_after_all(ui);
        if self.waits_for_systems() {
            self.show_downloads(ui);
        }
    }

    /// Is a system waited for, to be opened once it is here?
    pub(crate) fn waits_for_systems(&self) -> bool {
        !self.tries.lock().unwrap().wanted.is_empty()
    }

    /// A download was taken off the list: it is not waited for any more.
    pub(crate) fn no_try_of(&self, ui: &AppWindow, key: &str) {
        self.tries.lock().unwrap().wanted.remove(key);
        self.show_try(ui);
    }

    /// What a torrent brought was deleted: nothing found out about it counts any more.
    pub(crate) fn forget_brought(&self, hash: &str) {
        let mut tries = self.tries.lock().unwrap();
        tries.brought.retain(|_, brought| brought != hash);
        tries.found.remove(hash);
    }

    /// There was nothing to check this torrent's image against, or it could not be read.
    pub(crate) fn could_not_check(&self, hash: &str) {
        self.tries.lock().unwrap().found.insert(hash.to_string(), Found::Unchecked);
    }

    /// Everything a page that is not a torrent's own fetched is here. Where the page that is
    /// open is a system's, what it brought is looked into.
    pub(crate) fn system_arrived(self: &Arc<Self>, ui: &AppWindow, page: &str, arrived: &torrent::Progress) {
        let name = {
            let current = self.current.lock().unwrap();
            let details = current.details.as_ref().filter(|d| d.summary.id.to_string() == page && is_system(d));
            details.map(|details| details.summary.name.clone())
        };
        let Some(name) = name else { return };
        let hash = arrived.hash.to_ascii_lowercase();
        self.tries.lock().unwrap().brought.insert(page.to_string(), hash.clone());
        if self.verdict_on(&hash) == Verdict::CheckFirst {
            self.look_into(ui, &hash, &name, arrived);
        }
    }

    fn verdict_on(&self, hash: &str) -> Verdict {
        let checked = torrent::remembered(hash).map(|found| found.checked).unwrap_or_default();
        try_system::verdict(&checked, self.tries.lock().unwrap().found.get(hash).copied())
    }

    /// Hold an image against what its maker published. Its maker's list is asked whether it
    /// has that very torrent, where it did not come from there.
    fn look_into(self: &Arc<Self>, ui: &AppWindow, hash: &str, name: &str, arrived: &torrent::Progress) {
        let Some(found) = torrent::remembered(hash) else { return self.could_not_check(hash) };
        let (hash, place) = (hash.to_string(), arrived.path.clone());
        if place.is_empty() {
            return self.could_not_check(&hash);
        }
        if !found.official.is_empty() {
            return self.check_arrived(ui, &hash, &place);
        }
        if !self.tries.lock().unwrap().looked_for.insert(hash.clone()) {
            return;
        }
        let name = name.to_string();
        self.job(
            move |app| {
                let catalog = app.catalog();
                let folder = app.dirs.cache.join("official-torrents");
                let arch = catalog.platform.arch;
                crumpet_fetch::official::known(catalog.http().as_ref(), &name, &found, catalog.official, arch, &folder)
            },
            move |app, ui, known| {
                {
                    let mut tries = app.tries.lock().unwrap();
                    tries.looked_for.remove(&hash);
                    match &known {
                        Known::Listed(_) => {}
                        Known::NotListed => drop(tries.found.insert(hash.clone(), Found::Unchecked)),
                        Known::Altered => drop(tries.found.insert(hash.clone(), Found::Altered)),
                    }
                }
                if let Known::Listed(known) = known {
                    torrent::remember(*known);
                    app.keep_torrents(ui);
                    app.check_arrived(ui, &hash, &place);
                    // (Never looked up over and over, whatever that list says.)
                    if app.verdict_on(&hash) == Verdict::CheckFirst && !crate::torrents::is_checking(&hash) {
                        app.could_not_check(&hash);
                    }
                }
                app.show_check(ui);
                app.show_downloads(ui);
            },
        );
    }

    /// Open what was asked for and is all here by now, once it was looked into. Looked at
    /// each time the list of downloads is.
    pub(crate) fn open_tries(self: &Arc<Self>, ui: &AppWindow) {
        let wanted: Vec<(String, String, bool, bool)> = {
            let tries = self.tries.lock().unwrap();
            let all = tries.wanted.iter();
            all.map(|(page, wish)| (page.clone(), wish.name.clone(), wish.begun, wish.anew)).collect()
        };
        let Some(client) = self.torrents.as_ref().filter(|_| !wanted.is_empty()) else { return };
        for (page, name, begun, anew) in wanted {
            // (Opened by now, by what was done for the one before it.)
            if !self.tries.lock().unwrap().wanted.contains_key(&page) {
                continue;
            }
            // (The list names a torrent that two pages fetched by one of them only, so the
            // other is asked for by its own name.)
            let listed = client.all().into_iter().find(|(key, _)| *key == page).map(|(_, progress)| progress);
            let Some(here) = listed.or_else(|| client.progress(&page)).filter(|_| !anew) else {
                // Not begun: refused, or a question on the way is still on screen.
                if !self.is_coming(&page) && ui.global::<Store>().get_gate() == 0 {
                    self.no_try_of(ui, &page);
                    if begun {
                        self.toast(ui, COULD_NOT, true);
                    }
                }
                continue;
            };
            if let Some(wish) = self.tries.lock().unwrap().wanted.get_mut(&page) {
                wish.begun = true;
            }
            if here.trouble {
                self.no_try_of(ui, &page);
                self.toast(ui, COULD_NOT, true);
                continue;
            }
            if !here.finished {
                continue;
            }
            let hash = here.hash.to_ascii_lowercase();
            // (Kept as one of the person's torrents, where no page did that yet.)
            if torrent::remembered(&hash).is_none() {
                let _ = crumpet_fetch::source::torrent::offer_from(&here);
                self.keep_torrents(ui);
            }
            let under_way = {
                let mut tries = self.tries.lock().unwrap();
                tries.brought.insert(page.clone(), hash.clone());
                tries.looked_for.contains(&hash)
            };
            if under_way || crate::torrents::is_checking(&hash) {
                continue;
            }
            let verdict = self.verdict_on(&hash);
            if verdict == Verdict::CheckFirst {
                // (Its end looks at all of this again.)
                self.look_into(ui, &hash, &name, &here);
                continue;
            }
            self.no_try_of(ui, &page);
            match verdict {
                Verdict::Open => self.open_in_boxes(ui, &page, &here, true),
                Verdict::OpenUnchecked => self.open_in_boxes(ui, &page, &here, false),
                Verdict::Altered => self.toast(ui, ALTERED, true),
                _ => self.toast(ui, "It doesn't match what its maker published, so it was not opened.", true),
            }
        }
    }

    /// Hand the system's image to Boxes, which goes in first where it is missing. `checked`:
    /// it is what its maker published.
    fn open_in_boxes(self: &Arc<Self>, ui: &AppWindow, page: &str, here: &torrent::Progress, checked: bool) {
        let platform = self.platform.read().unwrap().clone();
        let Some(image) = try_system::image_in(&platform, Path::new(&here.path), &here.files) else {
            return self.toast(ui, "What was downloaded has no disc image that Boxes can open.", true);
        };
        if let Some((program, args)) = try_system::opens_with(&self.dirs, &image) {
            return self.start_boxes(ui, &program, &args, checked);
        }
        let then = move |app: &Arc<App>, ui: &AppWindow| {
            // (Put in, and still not found: said, not asked for again and again.)
            match try_system::opens_with(&app.dirs, &image) {
                Some((program, args)) => app.start_boxes(ui, &program, &args, checked),
                None => app.toast(ui, "Boxes could not be started.", true),
            }
        };
        let page = page.to_string();
        // (It can ask for the PIN, and the person may be answering something else by now.)
        self.when_answered(ui, move |app, ui| {
            app.toast(ui, "Setting up Boxes, which runs it…", false);
            let first = app.or_stand_in(try_system::boxes());
            app.ask_first(ui, first, page, crate::first::Then::Do(Box::new(then)));
        });
    }

    fn start_boxes(&self, ui: &AppWindow, program: &Path, args: &[String], checked: bool) {
        #[cfg(target_os = "linux")]
        self.vouch_for_next(ui);
        match (self.runner)(program, args) {
            Ok(()) if checked => self.toast(ui, "Opening it in Boxes. Press Create there to start it.", false),
            Ok(()) => {
                let said = "Opening it in Boxes. It could not be checked against its maker's list. Press Create there to start it.";
                self.toast_for(ui, said, false, 12);
            }
            Err(e) => self.toast(ui, &format!("Boxes could not be started: {e}"), true),
        }
    }

    /// For tests: what this computer has for it.
    #[doc(hidden)]
    pub fn pretend_machine(&self, machine: Machine) {
        *self.try_machine.lock().unwrap() = Some(machine);
    }
}
