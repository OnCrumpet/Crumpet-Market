//! Showing what Crumpet's own testers found (`crumpet_fetch::tested`): a few words on an
//! app's tile, and on its page a line beside the button with the whole of it under
//! Safety. Which test counts, and for how long, is Fetch's to say.

use crate::i18n::tr;
use crate::state::Settings;
use crate::text::l;
use crate::{App, AppCard, Store};
use crumpet_fetch::model::{AppId, AppSummary};
use crumpet_fetch::tested::{self, Known, Mark, Told};
use slint::ComponentHandle;
use std::sync::Arc;

/// (mark, place among the good ones, title, the short line, the whole of it), as
/// `App::show_glance` gathers them.
type Said = (i32, i32, String, String, String);

/// Nothing is fetched while the person has the tests switched off, or for a made-up device.
fn may_fetch(real_device: bool, settings: &Settings) -> bool {
    real_device && !settings.hide_own_tests
}

impl App {
    /// The tests in use; `None` where the person switched them off.
    fn own_tests(&self) -> Option<Arc<Known>> {
        (!self.state.lock().unwrap().settings.hide_own_tests).then(tested::known)
    }

    /// Fetch the list of tests again, when the copy kept is more than a day old, and mark
    /// what is shown by it where it says something new.
    pub fn load_own_tests(self: &Arc<Self>) {
        if !may_fetch(self.real_device, &self.state.lock().unwrap().settings) {
            return;
        }
        self.job(
            |app| tested::load(app.catalog().http().as_ref(), &app.dirs.cache),
            |app, ui, news| {
                if news {
                    app.refresh(ui);
                    // A page already open catches up.
                    let store = ui.global::<Store>();
                    if !store.get_app().id.is_empty() {
                        app.show_glance(&store);
                    }
                }
            },
        );
    }

    /// What the app's tile says of its test.
    pub(crate) fn mark_tested(&self, card: &mut AppCard, app: &AppSummary) {
        let Some(known) = self.own_tests() else { return };
        let platform = self.platform.read().unwrap().clone();
        let now = crumpet_fetch::library::now_unix();
        let Some(mark) = known.mark(&app.id, app.version.as_deref(), &platform, now) else { return };
        card.tested = l(mark.label());
        // One word, where there is room for no more. (Another kind of Linux is not said
        // so shortly: "Tested" alone would claim more than was done.)
        card.tested_short = match mark {
            Mark::Tested(_) => l("Tested"),
            Mark::TestedNear(_) => Default::default(),
            Mark::Failed => l("Failed a test"),
        };
        card.tested_bad = mark == Mark::Failed;
    }

    /// What the page of the app says of its tests, as one of the things worth knowing.
    pub(crate) fn tested_glance(&self, id: &str, version: &str) -> Option<Said> {
        let known = self.own_tests()?;
        let id = AppId::parse(id)?;
        let platform = self.platform.read().unwrap().clone();
        let offered = Some(version).filter(|version| !version.is_empty());
        let now = crumpet_fetch::library::now_unix();
        let page = known.page(&id, offered, &platform, now)?;
        let whole = page.told.iter().map(sentences).collect::<Vec<_>>().join("\n\n");
        let (mark, place, title) = match &page.mark {
            Some(mark @ Mark::Failed) => (2, 1, mark.label()),
            Some(mark) => (0, 2, mark.label()),
            // Nothing that says much of this device: told in the list, after the rest.
            None => (1, 30, l("Crumpet's own tests").to_string()),
        };
        Some((mark, place, tr(&title), tr(&page.line), whole))
    }
}

/// One test, told whole: Fetch's sentences, the tester's own words, and the day.
fn sentences(told: &Told) -> String {
    let mut said: Vec<String> = told.sentences().iter().map(|sentence| tr(sentence)).collect();
    if !told.test.notes.is_empty() {
        said.push(tr("The tester wrote: “{}”").replacen("{}", &told.test.notes, 1));
    }
    said.push(tr("Day of the test: {}.").replacen("{}", &told.test.date, 1));
    said.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_fetched_while_the_tests_are_switched_off() {
        let off = Settings { hide_own_tests: true, ..Settings::default() };
        assert!(may_fetch(true, &Settings::default()));
        assert!(!may_fetch(true, &off) && !may_fetch(false, &Settings::default()));
    }
}
