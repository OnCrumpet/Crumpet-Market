//! Showing what each source does to keep the person safe: on an app's page, beside
//! the other sources of the same app, in Settings, and once before the first install
//! from a source where nobody checks what is published.

use crate::gate::Guarded;
use crate::text::l;
use crate::{App, AppWindow, Brief, SourceSafety, Store};
use crumpet_fetch::advice;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use crumpet_fetch::safety::{self, About, Fact, Mark};
use crumpet_kit::ui::{SafetyFact, SafetyPermission};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// What is said of a source whose apps are made for another system than this one, and set
/// up to run here: winget's Windows programs and F-Droid's Android apps, on a Linux.
/// What is made for this system goes before them. `None` for every other source. (Of one
/// app: `App::made_elsewhere`.)
fn for_another_system(kind: SourceKind, os: crumpet_fetch::platform::Os) -> Option<&'static str> {
    match kind {
        _ if os != crumpet_fetch::platform::Os::Linux => None,
        SourceKind::Winget => Some("Windows version, through Proton"),
        SourceKind::FDroid | SourceKind::Repo | SourceKind::Obtainium => Some(FOR_ANDROID),
        _ => None,
    }
}

/// What is said of an Android app that is set up to run on a Linux.
pub(crate) const FOR_ANDROID: &str = "Android version, through Teacake";

impl App {
    /// What is said of this app where it is made for another system than this one: by its
    /// source, or by the file that a project turned out to have for this device.
    pub(crate) fn made_elsewhere(&self, id: &AppId) -> Option<&'static str> {
        let (os, runs_android) = {
            let platform = self.platform.read().unwrap();
            (platform.os, platform.runs_android())
        };
        // (Where none are looked after, what a project turned out to have before does not count.)
        let found = || runs_android && self.found_for_android.lock().unwrap().contains(&id.to_string().to_lowercase());
        for_another_system(id.source, os).or_else(|| found().then_some(FOR_ANDROID))
    }

    /// The Android app that was here is gone: what the project has now is found out again.
    pub(crate) fn forget_android_app(&self, id: &str) {
        self.found_for_android.lock().unwrap().remove(&id.to_lowercase());
    }

    /// The same of the one whose page this is, by the file it would install.
    pub(crate) fn note_android_page(&self, details: &crumpet_fetch::model::AppDetails) {
        let first = details.release.as_ref().and_then(|release| release.options.first());
        let mut offered = details.summary.clone();
        offered.install_label = first.map(|option| option.label());
        self.note_android_apps(&[offered]);
    }

    /// Keep which of these are Android apps to run here through Teacake, and which are not.
    pub(crate) fn note_android_apps(&self, apps: &[AppSummary]) {
        if !self.platform.read().unwrap().runs_android() {
            return;
        }
        let mut found = self.found_for_android.lock().unwrap();
        // (What is not known of one leaves it as it was.)
        for app in apps.iter().filter(|app| app.install_label.is_some()) {
            let id = app.id.to_string().to_lowercase();
            match crumpet_fetch::merge::for_android(app) {
                true => found.insert(id),
                false => found.remove(&id),
            };
        }
    }
}

/// Is this a source of Android apps on a Linux where they are not offered? It can be listed
/// there, among what does not run here, and nothing from it is the best of anything.
pub(crate) fn only_to_look_at(kind: SourceKind, platform: &crumpet_fetch::Platform) -> bool {
    matches!(kind, SourceKind::FDroid | SourceKind::Repo | SourceKind::Obtainium)
        && platform.os == crumpet_fetch::platform::Os::Linux
        && !platform.runs_android()
}

fn mark(mark: Mark) -> i32 {
    match mark {
        Mark::Good => 0,
        Mark::Note => 1,
        Mark::Risk => 2,
    }
}

pub(crate) fn rows(facts: &[Fact]) -> ModelRc<SafetyFact> {
    let rows: Vec<SafetyFact> = facts
        .iter()
        .map(|fact| SafetyFact {
            mark: mark(fact.mark),
            about: match fact.about {
                About::Review => 0,
                About::Build => 1,
                About::Download => 2,
                About::Access => 3,
                About::Updates => 4,
                About::Publisher => 5,
                About::Other => 6,
            },
            text: l(&fact.text),
            permissions: ModelRc::new(VecModel::from(
                fact.permissions
                    .iter()
                    .map(|asked| SafetyPermission {
                        mark: mark(asked.mark),
                        about: l(asked.about),
                        text: l(&asked.text),
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// How many of what is said are protections, things worth knowing, and risks:
/// every fact, and every permission under one.
pub(crate) fn tally(facts: &[Fact]) -> ModelRc<i32> {
    let mut counts = [0; 3];
    for said in
        facts.iter().map(|fact| fact.mark).chain(facts.iter().flat_map(|fact| fact.permissions.iter().map(|p| p.mark)))
    {
        counts[mark(said) as usize] += 1;
    }
    ModelRc::new(VecModel::from(counts.to_vec()))
}

/// Where a website, or an app fetched from its makers' site, comes from: a website's
/// own address, checked against Crumpet Market's list of sites' addresses (a typed or
/// merely popular one is not on it); or the only addresses an app's recipe fetches it
/// from (see `Recipe::allows`). `None` for any other source.
fn origin_fact(summary: &AppSummary) -> Option<SafetyFact> {
    let tr = crate::i18n::tr;
    let empty = || ModelRc::new(VecModel::from(Vec::<SafetyPermission>::new()));
    match summary.id.source {
        SourceKind::Web => {
            let host = summary.id.key.trim_start_matches("www.");
            let listed = crumpet_fetch::source::web::listed(&summary.id.key).is_some();
            let text = match listed {
                true => tr("{} is the site's own address: it is on Crumpet Market's list of sites checked by hand."),
                false => tr("{} is not on Crumpet Market's list of sites checked by hand. Make sure it is the address you meant."),
            };
            Some(SafetyFact {
                mark: if listed { 0 } else { 1 },
                about: 5,
                text: text.replacen("{}", host, 1).into(),
                permissions: empty(),
            })
        }
        // (An added list's app has any only where a recipe finds its files.)
        SourceKind::Recipe | SourceKind::Own => {
            let hosts: Vec<&str> =
                summary.links.iter().filter(|(kind, _)| *kind == "host").map(|(_, host)| host.as_str()).collect(); // (not shown)
            (!hosts.is_empty()).then(|| SafetyFact {
                // Of an added list, nobody says that these are the maker's.
                mark: if summary.id.source == SourceKind::Own { 1 } else { 0 },
                about: 2,
                text: tr("Crumpet Market fetches it only from the addresses its recipe names: {}.")
                    .replacen("{}", &hosts.join(", "), 1)
                    .into(),
                permissions: empty(),
            })
        }
        _ => None,
    }
}

/// The repository a pacman tab names ("pacman · chaotic-aur"; see `merge::source_label`).
pub(crate) fn repo_of(label: &str) -> Option<&str> {
    // (After it may come which of an app's packages it is: "pacman · extra · prebuilt".)
    label.strip_prefix("pacman · ").and_then(|rest| rest.split(" · ").next()) // (not shown)
}

/// Show the source the page is changing to (`Store.switching-to`) as the one chosen, in
/// the switch and in the list, while the rest of the page is still the last one's.
pub(crate) fn mark_switch(store: &Store) {
    let to = store.get_switching_to();
    if to.is_empty() {
        return;
    }
    let is_it = |tab: &crate::SourceTab| {
        (tab.torrents > 0 && to.starts_with("torrent:")) || tab.id.eq_ignore_ascii_case(&to)
        // (not shown)
    };
    let list = store.get_source_list();
    if !list.iter().any(|tab| is_it(&tab)) {
        return;
    }
    let mark = |tabs: &ModelRc<crate::SourceTab>| {
        for at in 0..tabs.row_count() {
            let Some(tab) = tabs.row_data(at) else { continue };
            let on = is_it(&tab);
            if tab.on != on {
                tabs.set_row_data(at, crate::SourceTab { on, ..tab });
            }
        }
    };
    let tabs = store.get_source_tabs();
    mark(&tabs);
    mark(&list);
    store.set_source_at(tabs.iter().position(|tab| tab.on).unwrap_or(0) as i32);
}

/// The five things said of a source, under its name.
pub(crate) fn of_source(kind: SourceKind, id: &str, system: &str) -> SourceSafety {
    let facts = safety::of_source(kind, system);
    let said: Vec<String> = facts
        .iter()
        .map(|fact| {
            let mark = ["A protection", "Worth knowing", "A risk"][mark(fact.mark) as usize];
            format!("{}: {}", crate::i18n::tr(mark), l(&fact.text))
        })
        .collect();
    let said = said.join(" ").into();
    SourceSafety { id: id.into(), label: l(kind.label()), facts: rows(&facts), said, tally: tally(&facts) }
}

/// What an AI model takes of this device's memory, in a few words and in a sentence. All of
/// it may be on the graphics card, whose memory it is then.
fn memory_taken(fit: &crumpet_fetch::memory::Fit) -> (String, String) {
    let (needs, has, card) = (fit.needs, fit.has, fit.card);
    match card {
        0 => (
            format!("Takes about {needs} of its {has} GB of memory"),
            format!("While it runs, it takes about {needs} GB of memory. This device has {has} GB."),
        ),
        _ if fit.quick => (
            format!("Takes about {needs} of its graphics card's {card} GB"),
            format!("While it runs, it takes about {needs} GB of memory. This device's graphics card has {card} GB."),
        ),
        _ => (
            format!("Takes about {needs} of its {} GB of memory", has + card),
            format!(
                "While it runs, it takes about {needs} GB of memory. This device has {has} GB, and {card} GB on its graphics card."
            ),
        ),
    }
}

impl App {
    /// The facts for the app on the page and the file its button installs; and for
    /// each other file offered, the lines that would be different for that one.
    pub(crate) fn show_safety(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let system = self.platform.read().unwrap().os_name.clone();
        let part_of_system = self.is_part_of_system(store.get_app().id.as_str());
        let (facts, others, summary) = {
            let current = self.current.lock().unwrap();
            let Some(details) = current.details.as_ref() else { return };
            let options = current.release().map(|release| release.options.as_slice()).unwrap_or_default();
            // (What only the library knows is there at once: a moment of "Download checked" for
            // a game nobody downloads would be untrue.)
            let own = match details.summary.id.source.lists_nothing() {
                true => self.catalog().safety(&details.summary.id),
                false => self.safety_own.lock().unwrap().clone(),
            };
            let of_file = |option| {
                let mut facts = safety::of_app(&details.summary, option, own.clone(), &system);
                if part_of_system {
                    safety::as_part_of_system(&mut facts);
                }
                facts
            };
            let facts = of_file(options.first());
            let others: Vec<Vec<Fact>> = options
                .iter()
                .skip(1)
                .map(|option| of_file(Some(option)).into_iter().filter(|fact| !facts.contains(fact)).collect())
                .collect();
            (facts, others, details.summary.clone())
        };
        // Where it comes from, once, among what is known of its safety (the tab beside
        // the button names the address already; the few things beside it do not
        // repeat it).
        let mut shown: Vec<SafetyFact> = rows(&facts).iter().collect();
        let mut counts: Vec<i32> = tally(&facts).iter().collect();
        if let Some(origin) = origin_fact(&summary) {
            if let Some(count) = counts.get_mut(origin.mark as usize) {
                *count += 1;
            }
            shown.push(origin);
        }
        store.set_safety(ModelRc::new(VecModel::from(shown)));
        store.set_safety_tally(ModelRc::new(VecModel::from(counts)));
        // The same in a few words each, for the line that stands for them.
        if let Some(kind) = AppId::parse(store.get_app().id.as_str()).map(|id| id.source) {
            let reviewer = safety::reviewer(&summary, &system);
            let said: Vec<Brief> = advice::verdict(&facts, kind, &reviewer)
                .into_iter()
                .map(|brief| Brief { mark: mark(brief.mark), text: l(&brief.text) })
                .collect();
            store.set_verdict(ModelRc::new(VecModel::from(said)));
        }
        self.show_source_notes(&store, &facts);
        let shown = store.get_options();
        for (at, different) in others.iter().enumerate() {
            if let Some(mut row) = shown.row_data(at + 1) {
                row.safety = rows(different);
                shown.set_row_data(at + 1, row);
            }
        }
    }

    /// Ask the source what it says of this one app (the files a Flatpak asks to
    /// reach). Extra: without an answer the page keeps what holds for the source.
    pub(crate) fn load_safety(self: &Arc<Self>, id: AppId, generation: u64) {
        self.job(
            move |app| app.catalog().safety(&id),
            move |app, ui, own| {
                if app.details_generation.load(Ordering::SeqCst) == generation && !own.is_empty() {
                    *app.safety_own.lock().unwrap() = own;
                    app.show_safety(ui);
                    app.show_compare(&ui.global::<Store>());
                }
            },
        );
    }

    /// The same five things for each other source the open app can come from, to
    /// set beside the one chosen.
    pub(crate) fn show_source_comparison(&self, store: &Store) {
        let system = self.platform.read().unwrap().os_name.clone();
        // (All its torrents are one source, as their tab is; none where it is on one.)
        let torrent_on = store.get_app().id.starts_with("torrent:");
        let mut torrents_said = false;
        let others: Vec<SourceSafety> = store
            .get_app_sources()
            .iter()
            .filter(|source| !source.on)
            .filter(|source| {
                if !source.id.starts_with("torrent:") {
                    return true;
                }
                let first = !torrents_said && !torrent_on;
                torrents_said = true;
                first
            })
            .filter_map(|source| Some(of_source(AppId::parse(&source.id)?.source, &source.id, &system)))
            .collect();
        store.set_other_sources(ModelRc::new(VecModel::from(others)));
    }

    /// What an AI model's page says of how it fits this device: the memory it takes, by the
    /// file that would be installed, and whether it answers quickly here.
    fn model_glance(&self, shown_id: &str) -> Vec<(i32, i32, String, String, String)> {
        let tr = crate::i18n::tr;
        let option = self.page_option.lock().unwrap().clone();
        let Some((_, option)) = option.filter(|(of, option)| {
            of.eq_ignore_ascii_case(shown_id) && option.info.format == crumpet_fetch::asset::Format::AiModel
        }) else {
            return Vec::new();
        };
        let Some(fit) = crumpet_fetch::memory::fit(option.asset.size, &self.platform.read().unwrap()) else {
            return Vec::new();
        };
        let (short, long) = memory_taken(&fit);
        let mut said = vec![(0, 0, tr("Fits this device"), tr(&short), tr(&long))];
        if fit.quick {
            said.push((0, 1, tr("Answers quickly here"), tr("This device's graphics run it"), String::new()));
        } else if let Some(slow) = option.verdict.note {
            said.push((1, 1, tr("Answers slowly here"), tr("A smaller model is quicker"), tr(&slow)));
        }
        said
    }

    /// What is worth knowing of the open app, most important first
    /// (`Store.glance-all`), and the three of them its page sets beside its main
    /// button (`Store.glance`), from what the page already says at length: whether it
    /// runs here, how well it suits the device, the security details in brief,
    /// what it needs first and what is in the way. Each is a few words and one
    /// short line that fits beside the button, with the whole of it kept for the
    /// list of them all. What is in the way and what to know first are never
    /// crowded out by what is good.
    pub fn show_glance(&self, store: &Store) {
        let tr = crate::i18n::tr;
        // A sentence of the page's own: "What: the rest" is split at the colon; a
        // short one is its own title; a long one is told in full in the list.
        let split = |text: &str| -> (String, String) {
            let text = text.trim();
            // (Chinese and Japanese have a colon of their own, with no space after it. Hindi's
            // vowels are letters of their own to the count: as many words are more of them.)
            let longest = if crate::i18n::language() == "hi" { 34 } else { 24 };
            match text.split_once(": ").or_else(|| text.split_once('：')) {
                Some((what, rest)) if what.chars().count() <= longest => {
                    let mut letters = rest.chars();
                    let rest: String =
                        letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default();
                    (what.to_string(), rest)
                }
                // Its own title, with where the word comes from under it; or too long
                // for one: then the sentence itself is the line, as far as it goes.
                _ if text.chars().count() <= 26 => (text.trim_end_matches('.').to_string(), tr("Its source says so")),
                // A source's own sentence: its first few words stand for it, cut at
                // a word. ("Worth knowing" over every such sentence said nothing.)
                _ => {
                    let mut title = String::new();
                    for word in text.split_whitespace() {
                        if !title.is_empty() && title.chars().count() + word.chars().count() + 1 > 22 {
                            break;
                        }
                        if !title.is_empty() {
                            title.push(' ');
                        }
                        title.push_str(word);
                    }
                    let whole = title.chars().count() == text.chars().count();
                    let title = title.trim_end_matches([',', ';', ':', '.']).to_string();
                    (if whole { title } else { format!("{title}…") }, text.to_string())
                }
            }
        };
        // What the store itself warns of has a name of its own: its sentences are
        // known here, so each is told by what it is about. Found by the sentence as
        // the person reads it, whole or by its first part.
        // With its mark: Crumpet Browser coming along is a plain fact, not a warning
        // (nothing is in the way, and nothing need be done).
        let own = |warning: &str| -> Option<(i32, String, String)> {
            // (Each is found by its words up to whatever is filled in: a version, say.)
            const OWN: [(&str, &str, &str, i32); 3] = [
                (
                    "Websites open in Crumpet Browser, a browser for TVs. It is not on this device yet, so Crumpet Market installs it along with this.",
                    "Needs Crumpet Browser",
                    "Installed along with this",
                    1,
                ),
                ("This is a pre-release. It may be unfinished or unstable.", "Pre-release version", "It may be unfinished", 2),
                (
                    "This is an older version. The newest for this device is {newest}.",
                    "An older version",
                    "A newer one is for this device",
                    2,
                ),
            ];
            OWN.iter()
                .find(|(whole, ..)| {
                    let said = crate::i18n::tr_sentences(whole);
                    let fixed = said.split('{').next().unwrap_or_default();
                    !fixed.is_empty() && warning.starts_with(fixed)
                })
                .map(|(_, title, line, mark)| (*mark, tr(title), tr(line)))
        };
        // The line under a title is short enough to be read whole beside the button:
        // a longer one is cut at a word, and told whole in the list. Never empty:
        // a title alone ("Made for Windows") left the person to
        // guess what was meant.
        // Its first sentence, which is the short line ("GOG has no Linux version of
        // it"): the rest is the notice's, under the tabs, and as the column's line it
        // ran to four lines and stretched the band beside it. It wraps only so that
        // a longer one in another language is never cut short.
        let brief = |note: &str| -> String {
            let note = note.trim();
            let first = note.split_once(". ").map_or(note, |(first, _)| first).trim_end_matches('.');
            if first.chars().count() <= 60 {
                return first.to_string();
            }
            let mut cut = String::new();
            for word in first.split_whitespace() {
                if cut.chars().count() + word.chars().count() + 1 > 56 {
                    break;
                }
                if !cut.is_empty() {
                    cut.push(' ');
                }
                cut.push_str(word);
            }
            format!("{}…", cut.trim_end_matches([',', ';', ':', '.']))
        };
        // (mark, place among the good ones, title, the short line, the whole of it)
        let mut said: Vec<(i32, i32, String, String, String)> = Vec::new();
        if store.get_details_loading() {
            store.set_glance(ModelRc::default());
            store.set_glance_all(ModelRc::default());
            return;
        }
        let installed = store.get_installed_version().to_string();
        let app = store.get_app();
        if self.is_part_of_system(app.id.as_str()) {
            // What brings its new versions is said, since no update of it is offered here.
            // (Known without asking anyone: also when the page could not be fetched.)
            let whole = tr("{} is part of this system and is updated with it.").replacen("{}", &app.name, 1);
            said.push((0, 0, tr("Installed"), tr("Part of this system"), whole));
        } else if !installed.is_empty() {
            let version = if installed == "installed" { tr("On this device") } else { installed };
            said.push((0, 0, tr("Installed"), version, String::new()));
        }
        // The page could not be asked for afresh: what is shown is what was kept.
        if !store.get_details_error().is_empty() {
            said.push((2, -1, tr("Not up to date"), tr("Its source did not answer"), store.get_details_error().into()));
        }
        // The last install of it stopped short.
        if store.get_install_state() == 3 {
            // (The line, and under it the reason where Fetch gave one.)
            let problem = store.get_install_problem();
            let whole = match problem.detail.is_empty() {
                true => store.get_install_message().to_string(),
                false => format!("{} {}", store.get_install_message(), problem.detail),
            };
            said.push((3, -2, tr("The install stopped"), tr("It did not finish"), whole));
        }
        let runs = store.get_runs().to_string();
        if !runs.is_empty() {
            let (mark, kind) = match store.get_runs_state() {
                1 => (0, "Runs well here"),
                3 => (3, "Will not run here"),
                _ => (2, "May not run here"),
            };
            // What players report at ProtonDB, inside it, credited (see `proton_line`).
            let runs = match self.proton_line(&store.get_app().id) {
                // (Its source's own "2830 players reported on it at ProtonDB." gives
                // way to ProtonDB's line, which says the same with its credit.)
                Some((line, _)) => {
                    let reported = crumpet_fetch::source::steam::REPORTED;
                    let kept = match runs.find(reported) {
                        // (The sentence starts after the one before it ends.)
                        Some(at) => runs[..runs[..at].rfind(". ").map_or(0, |end| end + 1)].trim_end().to_string(),
                        None => runs,
                    };
                    format!("{kept}\n\n{line}").trim_start().to_string()
                }
                None => runs,
            };
            said.push((mark, 1, tr(kind), store.get_runs_brief().into(), runs));
        }
        // How well it suits the device in hand. (Violet for what works with a
        // reservation: blue is the main button's. Not said of what will not run:
        // how well it would suit the device is then beside the point.)
        let fit = if store.get_runs_state() == 3 { 0 } else { store.get_app().fit };
        let torrent = store.get_app().id.starts_with("torrent:"); // (not shown)
        let controls = store.get_app().controls.to_string();
        // A website: Crumpet Browser drives it, and shows it in its own TV interface
        // where it has one.
        // (Not a game in the cloud, which a controller drives.)
        let website = store.get_app().id.starts_with("web:"); // (not shown)
        let in_the_cloud = store.get_app().id.starts_with("xcloud:"); // (not shown)
        match fit {
            1 if website => said.push((
                0,
                2,
                tr("Made for TVs"),
                tr("Its TV interface, in Crumpet Browser"),
                tr("Crumpet Browser shows this site in its own interface for TVs, made for a remote control and a big screen."),
            )),
            2 if website => said.push((
                4,
                2,
                tr("Works on TVs"),
                tr("Crumpet Browser drives it with a remote"),
                tr("Crumpet Browser lets you use this site with a remote control, though the site was made for a computer: expect some small text."),
            )),
            // A remote opens it and plays few of them.
            2 if in_the_cloud => said.push((
                2,
                2,
                tr("Played with a controller"),
                tr("Most of these games need a controller"),
                tr("Crumpet Market opens the game with a remote control, but most games in the cloud are played with a game controller. Connect one to this device first."),
            )),
            1 => said.push((
                0,
                2,
                tr("Made for TVs"),
                tr("Made for a remote"),
                tr("Made for a remote control and a big screen. Everything works from the sofa."),
            )),
            2 => said.push((
                4,
                2,
                tr("Works on TVs"),
                tr("A gamepad or remote works"),
                tr("Usable with a remote control or a gamepad, but not made for it: expect some small text or awkward menus."),
            )),
            // (On a phone a screen too small for it is reason enough: see `Fit::Desk`.)
            3 if self.platform.read().unwrap().form_factor == crumpet_fetch::platform::FormFactor::Mobile => {
                said.push((
                    2,
                    2,
                    tr("Made for a desk"),
                    tr("Needs a large screen, a mouse or a keyboard"),
                    tr("Made for a desk: its makers say it needs a large screen, a mouse or a keyboard."),
                ))
            }
            3 => said.push((
                2,
                2,
                tr("Made for a desk"),
                tr("Needs a mouse or keyboard"),
                tr("Made for a desk: its makers say it needs a mouse or a keyboard."),
            )),
            4 => said.push((
                2,
                2,
                tr("Made for phones"),
                tr("Needs a touch screen"),
                tr("Made for a touch screen held in the hand."),
            )),
            // The same on a phone, where it is what one hopes for.
            9 => said.push((
                0,
                2,
                tr("Made for phones"),
                tr("Fits a small touch screen"),
                tr("Its makers say it works on a small screen, by touch."),
            )),
            // Somebody tried it on a phone: credited to them, as their licence asks
            // (CC BY-SA 4.0, see Crumpet Fetch's data/NOTICES.md).
            6 => said.push((
                0,
                2,
                tr("Works on phones"),
                tr("Tested on a phone"),
                tr("LinuxPhoneApps.org's testers found it works well on a phone. Its makers may not have made it for one."),
            )),
            7 => said.push((
                0,
                2,
                tr("Works on handhelds"),
                tr("The built-in controls are enough"),
                tr("A gamepad works with it, or Valve tested it on the Steam Deck and found it playable there. Some text may be small."),
            )),
            8 => said.push((
                2,
                2,
                tr("Unsupported on Steam Deck"),
                tr("By Valve's own test"),
                tr("Valve tested it on the Steam Deck and lists it as unsupported there. It may still run on another handheld."),
            )),
            // Nothing says: said as it is, never "made for a desk" (Andrew, 2026-12-21).
            5 => said.push((
                1,
                2,
                tr("Not checked on TVs"),
                tr("Nothing says how it works with a remote"),
                tr("No store and none of its makers say whether it can be used with a remote control or a gamepad."),
            )),
            _ => {}
        }
        // (With how it suits the device said, how it is driven is told in the list.)
        if !controls.is_empty() {
            let title = controls.trim_end_matches('.').to_string();
            said.push((0, if fit == 0 { 2 } else { 20 }, title, tr("It can be driven from the sofa"), String::new()));
        }
        // The security details in brief, as its source words them: who looked at
        // it, whether it is kept apart, whether the download is checked. Each with
        // the few words that say what that means.
        let shown_id = store.get_app().id.to_string();
        let kind = AppId::parse(&shown_id).map(|id| id.source);
        // A store that downloads it itself (Steam): Crumpet Market checks nothing.
        let store_downloads = matches!(
            kind,
            Some(SourceKind::Steam | SourceKind::MacAppStore | SourceKind::MicrosoftStore | SourceKind::GooglePlay)
        );
        // Nothing from this source installs here: there is no download to speak of.
        let nothing_here = self.unusable.lock().unwrap().contains(&shown_id.to_lowercase());
        for (n, said_of) in store.get_verdict().iter().enumerate() {
            let text = said_of.text.to_string();
            if text == tr("Download checked") && nothing_here {
                continue;
            }
            let store_checks = kind.map(|kind| tr("{} checks what it downloads").replacen("{}", kind.label(), 1));
            let note = if text == tr("Download checked") && store_downloads {
                store_checks.as_deref().unwrap_or_default()
            } else if text == tr("Not reviewed") && torrent {
                "Anyone can publish a torrent"
            } else if text == tr("Not reviewed") {
                "Nobody has vetted it"
            } else if text == tr("Made by Crumpet") {
                "Nobody else has reviewed it"
            } else if text == tr("Sandboxed") {
                "Kept apart from your files"
            } else if text == tr("Not sandboxed") {
                "It can read your files"
            } else if text == tr("Download checked") {
                // (Said before anything is downloaded too: what will be done, not done.)
                "Checked before it installs"
            } else if text == tr("Publisher confirmed") {
                "Its maker is who it says"
            } else if said_of.mark == 0 {
                "It checks what it lists"
            } else {
                ""
            };
            said.push((said_of.mark, 3 + n as i32, text, tr(note), String::new()));
        }
        // What is true of every torrent: who can see the download, and how what
        // arrives is checked. (That nobody reviewed it is its source's own word,
        // among the security details above.)
        if torrent {
            said.push((
                2,
                4,
                tr("Shared in public"),
                tr("Others see your address"),
                tr("While it comes down and is shared, the others sharing it can see this device's address on the internet."),
            ));
            said.push((
                0,
                5,
                tr("Checked as it arrives"),
                tr("Every piece is verified"),
                tr("Each piece is checked against the torrent's own sums as it arrives; one that does not match is thrown away and fetched again."),
            ));
        }
        let unavailable = store.get_unavailable().to_string();
        // (Installed from this source already: there is nothing to install, and its
        // page says what there is to do with it instead.)
        let installed_here = !store.get_installed_version().is_empty();
        let helper = store.get_helper_label().to_string();
        // Only Flatpak or snapd is missing, and the button sets it up: not a "no",
        // but what it needs first (see below).
        let helper_name = store.get_helper_name().to_string();
        let set_up = !helper.is_empty() && matches!(helper_name.as_str(), "Flatpak" | "snapd");
        if !unavailable.is_empty() && !installed_here && !set_up {
            said.push((3, 0, tr("Not available here"), brief(&unavailable), unavailable.clone()));
        }
        let mut needs = store.get_need_note().to_string();
        if set_up && needs.is_empty() {
            needs = unavailable.clone();
        }
        let warned = store.get_warning().to_string();
        let warnings: Vec<&str> = warned.split('\n').filter(|line| !line.trim().is_empty()).collect();
        // What it needs first, and the page's word on why, are one thing to know.
        if helper_name == "Steam" && needs.is_empty() {
            needs = tr(crate::pages::NO_STEAM);
        }
        if !helper.is_empty() {
            let title = match helper_name.as_str() {
                "" | "Flathub" | "multilib" => tr("Needed first"),
                name => tr(&format!("Needs {name}")),
            };
            let line = if set_up { tr("This sets it up first") } else { tr("This installs it first") };
            said.push((2, 0, title, line, needs));
        } else if !needs.is_empty() {
            // The whole of it: the line, and what More info says on its page.
            let more = store.get_need_more().to_string();
            let whole = if more.is_empty() { needs } else { format!("{needs} {more}") };
            said.push((2, 0, tr("Needed first"), tr("Added when it is installed"), whole));
        }
        // An add-on is of no use without what it is for.
        let base = store.get_add_on_to();
        if !base.id.is_empty() {
            let name = base.name.to_string();
            if base.installed {
                let title = if store.get_add_ons_free() { tr("You have the app") } else { tr("You have the game") };
                said.push((0, -1, title, name, String::new()));
            } else {
                said.push((2, -1, tr("Needs {}").replace("{}", &name), tr("It is not on this device"), String::new()));
            }
        }
        for warning in warnings {
            let (mark, title, note) = own(warning).unwrap_or_else(|| {
                let (title, note) = split(warning);
                (2, title, note)
            });
            said.push((mark, 9, title, brief(&note), warning.to_string()));
        }
        let health = store.get_health().to_string();
        if !health.is_empty() {
            let (title, note) = split(&health);
            said.push((if store.get_health_state() == 3 { 2 } else { 1 }, 9, title, brief(&note), health));
        }
        // Known vulnerabilities in the version on offer, and an end of support that
        // has come, as other places say: told in full under Safety.
        let borrowed = self.borrowed_glance(&shown_id);
        // (Known vulnerabilities are told in full further down Safety: their line
        // leads there. An end of support, and Apple's chips, are said here only.)
        let here_only = [tr("No longer supported"), tr(crate::borrowed::ON_APPLES_CHIPS)];
        let below: Vec<String> =
            borrowed.iter().map(|(_, title, ..)| title.clone()).filter(|title| !here_only.contains(title)).collect();
        for (mark, title, note, more) in borrowed {
            said.push((mark, 9, title, note, more));
        }
        // An AI model: what it takes of this device's memory, and how quickly it answers.
        said.extend(self.model_glance(&shown_id));
        // Another company's account the game needs as well as its store, and the
        // launcher it plays through, as Steam says: "Ubisoft account needed · Played
        // through Ubisoft Connect". (Its page is among the page's links.)
        let needs = self.also_needs.lock().unwrap().clone().filter(|(id, _)| *id == shown_id);
        if let Some((_, needs)) = needs {
            let title = tr("{} account needed").replacen("{}", &needs.account, 1);
            let note = match &needs.launcher {
                Some(launcher) => tr("Played through {}").replacen("{}", launcher, 1),
                None => tr("Steam says so"),
            };
            let more = match &needs.launcher {
                Some(launcher) => tr("Steam says this game also needs an account with {}, and is played through {}.")
                    .replacen("{}", &needs.account, 1)
                    .replacen("{}", launcher, 1),
                None => tr("Steam says this game also needs an account with {}.").replacen("{}", &needs.account, 1),
            };
            said.push((2, 3, title, note, more));
        }
        // Whether this computer is strong enough for the game.
        let will_not = said.iter().any(|(mark, place, ..)| *mark == 3 && *place >= 0);
        said.extend(self.can_run_glance(&shown_id, will_not));
        // Where a website opens, said once: on a TV here, in Crumpet Browser; on a
        // computer beside the button, with the way to change it (see `BrowserLine`).
        if store.get_is_website() && self.opens_sites_in_browser() {
            said.push((1, 8, tr("Opens in Crumpet Browser"), tr("It is a website"), String::new()));
        }
        // What Crumpet's own testers found of it. (Not on a page with nothing to install.)
        if store.get_runs_state() != 3 {
            said.extend(self.tested_glance(&shown_id, store.get_app().version.as_str()));
        }
        // Most important first, and shown in that order: what is in the way; then
        // everything to know first; then what is good or plain, by its place. A
        // warning is never dropped in favour of something good.
        let class = |mark: i32| match mark {
            3 => 0,
            2 => 1,
            _ => 2,
        };
        said.sort_by_key(|(mark, place, ..)| (class(*mark), *place));
        let proton = self.proton_line(&store.get_app().id).map(|(_, credit)| credit).unwrap_or_default();
        let runs_title = [tr("Runs well here"), tr("May not run here"), tr("Will not run here")];
        let all: Vec<crate::Check> = said
            .into_iter()
            .map(|(mark, _, title, note, more)| crate::Check {
                mark,
                below: below.contains(&title),
                credit: if runs_title.contains(&title) { proton.clone() } else { Default::default() },
                title: title.into(),
                note: note.into(),
                more: more.into(),
            })
            .collect();
        let same = |a: &crate::Check, b: &crate::Check| a == b;
        let first: Vec<crate::Check> = all.iter().take(3).cloned().collect();
        if let Some(made) = crate::models::put_by(store.get_glance(), first, same) {
            store.set_glance(made);
        }
        let named = |list: slint::ModelRc<crate::Check>| list.iter().map(|check| check.title).collect::<Vec<_>>();
        let before = named(store.get_glance_all());
        if let Some(made) = crate::models::put_by(store.get_glance_all(), all, same) {
            store.set_glance_all(made);
        }
        if named(store.get_glance_all()) != before {
            store.set_glance_turn(store.get_glance_turn().wrapping_add(1));
        }
    }

    /// The open app's sources for the switch on its page (`Store.source-tabs` and
    /// the list of them all): the copy the person has first (installed, then owned),
    /// then the one Crumpet Market would pick, then the rest as they were found. Each
    /// says the one thing about it worth weighing against the others: what it
    /// costs, or which version it has; and, for the list, what sets it apart.
    pub(crate) fn show_source_tabs(&self, store: &Store) {
        let here = store.get_app().id.to_string();
        let sources: Vec<crate::SourceChoice> = store.get_app_sources().iter().collect();
        if sources.len() < 2 {
            // A torrent by itself: its tab says what it is all the same.
            match here.starts_with("torrent:") {
                true => {
                    self.show_torrents(store, std::slice::from_ref(&here));
                }
                false => {
                    store.set_torrent_choices(ModelRc::default());
                    store.set_torrent_uploads(false);
                    store.set_on_torrent(false);
                }
            }
            store.set_source_tabs(ModelRc::default());
            store.set_source_list(ModelRc::default());
            self.show_compare(store);
            store.set_installed_elsewhere(Default::default());
            store.set_source_pick(false);
            self.show_glance(store);
            return;
        }
        let system = self.platform.read().unwrap().os_name.clone();
        let versions = self.alternate_versions.lock().unwrap().clone();
        let kept = self.source_facts.lock().unwrap().clone();
        let priced = self.priced.lock().unwrap().clone();
        // (Does any of them ask money for it, or sell things and has not said?)
        let sold = sources.iter().any(|source| {
            let key = source.id.to_lowercase();
            let price = kept.get(&key).filter(|_| priced.contains(&key));
            crumpet_fetch::compare::asks_money(
                AppId::parse(&source.id).map(|id| id.source),
                price.map(|kept| kept.fact.as_str()),
                &crate::i18n::tr("Free"),
            )
        });
        let picks = self.lead_why.lock().unwrap().clone();
        let entry = |id: &str| -> Option<AppSummary> {
            let mut app = AppSummary::new(AppId::parse(id)?, "");
            app.version = versions.get(id).cloned();
            Some(app)
        };
        let chosen_kind = AppId::parse(&here).map(|id| id.source);
        let chosen: Vec<Fact> = chosen_kind.map(|kind| safety::of_source(kind, &system)).unwrap_or_default();
        let mut chosen_app = entry(&here);
        let shown = store.get_app().version.to_string();
        if let (Some(app), false) = (chosen_app.as_mut(), shown.is_empty()) {
            app.version = Some(shown.clone());
        }
        // Why the search showed a source first, in the few words a list has room for.
        let short = |why: &str| -> &'static str {
            use crumpet_fetch::merge::{Why, RECOMMENDED};
            if why == RECOMMENDED {
                "Crumpet Market's pick for a system like this"
            } else if why == Why::Easier.sentence() {
                "Installs it for you, with nothing to set up"
            } else if why == Why::Native.sentence() || why == Why::NotAndroid.sentence() {
                "Made for this system"
            } else if why == Why::Current.sentence() {
                "Up to date, where another source is not"
            } else {
                "The closest match, and the most used"
            }
        };
        // A Windows version, run here through Proton (winget's, on a Linux), or an
        // Android one through Teacake, and what is made for this system: where both are,
        // the one made for it is the best here, unless a search already said which is
        // first and why.
        let unusable = self.unusable.lock().unwrap().clone();
        let borrowed = |id: Option<&AppId>| id.and_then(|id| self.made_elsewhere(id));
        let platform = self.platform.read().unwrap().clone();
        let unusable = |id: &str, kind: Option<SourceKind>| {
            unusable.contains(&id.to_lowercase()) || kind.is_some_and(|kind| only_to_look_at(kind, &platform))
        };
        // Which source is really best for this device, whichever the page is on (it
        // opens on the one the person chose), as Fetch decides it (see
        // `safety::best_here`): the one the app is installed from, then the one they
        // own it at; then the one that does most to keep them safe, the cheaper
        // between two alike; or, where they asked for it, the cheapest of those that
        // work here. Never a Windows version through Proton where another is made for
        // here, nor one with nothing for this device.
        let lowest_price = self.state.lock().unwrap().settings.best_lowest_price;
        let candidates: Vec<safety::Candidate> = sources
            .iter()
            .map(|source| {
                let id = source.id.to_string();
                let parsed = AppId::parse(&id);
                let kind = parsed.as_ref().map(|id| id.source);
                safety::Candidate {
                    kind,
                    installed: self.state.lock().unwrap().installed(&id).is_some(),
                    owned: parsed.as_ref().is_some_and(|id| self.owns(id)),
                    unusable: unusable(&id, kind),
                    through_proton: borrowed(parsed.as_ref()).is_some(),
                    picked: picks.contains_key(&id),
                    price: kept.get(&id.to_lowercase()).map(|kept| kept.fact.clone()).unwrap_or_default(),
                    official: id
                        .strip_prefix("torrent:")
                        .and_then(crumpet_fetch::torrent::remembered)
                        .is_some_and(|torrent| !torrent.official.is_empty()),
                    third_party: repo_of(&source.label).is_some_and(|repo| {
                        crumpet_fetch::safety::repo_keeper(repo, &self.platform.read().unwrap().os_name).is_none()
                    }),
                }
            })
            .collect();
        // Why, in the few words a tab has room for.
        let reason = |at: usize, because: safety::BestBecause| -> &'static str {
            use safety::BestBecause as B;
            match because {
                B::Installed => return "Installed from here",
                B::Owned => return "Yours here",
                B::LowestPrice => return "The lowest price",
                B::Merit => {}
            }
            let id = sources[at].id.to_string();
            let Some(kind) = AppId::parse(&id).map(|id| id.source) else { return "" };
            let facts = safety::of_source(kind, &system);
            let good = |about: About| facts.iter().any(|fact| fact.about == about && fact.mark == Mark::Good);
            let (reviewed, sandboxed) = (good(About::Review), good(About::Access));
            let with_system = matches!(
                kind,
                SourceKind::Pacman
                    | SourceKind::Apt
                    | SourceKind::Dnf
                    | SourceKind::Zypper
                    | SourceKind::Apk
                    | SourceKind::MicrosoftStore
                    | SourceKind::MacAppStore
                    | SourceKind::GooglePlay
            );
            if reviewed && sandboxed {
                "Reviewed and sandboxed"
            } else if reviewed && with_system {
                "Reviewed, and updated with your system"
            } else if reviewed {
                "Reviewed before it is listed"
            } else if sandboxed {
                "Kept apart from your files"
            } else if let Some(said) = picks.get(&id) {
                short(said)
            } else {
                "The closest match, and the most used"
            }
        };
        let image = self.platform.read().unwrap().linux.as_ref().is_some_and(|linux| linux.image);
        let best: Option<(String, &'static str)> = safety::best_here_on(&candidates, lowest_price, image)
            .map(|(at, because)| (sources[at].id.to_string(), reason(at, because)));
        let mut tabs: Vec<(u8, crate::SourceTab)> = sources
            .iter()
            .map(|source| {
                let id = source.id.to_string();
                let parsed = AppId::parse(&id);
                let kind = parsed.as_ref().map(|id| id.source);
                // Installed by Crumpet Market, or found on the device as that source's
                // (the system's own package, a Flatpak put there by other means): a
                // package pacman had just installed stood unmarked beside the Flatpak.
                let installed = self.state.lock().unwrap().installed(&id).is_some()
                    || self.elsewhere.read().unwrap().ids.contains(&id.to_ascii_lowercase());
                let owned = parsed.as_ref().is_some_and(|id| self.owns(id));
                let pick = best.as_ref().filter(|(best, _)| *best == id).map(|(_, why)| *why);
                let nothing_here = unusable(&id, kind);
                let crate::cards::SourceFact { fact: price, was, off } =
                    kept.get(&id.to_lowercase()).cloned().unwrap_or_default();
                let version = if source.on && !shown.is_empty() {
                    shown.clone()
                } else {
                    versions.get(&id).cloned().unwrap_or_default()
                };
                // What it costs, whichever source the page is on; and its version beside
                // that, where there is room. (A website has neither.)
                let (price, was) = match priced.contains(&id.to_lowercase()) {
                    true => (price, was),
                    false => (String::new(), String::new()),
                };
                let price = if owned {
                    String::new()
                } else {
                    crate::i18n::tr(&crumpet_fetch::compare::price_said(kind, &price, sold))
                };
                let was = if price.is_empty() { String::new() } else { was };
                let version = if kind == Some(SourceKind::Web) { String::new() } else { version };
                let fact = if installed {
                    crate::i18n::tr("Installed")
                } else if owned {
                    crate::i18n::tr("Yours")
                } else {
                    price.clone()
                };
                let state = if installed { 1 } else { i32::from(owned) * 2 };
                // What sets it apart: why it is first; else how it differs from the
                // one on the page; else what kind of place it is.
                let differs = match (&chosen_app, entry(&id), kind) {
                    (Some(mine), Some(other), Some(kind)) if !source.on => {
                        advice::differs(&chosen, mine, &safety::of_source(kind, &system), &other)
                    }
                    _ => Vec::new(),
                };
                let caution = differs.iter().any(|what| what.starts_with("not ") || what.starts_with("older"));
                let (why, mark) = match pick {
                    Some(why) => (crate::i18n::tr(why), 1),
                    None if nothing_here => (crate::i18n::tr("Nothing from here installs on this device"), 2),
                    None if borrowed(parsed.as_ref()).is_some() => {
                        (borrowed(parsed.as_ref()).map(crate::i18n::tr).unwrap_or_default(), 0)
                    }
                    None if !differs.is_empty() => {
                        let said: Vec<String> = differs.iter().map(|what| crate::i18n::tr(what)).collect();
                        let said = said.join(", ");
                        let mut letters = said.chars();
                        let said =
                            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or(said);
                        (said, if caution { 2 } else { 0 })
                    }
                    None => (kind.map(|kind| crate::i18n::tr(kind.about())).unwrap_or_default(), 0),
                };
                let rank = if installed {
                    0
                } else if owned {
                    1
                } else if pick.is_some() {
                    2
                } else if nothing_here {
                    5
                } else if borrowed(parsed.as_ref()).is_some() {
                    4
                } else {
                    3
                };
                let tab = crate::SourceTab {
                    id: source.id.clone(),
                    label: source.label.clone(),
                    hue: kind.map(crate::cards::source_hue).unwrap_or(0),
                    fact: fact.into(),
                    on: source.on,
                    price: price.into(),
                    version: version.into(),
                    state,
                    off: if was.is_empty() { Default::default() } else { off.into() },
                    was: was.into(),
                    why: why.into(),
                    why_mark: mark,
                    torrents: 0,
                };
                (rank, tab)
            })
            .collect();
        tabs.sort_by_key(|(rank, _)| *rank);
        let mut all: Vec<crate::SourceTab> = tabs.into_iter().map(|(_, tab)| tab).collect();
        // All its torrents are one tab, "Torrents", after the stores': inside it the
        // person chooses which (see `show_torrents`). One tab for each, they looked
        // like so many stores.
        let torrent = |tab: &crate::SourceTab| tab.id.starts_with("torrent:");
        let ids: Vec<String> = all.iter().filter(|tab| torrent(tab)).map(|tab| tab.id.to_string()).collect();
        if !ids.is_empty() {
            let choices = self.show_torrents(store, &ids);
            let on = all.iter().any(|tab| torrent(tab) && tab.on);
            all.retain(|tab| !torrent(tab));
            let shown = choices.iter().find(|choice| choice.on).or(choices.first());
            // (Its count is of those listed: for this device, unless all were asked for.)
            let tab = crate::SourceTab {
                id: shown.map(|choice| choice.id.clone()).unwrap_or_default(),
                label: crate::i18n::tr("Torrents").into(),
                hue: crate::cards::source_hue(SourceKind::Torrent),
                fact: choices.len().to_string().into(),
                on,
                // (Said as plainly as any other's fact: what a torrent is, is said
                // inside its tab.)
                why: crate::i18n::tr("Not checked by any store").into(),
                why_mark: 0,
                torrents: choices.len() as i32,
                ..Default::default()
            };
            all.push(tab);
        } else {
            store.set_torrent_choices(ModelRc::default());
            store.set_torrent_uploads(false);
            store.set_on_torrent(false);
        }
        store.set_source_pick(all.iter().any(|tab| tab.on && tab.why_mark == 1));
        // Each says what it costs. Its version too, with two of them; with more, only the one
        // the page is on: four versions in a row are no longer read. (How many of them have
        // room is measured on the page: `SourceFit` in ui/lists.slint.)
        let mut shown_tabs = all.clone();
        if all.len() > 2 {
            for tab in shown_tabs.iter_mut().filter(|tab| !tab.on) {
                tab.version = Default::default();
            }
        }
        // The page is on a source it is not installed from, and another has it: said,
        // so that nobody installs a second copy without meaning to. (Each tab offers
        // only what its own source can do: this one says Install.)
        let here = all.iter().any(|tab| tab.on && tab.state == 1);
        let elsewhere = all.iter().find(|tab| !tab.on && tab.state == 1).filter(|_| !here);
        store.set_installed_elsewhere(elsewhere.map(|tab| tab.label.clone()).unwrap_or_default());
        store.set_source_at(shown_tabs.iter().position(|tab| tab.on).unwrap_or(0) as i32);
        store.set_source_tabs(ModelRc::new(VecModel::from(shown_tabs)));
        // (In the list of them all, the Torrents row has nothing in the column of
        // prices: its tab's count is no price.)
        let listed: Vec<crate::SourceTab> = all
            .into_iter()
            .map(|tab| match tab.torrents > 0 {
                true => crate::SourceTab { fact: slint::SharedString::new(), ..tab },
                false => tab,
            })
            .collect();
        store.set_source_list(ModelRc::new(VecModel::from(listed)));
        mark_switch(store);
        self.show_tab_prices(store, None);
        self.ask_to_compare(store);
        self.show_compare(store);
        self.show_glance(store);
        self.ask_source_prices(store);
    }

    /// The app's torrents, for its Torrents tab: each with what it is made for, its
    /// version and where it came from, narrowed to those for this device unless the
    /// person asked for all (or none is), in the order asked for. What is returned
    /// is what is listed: the tab's count and the torrent it opens on follow it.
    fn show_torrents(&self, store: &Store, ids: &[String]) -> Vec<crate::TorrentChoice> {
        use crumpet_fetch::platform::Os;
        let here = store.get_app().id.to_string();
        let (os, arch) = {
            let platform = self.platform.read().unwrap();
            (platform.os, platform.arch)
        };
        let (filter, sort) = *self.torrent_view.lock().unwrap();
        let plugins = crate::torrents::plugins_folder(&self.dirs);
        struct Listed {
            fit: u8,
            seeds: u64,
            size: u64,
            published: i64,
            version: Option<String>,
            choice: crate::TorrentChoice,
        }
        let all: Vec<Listed> = ids
            .iter()
            .map(|id| {
                let key = id.strip_prefix("torrent:").unwrap_or(id);
                let known = crumpet_fetch::torrent::remembered(key);
                let name = known.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| key.to_string());
                let files = known.as_ref().map(|t| t.files.clone()).unwrap_or_default();
                let release = crumpet_fetch::torrent_match::parse(&name);
                let (system, built_for) = crumpet_fetch::torrent_match::made_for(&name, &files);
                let fit = crumpet_fetch::torrent_match::fit(system, built_for, os, arch);
                let seeds = known.as_ref().and_then(|t| t.seeds).unwrap_or(0);
                let size = known.as_ref().map(|t| t.size).unwrap_or(0);
                let published = known.as_ref().and_then(|t| t.published).unwrap_or(0);
                let mut facts: Vec<String> = Vec::new();
                if size > 0 {
                    facts.push(crumpet_fetch::model::human_size(size));
                }
                if let Some(seeds) = known.as_ref().and_then(|t| t.seeds) {
                    facts.push(crate::i18n::trn("{n} seeder", "{n} seeders", seeds as usize));
                }
                if published > 0 {
                    facts.push(crumpet_fetch::model::date_from_unix(published));
                }
                // (A maker's own says whose it is on its badge.)
                let official = known.as_ref().map(|t| t.official.clone()).unwrap_or_default();
                if let Some(site) = known.as_ref().map(|t| t.site.clone()).filter(|site| !site.is_empty()) {
                    if official.is_empty() {
                        facts.push(site);
                    }
                }
                // ("v2.1", or "Build 12345" in the person's words.)
                let version =
                    release.version.clone().map(|version| match version.starts_with(|c: char| c.is_ascii_digit()) {
                        true => format!("v{version}"),
                        false => crate::i18n::tr(&version),
                    });
                // What it is made for, said in words: colour is never all of it.
                let mut system_label = match (system, built_for) {
                    (Some(os), Some(arch)) => format!("{} {}", os.label(), arch.label()),
                    (Some(os), None) => os.label().to_string(),
                    (None, Some(arch)) => arch.label().to_string(),
                    (None, None) => String::new(),
                };
                if fit == 2 {
                    system_label = format!("{system_label}  ·  {}", crate::i18n::tr("Through Proton"));
                }
                let system_tone = match system {
                    Some(Os::Linux) => 1,
                    Some(Os::Windows) => 2,
                    Some(Os::MacOs) => 3,
                    Some(Os::Android) => 4,
                    Some(Os::Ios) => 5,
                    None => 0,
                };
                let site = known.as_ref().map(|t| t.site.clone()).unwrap_or_default();
                let archived = known.as_ref().is_some_and(|t| !t.rights.is_empty());
                let licence = known
                    .as_ref()
                    .map(|t| t.rights.clone())
                    .filter(|rights| !rights.is_empty() && rights != crumpet_fetch::archive::UNSTATED)
                    // The uploader's word, never passed on as a licence.
                    .map(|rights| crate::i18n::tr("Marked by the uploader as {}").replacen("{}", &rights, 1))
                    .unwrap_or_default();
                // Its plugin's own icon, where the person put one beside it (as
                // qBittorrent's plugins come with); no site is asked for one.
                let plugin = known.as_ref().map(|t| t.plugin.clone()).unwrap_or_default();
                let icon = (!plugin.is_empty())
                    .then(|| plugins.join(format!("{plugin}.png")))
                    .filter(|png| png.is_file())
                    .and_then(|png| slint::Image::load_from_path(&png).ok());
                let (origin_kind, origin_said) = if !official.is_empty() {
                    (3, crate::i18n::tr("Official, from {}").replacen("{}", &official, 1))
                } else if archived {
                    (2, crate::i18n::tr("From the Internet Archive"))
                } else {
                    let kind = if icon.is_some() { 1 } else { 0 };
                    let said = match site.is_empty() {
                        true => crate::i18n::tr("From a link you brought"),
                        false => crate::i18n::tr("From {}").replacen("{}", &site, 1),
                    };
                    (kind, said)
                };
                let choice = crate::TorrentChoice {
                    id: id.into(),
                    name: name.into(),
                    facts: facts.join("  ·  ").into(),
                    on: id.eq_ignore_ascii_case(&here),
                    chosen: id.eq_ignore_ascii_case(&here),
                    system_label: system_label.into(),
                    system: system_tone,
                    version: version.clone().unwrap_or_default().into(),
                    origin_kind,
                    origin_initials: initials_of(&site).into(),
                    origin_hue: hue_of(&site),
                    origin_icon: icon.unwrap_or_default(),
                    origin_said: origin_said.into(),
                    licence: licence.into(),
                    official: match official.is_empty() {
                        true => slint::SharedString::new(),
                        false => crate::i18n::tr("Official · {}").replacen("{}", &official, 1).into(),
                    },
                };
                Listed { fit, seeds, size, published, version: release.version, choice }
            })
            .collect();
        // Somebody's upload to the Internet Archive among them, listed or not (see
        // `TorrentChoice::origin_kind`: 2 is the Archive's, and never a maker's own).
        let uploads = all.iter().any(|listed| listed.choice.origin_kind == 2);
        let here_count = all.iter().filter(|listed| listed.fit > 0).count();
        let none_here = here_count == 0 && !all.is_empty();
        let mut shown: Vec<Listed> =
            all.into_iter().filter(|listed| filter == 1 || none_here || listed.fit > 0 || listed.choice.on).collect();
        let newer = |a: &Option<String>, b: &Option<String>| match (a, b) {
            (Some(a), Some(b)) => crumpet_fetch::version::compare(b, a).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        match sort {
            1 => shown.sort_by_key(|listed| std::cmp::Reverse(listed.seeds)),
            2 => shown.sort_by_key(|listed| std::cmp::Reverse(listed.published)),
            3 => shown.sort_by_key(|listed| if listed.size == 0 { u64::MAX } else { listed.size }),
            _ => shown.sort_by(|a, b| {
                b.fit.cmp(&a.fit).then_with(|| newer(&a.version, &b.version)).then_with(|| b.seeds.cmp(&a.seeds))
            }),
        }
        // A maker's own first, in every order: it is the maker's download, the rest
        // anybody's.
        shown.sort_by_key(|listed| listed.choice.official.is_empty());
        let mut choices: Vec<crate::TorrentChoice> = shown.into_iter().map(|listed| listed.choice).collect();
        // (Where the page is not on one: the one its tab opens on, the first listed.)
        if !choices.iter().any(|choice| choice.chosen) {
            if let Some(first) = choices.first_mut() {
                first.chosen = true;
            }
        }
        store.set_torrent_filter(filter);
        store.set_torrent_sort(sort);
        store.set_torrents_here(here_count as i32);
        store.set_torrents_all(ids.len() as i32);
        store.set_torrents_none_here(none_here);
        store.set_on_torrent(here.starts_with("torrent:"));
        store.set_torrent_uploads(uploads);
        store.set_archive_report_link(crumpet_fetch::archive::COPYRIGHT_POLICY.into());
        store.set_torrent_choices(ModelRc::new(VecModel::from(choices.clone())));
        choices
    }

    /// Narrow the Torrents tab's list (0 for this device, 1 all), or order it (0 best
    /// fit, 1 most shared, 2 newest, 3 smallest): the tab is made again.
    pub fn set_torrent_view(&self, store: &Store, filter: Option<i32>, sort: Option<i32>) {
        {
            let mut view = self.torrent_view.lock().unwrap();
            if let Some(filter) = filter {
                view.0 = filter.clamp(0, 1);
            }
            if let Some(sort) = sort {
                view.1 = sort.clamp(0, 3);
            }
        }
        self.show_source_tabs(store);
    }

    /// A store that gave no price when it was asked (it could not be reached, or does not
    /// sell it now) is asked again on the next page that needs it.
    pub(crate) fn ask_prices_again(&self) {
        let priced = self.priced.lock().unwrap();
        self.source_prices_asked.lock().unwrap().retain(|id| priced.contains(id));
    }

    /// What a page's stores charge, where no list has said it yet: opened from GOG,
    /// Cyberpunk 2077's tabs said "GOG 2.51" and "Steam" and its button no price,
    /// which a search had filled when it was opened from Steam. Asked once for each
    /// (`Catalog::prices`, many at a time), then the tabs, and the page's own price,
    /// say it. [Seen for Cyberpunk 2077 opened from GOG and from Steam.]
    fn ask_source_prices(&self, store: &Store) {
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let here = store.get_app().id.to_string();
        let wanted: Vec<AppId> = {
            let priced = self.priced.lock().unwrap();
            let mut asked = self.source_prices_asked.lock().unwrap();
            std::iter::once(here.clone())
                .chain(store.get_app_sources().iter().map(|source| source.id.to_string()))
                .filter_map(|id| AppId::parse(&id))
                .filter(|id| matches!(id.source, SourceKind::Steam | SourceKind::Gog | SourceKind::Epic))
                .filter(|id| !priced.contains(&id.to_string().to_lowercase()))
                .filter(|id| asked.insert(id.to_string().to_lowercase()))
                .collect()
        };
        if wanted.is_empty() {
            return;
        }
        me.job(
            move |app| {
                let catalog = app.catalog();
                let mut found = Vec::new();
                for kind in [SourceKind::Steam, SourceKind::Gog, SourceKind::Epic] {
                    let keys: Vec<String> =
                        wanted.iter().filter(|id| id.source == kind).map(|id| id.key.clone()).collect();
                    if keys.is_empty() {
                        continue;
                    }
                    for (key, price, discount) in catalog.prices(kind, &keys) {
                        if let Some(price) = price.filter(|price| !price.is_empty()) {
                            found.push((AppId::new(kind, key), price, discount));
                        }
                    }
                }
                found
            },
            move |app, ui, found| {
                if found.is_empty() {
                    return;
                }
                let store = ui.global::<Store>();
                let shown = store.get_app();
                for (id, price, discount) in found {
                    let key = id.to_string().to_lowercase();
                    let mine = app.owns(&id);
                    let sale = discount.filter(|_| !mine);
                    let was = sale.as_ref().map(|d| d.was.clone()).unwrap_or_default();
                    let shown_price = crate::i18n::tr(&price);
                    let off = sale.as_ref().map(|d| crate::cards::cut_said(d, &price)).unwrap_or_default();
                    let fact =
                        crate::cards::SourceFact { fact: shown_price.clone(), was: was.clone(), off: off.clone() };
                    app.source_facts.lock().unwrap().insert(key.clone(), fact);
                    app.priced.lock().unwrap().insert(key);
                    // The page's own source: its button says it too.
                    if shown.id.eq_ignore_ascii_case(&id.to_string()) && shown.price.is_empty() {
                        store.set_app(crate::AppCard {
                            price: shown_price.into(),
                            was: was.into(),
                            discount: off.into(),
                            ..store.get_app()
                        });
                    }
                }
                app.show_source_tabs(&store);
            },
        );
    }

    /// How each other source of the open app differs from the one on the page, in
    /// one line: "Flathub: sandboxed, reviewed". Only what differs is said.
    fn show_source_notes(&self, store: &Store, chosen: &[Fact]) {
        let system = self.platform.read().unwrap().os_name.clone();
        let versions = self.alternate_versions.lock().unwrap();
        let entry = |id: &str| -> Option<AppSummary> {
            let mut app = AppSummary::new(AppId::parse(id)?, "");
            app.version = versions.get(id).cloned();
            Some(app)
        };
        let Some(mut here) = entry(store.get_app().id.as_str()) else { return };
        // The page knows the version it shows better than the search did.
        let shown = store.get_app().version.to_string();
        if !shown.is_empty() {
            here.version = Some(shown);
        }
        // (All its torrents are one, as their tab is: "Torrents: not reviewed".)
        let mut torrents_said = false;
        let torrent_on = store.get_app().id.starts_with("torrent:");
        let notes: Vec<String> = store
            .get_app_sources()
            .iter()
            .filter(|source| !source.on)
            .filter(|source| {
                if !source.id.starts_with("torrent:") {
                    return true;
                }
                let first = !torrents_said && !torrent_on;
                torrents_said = true;
                first
            })
            .map(|mut source| {
                if source.id.starts_with("torrent:") {
                    source.label = crate::i18n::tr("Torrents").into();
                }
                source
            })
            .filter_map(|source| {
                let other = entry(source.id.as_str())?;
                let theirs = safety::of_source(other.id.source, &system);
                let differs: Vec<String> =
                    advice::differs(chosen, &here, &theirs, &other).iter().map(|what| crate::i18n::tr(what)).collect();
                (!differs.is_empty()).then(|| format!("{}: {}", source.label, differs.join(", ")))
            })
            .collect();
        // And, on the source the search showed first, why it was that one.
        let why = self.lead_why.lock().unwrap().get(store.get_app().id.as_str()).cloned();
        let why = why.filter(|_| store.get_app_sources().iter().any(|source| !source.on));
        let mut said: Vec<String> = why.iter().map(|why| crate::i18n::tr(why)).collect();
        if !notes.is_empty() {
            said.push(notes.join("   ·   "));
        }
        store.set_source_notes(said.join("\n").into());
    }

    /// Before the first install from a source where nobody checks what is published:
    /// say what is different about it, once. True when the question was put and the
    /// install waits for the answer.
    pub(crate) fn warns_before_first_install(&self, ui: &AppWindow, index: i32) -> bool {
        let (kind, installed, verb, apk) = {
            let current = self.current.lock().unwrap();
            let Some(details) = current.details.as_ref() else { return false };
            let id = &details.summary.id;
            // A torrent the maker offers is only downloaded: nothing of it runs, so
            // there is nothing here to be warned of. (A torrent from anywhere is
            // another matter, and has its own notice.)
            let only_fetched = current
                .release()
                .and_then(|release| release.options.get(index.max(0) as usize))
                .is_some_and(|option| option.info.format == crumpet_fetch::asset::Format::Torrent);
            // (So is its maker's own torrent, which is its download: see `official`.)
            let makers = id.source != crumpet_fetch::model::SourceKind::Torrent || details.summary.verified;
            if only_fetched && makers {
                return false;
            }
            // A program a torrent brought is asked about every time, not once:
            // nobody has checked it, and it is about to be let loose.
            let from_torrent = id.source == crumpet_fetch::model::SourceKind::Torrent && !only_fetched;
            if from_torrent {
                if self.answered(&self.program_confirmed, &id.to_string()) {
                    return false;
                }
                let name = current
                    .release()
                    .and_then(|release| release.options.get(index.max(0) as usize))
                    .map(|option| option.asset.name.clone())
                    .unwrap_or_default();
                drop(current);
                let text = format!(
                    "{name} came from a torrent. Nobody has checked it, and once installed it can do whatever you can. Install it only if you trust where the torrent came from."
                );
                self.ask(
                    ui,
                    1,
                    "Install a program from a torrent?",
                    &text,
                    Guarded::FirstFrom(index, FROM_TORRENT.to_string()),
                );
                let store = ui.global::<Store>();
                store.set_gate_no(l("Cancel"));
                store.set_gate_yes(l("Install"));
                return true;
            }
            // The word on the button that was pressed: "Install", "Download".
            let verb = current
                .release()
                .and_then(|release| release.options.get(index.max(0) as usize))
                .map(|option| option.plan.verb.clone())
                .unwrap_or_else(|| "Install".to_string());
            // Already here, through the store or not: this is an update of it.
            let here = self.state.lock().unwrap().installed(&id.to_string()).is_some()
                || self
                    .elsewhere
                    .read()
                    .unwrap()
                    .apps
                    .iter()
                    .any(|(known, _)| known.eq_ignore_ascii_case(&id.to_string()));
            let apk = current
                .release()
                .and_then(|release| release.options.get(index.max(0) as usize))
                .is_some_and(|option| option.info.format == crumpet_fetch::asset::Format::Apk);
            (id.source, here, verb, apk)
        };
        // An update of something already here is not a first install.
        let (system, on_linux) = {
            let platform = self.platform.read().unwrap();
            (platform.os_name.clone(), platform.linux.is_some())
        };
        // An Android app on a Linux is held apart, which the source's other files are not: to
        // have read of the one is not to have read of the other.
        let held_apart = safety::before_first_android_app(kind).filter(|_| apk && on_linux);
        let source = match held_apart {
            Some(_) => format!("{}+android", kind.prefix()), // (not shown)
            None => kind.prefix().to_string(),
        };
        let known = self.state().settings.warned_sources.iter().any(|name| *name == source || name == kind.prefix());
        let words = held_apart.or_else(|| safety::before_first_install(kind, &system));
        let Some((title, text)) = words.filter(|_| !installed && !known) else {
            return false;
        };
        self.ask(ui, 1, &title, &text, Guarded::FirstFrom(index, source));
        let store = ui.global::<Store>();
        store.set_gate_no(l("Cancel"));
        store.set_gate_yes(l(&verb));
        true
    }
}

/// Stands in for a source's name in the question asked before a program from a
/// torrent is installed: that one is asked every time, and never remembered.
pub(crate) const FROM_TORRENT: &str = "a program from a torrent"; // (not shown)

impl App {
    /// Open an address for the person: in Crumpet Browser on a TV, where that is the
    /// browser a remote can work, and in their usual browser anywhere else.
    pub fn open_address(&self, ui: &AppWindow, url: &str) {
        // A player's review on Steam opens in the Steam app where that is installed:
        // the person is signed in there. Failing that, in the browser like the rest.
        if !self.lacks_steam() && !self.opens_sites_in_browser() {
            if let Some(inside) = crumpet_fetch::source::steam::in_steam(url) {
                if (self.opener)(std::path::Path::new(&inside)).is_ok() {
                    return;
                }
            }
        }
        let browser = self
            .opens_sites_in_browser()
            .then(|| crumpet_fetch_install::install::find_tv_browser(&self.dirs))
            .flatten();
        let opened = match browser {
            // The same rule as for the browser (`install::open_url`): an address from a
            // listing is anyone's to write, and only an https one is opened.
            Some(_) if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) => {
                Err(crumpet_fetch::Error::Unsupported(format!("Refusing to open \"{url}\": not an https link")))
            }
            Some(browser) => (self.runner)(&browser.program, &browser.args(&[format!("--url={url}")])),
            None => (self.browser)(url),
        };
        if let Err(e) = opened {
            self.toast(ui, &e.to_string(), true);
        }
    }
}

/// A site's initials, for the circle that marks where a torrent came from: the first
/// letters of its first two words ("Trial Tracker": "TT"), else its first two.
fn initials_of(site: &str) -> String {
    let words: Vec<&str> = site.split_whitespace().collect();
    let letters: String = match words.as_slice() {
        [one, two, ..] => one.chars().take(1).chain(two.chars().take(1)).collect(),
        [one] => one.chars().take(2).collect(),
        [] => "?".to_string(), // (not shown)
    };
    letters.to_uppercase()
}

/// Which of `Theme.origin-hues` a site wears: from its name, so always the same one.
fn hue_of(site: &str) -> i32 {
    let mut hash: u32 = 2166136261;
    for byte in site.to_lowercase().bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
    }
    (hash % 8) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumpet_fetch::platform::Os;

    /// A model that is all on a card of its own takes nothing of the device's memory: 23 of
    /// its 16 GB would be said otherwise.
    #[test]
    fn a_models_memory_is_said_of_where_it_is() {
        let said = |has, card, quick| memory_taken(&crumpet_fetch::memory::Fit { needs: 23, has, card, quick }).0;
        assert_eq!(said(32, 0, false), "Takes about 23 of its 32 GB of memory");
        assert_eq!(said(16, 24, true), "Takes about 23 of its graphics card's 24 GB");
        assert_eq!(said(16, 12, false), "Takes about 23 of its 28 GB of memory");
    }

    #[test]
    fn android_apps_are_only_to_look_at_where_they_are_not_offered() {
        let arch = crumpet_fetch::Platform::preset("linux-x64-arch").unwrap();
        assert!(only_to_look_at(SourceKind::FDroid, &arch) && !only_to_look_at(SourceKind::Flathub, &arch));
        let mut offered = arch.clone();
        offered.linux.as_mut().unwrap().android = true;
        assert!(!only_to_look_at(SourceKind::FDroid, &offered));
        let phone = crumpet_fetch::Platform::preset("android-arm64").unwrap();
        assert!(!only_to_look_at(SourceKind::FDroid, &phone));
    }

    #[test]
    fn only_a_linux_runs_what_is_made_for_another_system() {
        assert!(for_another_system(SourceKind::Winget, Os::Linux).is_some_and(|said| said.starts_with("Windows")));
        for kind in [SourceKind::FDroid, SourceKind::Repo, SourceKind::Obtainium] {
            assert!(for_another_system(kind, Os::Linux).is_some_and(|said| said.starts_with("Android")));
        }
        for (kind, os) in [
            (SourceKind::Winget, Os::Windows),
            (SourceKind::FDroid, Os::Android),
            (SourceKind::Repo, Os::Android),
            (SourceKind::Flathub, Os::Linux),
            (SourceKind::Steam, Os::Linux),
        ] {
            assert_eq!(for_another_system(kind, os), None, "{kind:?} on {os:?}");
        }
    }
}
