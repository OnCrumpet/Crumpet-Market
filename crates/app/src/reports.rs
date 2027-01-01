//! Reports of crashes and problems, which the person chooses to send.
//!
//! Crumpet Fetch decides all of it (`crumpet_fetch::troubles`): what a report holds, when
//! one is asked about, and how it is sent and deleted. Here its questions are put on screen,
//! in the place every other question has (see `gate`), and the answers passed on.
//!
//! A copy that was built without the inbox's address (`CRUMPET_REPORTS`) has none of this:
//! [`App::reports`] is `None`, nothing is asked and Settings says nothing of it.

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppWindow, GateTick, SentReport, Shell, Store};
use crumpet_fetch::troubles::{self, Choice, FailedInstall, Kind, Maker, Next, Report};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::sync::Arc;

/// A report as it stands in the question.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    pub(crate) report: Report,
    /// The app that did not install, whose name goes along only if the person says so.
    name: String,
    named: bool,
    /// The version and the system go along with what the person wrote.
    facts: bool,
    always: bool,
}

/// A tick under the question, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tick {
    Name,
    Facts,
    Always,
}

/// How many seconds the longer messages stay.
const LONGER: u64 = 12;

/// Where a crash waits and what was sent is listed: beside the store's own settings.
pub(crate) fn folder(files: &crate::state::Files) -> std::path::PathBuf {
    files.settings.with_file_name("reports") // (not shown)
}

/// What a report says of this copy and its device.
pub(crate) fn maker(platform: &crumpet_fetch::Platform, package: &str, layout: &str) -> Maker {
    Maker {
        app: "market", // (not shown)
        version: env!("CARGO_PKG_VERSION").to_string(),
        package: package.to_string(),
        system: platform.os_name.clone(),
        processor: platform.arch.label().to_string(),
        layout: layout.to_string(),
    }
}

/// What this copy was installed as, where that can be told.
pub(crate) fn package(own: Option<&std::path::Path>) -> &'static str {
    if cfg!(target_os = "android") {
        "APK" // (not shown)
    } else if std::env::var_os("FLATPAK_ID").is_some() {
        "Flatpak" // (not shown)
    } else if own.is_some_and(|own| own.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))) {
        "AppImage" // (not shown)
    } else {
        ""
    }
}

pub(crate) fn layout(shell: Shell) -> &'static str {
    match shell {
        Shell::Desktop => "desktop", // (not shown)
        Shell::Mobile => "phone",    // (not shown)
        Shell::Tv => "tv",           // (not shown)
    }
}

/// The choice as the interface numbers it.
fn number(choice: Choice) -> i32 {
    match choice {
        Choice::Ask => 0,
        Choice::Always => 1,
        Choice::Never => 2,
    }
}

pub(crate) fn choice_of(number: i32) -> Choice {
    match number {
        1 => Choice::Always,
        2 => Choice::Never,
        _ => Choice::Ask,
    }
}

/// Every line of a report, as it is shown.
fn listed(report: &Report) -> String {
    let lines = report.lines();
    lines.iter().map(|(what, said)| format!("{}: {said}", crate::i18n::tr(what))).collect::<Vec<_>>().join("\n")
}

impl Draft {
    fn of(report: Report, name: &str) -> Draft {
        Draft { report, name: name.to_string(), named: false, facts: true, always: false }
    }

    fn ticks(&self, may_always: bool) -> Vec<Tick> {
        match self.report.kind {
            Kind::Problem => vec![Tick::Facts],
            _ => {
                let name = (self.report.kind == Kind::Install && !self.name.is_empty()).then_some(Tick::Name);
                name.into_iter().chain(may_always.then_some(Tick::Always)).collect()
            }
        }
    }
}

impl App {
    fn maker(&self) -> Maker {
        let package = package(self.self_program.as_deref());
        maker(&self.platform.read().unwrap(), package, layout(self.shell_now()))
    }

    /// Which page is on screen, for a crash's report: one of ours by its name, never which
    /// app or what was searched for.
    pub(crate) fn showing(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let page = if store.get_details_open() {
            "an app's page" // (not shown)
        } else {
            // (Left by another road than Back or a tab, for a search above all: a question
            // in the middle of that would be in the way, and later nobody knows what of.)
            self.forget_failed_install();
            crate::options::page_name(store.get_page()).unwrap_or_default()
        };
        troubles::now_on(page, layout(ui.get_effective()));
    }

    /// At the start: a crash the last time is asked about, or sent where the person chose
    /// that; and what did not get through the last time is sent, or deleted.
    pub(crate) fn reports_at_start(self: &Arc<Self>, ui: &AppWindow) {
        let Some(reports) = &self.reports else { return };
        self.showing(ui);
        let choice = self.state().settings.reports;
        match reports.after_a_crash(choice) {
            Some(Next::Ask(report)) => {
                self.when_answered(ui, move |app, ui| app.ask_to_send(ui, Draft::of(report, "")));
            }
            Some(Next::Send(report)) => self.send_report(ui, report, false),
            None => {}
        }
        if reports.unfinished(choice) {
            let (reports, http) = (reports.clone(), self.reports_http.clone());
            self.job(move |_| reports.finish(http.as_ref(), choice), |app, ui, ()| app.show_reports(ui));
        }
    }

    /// An install failed. Sent at once where the person chose that; else its page asks when
    /// it is left: the question must not lie over what went wrong and what to do about it.
    pub(crate) fn install_failed(
        self: &Arc<Self>,
        ui: &AppWindow,
        error: &crumpet_fetch::Error,
        id: &crumpet_fetch::model::AppId,
        name: &str,
        way: &crumpet_fetch::plan::Action,
        on_page: bool,
    ) {
        let Some(reports) = &self.reports else { return };
        let way = format!("{way:?}");
        let way = way.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
        let id_names = id.to_string();
        // (A key may be a path of names: "maker/app".)
        let mut names: Vec<&str> = vec![name, &id_names, &id.key];
        names.extend(id.key.split('/'));
        let report = self.maker().failed_install(&FailedInstall {
            store: id_names.split(':').next().unwrap_or_default(),
            step: way,
            error,
            names: &names,
        });
        match reports.after_a_failed_install(self.state().settings.reports, error, report) {
            Some(Next::Send(report)) => self.send_report(ui, report, false),
            Some(Next::Ask(report)) if on_page => {
                *self.failed_install.lock().unwrap() = Some((report, name.to_string()));
            }
            _ => {}
        }
    }

    /// It is being tried again, or went well after all.
    pub(crate) fn forget_failed_install(&self) {
        *self.failed_install.lock().unwrap() = None;
    }

    /// The page of an app that did not install was left, by Back or by a tab. (Back to the
    /// page of another app is not out of them yet.)
    pub(crate) fn ask_about_failed_install(self: &Arc<Self>, ui: &AppWindow) {
        if ui.global::<Store>().get_details_open() {
            return;
        }
        let Some((report, name)) = self.failed_install.lock().unwrap().take() else { return };
        self.when_answered(ui, move |app, ui| app.ask_to_send(ui, Draft::of(report, &name)));
    }

    /// "Report a problem": `words` is what was typed already (on a TV, whose keyboard comes
    /// first).
    pub fn report_problem(self: &Arc<Self>, ui: &AppWindow, words: &str) {
        if self.reports.is_none() {
            return;
        }
        let report = self.maker().problem(words, true);
        self.ask_to_send(ui, Draft::of(report, ""));
    }

    /// Only who has the PIN lets reports go without asking.
    fn may_choose_always(&self) -> bool {
        self.state().settings.pin_hash.is_empty()
    }

    fn ask_to_send(self: &Arc<Self>, ui: &AppWindow, draft: Draft) {
        let store = ui.global::<Store>();
        let tv = ui.get_effective() == Shell::Tv;
        let title = match draft.report.kind {
            Kind::Crash => "Crumpet Market closed unexpectedly last time",
            Kind::Install => "Report that an app did not install?",
            Kind::Problem => "Report a problem",
        };
        let text = match (draft.report.kind, tv) {
            (Kind::Problem, _) => "It goes to the people who make Crumpet Market, when you press Send report. Nobody can answer you: leave out your name and anything private.",
            (_, true) => "A report would help us fix it. Nothing has been sent. It holds the version, your system and where the fault was. It has no account, no list of your apps and nothing you typed.",
            (_, false) => "A report would help us fix it. Nothing has been sent. This is all of it:",
        };
        let asks_words = !tv;
        self.ask(ui, 1, title, text, Guarded::Report(Box::new(draft)));
        store.set_gate_no(l("Don't send"));
        store.set_gate_yes(l("Send report"));
        store.set_gate_level(true);
        store.set_gate_words(SharedString::new());
        store.set_gate_asks_words(asks_words);
        self.show_draft(ui);
        if tv {
            let see = crate::LinkRow { label: l("See what is in it"), url: SharedString::new() };
            store.set_gate_links(ModelRc::new(VecModel::from(vec![see])));
            store.set_gate_report_shown(false);
        }
    }

    /// Show the report in the question as it now stands, with its ticks.
    fn show_draft(&self, ui: &AppWindow) {
        let pending = self.pending.lock().unwrap();
        let Some(Guarded::Report(draft)) = pending.as_ref() else { return };
        let store = ui.global::<Store>();
        store.set_gate_problem(draft.report.kind == Kind::Problem);
        store.set_gate_report(listed(&draft.report).into());
        let ticks = draft.ticks(self.may_choose_always()).into_iter().map(|tick| match tick {
            Tick::Name => GateTick {
                label: crate::i18n::tr(&format!("Say which app it was: {}", draft.name)).into(),
                on: draft.named,
            },
            Tick::Facts => GateTick { label: l("Add the version and your system"), on: draft.facts },
            Tick::Always => GateTick { label: l("Always send crash reports, without asking"), on: draft.always },
        });
        store.set_gate_ticks(ModelRc::new(VecModel::from(ticks.collect::<Vec<_>>())));
    }

    /// One of the ticks under the question was pressed.
    pub fn gate_tick(&self, ui: &AppWindow, at: i32) {
        {
            let may_always = self.may_choose_always();
            let mut pending = self.pending.lock().unwrap();
            let Some(Guarded::Report(draft)) = pending.as_mut() else { return };
            match draft.ticks(may_always).get(at.max(0) as usize) {
                Some(Tick::Always) => draft.always = !draft.always,
                Some(Tick::Name) => {
                    draft.named = !draft.named;
                    let name = if draft.named { draft.name.as_str() } else { "" };
                    draft.report = draft.report.clone().about(name);
                }
                Some(Tick::Facts) => {
                    draft.facts = !draft.facts;
                    draft.report = self.maker().problem(draft.report.words(), draft.facts);
                }
                None => return,
            }
        }
        self.show_draft(ui);
    }

    /// The question about a report was answered. True when it stays on screen.
    pub(crate) fn answer_report(self: &Arc<Self>, ui: &AppWindow, draft: Draft, yes: bool) -> bool {
        let store = ui.global::<Store>();
        let mut report = draft.report.clone();
        if store.get_gate_asks_words() {
            report = report.with_words(&store.get_gate_words());
        }
        if yes && report.kind == Kind::Problem && report.words().is_empty() {
            *self.pending.lock().unwrap() = Some(Guarded::Report(Box::new(draft)));
            store.set_gate_error(l("Write what went wrong first."));
            return true;
        }
        self.close_gate(ui);
        if yes {
            if draft.always && self.may_choose_always() {
                self.choose_reports(ui, Choice::Always);
            }
            self.send_report(ui, report, true);
        } else if let Some(reports) = self.reports.as_ref().filter(|_| report.kind != Kind::Problem) {
            reports.answered(&report);
        }
        false
    }

    /// `asked`: the person just said yes to this one, and hears how it went.
    fn send_report(self: &Arc<Self>, ui: &AppWindow, report: Report, asked: bool) {
        let Some(reports) = self.reports.clone() else { return };
        let http = self.reports_http.clone();
        if asked {
            self.toast(ui, "Sending the report…", false);
        }
        self.job(
            move |_| reports.send(http.as_ref(), &report, asked),
            move |app, ui, done| {
                app.show_reports(ui);
                match done {
                    _ if !asked => {}
                    Ok(()) => app.toast(ui, "The report was sent. Thank you.", false),
                    Err(e) => {
                        let told = e.told("");
                        let said = [told.summary, told.detail].map(|line| crate::i18n::tr(&line)).join(" ");
                        app.toast_for(ui, said.trim(), true, LONGER);
                    }
                }
            },
        );
    }

    pub(crate) fn choose_reports(&self, ui: &AppWindow, choice: Choice) {
        self.update_state(ui, |state| state.settings.reports = choice);
        self.show_reports(ui);
    }

    /// The next of the three choices, round and round: ask, never, always. With a PIN, the
    /// one that needs it is passed over unless the PIN is given: who does not have it still
    /// gets from "never" back to "ask".
    pub fn next_reports(self: &Arc<Self>, ui: &AppWindow) {
        let next = match self.state().settings.reports {
            Choice::Ask => Choice::Never,
            Choice::Always => Choice::Ask,
            Choice::Never => {
                if !self.may_choose_always() {
                    self.choose_reports(ui, Choice::Ask);
                }
                Choice::Always
            }
        };
        self.request_setting(ui, crate::settings::Change::Reports(next));
    }

    /// What Settings says of reports.
    pub(crate) fn show_reports(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        store.set_reports_here(self.reports.is_some());
        store.set_reports_choice(number(self.state().settings.reports));
        let Some(reports) = &self.reports else { return };
        let now = crate::state::now_unix();
        let sent = reports.sent().into_iter().map(|sent| {
            let days = (now.saturating_sub(sent.at) / (24 * 60 * 60)) as usize;
            let when = match days {
                _ if sent.deleted => l("Waiting to be deleted"),
                _ if !sent.arrived => l("Not sent yet"),
                0 => l("Today"),
                _ => crate::i18n::trn("{n} day ago", "{n} days ago", days).into(),
            };
            SentReport { key: sent.key().into(), summary: sent.report.summary().into(), when }
        });
        store.set_reports_sent(ModelRc::new(VecModel::from(sent.collect::<Vec<_>>())));
    }

    /// One of "Reports you sent" was pressed: all of it, with the way to delete it.
    pub fn open_sent_report(self: &Arc<Self>, ui: &AppWindow, key: &str) {
        let Some(reports) = &self.reports else { return };
        let Some(sent) = reports.sent().into_iter().find(|sent| sent.key() == key) else { return };
        let text = "This is all of it. It is deleted by itself after 90 days.";
        let text = if sent.deleted {
            troubles::DELETED_LATER
        } else if sent.arrived {
            text
        } else if sent.goes_again(self.state().settings.reports) {
            "It did not get through yet. It is sent again when Crumpet Market starts."
        } else {
            "It may not have arrived. It is not sent again unless you choose to always send reports."
        };
        self.ask(ui, 1, "A report you sent", text, Guarded::DeleteReport(key.to_string()));
        let store = ui.global::<Store>();
        store.set_gate_no(l("Close"));
        store.set_gate_yes(l("Delete it"));
        store.set_gate_level(true);
        store.set_gate_report(listed(&sent.report).into());
        store.set_gate_report_shown(true);
    }

    pub(crate) fn delete_report(self: &Arc<Self>, key: String) {
        let Some(reports) = self.reports.clone() else { return };
        let http = self.reports_http.clone();
        self.job(
            move |_| reports.delete(http.as_ref(), &key),
            |app, ui, done| {
                app.show_reports(ui);
                match done {
                    Ok(()) => app.toast(ui, "The report was deleted.", false),
                    Err(e) => app.toast(ui, &e.told("").summary, true),
                }
            },
        );
    }
}
