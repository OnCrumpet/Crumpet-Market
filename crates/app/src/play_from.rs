//! The apps and games of the person's other computers. Moonlight's page lists those
//! computers, adds and removes them, and shows what each has ready; the page of an app that
//! one of them has gets a row to open it from there. Both are the rows and the form that a
//! server's page has (see `home_server`), so that every layout has them.
//!
//! What another computer has is kept for as long as Market runs and asked for again after a
//! while. It is asked of the computers the person added and of nobody else.

use crate::gate::Guarded;
use crate::home_server::{in_words, put_form, row, Asked};
use crate::text::l;
use crate::{App, AppWindow, ServerPage, ServerRow, Store};
use crumpet_fetch::computer::Computer;
use crumpet_fetch::model::AppId;
use crumpet_fetch::servers::{is_moonlight, screen_for, senders};
use crumpet_fetch::Result;
use crumpet_fetch_install::servers::moonlight::{self, NOT_LET_IN};
use crumpet_fetch_install::servers::nearby::{same_app, Computer as Nearby};
use crumpet_fetch_install::servers::others::{digits, Others};
use slint::{ComponentHandle, Model, SharedString};
use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

/// How long what a computer has is taken for granted.
const FRESH: Duration = Duration::from_secs(300);
/// How long a computer is asked whether it let this device in.
const PATIENCE: Duration = Duration::from_secs(180);

/// What is known of them.
#[derive(Default)]
pub(crate) struct PlayFrom {
    kept: Vec<Nearby>,
    /// The ones on this network, once it was looked at.
    near: Option<Vec<Nearby>>,
    lists: BTreeMap<String, List>,
    asked: Option<Instant>,
    /// The computer whose apps are shown.
    open: Option<String>,
    form: Option<Form>,
    /// The computer whose "Remove" was pressed once: the second press does it.
    sure: Option<String>,
    /// Waiting to be let in there, with these digits, since then.
    pairing: Option<(Nearby, String, Instant)>,
    doing: String,
    wrong: String,
    /// Moonlight is here.
    ready: bool,
    /// How often the list was read: what an earlier reading says comes too late.
    read: u64,
}

#[derive(Clone, PartialEq)]
enum List {
    Has(Vec<moonlight::App>),
    NotLetIn,
    /// Why there is none.
    Wrong(String),
}

#[derive(Clone, PartialEq)]
enum Form {
    Address,
}

impl Form {
    fn says(&self) -> Asked {
        match self {
            Form::Address => (
                l("Add a computer by its address"),
                l("Its name or its number on your home network, such as 192.168.1.5. The computer shows it in its network settings."),
                l("Add it"),
                vec![(l("Address of the computer"), false)],
            ),
        }
    }
}

/// Which page this is about.
enum Page {
    /// Moonlight's own.
    Computers,
    /// The page of an app by this name, which one of them has.
    Of(String),
}

/// The computers that have the app called `name`, and what it is there.
fn that_have(seen: &PlayFrom, name: &str) -> Vec<(Nearby, moonlight::App)> {
    let has = |computer: &Nearby| match seen.lists.get(&computer.id)? {
        List::Has(apps) => apps.iter().find(|app| app.can_start && same_app(&app.name, name)).cloned(),
        _ => None,
    };
    seen.kept.iter().filter_map(|one| Some((one.clone(), has(one)?))).collect()
}

fn rows_of_app(seen: &PlayFrom, name: &str) -> Vec<ServerRow> {
    let one = |(computer, _): (Nearby, moonlight::App)| {
        let title = l(format!("Open from {}", computer.name));
        let note = l(format!("It runs on {} and is shown here.", computer.name));
        ServerRow { button: l("Open"), ..row(&format!("from:{}", computer.id), title, note) }
    };
    that_have(seen, name).into_iter().map(one).collect()
}

/// `private`: nothing of what a computer has is said before its list is open.
fn rows_of_computers(seen: &PlayFrom, lists: bool, private: bool) -> Vec<ServerRow> {
    let mut rows = Vec::new();
    for computer in &seen.kept {
        let (id, list) = (&computer.id, seen.lists.get(&computer.id));
        let open = seen.open.as_ref() == Some(id);
        let (button, note) = match list {
            _ if !lists => {
                (l("Open"), l("Opens its apps in Moonlight. Choose the computer there once first, to be let in."))
            }
            None => (SharedString::new(), l("Asking it what it has…")),
            Some(List::Has(apps)) if apps.is_empty() => (l("Look again"), l("It has nothing ready yet.")),
            Some(List::Has(apps)) => {
                let names: Vec<&str> = apps.iter().take(3).map(|app| app.name.as_str()).collect();
                let more = if apps.len() > 3 { "…" } else { "" };
                let note = if private && !open { l(UNRATED) } else { format!("{}{more}", names.join(", ")).into() };
                (if open { l("Hide") } else { l("Show its apps") }, note)
            }
            Some(List::NotLetIn) => (l("Get let in"), l("It doesn't know this device yet.")),
            Some(List::Wrong(why)) => (l("Look again"), why.as_str().into()),
        };
        let this = row(&format!("pc:{id}"), computer.name.as_str().into(), note);
        rows.push(ServerRow { enabled: !button.is_empty(), button, ..this });
        if let (true, Some(List::Has(apps))) = (open, list) {
            for (at, app) in apps.iter().enumerate() {
                let note = if app.can_start {
                    l(format!("It runs on {} and is shown here.", computer.name))
                } else {
                    l("Two there have this name. Choose it in Moonlight itself.")
                };
                let this = row(&format!("app:{at}"), app.name.as_str().into(), note);
                rows.push(ServerRow { button: l("Open"), enabled: app.can_start, ..this });
            }
        }
    }
    for computer in seen.near.iter().flatten().filter(|one| !seen.kept.iter().any(|kept| kept.id == one.id)) {
        let note = l(format!("On your home network, at {}", computer.address));
        let this = row(&format!("add:{}", computer.id), computer.name.as_str().into(), note);
        rows.push(ServerRow { button: l("Add"), ..this });
    }
    let note = l("On that computer, install Sunshine, or Moonshine on Linux, and let this device in there.");
    rows.push(ServerRow { button: l("Look again"), ..row("look", l("Look for your computers"), note) });
    let note = l("For one that isn't found by itself.");
    rows.push(ServerRow { button: l("Type it"), asks: true, ..row("type", l("Add a computer by its address"), note) });
    for computer in &seen.kept {
        let name = l(format!("Remove {} from this list", computer.name));
        let sure = seen.sure.as_ref() == Some(&computer.id);
        let note = if sure {
            l("Its apps are no longer offered here then. Nothing changes on that computer.")
        } else {
            SharedString::new()
        };
        let this = row(&format!("forget:{}", computer.id), name, note);
        rows.push(ServerRow { button: if sure { l("Remove it") } else { l("Remove") }, ..this });
    }
    rows
}

/// Nobody knows here what its apps are rated.
const UNRATED: &str = "Family mode is on, and the age ratings of that computer's apps aren't known here.";

fn asked_of(others: &dyn Others, computer: &Nearby) -> List {
    match others.apps(computer) {
        Ok(apps) => List::Has(apps),
        Err(e) if e.told("").summary == NOT_LET_IN => List::NotLetIn,
        Err(e) => List::Wrong(in_words(&e, &computer.name)),
    }
}

impl App {
    fn with_others<T>(&self, with: impl FnOnce(&mut PlayFrom) -> T) -> T {
        with(&mut self.play_from.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn others_page(&self, ui: &AppWindow) -> Option<Page> {
        let app = ui.global::<Store>().get_app();
        let id = AppId::parse(&app.id)?;
        self.with_others(|seen| {
            if is_moonlight(&id) {
                // (Its own install, or one that was there before Market.)
                return (seen.ready || self.state().installed(&app.id).is_some()).then_some(Page::Computers);
            }
            (!that_have(seen, &app.name).is_empty()).then(|| Page::Of(app.name.to_string()))
        })
    }

    pub(crate) fn on_others(&self, ui: &AppWindow) -> bool {
        self.others_page(ui).is_some()
    }

    /// The page was left: no list of somebody's apps stays open for who comes next.
    pub(crate) fn leave_others(&self) {
        self.with_others(|seen| {
            (seen.open, seen.form, seen.sure) = (None, None, None);
            seen.wrong.clear();
        });
    }

    /// The page where this computer's apps are made ready for other devices (`send`), or the
    /// one of the apps of others.
    pub(crate) fn open_sharing(self: &Arc<Self>, ui: &AppWindow, send: bool) {
        let platform = self.platform.read().unwrap().clone();
        if !send {
            let Some(id) = screen_for(platform.os) else { return };
            // (Where it came from elsewhere, its own page knows that it is here.)
            let library = self.state().library.clone();
            let here =
                library.into_iter().map(|app| app.id).find(|id| AppId::parse(id).is_some_and(|id| is_moonlight(&id)));
            return self.open(ui, &here.unwrap_or_else(|| id.to_string()));
        }
        let own = self.dirs.applications.clone();
        self.job(
            move |_| {
                let computer = Computer::here(&platform, &own).unwrap_or_else(|| Computer::unknown(&platform));
                senders(&computer).first().map(|id| id.to_string())
            },
            |app, ui, id| {
                if let Some(id) = id {
                    app.open(ui, &id);
                }
            },
        );
    }

    pub(crate) fn show_others(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let Some(page) = self.others_page(ui) else { return };
        let (lists, private) = (self.others.lists(), self.state().settings.family_mode);
        let (page, asked, rows) = self.with_others(|seen| {
            let (heading, plain, mut rows) = match &page {
                Page::Computers => {
                    let said = if seen.kept.is_empty() {
                        l("Open the apps and games of your other computers on this screen.")
                    } else {
                        SharedString::new()
                    };
                    (l("Your other computers"), said, rows_of_computers(seen, lists, private))
                }
                Page::Of(name) => (l("On your other computers"), SharedString::new(), rows_of_app(seen, name)),
            };
            let (status, tone) = match &seen.pairing {
                _ if !seen.wrong.is_empty() => (seen.wrong.as_str().into(), 3),
                _ if !seen.doing.is_empty() => (seen.doing.as_str().into(), 2),
                Some((computer, digits, _)) => {
                    (l(format!("Type {digits} on {}, where it asks for it.", computer.name)), 2)
                }
                None => (plain, 0),
            };
            let busy = !seen.doing.is_empty() || seen.pairing.is_some();
            if busy {
                rows.iter_mut().for_each(|row| row.enabled = false);
            }
            // (Its window may have been closed without the digits being typed anywhere.)
            if seen.pairing.is_some() && matches!(page, Page::Computers) {
                let stop = row("stop", l("Stop waiting to be let in"), SharedString::new());
                rows.insert(0, ServerRow { button: l("Cancel"), ..stop });
            }
            let page = ServerPage { shown: true, here: true, heading, status, tone, busy, ..ServerPage::default() };
            (page, seen.form.as_ref().map(Form::says), rows)
        });
        store.set_server(put_form(&store, asked, page));
        if let Some(made) = crate::models::put(store.get_server_rows(), rows) {
            store.set_server_rows(made);
        }
    }

    /// Ask the computers the person added what they have, where that was long ago. `near`:
    /// look at who else is on the network, too.
    pub(crate) fn look_at_others(self: &Arc<Self>, near: bool, again: bool) {
        let ask = self.with_others(|seen| {
            let old = seen.asked.is_none_or(|asked| asked.elapsed() > FRESH);
            if old || again {
                seen.asked = Some(Instant::now());
            }
            old || again
        });
        if !ask && !near {
            return;
        }
        self.read_others(ask);
        if near {
            let others = self.others.clone();
            self.job(
                move |_| others.look().unwrap_or_default(),
                |app, _, found| {
                    app.with_others(|seen| seen.near = Some(found));
                    // (One of those kept may have been found at another address.)
                    app.read_others(false);
                },
            );
        }
    }

    /// Read which computers the person keeps, and ask those what they have: each of them
    /// (`ask`), or only the ones it isn't known of.
    fn read_others(self: &Arc<Self>, ask: bool) {
        let turn = self.with_others(|seen| {
            seen.read += 1;
            seen.read
        });
        let others = self.others.clone();
        self.job(
            move |_| (others.ready(), others.kept().map_err(|e| in_words(&e, "Moonlight"))),
            move |app, ui, (ready, kept)| {
                let kept = app.with_others(|seen| {
                    seen.ready = ready;
                    match kept {
                        // (One was added or removed since.)
                        _ if seen.read != turn => {}
                        Ok(kept) => {
                            // (One that is somewhere else now is asked there.)
                            let old = std::mem::replace(&mut seen.kept, kept);
                            let moved = old.iter().filter(|old| {
                                seen.kept.iter().any(|now| now.id == old.id && now.address != old.address)
                            });
                            moved.for_each(|one| drop(seen.lists.remove(&one.id)));
                        }
                        Err(why) => seen.wrong = why,
                    }
                    seen.lists.retain(|id, _| seen.kept.iter().any(|one| one.id == *id));
                    seen.kept.clone()
                });
                app.show_server(ui);
                if ready && app.others.lists() {
                    // (Somebody may have let this device in there since.)
                    let unknown = |one: &Nearby| {
                        app.with_others(|seen| matches!(seen.lists.get(&one.id), None | Some(List::NotLetIn)))
                    };
                    kept.iter().filter(|one| ask || unknown(one)).for_each(|one| app.ask_other(one.clone()));
                }
            },
        );
    }

    /// (Each on its own: one that is off takes half a minute not to answer.)
    fn ask_other(self: &Arc<Self>, computer: Nearby) {
        let others = self.others.clone();
        self.job(
            move |_| {
                let list = asked_of(others.as_ref(), &computer);
                (computer, list)
            },
            |app, ui, (computer, list)| {
                let still = app.with_others(|seen| {
                    // (One answer that got lost is no answer to that: the digits still count.)
                    let waits = matches!(&seen.pairing, Some((one, ..)) if one.id == computer.id);
                    if waits && matches!(list, List::Has(_)) {
                        seen.pairing = None;
                    }
                    // (Nor does one from where it was before count.)
                    let there = seen.kept.iter().any(|one| one.id == computer.id && one.address == computer.address);
                    if there && !(waits && matches!(list, List::Wrong(_))) {
                        seen.lists.insert(computer.id.clone(), list);
                    }
                    let over = seen.pairing.take_if(|(_, _, since)| since.elapsed() > PATIENCE);
                    if let Some((computer, ..)) = over {
                        seen.wrong = l(format!("{} did not let this device in.", computer.name)).into();
                    }
                    seen.pairing.as_ref().is_some_and(|(one, ..)| one.id == computer.id)
                });
                app.show_server(ui);
                if still && !app.inline {
                    let app = app.clone();
                    slint::Timer::single_shot(Duration::from_secs(3), move || app.ask_other(computer.clone()));
                }
            },
        );
    }

    fn change_others<T: Send + 'static>(
        self: &Arc<Self>,
        ui: &AppWindow,
        doing: &str,
        work: impl FnOnce(&dyn Others) -> Result<T> + Send + 'static,
        then: impl FnOnce(&Arc<App>, &AppWindow, T) + Send + 'static,
    ) {
        self.with_others(|seen| {
            seen.doing = l(doing).into();
            seen.wrong.clear();
        });
        self.show_server(ui);
        let others = self.others.clone();
        self.job(
            move |_| work(others.as_ref()),
            |app, ui, done| {
                let done = app.with_others(|seen| {
                    seen.doing.clear();
                    done.map_err(|e| seen.wrong = in_words(&e, "Moonlight")).ok()
                });
                if let Some(done) = done {
                    app.with_others(|seen| seen.form = None);
                    then(app, ui, done);
                }
                app.show_server(ui);
            },
        );
    }

    fn open_from(self: &Arc<Self>, ui: &AppWindow, computer: Nearby, app: moonlight::App) {
        let doing = l(format!("Opening {} from {}…", app.name, computer.name));
        self.change_others(ui, &doing, move |others| others.play(&computer, &app), |_, _, ()| {});
    }

    fn keep_other(self: &Arc<Self>, ui: &AppWindow, find: impl FnOnce(&dyn Others) -> Result<Nearby> + Send + 'static) {
        let keep = move |others: &dyn Others| {
            let computer = find(others)?;
            others.keep(&computer)?;
            Ok(())
        };
        self.change_others(ui, "Adding it…", keep, |app, _, ()| app.look_at_others(false, true));
    }

    pub(crate) fn press_others(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let (kept, near, pairing) =
            self.with_others(|seen| (seen.kept.clone(), seen.near.clone().unwrap_or_default(), seen.pairing.is_some()));
        let (what, id) = key.split_once(':').unwrap_or((key, ""));
        if pairing && what != "stop" && what != "away" {
            return;
        }
        let computer = || kept.iter().find(|one| one.id == id).cloned();
        match what {
            "stop" | "away" => {
                self.with_others(|seen| (seen.form, seen.pairing) = (None, None));
                self.show_server(ui);
            }
            "look" => {
                self.with_others(|seen| seen.wrong.clear());
                self.look_at_others(true, true);
            }
            "type" => self.ask_others(ui, Form::Address),
            "forget" => {
                let Some(computer) = computer() else { return };
                if self.with_others(|seen| seen.sure.replace(computer.id.clone())).as_ref() != Some(&computer.id) {
                    return self.show_server(ui);
                }
                self.with_others(|seen| seen.sure = None);
                let gone = move |others: &dyn Others| others.forget(&computer.id);
                self.change_others(ui, "Removing it…", gone, |app, _, ()| app.look_at_others(false, true));
            }
            "add" => {
                if let Some(one) = near.into_iter().find(|one| one.id == id) {
                    self.keep_other(ui, move |_| Ok(one));
                }
            }
            "pc" => computer().into_iter().for_each(|one| self.press_other(ui, key, one)),
            "app" => {
                let chosen = self.with_others(|seen| {
                    let computer = seen.kept.iter().find(|one| Some(&one.id) == seen.open.as_ref())?;
                    let List::Has(apps) = seen.lists.get(&computer.id)? else { return None };
                    Some((computer.clone(), apps.get(id.parse::<usize>().ok()?)?.clone()))
                });
                if let Some((computer, app)) = chosen {
                    self.open_from(ui, computer, app);
                }
            }
            "from" => {
                let name = ui.global::<Store>().get_app().name;
                let all = self.with_others(|seen| that_have(seen, &name));
                if let Some((computer, app)) = all.into_iter().find(|(one, _)| one.id == id) {
                    self.open_from(ui, computer, app);
                }
            }
            _ => {}
        }
    }

    /// One of the computers was pressed: what that does depends on how it stands.
    fn press_other(self: &Arc<Self>, ui: &AppWindow, key: &str, computer: Nearby) {
        // With Family mode on, the list asks for the PIN ([`UNRATED`]). An app's own page went past Family mode already.
        let settings = self.state().settings;
        let page = ui.global::<Store>().get_app().id;
        let what = format!("{page}:{key}");
        let shown = self.with_others(|seen| seen.open.as_ref() == Some(&computer.id));
        if settings.family_mode && !shown && !self.take_answer(&self.install_cleared, &what) {
            if settings.pin_hash.is_empty() {
                self.with_others(|seen| seen.wrong = l(UNRATED).into());
                return self.show_server(ui);
            }
            return self.ask(ui, 2, "Enter the PIN", UNRATED, Guarded::ServerPress(page.into(), key.into()));
        }
        self.with_others(|seen| seen.wrong.clear());
        if !self.others.lists() {
            let all = moonlight::App { name: String::new(), can_start: true };
            return self.open_from(ui, computer, all);
        }
        match self.with_others(|seen| seen.lists.get(&computer.id).cloned()) {
            Some(List::Has(apps)) if !apps.is_empty() => {
                self.with_others(|seen| {
                    seen.open = if seen.open.as_ref() == Some(&computer.id) { None } else { Some(computer.id) };
                });
                self.show_server(ui);
            }
            Some(List::NotLetIn) => {
                let asked = computer.clone();
                let pair = move |others: &dyn Others| {
                    let digits = digits()?;
                    others.pair(&asked, &digits)?;
                    Ok(digits)
                };
                self.change_others(ui, "Asking to be let in…", pair, move |app, _, digits| {
                    app.with_others(|seen| seen.pairing = Some((computer.clone(), digits, Instant::now())));
                    app.ask_other(computer);
                });
            }
            _ => {
                self.with_others(|seen| seen.lists.remove(&computer.id));
                self.show_server(ui);
                self.ask_other(computer);
            }
        }
    }

    fn ask_others(&self, ui: &AppWindow, form: Form) {
        self.with_others(|seen| {
            seen.wrong.clear();
            seen.form = if seen.form.as_ref() == Some(&form) { None } else { Some(form) };
        });
        self.show_server(ui);
    }

    pub(crate) fn answer_others(self: &Arc<Self>, ui: &AppWindow) {
        let Some(form) = self.with_others(|seen| seen.form.clone()) else { return };
        match form {
            Form::Address => {
                let given = ui.global::<Store>().get_server_fields().iter().next().map(|one| one.value.to_string());
                let address = given.unwrap_or_default();
                self.keep_other(ui, move |others| others.at(&address));
            }
        }
    }
}

/// On Android, where Moonlight can't be asked what a computer has: it shows that itself.
/// [Not tried on a real phone. What starts it was tried with Moonlight 12.2 on the emulator.]
#[cfg(target_os = "android")]
pub(crate) struct OnAndroid(crumpet_fetch_install::servers::nearby::Kept);

#[cfg(target_os = "android")]
impl OnAndroid {
    pub(crate) fn new(config: &std::path::Path) -> OnAndroid {
        OnAndroid(crumpet_fetch_install::servers::nearby::Kept::at(config))
    }
}

#[cfg(target_os = "android")]
impl Others for OnAndroid {
    fn ready(&self) -> bool {
        crate::android::enabled("com.limelight") // (not shown)
    }
    fn lists(&self) -> bool {
        false
    }
    fn kept(&self) -> Result<Vec<Nearby>> {
        self.0.all()
    }
    fn keep(&self, computer: &Nearby) -> Result<()> {
        self.0.keep(computer)
    }
    fn forget(&self, id: &str) -> Result<()> {
        self.0.forget(id)
    }
    fn look(&self) -> Result<Vec<Nearby>> {
        crumpet_fetch_install::servers::nearby::look(Duration::from_secs(3))
    }
    fn at(&self, address: &str) -> Result<Nearby> {
        crumpet_fetch_install::servers::nearby::at(address)
    }
    fn apps(&self, _: &Nearby) -> Result<Vec<moonlight::App>> {
        Ok(Vec::new())
    }
    fn play(&self, computer: &Nearby, _: &moonlight::App) -> Result<()> {
        crate::android::show_in_moonlight(&computer.id)
    }
    fn pair(&self, _: &Nearby, _: &str) -> Result<()> {
        Ok(())
    }
}
