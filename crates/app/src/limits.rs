//! A store that said to stop asking for a while (GitHub's allowance for the hour used
//! up; "too many requests" from another): said on Home among its rows, and on a page
//! left short by it, with until when. It goes by itself once that time has come, and
//! what came up short is asked for again then.

use crate::home_tabs::HomeTab;
use crate::i18n::tr;
use crate::{App, AppWindow, Section, Store};
use crumpet_fetch::http::Spent;
use slint::ComponentHandle;
use std::sync::atomic::Ordering;

/// GitHub's own name, as [`crumpet_fetch::http::Spent`] gives it.
const GITHUB: &str = "GitHub"; // (not shown)

impl App {
    /// What the banner says, set for the pages that show it; and Home's row of it,
    /// while there is something to say that matters under the tab Home is on.
    pub(crate) fn limit_row(&self, ui: &AppWindow, tab: HomeTab) -> Option<Section> {
        let store = ui.global::<Store>();
        let spent = self.catalog().spent();
        let signed_in = !self.state().sign_ins.github_token.trim().is_empty();
        let said_of = |first: Option<&Spent>| match first {
            None => (String::new(), String::new(), false),
            Some(s) if s.source == GITHUB => {
                let mut note = tr("Apps from GitHub can't be looked up until {}.").replacen("{}", &clock(s.until), 1);
                // Signing in helps only where it has not been done.
                if !signed_in {
                    note = format!("{note} {}", tr("Signing in to GitHub raises it from 60 to 5,000 an hour."));
                }
                (tr("GitHub's limit for this hour is used up"), note, !signed_in)
            }
            Some(s) => (
                tr("{} asked Crumpet Market to wait").replacen("{}", &s.source, 1),
                tr("Apps from {} can't be looked up until {}.").replacen("{}", &s.source, 1).replacen(
                    "{}",
                    &clock(s.until),
                    1,
                ),
                false,
            ),
        };
        // (GitHub's first, where it is one of several: signing in may do something about it.)
        let (title, note, signin) = said_of(spent.iter().find(|s| s.source == GITHUB).or(spent.first()));
        if store.get_limit_title().as_str() != title || store.get_limit_note().as_str() != note {
            store.set_limit_title(title.clone().into());
            store.set_limit_note(note.clone().into());
        }
        store.set_limit_signin(signin);
        if let Some(until) = spent.iter().map(|s| s.until).max() {
            self.wake_at(ui, until);
        }
        let mut here = spent.iter().filter(|s| tab.misses(&s.source));
        let (title, note, signin) = said_of(here.clone().find(|s| s.source == GITHUB).or(here.next()));
        // On a TV the banner is a row the remote stops on, with its button where it has
        // one: what it holds is that. (The desk and the phone draw their own button.)
        let button = crate::AppCard {
            id: if signin { crate::cards::LIMIT_SIGNIN_CARD.into() } else { Default::default() },
            name: if signin { crate::l("Sign in to GitHub") } else { Default::default() },
            ..Default::default()
        };
        (!title.is_empty()).then(|| Section {
            title: title.into(),
            note: note.into(),
            look: 13,
            marked: signin,
            apps: slint::ModelRc::new(slint::VecModel::from(vec![button])),
            ..Default::default()
        })
    }

    /// Once the time is up: the banner gone, the end of Home asked again at once
    /// (not after the wait a failed source is given), and a page that could not be
    /// shown tried again.
    fn wake_at(&self, ui: &AppWindow, until: u64) {
        if self.limit_wake.swap(until, Ordering::SeqCst) == until {
            return;
        }
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_secs(until.saturating_sub(now) + 2), move || {
            let Some(ui) = weak.upgrade() else { return };
            me.limit_wake.store(0, Ordering::SeqCst);
            for at in me.later_paging.lock().unwrap().values_mut() {
                at.wait_until = None;
            }
            if me.later_wanted.load(Ordering::SeqCst) {
                me.load_later_collections(&ui);
            }
            let store = ui.global::<Store>();
            if store.get_details_open() && store.get_details_error() != "" && store.get_limit_title() != "" {
                store.invoke_retry_details();
            }
            me.refresh(&ui);
        });
    }
}

/// A time later today as this device's clock shows it ("16:42").
fn clock(at: u64) -> String {
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
    {
        let time = at as libc::time_t;
        let mut parts: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: `localtime_r` writes only into `parts`, which is ours and whole.
        if !unsafe { libc::localtime_r(&time, &mut parts) }.is_null() {
            return format!("{:02}:{:02}", parts.tm_hour, parts.tm_min);
        }
    }
    // [Elsewhere, not tried: the time as UTC, said to be.]
    format!("{:02}:{:02} UTC", (at / 3600) % 24, (at / 60) % 60) // (not shown)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_reads_as_hours_and_minutes() {
        let said = super::clock(1_700_000_000);
        assert!(said.len() >= 5 && said.as_bytes()[2] == b':', "{said}");
    }
}
