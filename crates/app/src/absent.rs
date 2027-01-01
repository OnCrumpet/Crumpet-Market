//! The box above a search's results where the app that was typed is not to be had on
//! this device: what it says, in the language in use. Whether there is anything to say,
//! and what, is Crumpet Fetch's to work out (`crumpet_fetch::absent`).

use crate::i18n;
use crate::text::l;
use crate::{App, AppWindow, Store};
use crumpet_fetch::absent::{Absent, Beside, Device, Why};
use crumpet_fetch::platform::FormFactor;
use slint::{ComponentHandle, SharedString};
use std::sync::atomic::Ordering;

impl App {
    /// What there is to say of the app typed, for the results on the page. Browsing (a
    /// kind of app, one source) puts other apps there, with no words typed for them.
    /// What the torrent plugins have found since, or may yet find, counts too.
    pub(crate) fn absent_said(&self) -> Option<Absent> {
        let results = self.results.lock().unwrap();
        if results.0.is_empty() {
            return None;
        }
        let awaited = self.plugins_asked.load(Ordering::SeqCst) > 0;
        self.search_absent.lock().unwrap().as_ref()?.after(&results.1, awaited)
    }

    /// What the results are, seen from the app that is not among them.
    pub(crate) fn beside_said(&self, absent: &Absent) -> Option<&'static str> {
        let as_found = *self.result_refine.lock().unwrap() == (0, false)
            && self.kind_filter.lock().unwrap().is_none()
            && self.result_filter.lock().unwrap().is_none()
            && !self.out_of_order();
        beside(absent.beside, as_found)
    }

    /// Put it in its box, or take the box away. Under it the note is said once more: what
    /// it says of the first results may not be so since they were narrowed or sorted.
    pub(crate) fn show_absent(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let absent = self.absent_said();
        let form = self.platform.read().unwrap().form_factor;
        let (title, text) = absent.as_ref().map(|absent| words(absent, form)).unwrap_or_default();
        if absent.is_some() && !store.get_searching() {
            let (query, shown) = {
                let results = self.results.lock().unwrap();
                (results.0.clone(), crate::search::tiles(&results.0, &results.1))
            };
            store.set_search_note(self.search_note(&query, shown));
        }
        store.set_absent_title(title);
        store.set_absent_text(text);
        // (Family mode may have been switched on since the search.)
        let leads_out = !self.catalog().parental.family_mode;
        let site =
            absent.as_ref().filter(|_| leads_out).and_then(|absent| absent.site_name().zip(absent.site.as_deref()));
        store.set_absent_site(site.map(|(name, _)| name).unwrap_or_default().into());
        store.set_absent_link(site.map(|(_, link)| link).unwrap_or_default().into());
    }
}

/// What the results are, in a line. Nothing of the first of them where they are not as they
/// were found: put in another order, or narrowed.
fn beside(beside: Beside, as_found: bool) -> Option<&'static str> {
    match beside {
        Beside::SameJob => Some("These do the same job."),
        Beside::SameJobFirst => as_found.then_some("The first of these do the same job."),
        Beside::Closest => Some("These are the closest matches."),
    }
}

/// The box's title and what stands under it.
fn words(absent: &Absent, form: FormFactor) -> (SharedString, SharedString) {
    let name = &absent.name;
    let not_for_this = || match form {
        FormFactor::Desktop => format!("{name} isn't offered for this computer"),
        FormFactor::Mobile => format!("{name} isn't offered for this phone"),
        FormFactor::Tv => format!("{name} isn't offered for this TV"),
    };
    let named = |devices: &[Device]| devices.iter().map(|d| i18n::tr(d.label())).collect::<Vec<_>>().join(", ");
    match &absent.why {
        Why::NoSource => {
            let none = match form {
                FormFactor::Desktop => "None of Crumpet Market's sources has it for this computer.",
                FormFactor::Mobile => "None of Crumpet Market's sources has it for this phone.",
                FormFactor::Tv => "None of Crumpet Market's sources has it for this TV.",
            };
            let text = [i18n::tr(none), i18n::tr("Its makers have it on their own website.")].join(" ");
            (l(format!("{name} isn't offered here")), text.into())
        }
        Why::MadeFor(devices) => (l(not_for_this()), l(format!("Its makers have it for: {}.", named(devices)))),
        Why::OfferedFor(devices) => {
            let text = match devices[..] {
                [Device::Android] => l("Crumpet Market has it for Android phones."),
                [Device::Windows] => l("Crumpet Market has it for Windows."),
                [Device::MacOs] => l("Crumpet Market has it for Mac."),
                [Device::Linux] => l("Crumpet Market has it for Linux."),
                _ => l(format!("Crumpet Market has it for: {}.", named(devices))),
            };
            // (Not "for this computer": its makers may well have it for one.)
            (l(format!("{name} isn't offered here")), text)
        }
        Why::Closed { by, year, now } => {
            (l(format!("{name} has closed")), l(format!("{by} ended it in {year} and moved people to {now}.")))
        }
        Why::Unknown => (l(format!("No app named “{name}” was found")), SharedString::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(why: Why, form: FormFactor) -> [String; 2] {
        let absent = Absent { name: "Tidewater".into(), why, site: None, beside: Beside::Closest };
        let (title, text) = words(&absent, form);
        [title.into(), text.into()]
    }

    #[test]
    fn each_reason_is_said_in_its_own_words() {
        use Device::{Android, Linux, Windows};
        let tv = said(Why::NoSource, FormFactor::Tv);
        assert_eq!(tv[0], "Tidewater isn't offered here");
        assert!(tv[1].starts_with("None of Crumpet Market's sources has it for this TV. Its makers"), "{}", tv[1]);
        let made = said(Why::MadeFor(vec![Windows, Linux]), FormFactor::Mobile);
        assert_eq!(made, ["Tidewater isn't offered for this phone", "Its makers have it for: Windows, Linux."]);
        let offered = said(Why::OfferedFor(vec![Windows, Android]), FormFactor::Desktop);
        assert_eq!(offered, ["Tidewater isn't offered here", "Crumpet Market has it for: Windows, Android phones."]);
        assert_eq!(said(Why::Unknown, FormFactor::Desktop), ["No app named “Tidewater” was found", ""]);
    }

    #[test]
    fn nothing_is_said_of_the_first_results_once_they_are_sorted_or_narrowed() {
        assert!(beside(Beside::SameJobFirst, true).is_some());
        assert_eq!(beside(Beside::SameJobFirst, false), None);
        assert!(beside(Beside::SameJob, false).is_some() && beside(Beside::Closest, false).is_some());
    }
}
