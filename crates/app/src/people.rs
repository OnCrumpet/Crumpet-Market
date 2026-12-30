//! "Make Crumpet better", its "For everyone" half: short questions about the apps on this
//! device, and what everyone who answered says of an app (`crumpet_fetch::works_with`).
//!
//! The person answers first, and signs in to GitHub only to send. Until then, and without
//! a connection, their answers wait on this device. What is asked, what counts and what is
//! sent is Fetch's to say; which app comes next, and what waits, is decided here.

use crate::i18n::{tr, trn};
use crate::state::{now_unix, Settings};
use crate::text::l;
use crate::{App, AppCard, AppWindow, AskCard, AskRow, Store};
use crumpet_fetch::model::{AppId, AppSummary};
use crumpet_fetch::platform::{FormFactor, Platform};
use crumpet_fetch::works_with::{self, Age, Answer, Control, Known, Refused, Said, Verdict, Word};
use crumpet_fetch_accounts::github_answers::{self, Key, Step};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, SharedString};
use std::collections::HashSet;
use std::ops::ControlFlow;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Which tab of the page it is (see `Store.tips-tab`).
const TAB: i32 = 1;

/// Between two answers sent, so that GitHub does not take them for a flood. [Chosen: it asks
/// for at least a second between requests that write.]
/// <https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api>
const PACE: Duration = Duration::from_secs(3);

/// The first wait after GitHub did not take one, doubled at each after it up to an hour.
const REST: Duration = Duration::from_secs(60);

/// Where a GitHub account is made. (The interface opens it by the same address.)
const SIGN_UP: &str = "https://github.com/signup";

/// How many apps Home's row of what people say works has at most.
const ON_HOME: usize = 12;

/// (mark, place among the good ones, title, the short line, the whole of it), as
/// `App::show_glance` gathers them.
type Told = (i32, i32, String, String, String);

/// What the person said of one app, as it is kept on this device.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answered {
    pub app: String,
    pub name: String,
    /// The version they had when they said it.
    pub version: String,
    pub device: String,
    pub said: Vec<SaidOf>,
    /// The questions they passed over: skipped, or "Haven't tried".
    pub passed: Vec<String>,
    /// GitHub does not have it as it is here.
    pub waiting: bool,
    /// The issue it was sent to; 0 for one that never was.
    pub issue: u64,
}

/// One question and its answer, by the names they go by in public. (As text: a name a later
/// version writes is passed over by this one, and does not make the whole file unreadable.)
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaidOf {
    pub asked: String,
    pub word: String,
}

impl Answered {
    fn word(&self, control: Control) -> Option<Word> {
        self.said.iter().find(|one| one.asked == control.key()).and_then(|one| Word::named(&one.word))
    }

    fn has_passed(&self, control: Control) -> bool {
        self.passed.iter().any(|asked| asked == control.key())
    }

    /// The first question from `from` on that they have not been asked yet.
    fn left(&self, asked: &[Control], from: usize) -> Option<usize> {
        (from..asked.len()).find(|at| self.word(asked[*at]).is_none() && !self.has_passed(asked[*at]))
    }

    /// Their word on one question; `None` for "Haven't tried". It takes the place of an
    /// earlier one.
    fn say(&mut self, control: Control, word: Option<Word>) {
        let before = self.word(control);
        self.said.retain(|one| one.asked != control.key());
        self.passed.retain(|asked| asked != control.key());
        match word {
            Some(word) => self.said.push(SaidOf { asked: control.key().into(), word: word.key().into() }),
            None => self.passed.push(control.key().into()),
        }
        // What was never sent and says nothing has nothing to wait for.
        self.waiting = (self.waiting || before != word) && (!self.said.is_empty() || self.issue != 0);
    }

    /// Their answer to one question. "Haven't tried" where they now say nothing of the app
    /// takes back whatever they posted of it before, of an earlier version too. (To skip the
    /// app does not.)
    fn answer(&mut self, control: Control, word: Option<Word>) {
        self.say(control, word);
        self.waiting |= word.is_none() && self.said.is_empty() && self.issue != 0;
    }

    /// A clean sheet for another version of the app, on the same issue. What was still to be
    /// taken back there still is.
    fn anew(&self) -> Answered {
        let waiting = self.waiting && self.said.is_empty() && self.issue != 0;
        Answered { issue: self.issue, waiting, ..Default::default() }
    }

    /// What is to be sent of it. Nothing while it does not wait, nor for what this version
    /// cannot read or does not ask about any more: that holds up no other.
    fn to_send(&self) -> Option<Answer> {
        let said = self.said.iter().filter_map(|one| Some((Control::named(&one.asked)?, Word::named(&one.word)?)));
        let answer = Answer {
            app: AppId::parse(&self.app).filter(works_with::may_ask)?,
            device: self.device.clone(),
            version: self.version.clone(),
            said: said.collect(),
        };
        // (One that says nothing takes back what was sent. One with only words of a later
        // version is not that.)
        let takes_back = self.said.is_empty() && self.issue != 0;
        (self.waiting && (takes_back || !answer.said.is_empty())).then_some(answer)
    }
}

/// An app on this device that can be asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Here {
    id: AppId,
    name: String,
    version: String,
    /// It was updated since people last answered: whoever has it can say if that still holds.
    updated: bool,
}

/// Where the page is, and how sending goes.
#[derive(Default)]
pub(crate) struct Asking {
    /// The apps in the order they are asked about, kept while the page is open.
    order: Vec<String>,
    /// The app and which of its questions; `None` once all were asked.
    at: Option<(String, usize)>,
    /// The apps before it, the last one last.
    trail: Vec<String>,
    sending: bool,
    /// GitHub is not asked again before this.
    until: Option<Instant>,
    failures: u32,
    /// The apps whose answers GitHub did not take, the last one last.
    refused: Vec<String>,
    /// The sign-in was renewed, and nothing has gone out with it yet.
    renewed: bool,
    /// GitHub ended the sign-in: the person is asked to sign in again.
    ended: bool,
    /// What people say can be used here, for Home's row.
    pub(crate) row: Vec<AppSummary>,
    /// How often it was looked for again since it last could have changed.
    looked: u32,
}

/// The apps in the order they are asked about: those updated since people last answered
/// first (nobody is better placed to say), then by name.
fn in_order(mut here: Vec<Here>) -> Vec<Here> {
    here.sort_by_cached_key(|app| (!app.updated, app.name.to_lowercase(), app.id.to_string()));
    here
}

/// What was said of this app, unless it was of a version before the one that is here now:
/// then it is asked about again.
fn said_of<'a>(people: &'a [Answered], app: &Here) -> Option<&'a Answered> {
    let id = app.id.to_string();
    people
        .iter()
        .find(|one| one.app.eq_ignore_ascii_case(&id))
        .filter(|one| works_with::age(&one.version, Some(&app.version)) != Age::Older)
}

/// The next app after `after` with a question left, round to the start again.
fn next_app(here: &[Here], people: &[Answered], asked: &[Control], after: Option<&str>) -> Option<(String, usize)> {
    let start = after.and_then(|id| here.iter().position(|app| app.id.to_string() == id)).map_or(0, |at| at + 1);
    let round = here.iter().cycle().skip(start).take(here.len());
    let none = Answered::default();
    round.filter_map(|app| Some((app.id.to_string(), said_of(people, app).unwrap_or(&none).left(asked, 0)?))).next()
}

/// The one to send next: not one the person is still at, and one that was `refused` only
/// after every other, the one refused longest ago first.
fn next_to_send(people: &[Answered], at: Option<&str>, refused: &[String]) -> Option<(Answered, Answer)> {
    let waiting = people.iter().filter(|one| Some(one.app.as_str()) != at);
    let waiting = waiting.filter_map(|one| Some((one, one.to_send()?)));
    let turn = |app: &str| refused.iter().position(|one| one == app).map_or(0, |at| at + 1);
    waiting.min_by_key(|(one, _)| turn(&one.app)).map(|(one, answer)| (one.clone(), answer))
}

fn question(control: Control, name: &str) -> String {
    match control {
        Control::Remote => tr("Can you use {} with just the remote?"),
        Control::Gamepad => tr("Can you use {} with a game controller?"),
    }
    .replacen("{}", name, 1)
}

/// What people say, as a title that says whose word it is.
fn title(said: &Said) -> String {
    tr(match (said.control, said.verdict) {
        (Control::Remote, Verdict::Works) => "People say: works with just the remote",
        (Control::Remote, Verdict::Partly) => "People say: partly works with just the remote",
        (Control::Remote, Verdict::Fails) => "People say: did not work with just the remote",
        (Control::Gamepad, Verdict::Works) => "People say: works with a game controller",
        (Control::Gamepad, Verdict::Partly) => "People say: partly works with a game controller",
        (Control::Gamepad, Verdict::Fails) => "People say: did not work with a game controller",
    })
}

/// "Older version · 9 of 10 who tried it say so".
fn line(said: &Said) -> String {
    let count = tr("{so} of {all} who tried it say so")
        .replace("{so}", &said.so.to_string())
        .replace("{all}", &said.of.to_string());
    match said.age {
        Age::Older => format!("{} · {count}", tr("Older version")),
        _ => count,
    }
}

/// The rest of it: whose word it is, and what is different about the version offered.
fn whole(said: &Said, offered: &str) -> String {
    let mut told = Vec::new();
    match said.age {
        Age::Older if said.verdict == Verdict::Fails => told.push(
            tr("That was version {}. This is {}, so it may work now.")
                .replacen("{}", &said.version, 1)
                .replacen("{}", offered, 1),
        ),
        Age::Older => told
            .push(tr("That was version {}. This is {}.").replacen("{}", &said.version, 1).replacen("{}", offered, 1)),
        Age::Unknown if !said.version.is_empty() => {
            told.push(tr("They had version {}.").replacen("{}", &said.version, 1));
        }
        Age::Current | Age::Unknown => {}
    }
    if let Some((works, all)) = said.newer {
        told.push(
            trn(
                "So far {n} person has tried version {}. It all works for: {}.",
                "So far {n} people have tried version {}. It all works for: {}.",
                all as usize,
            )
            .replacen("{}", offered, 1)
            .replacen("{}", &works.to_string(), 1),
        );
    }
    told.push(tr("This comes from people who use it on the same system, through Crumpet Market. Neither its makers nor Crumpet checked it."));
    format!("{} · {}", line(said), told.join(" "))
}

/// Is what some other program installed surely a listing everybody can see?
fn is_public(id: &str, strange: &HashSet<String>) -> bool {
    (id.starts_with("flathub:") || id.starts_with("steam:")) && !strange.contains(&id.to_ascii_lowercase())
}

/// Did a Flatpak come from a store everybody knows, by what this device calls the place it
/// is updated from? An employer's or a friend's says nothing to anyone else, and its apps can
/// go by any id.
pub(crate) fn is_everybodys(origin: Option<&str>) -> bool {
    matches!(origin, Some("flathub" | "flathub-beta" | "fedora"))
}

/// Made-up devices (the demo, the tests) have it all, so that it can be seen and tested.
fn ready(real_device: bool, registered: bool, asked: &[Control]) -> bool {
    (!real_device || registered) && !asked.is_empty()
}

/// The list is neither shown nor fetched while the person has it switched off, nor before
/// there is one: nobody can answer until then.
fn may_fetch(settings: &Settings, ready: bool, in_a_test: bool) -> bool {
    !settings.hide_people && ready && !in_a_test
}

impl App {
    /// Can answers be given here at all? Not before Crumpet is registered at GitHub: what
    /// the person said would wait for ever.
    pub(crate) fn people_ready(&self) -> bool {
        ready(self.real_device, github_answers::is_ready(), works_with::asked_on(&self.platform.read().unwrap()))
    }

    fn asked_here(&self) -> &'static [Control] {
        works_with::asked_on(&self.platform.read().unwrap())
    }

    /// The apps on this device that can be asked about.
    fn people_apps(&self) -> Vec<Here> {
        let platform = self.platform.read().unwrap().clone();
        let known = works_with::known();
        let (library, family) = {
            let state = self.state.lock().unwrap();
            (state.library.clone(), state.settings.family_mode)
        };
        let mut found: Vec<Here> = Vec::new();
        let mut add = |id: &str, name: &str, version: &str| {
            let Some(id) =
                AppId::parse(id).filter(|id| works_with::may_ask(id) && !crumpet_fetch::model::is_itself(id))
            else {
                return;
            };
            if found.iter().any(|app| app.id == id) {
                return;
            }
            let older = |control: &Control| {
                let said = known.said(&id, *control, Some(version).filter(|v| !v.is_empty()), &platform);
                said.is_some_and(|said| said.age == Age::Older)
            };
            let updated = works_with::asked_on(&platform).iter().any(older);
            found.push(Here { updated, id, name: name.to_string(), version: version.to_string() });
        };
        for app in library.iter().filter(|app| !(family && app.adult)) {
            add(&app.id, &app.name, &app.version);
        }
        // (What is not known to be for everyone is not brought up in Family mode.)
        // Of what some other program installed, only what is surely in a store everybody
        // knows: anything else may be the person's, or their employer's, alone.
        if !family {
            let elsewhere = self.elsewhere.read().unwrap();
            for (id, name) in elsewhere.apps.iter().filter(|(id, _)| is_public(id, &elsewhere.strange)) {
                add(id, name, "");
            }
        }
        in_order(found)
    }

    fn people_key(&self) -> Option<Key> {
        Key::read(&self.state.lock().unwrap().sign_ins.github_answers)
    }

    /// The app the person is at, while they are at it.
    fn people_at(&self, ui: &AppWindow) -> Option<String> {
        let store = ui.global::<Store>();
        let looking = store.get_page() == crate::tips::PAGE && store.get_tips_tab() == TAB && !store.get_details_open();
        self.people.lock().unwrap().at.as_ref().filter(|_| looking).map(|(id, _)| id.clone())
    }

    /// Open the other half of the page, or come back to the first.
    pub fn show_tips_tab(self: &Arc<Self>, ui: &AppWindow, tab: i32) {
        let store = ui.global::<Store>();
        let tab = if self.people_ready() { tab } else { 0 };
        store.set_tips_tab(tab);
        if tab == TAB {
            {
                let mut asking = self.people.lock().unwrap();
                asking.order.clear();
                asking.trail.clear();
                asking.at = None;
            }
            self.people_next(ui, None);
        } else {
            self.show_people(ui);
        }
        self.send_people(ui);
    }

    fn people_next(&self, ui: &AppWindow, after: Option<&str>) {
        let here = self.people_apps_as_shown();
        let people = self.state.lock().unwrap().settings.people.clone();
        let next = next_app(&here, &people, self.asked_here(), after);
        self.people.lock().unwrap().at = next;
        self.show_people(ui);
    }

    /// The apps in the order the page has them. What came meanwhile goes last.
    fn people_apps_as_shown(&self) -> Vec<Here> {
        let mut here = self.people_apps();
        let mut asking = self.people.lock().unwrap();
        here.sort_by_key(|app| {
            let id = app.id.to_string();
            asking.order.iter().position(|one| *one == id).unwrap_or(usize::MAX)
        });
        asking.order = here.iter().map(|app| app.id.to_string()).collect();
        here
    }

    /// Put the question, the list and how sending stands on the page. Costs nothing but
    /// memory.
    pub(crate) fn show_people(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let ready = self.people_ready();
        store.set_ask_ready(ready);
        if !ready || store.get_page() != crate::tips::PAGE || store.get_tips_tab() != TAB {
            return;
        }
        let here = self.people_apps_as_shown();
        let people = self.state.lock().unwrap().settings.people.clone();
        let asked = self.asked_here();
        let platform = self.platform.read().unwrap().clone();
        let (at, can_go_back) = {
            let mut asking = self.people.lock().unwrap();
            // An app that was removed meanwhile is not asked about any more.
            let gone = |id: &str| !here.iter().any(|app| app.id.to_string() == id);
            if asking.at.as_ref().is_some_and(|(id, _)| gone(id)) {
                asking.at = next_app(&here, &people, asked, None);
            }
            asking.trail.retain(|id| !gone(id));
            (asking.at.clone(), !asking.trail.is_empty())
        };
        let done = |app: &Here| said_of(&people, app).is_some_and(|said| said.left(asked, 0).is_none());
        let rows = here.iter().map(|app| {
            let id = app.id.to_string();
            AskRow {
                said: said_of(&people, app).map(|said| in_short(said, asked)).unwrap_or_default().into(),
                done: done(app),
                current: at.as_ref().is_some_and(|(at, _)| *at == id),
                name: app.name.as_str().into(),
                id: id.into(),
            }
        });
        if let Some(made) = crate::models::put(store.get_ask_rows(), rows.collect()) {
            store.set_ask_rows(made);
        }
        let card = at.and_then(|(id, n)| {
            let app = here.iter().find(|app| app.id.to_string() == id)?;
            let control = *asked.get(n)?;
            Some(self.ask_card(app, control, said_of(&people, app), &platform))
        });
        store.set_ask(card.unwrap_or_default());
        let finished = here.iter().filter(|app| done(app)).count();
        store.set_ask_progress(match here.len() {
            0 => SharedString::new(),
            all => trn("{} of {n} app answered", "{} of {n} apps answered", all)
                .replacen("{}", &finished.to_string(), 1)
                .into(),
        });
        store.set_ask_back_there(can_go_back);
        if store.get_ask_signup_picture().size().width == 0 {
            store.set_ask_signup_picture(crate::pictures::code_image(SIGN_UP));
        }
        self.show_sending(ui);
    }

    fn ask_card(&self, app: &Here, control: Control, said: Option<&Answered>, platform: &Platform) -> AskCard {
        let id = app.id.to_string();
        let source = crate::cards::source_name(&id, &self.state.lock().unwrap().settings);
        let version = Some(app.version.trim_start_matches(['v', 'V'])).filter(|version| !version.is_empty());
        let from = tr("From {}").replacen("{}", &tr(&source), 1);
        let line = match version {
            Some(version) => format!("{from} · {}", tr("version {}").replacen("{}", version, 1)),
            None => from,
        };
        let known = works_with::known();
        let offered = Some(app.version.as_str()).filter(|version| !version.is_empty());
        let chosen = said.map_or(0, |said| match said.word(control) {
            Some(Word::Yes) => 1,
            Some(Word::Partly) => 2,
            Some(Word::No) => 3,
            None if said.has_passed(control) => 4,
            None => 0,
        });
        // What the others say is told once the person has said it themselves: it is their own
        // experience that is asked for. Until then, only how many answered.
        // (Nothing where the list was not read, or is not to be shown: that nobody answered
        // is not known then.)
        let people = match known.said(&app.id, control, offered, platform).filter(|_| chosen != 0) {
            _ if self.state.lock().unwrap().settings.hide_people || !works_with::is_read() => String::new(),
            Some(said) => format!("{} · {}", title(&said), self::line(&said)),
            None => match known.answered(&app.id, control, platform) {
                0 => tr("Nobody has answered this yet. Yours would be the first."),
                n => trn("{n} person has answered this so far.", "{n} people have answered this so far.", n as usize),
            },
        };
        AskCard {
            question: question(control, &app.name).into(),
            name: app.name.as_str().into(),
            line: line.into(),
            note: if app.updated { l("Updated since people last answered") } else { SharedString::new() },
            people: people.into(),
            control: i32::from(control == Control::Gamepad),
            chosen,
            initials: crate::text::initials(&app.name).into(),
            tint: crate::cards::tint_for(&id),
            icon: crate::pictures::picture_for(&id),
            id: id.into(),
        }
    }

    /// How many answers wait, who is signed in, and what becomes of them.
    fn show_sending(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let (waiting, given) = {
            let people = &self.state.lock().unwrap().settings.people;
            (people.iter().filter(|one| one.to_send().is_some()).count(), people.iter().any(|one| one.issue != 0))
        };
        let key = self.people_key();
        let (sending, resting, ended) = {
            let asking = self.people.lock().unwrap();
            (asking.sending, asking.until.is_some_and(|until| until > Instant::now()), asking.ended)
        };
        store.set_ask_waiting(waiting as i32);
        store.set_ask_signed_in(key.is_some());
        let who = match &key {
            Some(key) if !key.name.is_empty() => tr("Signed in as {}").replacen("{}", &key.name, 1),
            Some(_) => tr("Signed in to GitHub"),
            None => String::new(),
        };
        store.set_ask_signed(who.into());
        store.set_ask_state(match key {
            None if waiting > 0 && ended => {
                l("GitHub ended the last sign-in. Your answers wait on this device until you sign in again.")
            }
            None if waiting > 0 => l("Your answers wait on this device until you sign in to GitHub."),
            None => SharedString::new(),
            Some(_) if waiting == 0 && !given => SharedString::new(),
            Some(_) if waiting == 0 => l("All your answers are sent. Thank you."),
            Some(_) if sending => l("Sending your answers…"),
            Some(_) if resting => l("GitHub could not take them just now. They are sent a little later by themselves."),
            Some(_) => l("Your answer is sent when you go on to the next app."),
        });
    }

    /// One of the answers was pressed: 1 yes, 2 partly, 3 no, 4 "Haven't tried".
    pub fn answer_ask(self: &Arc<Self>, ui: &AppWindow, answer: i32) {
        let word = match answer {
            1 => Some(Word::Yes),
            2 => Some(Word::Partly),
            3 => Some(Word::No),
            _ => None,
        };
        let asked = self.asked_here();
        let Some((id, n)) = self.people.lock().unwrap().at.clone() else { return };
        let Some(control) = asked.get(n).copied() else { return };
        // The next question stands where this one did: the second half of a double press is
        // no answer to it.
        if self.pressed_twice(&format!("{id} {}", control.key())) {
            return;
        }
        let Some(left) = self.people_say(ui, &id, |said| {
            // All of it was said before: they came back to say something else, perhaps of the
            // question after this one, so that is asked again too.
            let again = said.left(asked, 0).is_none();
            said.answer(control, word);
            match again {
                true => Some(n + 1).filter(|next| *next < asked.len()),
                false => said.left(asked, n + 1),
            }
        }) else {
            return;
        };
        match left {
            Some(next) => {
                self.people.lock().unwrap().at = Some((id, next));
                self.show_people(ui);
            }
            None => self.people_leave(ui, &id),
        }
    }

    /// Change what is kept of the person's word on an app that is here.
    fn people_say<T>(&self, ui: &AppWindow, id: &str, change: impl FnOnce(&mut Answered) -> T) -> Option<T> {
        let app = self.people_apps().into_iter().find(|app| app.id.to_string() == id)?;
        let device = works_with::device_of(&self.platform.read().unwrap())?;
        let mut told = None;
        self.update_state(ui, |state| {
            let people = &mut state.settings.people;
            let stands = said_of(people, &app).is_some();
            let at = people.iter().position(|one| one.app.eq_ignore_ascii_case(id));
            let at = at.unwrap_or_else(|| {
                people.push(Answered::default());
                people.len() - 1
            });
            let one = &mut people[at];
            if !stands {
                // Of an older version, or nothing yet.
                *one = one.anew();
            }
            // (An answer goes by the version it was given about. One of them given now is
            // about this one, and the other still holds, or it would have been asked again.)
            one.app = app.id.to_string();
            one.name = app.name.clone();
            one.version = app.version.clone();
            one.device = device;
            told = Some(change(one));
        });
        told
    }

    /// Done with this app: on to the next, and what was said of this one goes out.
    fn people_leave(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        {
            let mut asking = self.people.lock().unwrap();
            asking.trail.retain(|one| one != id);
            asking.trail.push(id.to_string());
        }
        self.people_next(ui, Some(id));
        self.send_people(ui);
    }

    /// "Skip this app": its questions that are left are not asked again for this version.
    pub fn skip_ask(self: &Arc<Self>, ui: &AppWindow) {
        let Some((id, _)) = self.people.lock().unwrap().at.clone() else { return };
        let press = format!("{id} skip"); // (not shown)
        if self.pressed_twice(&press) {
            return;
        }
        let asked = self.asked_here();
        self.people_say(ui, &id, |said| {
            while let Some(n) = said.left(asked, 0) {
                said.say(asked[n], None);
            }
        });
        self.people_leave(ui, &id);
    }

    /// Back to the app before, to say something else of it.
    pub fn back_ask(self: &Arc<Self>, ui: &AppWindow) {
        {
            let mut asking = self.people.lock().unwrap();
            let Some(before) = asking.trail.pop() else { return };
            asking.at = Some((before, 0));
        }
        self.show_people(ui);
        self.send_people(ui);
    }

    /// Ask about this app: chosen in the list, or from its own page.
    pub fn ask_about(self: &Arc<Self>, ui: &AppWindow, id: &str) {
        let store = ui.global::<Store>();
        if store.get_page() != crate::tips::PAGE || store.get_details_open() || store.get_tips_tab() != TAB {
            self.open_tips(ui);
            self.show_tips_tab(ui, TAB);
        }
        let here = self.people_apps_as_shown();
        let Some(app) = here.iter().find(|app| app.id.to_string().eq_ignore_ascii_case(id)) else { return };
        let id = app.id.to_string();
        let first = {
            let state = self.state.lock().unwrap();
            said_of(&state.settings.people, app).and_then(|said| said.left(self.asked_here(), 0)).unwrap_or(0)
        };
        {
            let mut asking = self.people.lock().unwrap();
            if let Some((before, _)) = asking.at.replace((id.clone(), first)).filter(|(before, _)| *before != id) {
                asking.trail.retain(|one| *one != before && *one != id);
                asking.trail.push(before);
            }
        }
        self.show_people(ui);
        self.send_people(ui);
    }

    /// What the button on the page of an app that is here says; empty where nothing is asked.
    pub(crate) fn show_app_ask(&self, store: &Store) {
        let id = store.get_app().id;
        let app = match self.people_ready() && !id.is_empty() {
            true => self.people_apps().into_iter().find(|app| app.id.to_string().eq_ignore_ascii_case(&id)),
            false => None,
        };
        store.set_app_ask(match app {
            None => SharedString::new(),
            Some(app) => {
                let state = self.state.lock().unwrap();
                match said_of(&state.settings.people, &app).is_some_and(|said| !said.said.is_empty()) {
                    true => l("Change what you said about it"),
                    false if self.asked_here().contains(&Control::Remote) => l("Say if it works with the remote"),
                    false => l("Say if it works with a game controller"),
                }
            }
        });
    }

    /// Sign in with the leave to post answers, and nothing else. (Behind the PIN, where there
    /// is one: what is sent is public, under the name of whoever signs in.)
    pub(crate) fn people_signin(self: &Arc<Self>, ui: &AppWindow) {
        ui.global::<Store>().set_signin_answers(true);
        self.github_code(
            ui,
            |http| github_answers::start(http),
            |http, code| {
                Ok(match github_answers::poll(http, code, now_unix())? {
                    Step::Done(key) => ControlFlow::Break(key),
                    Step::Waiting(poll) => ControlFlow::Continue(poll),
                })
            },
            |app, ui, key: Key| {
                let who = key.name.clone();
                app.keep_people_key(ui, Some(&key));
                {
                    let mut asking = app.people.lock().unwrap();
                    (asking.until, asking.failures, asking.renewed, asking.ended) = (None, 0, false, false);
                }
                let said = match who.is_empty() {
                    true => tr("Signed in to GitHub"),
                    false => tr("Signed in as {}").replacen("{}", &who, 1),
                };
                app.toast(ui, &said, false);
                app.show_people(ui);
                app.send_people(ui);
            },
        );
    }

    fn keep_people_key(&self, ui: &AppWindow, key: Option<&Key>) -> bool {
        self.saved_state(ui, |state| state.sign_ins.github_answers = key.map(Key::kept).unwrap_or_default())
    }

    /// Forget the sign-in on this device. What was answered stays, here and at GitHub.
    pub fn people_signout(&self, ui: &AppWindow) {
        self.keep_people_key(ui, None);
        self.people.lock().unwrap().ended = false;
        self.show_people(ui);
    }

    /// Send what waits, one app after another. Called wherever something may wait: it does
    /// nothing while nobody is signed in, while one is on its way, or while GitHub rests.
    pub(crate) fn send_people(self: &Arc<Self>, ui: &AppWindow) {
        if !self.people_ready() {
            return;
        }
        let at = self.people_at(ui);
        let Some(key) = self.people_key() else { return };
        let refused = self.people.lock().unwrap().refused.clone();
        let next = next_to_send(&self.state.lock().unwrap().settings.people, at.as_deref(), &refused);
        let Some((next, answer)) = next else { return };
        {
            let mut asking = self.people.lock().unwrap();
            if asking.sending || asking.until.is_some_and(|until| until > Instant::now()) {
                return;
            }
            asking.sending = true;
        }
        self.show_sending(ui);
        if key.is_spent(now_unix()) {
            return self.renew_people(key);
        }
        let sent_with = key.token.clone();
        let app_sent = next.app.clone();
        self.job(
            move |app| {
                let catalog = app.catalog();
                let http = catalog.http();
                let known = works_with::listed(http.as_ref(), &app.dirs.cache)?;
                // (Signed out while the list was on its way: nothing goes out any more.)
                if app.people_key().is_none_or(|now| now.token != key.token) {
                    return Ok(None);
                }
                let opened = Some(next.issue).filter(|issue| *issue != 0);
                works_with::send(http.as_ref(), &key.token, &known, &answer, opened).map(|issue| Some((next, issue)))
            },
            move |app, ui, sent: crumpet_fetch::Result<Option<(Answered, u64)>>| {
                app.people.lock().unwrap().sending = false;
                match sent {
                    // (Somebody else may be signed in by now.)
                    Ok(None) => app.send_people_after(PACE),
                    Ok(Some((sent, issue))) => {
                        {
                            let mut asking = app.people.lock().unwrap();
                            (asking.failures, asking.renewed) = (0, false);
                            asking.refused.retain(|one| *one != sent.app);
                        }
                        app.update_state(ui, |state| {
                            if let Some(one) = state.settings.people.iter_mut().find(|one| one.app == sent.app) {
                                // (Something else was said meanwhile: that goes out too.)
                                one.waiting = Answered { issue: one.issue, ..sent.clone() } != *one;
                                one.issue = issue;
                            }
                        });
                        app.send_people_after(PACE);
                    }
                    Err(e) => match works_with::refused(&e) {
                        Refused::SignIn => app.people_key_refused(ui, &sent_with),
                        Refused::Later => {
                            {
                                // The next try is with another, where one waits: this may be
                                // about this one alone.
                                let mut asking = app.people.lock().unwrap();
                                asking.refused.retain(|one| *one != app_sent);
                                asking.refused.push(app_sent);
                            }
                            app.people_rest();
                        }
                    },
                }
                app.show_sending(ui);
            },
        );
    }

    /// GitHub does not know the sign-in any more: renewed once, and then ended.
    fn people_key_refused(self: &Arc<Self>, ui: &AppWindow, sent_with: &str) {
        // (Another sign-in since is not the one that was refused.)
        let Some(key) = self.people_key().filter(|key| key.token == sent_with) else {
            return self.send_people_after(PACE);
        };
        if key.renew.is_empty() || self.people.lock().unwrap().renewed {
            return self.people_ended(ui);
        }
        self.people.lock().unwrap().sending = true;
        self.renew_people(key);
    }

    fn renew_people(self: &Arc<Self>, key: Key) {
        let was = key.token.clone();
        self.job(
            move |app| github_answers::renew(app.catalog().http().as_ref(), &key, now_unix()),
            move |app, ui, renewed| {
                app.people.lock().unwrap().sending = false;
                // (Signed out, or in again, meanwhile.)
                if app.people_key().is_none_or(|key| key.token != was) {
                    app.send_people_after(PACE);
                    return app.show_sending(ui);
                }
                match renewed {
                    // Kept before it is used: the one before it is worth nothing now.
                    Ok(Some(new)) => {
                        app.keep_people_key(ui, Some(&new));
                        app.people.lock().unwrap().renewed = true;
                        app.send_people(ui);
                    }
                    Ok(None) => app.people_ended(ui),
                    Err(_) => app.people_rest(),
                }
                app.show_sending(ui);
            },
        );
    }

    fn people_ended(&self, ui: &AppWindow) {
        self.keep_people_key(ui, None);
        self.people.lock().unwrap().ended = true;
    }

    /// Leave GitHub alone for a while: it does not say when an account posts too fast, only
    /// that a minute at least is to pass.
    fn people_rest(self: &Arc<Self>) {
        let wait = {
            let mut asking = self.people.lock().unwrap();
            let wait = (REST * (1 << asking.failures.min(6))).min(Duration::from_secs(60 * 60));
            asking.failures += 1;
            asking.until = Some(Instant::now() + wait);
            wait
        };
        self.send_people_after(wait + Duration::from_secs(1));
    }

    fn send_people_after(self: &Arc<Self>, wait: Duration) {
        let app = self.clone();
        slint::Timer::single_shot(wait, move || {
            if let Some(ui) = app.ui.upgrade() {
                app.send_people(&ui);
            }
        });
    }

    /// What people say, unless the person switched it off.
    fn people_known(&self) -> Option<Arc<Known>> {
        (!self.state.lock().unwrap().settings.hide_people).then(works_with::known)
    }

    /// Fetch what people say again, when the copy kept is more than a day old, and show it
    /// where it says something new.
    pub fn load_people(self: &Arc<Self>) {
        if !may_fetch(&self.state.lock().unwrap().settings, self.people_ready(), self.inline) {
            return;
        }
        self.job(
            |app| works_with::load(app.catalog().http().as_ref(), &app.dirs.cache),
            |app, ui, news| {
                // Switched off while it was on its way: it is not used after all.
                if app.state.lock().unwrap().settings.hide_people {
                    return works_with::stop_using();
                }
                if news {
                    app.show_people_news(ui);
                }
            },
        );
    }

    /// Home's row again where it has nothing and should have: a TV is often on before its
    /// network is. (For some hours: it may have nothing that is shown here.)
    pub(crate) fn look_again_for_people_row(self: &Arc<Self>) {
        let platform = self.platform.read().unwrap().clone();
        let again = {
            let asking = self.people.lock().unwrap();
            asking.row.is_empty() && asking.looked < 24
        };
        if again && self.people_known().is_some_and(|known| !known.suited(&platform).is_empty()) {
            self.people.lock().unwrap().looked += 1;
            self.load_people_row();
        }
    }

    /// The switch in Settings: off, nothing of it is shown, counted or fetched.
    pub(crate) fn people_switched(self: &Arc<Self>, ui: &AppWindow, on: bool) {
        // (Under test the counts are those of every test that runs beside this one.)
        if !on && !self.inline {
            works_with::stop_using();
        }
        self.show_people_news(ui);
        self.load_people();
    }

    /// What people say changed, or was switched on or off.
    pub(crate) fn show_people_news(self: &Arc<Self>, ui: &AppWindow) {
        self.people.lock().unwrap().looked = 0;
        self.load_people_row();
        self.refresh(ui);
        let store = ui.global::<Store>();
        if !store.get_app().id.is_empty() {
            self.show_glance(&store);
        }
    }

    /// The apps people say can be used on this TV or handheld, for a row of Home's: each as
    /// its own source tells of it.
    pub(crate) fn load_people_row(self: &Arc<Self>) {
        let Some(known) = self.people_known().filter(|_| self.has_people_row()) else { return };
        // A later call is about what holds then.
        let asked = self.people_rows.fetch_add(1, Ordering::SeqCst) + 1;
        self.job(
            move |app| app.catalog().said_to_work(&known, ON_HOME),
            move |app, ui, row| {
                if app.people_rows.load(Ordering::SeqCst) == asked {
                    app.people.lock().unwrap().row = row;
                    app.refresh(ui);
                }
            },
        );
    }

    /// The same, once the row may not hold any more: for whom it is shown to (Family mode), on
    /// this layout, or from the sources in use. It is gone until the new one is there.
    pub(crate) fn people_row_anew(self: &Arc<Self>) {
        {
            let mut asking = self.people.lock().unwrap();
            asking.row.clear();
            asking.looked = 0;
        }
        self.load_people_row();
    }

    /// A row of its own is for a TV and a handheld: elsewhere nobody needs to be told that
    /// an app can be used from a sofa.
    fn has_people_row(&self) -> bool {
        let platform = self.platform.read().unwrap();
        platform.form_factor == FormFactor::Tv || platform.handheld
    }

    /// Home's row of them, or nothing: a single app is no row.
    pub(crate) fn people_row(&self, seen: &mut crate::one::Shown) -> Option<crumpet_fetch::index::Section> {
        self.people_known().filter(|_| self.has_people_row())?;
        let mut apps = self.people.lock().unwrap().row.clone();
        let settings = self.state.lock().unwrap().settings.clone();
        let covered = settings.family_mode || !settings.adult_on_home;
        apps.retain(|app| !crumpet_fetch::model::is_itself(&app.id) && !(app.adult && covered) && seen.first(app));
        let handheld = self.platform.read().unwrap().handheld;
        let title = if handheld {
            "People say these work with a controller"
        } else {
            "People say these work with a remote or controller"
        };
        (apps.len() > 1).then(|| crumpet_fetch::index::Section { title: title.to_string(), apps })
    }

    /// What the page of an app says of what people say, a line for each question that enough
    /// have answered.
    pub(crate) fn people_glance(&self, id: &str, version: &str) -> Vec<Told> {
        let (Some(known), Some(id)) = (self.people_known(), AppId::parse(id)) else { return Vec::new() };
        let platform = self.platform.read().unwrap().clone();
        let offered = Some(version).filter(|version| !version.is_empty());
        let said =
            works_with::asked_on(&platform).iter().filter_map(|asked| known.said(&id, *asked, offered, &platform));
        said.map(|said| {
            let (mark, place) = match said.verdict {
                Verdict::Works => (0, 4),
                Verdict::Partly => (4, 5),
                // One that failed before an update is no warning about this version.
                Verdict::Fails if said.age == Age::Older => (1, 12),
                Verdict::Fails => (2, 4),
            };
            (mark, place, title(&said), line(&said), whole(&said, version))
        })
        .collect()
    }

    /// How many of the people who use it say that it can be used here, where nobody else
    /// does: "14 of 16 who tried it say so".
    pub(crate) fn only_people_say(&self, card: &AppCard) -> Option<String> {
        let id = AppId::parse(&card.id).filter(|_| card.controls.is_empty() && !card.deck_playable)?;
        let platform = self.platform.read().unwrap().clone();
        let known = self.people_known()?;
        let said = |control: &Control| known.said(&id, *control, Some(card.version.as_str()), &platform);
        let works = works_with::asked_on(&platform).iter().filter_map(said).find(|said| said.verdict == Verdict::Works);
        works.map(|said| line(&said))
    }
}

/// What was said of an app, in a word or two for the list: "Yes · Partly".
fn in_short(said: &Answered, asked: &[Control]) -> String {
    let words: Vec<String> = asked
        .iter()
        .filter_map(|control| match said.word(*control) {
            Some(Word::Yes) => Some(tr("Yes")),
            Some(Word::Partly) => Some(tr("Partly")),
            Some(Word::No) => Some(tr("No")),
            None => None,
        })
        .collect();
    match words.is_empty() {
        true if said.passed.is_empty() => String::new(),
        true => tr("Skipped"),
        false => words.join(" · "),
    }
}

#[cfg(test)]
mod tests;
