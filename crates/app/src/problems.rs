//! Showing what did not work as Crumpet Fetch tells it (`crumpet_fetch::told`): a
//! short line, the reason for whoever asks, and the button that would put it right.
//! Fetch decides all three; here they are given words in the person's language and
//! the button is made to do what it says.

use crate::settings::Change;
use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::model::SourceKind;
use crumpet_fetch::told::{Account, Action, Helper, Told};
use crumpet_kit::ui::Problem;
use slint::ComponentHandle;
use std::sync::Arc;

/// The words on the button for what would put it right. None where the page's own
/// main button already is the way on ("Try again"), or where there is nothing to press.
fn label(action: &Action) -> &'static str {
    match action {
        Action::UpdateSystem => "Update system",
        Action::Repair => "Repair",
        Action::Restart => "Restart now",
        Action::Install(Helper::Steam) => "Install Steam",
        Action::Install(Helper::Flatpak) => "Set up Flatpak",
        Action::Install(Helper::Snapd) => "Set up snapd",
        Action::SignIn(Account::GitHub) => "Sign in to GitHub",
        Action::SignIn(Account::Gog) => "Sign in to GOG",
        Action::SignIn(Account::Epic) => "Sign in to Epic",
        Action::SignIn(Account::Amazon) => "Sign in to Amazon",
        Action::SignIn(Account::Steam) => "Sign in to Steam",
        Action::FreeRoom => "See what takes room",
        Action::OpenPage(_) => "Open its page",
        Action::OpenAddress(_) => "Open its page",
        Action::OpenFolder(_) => "Open its folder",
        Action::FindGame => "Choose its folder",
        // [Not given a button yet: what each needs is not built here.]
        Action::None | Action::TryAgain | Action::Install(_) | Action::AllowInstalls | Action::Settings(_) => "",
        // (Asked as a question at once: see `installing::ask_about_found_source`.)
        Action::AllowSource(_) => "",
        // (The same: see `installing::ask_about_replacing`.)
        Action::AllowReplacing { .. } | Action::TakeOver(_) => "",
        Action::TurnOn(crumpet_fetch::told::Switched::Flathub) => "Turn on Flathub",
        Action::TurnOn(crumpet_fetch::told::Switched::Multilib) => "Turn on multilib",
        Action::SwitchOffSource(_) => "Switch it off",
    }
}

/// The one line for an app that could not be taken off the device. Where Fetch
/// told it as that already (the tool failed, the password was not given), its line,
/// about this app. Anything else is "{name} could not be uninstalled."; the reason
/// goes to the terminal, since a message has no room for a second sentence and
/// glued after a colon it read as "…could not be uninstalled: it gave no reason".
pub(crate) fn not_uninstalled(error: &crumpet_fetch::Error, name: &str) -> String {
    let told = error.told(name);
    if matches!(error, crumpet_fetch::Error::Told(_)) {
        return told.summary;
    }
    eprintln!("crumpet-market: {name} was not uninstalled: {}", told.summary); // (not shown)
    format!("{name} could not be uninstalled.")
}

fn on_a_tv(store: &Store) -> bool {
    store.get_shell() == crate::Shell::Tv
}

impl App {
    /// Take the person to the part of Settings that holds what they are to do next.
    /// `tv` is where a TV puts the remote (see `Store.tv-settings-at`).
    pub(crate) fn show_settings(self: &Arc<Self>, ui: &AppWindow, section: i32, tv: i32) {
        self.close_details(ui);
        let store = ui.global::<Store>();
        store.set_settings_section(section);
        store.set_tv_settings_at(tv);
        store.set_page(3);
    }

    /// Say on the app's page why its install stopped, or (with `None`) say nothing.
    pub(crate) fn show_problem(&self, store: &Store, mut told: Option<Told>) {
        // A folder is chosen in a window of the system's, which no remote can work.
        if let Some(told) = told.as_mut().filter(|told| told.action == Action::FindGame && on_a_tv(store)) {
            told.detail = "If it is, choose the folder it is in once in the desktop layout.".to_string();
            told.action = Action::None;
        }
        let shown = match &told {
            Some(told) => Problem {
                summary: l(told.summary.as_str()),
                detail: if told.detail.is_empty() { Default::default() } else { l(told.detail.as_str()) },
                action_label: match label(&told.action) {
                    "" => Default::default(),
                    words => l(words),
                },
                log: told.log,
            },
            None => Problem::default(),
        };
        store.set_install_problem(shown);
        *self.problem.lock().unwrap() = told;
    }

    /// The button beside what did not work was pressed: do what it says.
    pub fn problem_action(self: &Arc<Self>, ui: &AppWindow) {
        let Some(told) = self.problem.lock().unwrap().clone() else { return };
        let store = ui.global::<Store>();
        match told.action {
            // Begun at once, and seen to be going where its bar and its log are.
            Action::UpdateSystem => {
                self.close_details(ui);
                store.set_page(2);
                self.update_system(ui);
            }
            Action::Repair => {
                self.note_repair(&told);
                self.repair_system(ui)
            }
            Action::Restart => self.ask_restart_for_updates(ui),
            Action::Install(Helper::Steam) => self.install_helper(ui),
            Action::Install(helper @ (Helper::Flatpak | Helper::Snapd)) => {
                self.request_setting(ui, Change::SetUp(helper))
            }
            Action::TurnOn(crumpet_fetch::told::Switched::Flathub) => self.turn_on_flathub(ui),
            Action::TurnOn(crumpet_fetch::told::Switched::Multilib) => self.turn_on_multilib(ui),
            Action::SwitchOffSource(file) => self.switch_off_source(ui, &file),
            Action::SignIn(Account::GitHub) => self.github_signin_shown(ui),
            Action::SignIn(Account::Gog) => self.sign_in_to(ui, SourceKind::Gog),
            Action::SignIn(Account::Epic) => self.sign_in_to(ui, SourceKind::Epic),
            Action::SignIn(Account::Amazon) => self.sign_in_to(ui, SourceKind::Amazon),
            Action::SignIn(Account::Steam) => self.sign_in_to(ui, SourceKind::Steam),
            // Settings › Storage, which lists what takes room and can clear it.
            Action::FreeRoom => {
                self.show_settings(ui, 8, 8);
            }
            Action::OpenPage(id) => self.open(ui, &id.to_string()),
            Action::FindGame => self.find_the_game(ui),
            Action::OpenAddress(address) => {
                if let Err(e) = (self.opener)(std::path::Path::new(&address)) {
                    self.toast(ui, &e.to_string(), true);
                }
            }
            Action::OpenFolder(folder) => {
                if let Err(e) = (self.opener)(&folder) {
                    self.toast(ui, &e.to_string(), true);
                }
            }
            _ => {}
        }
    }

    /// Switch off the software source that stops every update (see
    /// `os::switch_off_source`), then look at the system again.
    pub(crate) fn switch_off_source(self: &Arc<Self>, _ui: &AppWindow, file: &str) {
        let file = file.to_string();
        self.job(
            move |app| crumpet_fetch_install::os::switch_off_source(app.host.as_ref(), &file),
            |app, ui, done| match done {
                Ok(()) => {
                    app.show_problem(&ui.global::<Store>(), None);
                    *app.broken_source.lock().unwrap() = None;
                    ui.global::<Store>().set_system_log_error(Default::default());
                    app.toast(ui, "The source is switched off.", false);
                    app.check_system(ui, true);
                }
                Err(e) => app.toast(ui, &e.told("").summary, true),
            },
        );
    }
}
