//! The rest of what is known of an app's safety, each said as a note under Safety: of the
//! very file or version on offer ([`of_this_file`]), and of the service the app belongs to
//! and the person's account there ([`of_its_service`]).
//!
//! The two are kept apart because the first goes by the source the page is on, and the
//! second does not. Each says only what its place says: a leak, a grade, a list the app is
//! on. That a place knows of nothing is not said at all, because it does not make an app
//! safe.

use crate::borrowed::credit_of;
use crate::i18n::{tr, trn};
use crate::{Credit, CreditedNote};
use crumpet_fetch::looked::Signature;
use crumpet_fetch::meta::breaches::Breach;
use crumpet_fetch::meta::leaving::Difficulty;
use crumpet_fetch::meta::{attacked, Meta};
use crumpet_fetch::model::{days_since, human_count};
use crumpet_fetch::trackers::Trackers;

// (As a `CreditedNote`'s mark.)
const GOOD: i32 = 0;
const NOTE: i32 = 1;
const RISK: i32 = 2;

/// How many leaks of one service are said, the newest first.
const LEAKS: usize = 3;
/// How many kinds of leaked data, and how many trackers, are named.
const NAMED: usize = 5;

fn note(mark: i32, title: String, text: String, link: &str, credit: Credit) -> CreditedNote {
    CreditedNote { mark, title: title.into(), text: text.into(), link: link.into(), credit }
}

/// The names, as many as fit, and that there are others: "A, B, C and 4 more".
fn listed(names: &[String]) -> String {
    let more = names.len().saturating_sub(NAMED);
    let first = names[..names.len() - more].join(", ");
    match more {
        0 => first,
        _ => tr("{} and {} more").replacen("{}", &first, 1).replacen("{}", &more.to_string(), 1),
    }
}

/// A flaw attackers use that is known to be in the version on offer: said first among its
/// known vulnerabilities, and beside the button.
pub(crate) fn attacked_now(found: &Meta) -> Option<CreditedNote> {
    let flaw = found.attacked.as_ref()?.here.first()?;
    Some(note(
        RISK,
        tr("Attackers are using a flaw in this version"),
        flaw_line(flaw),
        &flaw.credit.link,
        credit_of(&flaw.credit),
    ))
}

fn flaw_line(flaw: &attacked::Flaw) -> String {
    let mut line = tr("{} is on CISA's list of flaws used in attacks since {}.").replacen("{}", &flaw.id, 1).replacen(
        "{}",
        &flaw.since,
        1,
    );
    if flaw.ransom {
        line = format!("{line} {}", tr("It has been used to hold people's files for ransom."));
    }
    line
}

/// What is known of the very file or version on offer, from this source.
pub(crate) fn of_this_file(found: &Meta) -> Vec<CreditedNote> {
    let mut notes = Vec::new();
    if let Some(flaw) = found.attacked.as_ref().and_then(|attacked| attacked.before.as_ref()) {
        let text =
            format!("{} {}", flaw_line(flaw), tr("Newer versions usually fix such flaws, so keep it up to date."));
        let title = tr("Attackers have used a flaw in this app");
        notes.push(note(NOTE, title, text, &flaw.credit.link, credit_of(&flaw.credit)));
    }
    let looked = found.looked.as_ref();
    let when = looked.map(|looked| looked.date.as_str()).unwrap_or_default();
    if let Some(signature) = looked.and_then(|looked| looked.signature.as_ref()) {
        notes.push(signed(signature, when));
    }
    if let Some(rebuilt) = &found.rebuilt {
        let (mark, title, text) = match rebuilt.same {
            true => (
                GOOD,
                tr("Matches its published code"),
                tr("IzzyOnDroid built version {} from its code and got exactly this file."),
            ),
            false => (
                NOTE,
                tr("Differs from its published code"),
                tr("IzzyOnDroid built version {} from its code and got a different file. The reason can be harmless."),
            ),
        };
        let text = text.replacen("{}", &rebuilt.version, 1);
        notes.push(note(mark, title, text, &rebuilt.credit.link, credit_of(&rebuilt.credit)));
    }
    // What is in the file that was fetched says all of it; its manifest alone, some.
    let whole = looked.and_then(|looked| looked.trackers.as_ref());
    if let Some(trackers) = whole.or(found.trackers.as_ref()) {
        notes.push(tracked(trackers, when));
    }
    notes
}

/// Who signed a Windows program, as Windows said when it was fetched.
fn signed(signature: &Signature, when: &str) -> CreditedNote {
    let checked = || tr("Windows checked the file you got on {}.").replacen("{}", when, 1);
    let (mark, title, text) = match signature {
        Signature::By(name) => (GOOD, tr("Signed by {}").replacen("{}", name, 1), checked()),
        Signature::Unproven(name) => {
            (NOTE, tr("Signed by {}, unconfirmed").replacen("{}", name, 1), tr("Windows can't confirm who that is."))
        }
        Signature::None => (NOTE, tr("Not signed"), tr("The file doesn't say who made it, so Windows can't check.")),
        Signature::Broken(_) => (RISK, tr("Changed after it was signed"), checked()),
    };
    // (Windows' own word, on this device: no page to open.)
    let source = "Windows".into(); // (not shown)
    let credit = Credit { source, how: tr("By the file itself").into(), ..Credit::default() };
    note(mark, title, text, "", credit)
}

/// The trackers in an Android app: code Exodus Privacy lists, whatever it sends.
fn tracked(trackers: &Trackers, when: &str) -> CreditedNote {
    let names: Vec<String> = trackers.found.iter().map(|one| one.name.clone()).collect();
    let credit = credit_of(&trackers.credit);
    let link = credit.link.to_string();
    if names.is_empty() {
        let text = tr("None of the {} on Exodus Privacy's list is in the file you got on {}.")
            .replacen("{}", &trackers.looked_for.to_string(), 1)
            .replacen("{}", when, 1);
        return note(GOOD, tr("No known trackers"), text, &link, credit);
    }
    let crashes = trackers.found.iter().all(|one| one.kinds.iter().all(|kind| kind == "Crash reporting")); // (not shown)
    let title = match crashes {
        true => tr("Can send crash reports"),
        false => trn("{n} known tracker", "{n} known trackers", names.len()),
    };
    let mut text = listed(&names);
    if !trackers.whole {
        text = format!("{text}. {}", tr("There may be more that show only once it is downloaded."));
    }
    note(NOTE, title, text, &link, credit)
}

/// What is known of the service the app belongs to, whichever source the app is from.
/// `now` in seconds since 1970.
pub(crate) fn of_its_service(found: &Meta, now: u64) -> Vec<CreditedNote> {
    let mut notes = Vec::new();
    for breach in found.breaches.iter().flat_map(|breaches| &breaches.found).take(LEAKS) {
        notes.push(leaked(breach, now));
    }
    if let Some(two_step) = &found.two_step {
        let methods: Vec<String> = two_step.methods.iter().filter_map(|method| method_words(method)).collect();
        let (mark, title, text) = match two_step.methods.is_empty() {
            true => (NOTE, tr("No two-step sign-in at {}"), tr("Use a password there that you use nowhere else.")),
            false => (GOOD, tr("Two-step sign-in at {}"), tr("With {}.").replacen("{}", &listed(&methods), 1)),
        };
        notes.push(note(
            mark,
            title.replacen("{}", &two_step.site, 1),
            text,
            &two_step.how,
            credit_of(&two_step.credit),
        ));
    }
    if let Some(terms) = &found.terms {
        let mark = match terms.grade {
            'A' | 'B' => GOOD,
            'E' => RISK,
            _ => NOTE,
        };
        let title =
            tr("Terms of {}: grade {}").replacen("{}", &terms.name, 1).replacen("{}", &terms.grade.to_string(), 1);
        let mut text = tr("Volunteers graded them from A (best) to E, last on {}: {} points for, {} against.")
            .replacen("{}", &terms.date, 1)
            .replacen("{}", &terms.good.to_string(), 1)
            .replacen("{}", &terms.bad.to_string(), 1);
        // (ToS;DR's own words are English only, so what leads to them is too.)
        if let Some(worst) = terms.worst.first().filter(|_| mark != GOOD && crate::i18n::language() == "en") {
            let worst = worst.trim_end_matches('.');
            text = format!("{text} One against: {worst}."); // (not shown) but in English
        }
        notes.push(note(mark, title, text, &terms.credit.link, credit_of(&terms.credit)));
    }
    if let Some(leaving) = &found.leaving {
        let (mark, text) = match leaving.difficulty {
            Difficulty::Easy => (GOOD, tr("Easy to do yourself.")),
            Difficulty::Medium => (NOTE, tr("Takes a few extra steps.")),
            Difficulty::Hard => (NOTE, tr("You have to ask its support.")),
            Difficulty::Limited => (NOTE, tr("Only possible in some places.")),
            Difficulty::Impossible => (RISK, tr("Not possible.")),
        };
        let title = tr("Deleting an account at {}").replacen("{}", &leaving.site, 1);
        notes.push(note(mark, title, text, &leaving.link, credit_of(&leaving.credit)));
    }
    if let Some(recommended) = &found.recommended {
        let text = tr("A group of volunteers who write about privacy.");
        let credit = credit_of(&recommended.credit);
        notes.push(note(GOOD, tr("Recommended by Privacy Guides"), text, &recommended.credit.link, credit));
    }
    notes
}

/// One leak: whose, when, how many and what. One of the last year is a risk; an old one
/// is worth knowing.
fn leaked(breach: &Breach, now: u64) -> CreditedNote {
    let lately = days_since(&breach.date, now).is_some_and(|days| days < 365);
    let title = tr("{} leaked accounts in {}").replacen("{}", &breach.site, 1).replacen(
        "{}",
        breach.date.get(..4).unwrap_or(""),
        1,
    );
    // The gravest first; the kinds not known here are left to its page.
    let kinds: Vec<String> = KINDS
        .iter()
        .filter(|(theirs, _)| breach.kinds.iter().any(|said| said == theirs))
        .map(|(_, ours)| tr(ours))
        .collect();
    let mut text = trn("{n} account", "{n} accounts", breach.accounts as usize).replacen(
        &breach.accounts.to_string(),
        &human_count(breach.accounts),
        1,
    );
    if !kinds.is_empty() {
        text = format!("{text}: {}", listed(&kinds));
    }
    text.push('.');
    let passwords = breach.kinds.iter().any(|kind| kind == "Passwords"); // (not shown)
    if passwords {
        text = format!("{text} {}", tr("If you had one then, change its password."));
    }
    note(if lately { RISK } else { NOTE }, title, text, &breach.credit.link, credit_of(&breach.credit))
}

/// The kinds of leaked data that are named, the gravest first: as Have I Been Pwned writes
/// each, and as the page does.
const KINDS: [(&str, &str); 14] = [
    (
        "Passwords", // (not shown)
        "passwords",
    ),
    (
        "Credit cards", // (not shown)
        "card numbers",
    ),
    (
        "Bank account numbers", // (not shown)
        "bank account numbers",
    ),
    (
        "Government issued IDs", // (not shown)
        "ID documents",
    ),
    (
        "Partial credit card data", // (not shown)
        "parts of card numbers",
    ),
    (
        "Private messages", // (not shown)
        "private messages",
    ),
    (
        "Email addresses", // (not shown)
        "email addresses",
    ),
    (
        "Phone numbers", // (not shown)
        "phone numbers",
    ),
    (
        "Physical addresses", // (not shown)
        "home addresses",
    ),
    (
        "Dates of birth", // (not shown)
        "dates of birth",
    ),
    (
        "Names", // (not shown)
        "names",
    ),
    (
        "Usernames", // (not shown)
        "user names",
    ),
    (
        "IP addresses", // (not shown)
        "IP addresses",
    ),
    (
        "Purchases", // (not shown)
        "purchases",
    ),
];

/// A second step as a person knows it, from 2FA Directory's word for it.
fn method_words(method: &str) -> Option<String> {
    Some(match method {
        "totp" => tr("a code from an app"),
        "u2f" => tr("a security key"),
        "sms" => tr("a text message"),
        "call" => tr("a phone call"),
        "email" => tr("an email"),
        "custom-software" => tr("its own app"),
        "custom-hardware" => tr("its own device"),
        _ => return None,
    })
}

/// Something of each kind, made up, for a picture of all of it at once (`--script
/// show:known`). Not one of these is real.
pub(crate) fn made_up() -> Meta {
    use crumpet_fetch::meta::{self as meta, Matched};
    // (None of this is put into another language: names, dates and numbers.)
    let credit = |source: &str, link: &str| meta::Credit {
        source: source.to_string(),
        link: link.to_string(),
        licence: String::new(),
        licence_link: String::new(),
        matched: Matched::Website,
        by: String::new(),
    };
    let site = || "lumen.example".to_string(); // (not shown)
    let flaw = attacked::Flaw {
        id: "CVE-0000-0001".to_string(), // (not shown)
        since: "2026-11-20".to_string(), // (not shown)
        ransom: false,
        credit: credit("CISA", "https://www.cisa.gov/known-exploited-vulnerabilities-catalog"), // (not shown)
    };
    let tracker = |name: &str, kind: &str| crumpet_fetch::trackers::Tracker {
        name: name.to_string(),
        kinds: vec![kind.to_string()],
    };
    Meta {
        attacked: Some(attacked::Attacked { here: Vec::new(), before: Some(flaw) }),
        rebuilt: Some(meta::rebuilt::Rebuilt {
            same: true,
            version: "1.4.2".to_string(),   // (not shown)
            date: "2026-12-01".to_string(), // (not shown)
            credit: credit("IzzyOnDroid", "https://codeberg.org/IzzyOnDroid/rbtlog"), // (not shown)
        }),
        trackers: Some(Trackers {
            found: vec![tracker("Example Ads", "Advertisement"), tracker("Example Analytics", "Analytics")], // (not shown)
            whole: false,
            looked_for: 428,
            credit: credit("Exodus Privacy", "https://reports.exodus-privacy.eu.org/trackers/"), // (not shown)
        }),
        breaches: Some(meta::breaches::Breaches {
            found: vec![Breach {
                site: site(),
                date: "2024-05-24".to_string(), // (not shown)
                accounts: 1_372_721,
                kinds: ["Email addresses", "Names", "Passwords"].map(String::from).to_vec(), // (not shown)
                credit: credit("Have I Been Pwned", "https://haveibeenpwned.com/"),          // (not shown)
            }],
        }),
        two_step: Some(meta::two_step::TwoStep {
            site: site(),
            methods: ["totp", "u2f", "sms"].map(String::from).to_vec(), // (not shown)
            how: "https://example.com/two-step".to_string(),            // (not shown)
            credit: credit("2FA Directory", "https://2fa.directory/"),  // (not shown)
        }),
        terms: Some(meta::terms::Terms {
            name: "Lumen".to_string(), // (not shown)
            site: site(),
            grade: 'D',
            date: "2026-06-17".to_string(), // (not shown)
            good: 15,
            bad: 28,
            worst: vec!["Your content can be licensed to third parties".to_string()], // (not shown)
            credit: credit("ToS;DR", "https://tosdr.org/"),                           // (not shown)
        }),
        leaving: Some(meta::leaving::Leaving {
            site: site(),
            difficulty: Difficulty::Hard,
            link: "https://example.com/leave".to_string(), // (not shown)
            credit: credit("JustDeleteMe", "https://justdeleteme.xyz/"), // (not shown)
        }),
        recommended: Some(meta::recommended::Recommended {
            credit: credit("Privacy Guides", "https://www.privacyguides.org/"), // (not shown)
        }),
        ..Meta::default()
    }
}
