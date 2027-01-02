//! Choosing another source of the app whose page is open: the page stays as it is until
//! that source has answered, and every source says what it asks for the app.

use super::*;
use crumpet_fetch::demo::DemoHttp;
use crumpet_fetch::http::Http;
use crumpet_fetch::meta::{two_step::TwoStep, Credit, Matched, Meta};
use crumpet_market::{CompareRow, SourceTab};
use slint::{ModelRc, VecModel};
use std::cell::Cell;
use std::rc::Rc;

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
}

pub(crate) type Look = Rc<dyn Fn(&str)>;

thread_local! {
    /// Called as a source is being asked, before it answers: what is on the page then.
    /// (Under test the asking is done inline, so that this is the middle of it.)
    pub(crate) static LOOK: std::cell::RefCell<Option<Look>> = const { std::cell::RefCell::new(None) };
    /// Whether nothing answers just now.
    static CUT_OFF: Cell<bool> = const { Cell::new(false) };
    /// Whether what is fetched breaks off, and is looked at when it does.
    static BREAKS_OFF: Cell<bool> = const { Cell::new(false) };
}

/// The made-up network, with somebody looking at the page while it is asked.
struct Watched;

fn look(url: &str) {
    let look = LOOK.with(|look| look.borrow().clone());
    if let Some(look) = look {
        look(url);
    }
}

impl Http for Watched {
    fn get(&self, url: &str) -> crumpet_fetch::Result<String> {
        look(url);
        if CUT_OFF.with(Cell::get) {
            return Err(crumpet_fetch::Error::Network("cut off".into()));
        }
        DemoHttp.get(url)
    }
    fn get_private(&self, url: &str) -> crumpet_fetch::Result<String> {
        look(url);
        DemoHttp.get_private(url)
    }
    fn get_signed(&self, url: &str, authorization: &str) -> crumpet_fetch::Result<String> {
        look(url);
        DemoHttp.get_signed(url, authorization)
    }
    fn download(
        &self,
        url: &str,
        to: &std::path::Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<String> {
        if BREAKS_OFF.with(Cell::get) {
            look(url);
            return Err(crumpet_fetch::Error::Network("broke off".into()));
        }
        DemoHttp.download(url, to, progress)
    }
}

/// (What is sent rather than asked for gets no answer at all: Steam has no code to scan.)
pub(crate) fn watched(shell: Shell) -> Session {
    asking(shell, Arc::new(Watched))
}

fn asking(shell: Shell, http: Arc<dyn Http>) -> Session {
    let made: crumpet_market::CatalogFactory = Arc::new(move |platform, _, _, _| {
        Arc::new(crumpet_fetch::Catalog::new(platform.clone(), http.clone(), crumpet_fetch::demo::index()))
    });
    CATALOG.with(|catalog| *catalog.borrow_mut() = Some(made));
    let s = start("linux-x64-arch", shell);
    CATALOG.with(|catalog| *catalog.borrow_mut() = None);
    s
}

fn tabs(s: &Session) -> Vec<SourceTab> {
    s.store().get_source_list().iter().collect()
}

/// With a window that has a whole page in view (only what is in view can be found).
fn roomy(shell: Shell) -> Session {
    let s = start("linux-x64-arch", shell);
    if shell == Shell::Mobile {
        s.ui.window().set_size(slint::LogicalSize::new(760.0, 2400.0));
    }
    s
}

/// Relay's page, on the source a search leads with, and the id of another that has it.
fn relay(s: &Session) -> String {
    page_with_another(s, "relay")
}

/// The same of an app both of whose sources are asked over the network.
fn lumen(s: &Session) -> String {
    page_with_another(s, "lumen")
}

fn page_with_another(s: &Session, name: &str) -> String {
    s.app.search(&s.ui, name);
    let found = s.store().get_results().iter().find(|card| card.name.to_lowercase() == name).expect("found");
    s.app.open(&s.ui, &found.id);
    wait(50);
    tabs(s).iter().find(|tab| !tab.on && tab.torrents == 0).expect("another source has it").id.to_string()
}

/// What a page shows, where a page taken down for its next source would show nothing.
#[derive(Clone, Debug, PartialEq)]
struct Page {
    id: String,
    version: String,
    options: usize,
    about: String,
    facts: usize,
    glance: usize,
    loading: bool,
}

fn page_of(ui: &AppWindow) -> Page {
    let store = ui.global::<Store>();
    Page {
        id: store.get_app().id.to_string(),
        version: store.get_app().version.to_string(),
        options: store.get_options().row_count(),
        about: store.get_about().to_string(),
        facts: store.get_facts().row_count(),
        glance: store.get_glance_all().row_count(),
        loading: store.get_details_loading(),
    }
}

/// What is known of an app's service, as the 2FA Directory might say it.
fn with_two_step() -> Meta {
    let credit = Credit {
        source: "2FA Directory".to_string(),
        link: String::new(),
        licence: String::new(),
        licence_link: String::new(),
        matched: Matched::Website,
        by: String::new(),
    };
    let two_step = TwoStep { site: "lumen.example".to_string(), methods: Vec::new(), how: String::new(), credit };
    Meta { two_step: Some(two_step), ..Meta::default() }
}

/// Whether this computer is enough for a game is as true of the game's next source: the
/// line stays when only the source is changed, and is gone from another app's page.
#[test]
fn what_is_said_of_this_computer_stays_when_the_source_is_changed() {
    use crumpet_fetch::computer::Computer;
    let here = crumpet_fetch::Platform::preset("linux-x64-arch").unwrap();
    let list = "<ul><li>Memory: 8 GB RAM</li></ul>";
    let needs = crumpet_fetch::needs::read(crumpet_fetch::platform::Os::Linux, list, list).unwrap();
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = roomy(shell);
        let other = relay(&s);
        let said = || s.store().get_glance_all().iter().any(|row| row.more.contains("its page at Steam asks for"));
        let answer = needs.on(&Computer { memory: Some(4 << 30), ..Computer::unknown(&here) });
        s.app.show_can_run(&s.store(), &s.store().get_app().id, Some(answer));
        assert!(said(), "{shell:?}");
        s.app.open(&s.ui, &other);
        assert_eq!(s.store().get_app().id, other.as_str());
        assert!(said(), "{shell:?}: it went with the source");
        s.app.open(&s.ui, "github:lumen-labs/lumen");
        assert!(!said(), "{shell:?}: it is said of another app");
    }
}

/// What other places say of a game, and what its files here say it is made with, stay while
/// the next source is asked about: they went, and came back when everybody had answered. A
/// version's known holes are the last source's own, and go with it.
#[test]
fn what_others_say_of_a_game_stays_while_its_next_source_is_asked() {
    use crumpet_fetch::made::{Kind, Made, Part};
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let (s, other) = almanac(shell);
        let here = s.store().get_app().id.to_string();
        let mut found = crumpet_fetch::meta::Meta::default();
        let credit = crumpet_fetch::meta::Credit {
            source: "Does It ARM".into(),
            link: String::new(),
            licence: "CC BY 4.0".into(),
            licence_link: String::new(),
            matched: crumpet_fetch::meta::Matched::Repository,
            by: String::new(),
        };
        let hole = crumpet_fetch::meta::security::Advisory {
            id: "GHSA-test-0001".into(),
            aliases: Vec::new(),
            summary: "A crafted file can crash it.".into(),
            severity: "high".into(),
            fixed: "2.1.1".into(),
            credit: credit.clone(),
        };
        found.security = Some(crumpet_fetch::meta::security::Security {
            version: "2.1.0".into(),
            asked: Vec::new(),
            advisories: vec![hole],
            credit: credit.clone(),
        });
        found.apple_chips = Some(crumpet_fetch::meta::arm::Report {
            runs: crumpet_fetch::meta::arm::Runs::Native,
            since: String::new(),
            said: String::new(),
            credit,
        });
        s.app.show_borrowed(&s.store(), &here, &found, None);
        let part = Part { kind: Kind::Upscaling, name: "NVIDIA DLSS", id: "SDK.NVIDIA_DLSS", deduced: false };
        s.app.show_made(&s.store(), &here, Some(Made { parts: vec![part], whole: true }));
        let told = |ui: &AppWindow| {
            let store = ui.global::<Store>();
            let made = store.get_borrowed_facts().iter().any(|fact| fact.value == "NVIDIA DLSS");
            let glance: Vec<String> = store.get_glance_all().iter().map(|row| row.title.to_string()).collect();
            let has = |title: &str| glance.iter().any(|one| one == title);
            (made, has("On Apple's chips"), has("1 known vulnerability"))
        };
        assert_eq!(told(&s.ui), (true, true, true), "{shell:?}: to begin with");
        // Looked at as Wikidata is asked, once the page is the other source's.
        let during: Rc<std::cell::RefCell<Vec<(bool, bool, bool)>>> = Rc::default();
        let (seen, ui, to) = (during.clone(), s.ui.as_weak(), other.clone());
        LOOK.with(|look| {
            *look.borrow_mut() = Some(Rc::new(move |url| {
                let ui = ui.unwrap();
                if url.contains("wikidata.org") && ui.global::<Store>().get_app().id == to.as_str() {
                    seen.borrow_mut().push(told(&ui));
                }
            }))
        });
        s.store().invoke_switch_source(other.as_str().into());
        LOOK.with(|look| *look.borrow_mut() = None);
        let first = *during.borrow().first().expect("Wikidata is asked about the other source");
        assert_eq!(first, (true, true, false), "{shell:?}: as the other source is asked about");
        // (Nothing is installed: once its files have been looked for, nothing is said of them.)
        let made = s.store().get_borrowed_facts().iter().any(|fact| fact.value == "NVIDIA DLSS");
        assert!(!made, "{shell:?}: what is not there any more is taken away");
    }
}

/// A made-up app of this test's own, on GitHub and on Flathub: what the made-up network
/// says of two other apps, under its ids.
struct Almanac;

const ALMANAC: [(&str, &str); 2] =
    [("lumen-labs/almanac", "lumen-labs/lumen"), ("org.halyard.Almanac", "io.quillpad.Quillpad")];

impl Http for Almanac {
    fn get(&self, url: &str) -> crumpet_fetch::Result<String> {
        let asked = ALMANAC.iter().fold(url.to_string(), |url, (here, there)| url.replace(here, there));
        let said = Watched.get(&asked)?;
        Ok(ALMANAC.iter().fold(said, |said, (here, there)| said.replace(there, here)))
    }
    fn download(
        &self,
        url: &str,
        to: &std::path::Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> crumpet_fetch::Result<String> {
        Watched.download(url, to, progress)
    }
}

/// Its page on GitHub, and its id on Flathub. (Which entries are one app is known to the whole
/// program: another test's search may take the made-up network's own apps apart meanwhile.)
fn almanac(shell: Shell) -> (Session, String) {
    use crumpet_fetch::merge::Member;
    let (first, other) = ("github:lumen-labs/almanac", "flathub:org.halyard.Almanac");
    let s = asking(shell, Arc::new(Almanac));
    let member = |id: &str, label: &str, named_by| Member { id: id.into(), label: label.into(), named_by };
    let one = vec![member(first, "GitHub", vec![other.to_string()]), member(other, "Flathub", Vec::new())];
    crumpet_fetch::merge::restore(vec![one]);
    s.app.open(&s.ui, first);
    assert_eq!(s.store().get_app().id, first, "{shell:?}");
    (s, other.to_string())
}

/// The add-ons stay on the page until the source chosen has said which it has: taken down for
/// that moment, they threw a TV's remote off their tab.
#[test]
fn add_ons_stay_while_another_source_is_asked_for_its_own() {
    for shell in [Shell::Desktop, Shell::Tv] {
        let (s, other) = almanac(shell);
        let card = s.store().get_app();
        s.store().set_add_ons(ModelRc::new(VecModel::from(vec![card.clone()])));
        s.store().set_made_for_it(ModelRc::new(VecModel::from(vec![card])));
        let during: Rc<std::cell::RefCell<Vec<(usize, usize)>>> = Rc::default();
        let (seen, ui, to) = (during.clone(), s.ui.as_weak(), other.clone());
        LOOK.with(|look| {
            *look.borrow_mut() = Some(Rc::new(move |_| {
                let ui = ui.unwrap();
                let store = ui.global::<Store>();
                if store.get_app().id == to.as_str() {
                    seen.borrow_mut().push((store.get_add_ons().row_count(), store.get_made_for_it().row_count()));
                }
            }))
        });
        s.store().invoke_switch_source(other.as_str().into());
        LOOK.with(|look| *look.borrow_mut() = None);
        assert_eq!(s.store().get_app().id, other.as_str(), "{shell:?}");
        assert_eq!(during.borrow().first(), Some(&(1, 1)), "{shell:?}");
        assert!(s.store().get_add_ons_free(), "{shell:?}: Flathub's are not sold");
        // Then they are those of the source that was chosen: it has none that others made.
        assert_eq!(s.store().get_made_for_it().row_count(), 0, "{shell:?}");
    }
}

/// A source that does not answer once it has been chosen: the page says so, with nothing on
/// it of the source before; Compare says which did not answer, and asks it again later.
#[test]
fn a_source_that_does_not_answer_is_said_to_be_silent() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = watched(shell);
        let other = lumen(&s);
        let silent = |s: &Session| -> Vec<String> {
            let sources = s.store().get_compare_sources();
            sources.iter().filter(|source| source.silent).map(|source| source.id.to_string()).collect()
        };
        CUT_OFF.with(|off| off.set(true));
        s.store().invoke_open_compare();
        let asked: Vec<String> = tabs(&s).iter().filter(|tab| !tab.on).map(|tab| tab.id.to_string()).collect();
        assert!(asked.contains(&other), "{shell:?}: {asked:?}");
        assert_eq!(silent(&s), asked, "{shell:?}: those that were asked and said nothing");
        assert!(!rows(&s).iter().any(|row| row.cells.iter().any(|cell| cell.asking)), "{shell:?}: nor waited for");
        CUT_OFF.with(|off| off.set(false));
        s.store().invoke_open_compare();
        assert!(silent(&s).is_empty(), "{shell:?}: opened again, it is asked again: {:?}", silent(&s));
        // The same page shown again under it: what the sources said still stands.
        let here = s.store().get_app().id.to_string();
        s.app.open(&s.ui, &here);
        assert!(!rows(&s).iter().any(|row| row.cells.iter().any(|cell| cell.asking)), "{shell:?}: still answered");

        let s = watched(shell);
        let other = lumen(&s);
        let id = s.store().get_app().id.to_string();
        s.app.show_borrowed(&s.store(), &id, &with_two_step(), None);
        assert!(s.store().get_service_safety().row_count() > 0, "{shell:?}");
        CUT_OFF.with(|off| off.set(true));
        s.store().invoke_switch_source(other.as_str().into());
        assert_eq!((s.store().get_app().id.as_str(), s.store().get_switching_to().as_str()), (other.as_str(), ""));
        assert_eq!(s.store().get_service_safety().row_count(), 0, "{shell:?}: nor what is known of its service");
        assert!(!s.store().get_details_error().is_empty(), "{shell:?}: the page says it could not be had");
        assert_eq!(s.store().get_options().row_count(), 0, "{shell:?}: and has nothing of the last source");
        s.store().invoke_open_compare();
        assert!(silent(&s).contains(&other), "{shell:?}: the page's own source too: {:?}", silent(&s));
        CUT_OFF.with(|off| off.set(false));
    }
}

#[test]
fn the_page_stays_until_the_other_source_has_answered() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = watched(shell);
        let other = lumen(&s);
        let before = page_of(&s.ui);
        assert!(before.options > 0 && !before.version.is_empty(), "{shell:?}: a whole page to begin with: {before:?}");
        let during: Rc<std::cell::RefCell<Vec<(Page, String, bool)>>> = Rc::default();
        let (seen, ui) = (during.clone(), s.ui.as_weak());
        LOOK.with(|look| {
            *look.borrow_mut() = Some(Rc::new(move |_| {
                let ui = ui.unwrap();
                let to = ui.global::<Store>().get_switching_to().to_string();
                let marked = ui.global::<Store>().get_source_tabs().iter().any(|tab| tab.on && tab.id == to.as_str());
                seen.borrow_mut().push((page_of(&ui), to, marked));
            }))
        });
        s.store().invoke_switch_source(other.as_str().into());
        LOOK.with(|look| *look.borrow_mut() = None);
        let during = during.borrow();
        let (page, to, marked) = during.first().expect("the other source was asked");
        assert_eq!(*page, before, "{shell:?}: nothing of the page went while the other source was asked");
        assert_eq!(to.as_str(), other, "{shell:?}");
        assert!(marked, "{shell:?}: the source chosen is marked at once");
        // And then all of it is the other source's.
        assert_eq!(s.store().get_app().id.as_str(), other, "{shell:?}");
        assert_eq!(s.store().get_switching_to(), "", "{shell:?}");
        assert!(s.store().get_options().row_count() > 0, "{shell:?}");
        assert_eq!(tabs(&s).iter().filter(|tab| tab.on).count(), 1, "{shell:?}");
    }
}

/// The last source's description stands until the new one's own is here. Its links do not:
/// going later, they would move the others from under a remote's highlight.
#[test]
fn a_late_description_moves_no_link_that_is_there() {
    let s = watched(Shell::Tv);
    let other = lumen(&s);
    s.store().set_about("Tour https://old.example/tour and chat https://old.example/chat".into());
    type Links = Vec<(bool, Vec<String>)>;
    let during: Rc<std::cell::RefCell<Links>> = Rc::default();
    let links = |ui: &AppWindow| -> Vec<String> {
        ui.global::<Store>().get_about_links().iter().map(|link| link.to_string()).collect()
    };
    let (seen, ui, now) = (during.clone(), s.ui.as_weak(), other.clone());
    LOOK.with(|look| {
        *look.borrow_mut() = Some(Rc::new(move |_| {
            let ui = ui.unwrap();
            if ui.global::<Store>().get_app().id == now.as_str() {
                let old = ui.global::<Store>().get_about().contains("old.example");
                seen.borrow_mut().push((old, links(&ui)));
            }
        }))
    });
    s.store().invoke_switch_source(other.as_str().into());
    LOOK.with(|look| *look.borrow_mut() = None);
    let during = during.borrow();
    assert!(during.iter().any(|(old, links)| *old && !links.is_empty()), "links beside the last description");
    let mut before: Vec<String> = Vec::new();
    for (_, now) in during.iter().chain([&(false, links(&s.ui))]) {
        assert!(now.starts_with(&before), "{before:?} became {now:?}");
        assert!(!now.iter().any(|link| link.contains("old.example")), "{now:?}");
        before = now.clone();
    }
}

/// While another source is asked, the buttons are still the old one's: pressed then, they
/// do nothing, so that nobody gets the app from a source they have just left.
#[test]
fn nothing_is_installed_from_a_source_that_was_just_left() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        let other = relay(&s);
        let was = s.store().get_app().id.to_string();
        let asked = Rc::new(Cell::new(0));
        let count = asked.clone();
        s.store().on_install(move |_| count.set(count.get() + 1));
        let press = |s: &Session| {
            let root = s.ui.root_element();
            let main = root
                .query_descendants()
                .match_predicate(|one| {
                    one.accessible_role() == Some(slint::private_unstable_api::re_exports::AccessibleRole::Button)
                        && one.accessible_label().is_some_and(|label| label.starts_with("Install"))
                        && !one.accessible_label().is_some_and(|label| label.starts_with("Installing from"))
                })
                .find_first()
                .expect("the main button");
            main.invoke_accessible_default_action();
        };
        s.store().set_switching_to(other.as_str().into());
        press(&s);
        assert_eq!(asked.get(), 0, "{shell:?}: {was} was left");
        s.store().set_switching_to("".into());
        press(&s);
        assert_eq!(asked.get(), 1, "{shell:?}: and it is the button that installs");
        // Whatever else asks for it (a file's own row, one that was left out, the answer to
        // a question): the store itself refuses.
        let s = start("linux-x64-arch", shell);
        s.app.open_named(&s.ui, "github:relay-app/relay");
        assert!(s.store().get_hidden().row_count() > 0, "{shell:?}: files that were left out");
        s.store().set_switching_to(other.as_str().into());
        s.store().invoke_download_hidden(0);
        assert_eq!(s.store().get_toast(), "", "{shell:?}: nothing was fetched");
        for at in 0..s.store().get_options().row_count() as i32 {
            s.store().invoke_install(at);
        }
        assert_eq!(s.store().get_install_state(), 0, "{shell:?}: nor installed");
        assert!(s.store().get_toast().contains("could not be installed"), "{shell:?}: and it is said");
        // The page shown again meanwhile does not undo what was chosen.
        s.app.open(&s.ui, "github:relay-app/relay");
        assert_eq!(s.store().get_switching_to(), other.as_str(), "{shell:?}");
        s.store().set_switching_to("".into());
        s.store().invoke_install(0);
        assert_ne!(s.store().get_install_state(), 0, "{shell:?}: and now it is");
    }
}

/// The tab that was open under the sources stays open, and a new page begins on its first.
#[test]
fn the_part_of_the_page_being_read_stays_open() {
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = start("linux-x64-arch", shell);
        s.ui.window().set_size(slint::LogicalSize::new(if shell == Shell::Mobile { 760.0 } else { 1280.0 }, 2400.0));
        let other = relay(&s);
        s.click("About");
        assert!(s.has("Information"), "{shell:?}");
        s.store().invoke_switch_source(other.as_str().into());
        assert_eq!(s.store().get_app().id.as_str(), other);
        assert!(s.has("Information"), "{shell:?}: still on About");
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(!s.has("Information"), "{shell:?}: another app's page begins on Overview");
        // (Drawn before the way back is taken, as a person sees it.)
        wait(100);
        s.app.details_back(&s.ui);
        assert_eq!(s.store().get_app().id.as_str(), other, "{shell:?}");
        assert!(s.has("Information"), "{shell:?}: and come back to, it is on About as it was left");
    }
}

/// A page is known by its app in whatever letters it was asked for: GitHub's own name of a
/// project often has others, and Back asks by that one.
#[test]
fn a_page_is_the_same_in_other_letters() {
    let s = start("linux-x64-arch", Shell::Desktop);
    let key = |id: &str| {
        s.app.open(&s.ui, id);
        s.store().get_page_key().to_string()
    };
    let asked = key("github:Relay-App/Relay");
    assert_ne!(key("github:tidewave/tidewave"), asked);
    assert_eq!(key("github:relay-app/relay"), asked);
}

/// On a TV, with the remote on the row "Technical details" when the other source answers: it
/// is on it still, and OK opens that and does nothing else.
#[test]
fn on_a_tv_the_remote_stays_on_its_row() {
    let s = start("linux-x64-arch", Shell::Tv);
    let other = relay(&s);
    s.activate("About");
    s.tv_down_to("Technical details");
    s.store().invoke_switch_source(other.as_str().into());
    wait(1000);
    assert_eq!(s.store().get_app().id.as_str(), other);
    assert_eq!(s.focused().as_deref(), Some("Technical details"));
    s.press(Key::Return);
    let reader =
        |s: &Session| s.ui.root_element().query_descendants().match_inherits("TvReader").find_first().is_some();
    assert!(reader(&s), "OK opens what the remote is on");
}

/// Something of the last source's, open to be read, is shut when the page changes; and the
/// remote is never on one of the checks that the new source has none of.
#[test]
fn on_a_tv_nothing_of_the_last_source_stays_open() {
    let s = start("linux-x64-arch", Shell::Tv);
    let other = relay(&s);
    let things: Vec<_> = s.store().get_glance_all().iter().collect();
    assert!(things.len() > 2);
    let last = things.last().unwrap().title.to_string();
    s.activate("Safety");
    for _ in 0..things.len() + 3 {
        s.press(Key::DownArrow);
        wait(400);
    }
    let on = s.focused().unwrap_or_default();
    assert!(on.starts_with(&last), "on the last of them: {on:?}, not {last:?}");
    s.press(Key::Return);
    wait(400);
    let reader =
        |s: &Session| s.ui.root_element().query_descendants().match_inherits("TvReader").find_first().is_some();
    assert!(reader(&s), "it is open to be read");
    s.store().invoke_switch_source(other.as_str().into());
    wait(1000);
    assert!(!reader(&s), "and is not once the page is another source's");
    assert!(s.focused().is_some_and(|on| !on.is_empty()), "the remote is on something");
    // Fewer of them than there were.
    s.store().set_glance_all(slint::ModelRc::new(slint::VecModel::from(things[..2].to_vec())));
    wait(400);
    let on = s.focused().unwrap_or_default();
    assert!(things[..2].iter().any(|thing| on.contains(thing.title.as_str())), "on one that is there: {on:?}");
    // Nor do its credits, which the next source's may stand in another order than.
    let back = tabs(&s).iter().find(|tab| !tab.on && tab.torrents == 0).unwrap().id.clone();
    let credit = crumpet_market::Credit { source: "A place".into(), ..Default::default() };
    s.store().set_credits(slint::ModelRc::new(slint::VecModel::from(vec![credit])));
    s.activate("About");
    wait(400);
    for _ in 0..40 {
        if s.tv_on("Credits") {
            break;
        }
        s.press(Key::DownArrow);
        wait(400);
    }
    s.press(Key::Return);
    wait(400);
    const HOW: &str = "Up and Down to choose. OK opens its page, Back closes.";
    assert!(s.has(HOW), "the credits are open");
    s.store().invoke_switch_source(back);
    wait(1000);
    assert!(!s.has(HOW), "and are not once the page is another source's");
}

/// Closed and opened again on a TV, a page has the remote on its main button: also where its
/// source was changed the last time, from the row of them.
#[test]
fn on_a_tv_a_page_opened_again_begins_on_its_main_button() {
    let s = start("linux-x64-arch", Shell::Tv);
    let other = relay(&s);
    let first = s.store().get_app().id.to_string();
    let main = s.focused().expect("the main button");
    assert!(main.starts_with("Install"), "{main}");
    for again in [&first, &other] {
        s.app.open_named(&s.ui, &first);
        wait(400);
        s.press(Key::UpArrow);
        s.store().invoke_switch_source(other.as_str().into());
        wait(400);
        let on = s.focused().unwrap_or_default();
        assert!(!on.starts_with("Install"), "the remote is on the sources: {on:?}");
        s.store().invoke_close_details();
        wait(400);
        assert!(!s.store().get_details_open());
        s.app.open_named(&s.ui, again);
        wait(400);
        let on = s.focused().unwrap_or_default();
        assert!(on.starts_with("Install"), "{again}: {on:?}");
        // And from there a source is chosen as it was the first time.
        s.press(Key::UpArrow);
        let to = if again == &first { &other } else { &first };
        s.store().invoke_switch_source(to.as_str().into());
        wait(400);
        let on = s.focused().unwrap_or_default();
        assert!(!on.starts_with("Install"), "{again}: the remote stays on the sources: {on:?}");
        s.store().invoke_close_details();
        wait(400);
    }
}

/// An install that fails while its page is on its way to another source: said in a line, and
/// why is on its page when that is opened again. (It was said on the page that went.)
#[test]
fn a_failure_on_a_page_that_is_being_left_is_said() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = watched(shell);
        s.app.open_named(&s.ui, "github:relay-app/relay");
        let ui = s.ui.as_weak();
        LOOK.with(|look| {
            *look.borrow_mut() =
                Some(Rc::new(move |_| ui.unwrap().global::<Store>().set_switching_to("pacman:relay".into())))
        });
        BREAKS_OFF.with(|off| off.set(true));
        s.store().invoke_install(0);
        LOOK.with(|look| *look.borrow_mut() = None);
        BREAKS_OFF.with(|off| off.set(false));
        assert!(s.store().get_toast().contains("could not be installed"), "{shell:?}: {:?}", s.store().get_toast());
        assert!(s.store().get_corner_failed(), "{shell:?}: and in the corner of every page");
        s.store().set_switching_to("".into());
        s.app.open_named(&s.ui, "github:tidewave/tidewave");
        s.app.open_named(&s.ui, "github:relay-app/relay");
        assert_eq!(s.store().get_install_state(), 3, "{shell:?}");
        assert!(!s.store().get_install_message().is_empty(), "{shell:?}: its page says why");
    }
}

/// Every source says what it asks for the app, not only the one the page is on; one that
/// is installed or owned says that too.
#[test]
fn every_source_says_its_price_whichever_the_page_is_on() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = roomy(shell);
        let other = relay(&s);
        for _ in 0..2 {
            for tab in tabs(&s).iter().filter(|tab| tab.torrents == 0) {
                assert_eq!(tab.price, "Free", "{shell:?}: {} on {}", tab.label, s.store().get_app().id);
            }
            let drawn = s.store().get_source_tabs().iter().filter(|tab| tab.price == "Free").count();
            let free = s.labelled("Free").len();
            assert!(free >= drawn, "{shell:?}: {free} of {drawn} on screen");
            s.store().invoke_switch_source(other.as_str().into());
        }
        s.store().invoke_install(0);
        let on = tabs(&s).into_iter().find(|tab| tab.on).unwrap();
        assert_eq!((on.fact.as_str(), on.price.as_str(), on.state), ("Installed", "Free", 1), "{shell:?}");
    }
}

/// Press what ends the row of sources: "Compare", or "N more" where they do not all fit.
fn open_compare(s: &Session) {
    let all = s.store().get_source_tabs().row_count();
    let more = (1..all).flat_map(|n| {
        let many = if n == 1 { "" } else { "s" };
        [format!("{n} more"), format!("{n} more source{many}")]
    });
    let end = std::iter::once("Compare".to_string()).chain(more).find(|label| s.has(label));
    s.activate(&end.expect("the row of sources ends with the way to compare them"));
}

fn rows(s: &Session) -> Vec<CompareRow> {
    s.store().get_compare_rows().iter().collect()
}

/// Compare says what the sources differ in, with each source's own answer; nothing is
/// asked for it before it is opened; and a row that no source answers is not there.
#[test]
fn compare_says_what_the_sources_differ_in() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = roomy(shell);
        relay(&s);
        assert!(
            rows(&s).iter().any(|row| row.cells.iter().any(|cell| cell.asking)),
            "{shell:?}: not asked before it is wanted"
        );
        open_compare(&s);
        let sources: Vec<_> = s.store().get_compare_sources().iter().collect();
        assert!(sources.len() >= 2, "{shell:?}");
        let shown = rows(&s);
        assert!(!shown.iter().any(|row| row.cells.iter().any(|cell| cell.asking)), "{shell:?}: all have answered");
        assert_eq!(shown[0].name, "Price", "{shell:?}");
        for row in &shown {
            assert_eq!(row.cells.row_count(), sources.len(), "{shell:?}: {}", row.name);
            assert!(row.cells.iter().any(|cell| !cell.text.is_empty()), "{shell:?}: {} says nothing", row.name);
            let first = row.cells.row_data(0).unwrap();
            assert!(
                row.price || row.cells.iter().any(|cell| (&cell.text, &cell.note) != (&first.text, &first.note)),
                "{shell:?}: {} is the same at each",
                row.name
            );
            // (To a screen reader each cell is whole: "GitHub, Version: 3.4", on a TV
            // "Version: 3.4".)
            let said = format!("{}: ", row.name);
            let on_screen = s.ui.root_element();
            let on_screen = on_screen
                .query_descendants()
                .match_predicate(move |one| one.accessible_label().is_some_and(|label| label.contains(&said)));
            assert!(on_screen.find_first().is_some(), "{shell:?}: {}", row.name);
        }
        // Each source has its own answer in its own column.
        let version = shown.iter().find(|row| row.name == "Version").expect("their versions differ");
        for (id, is) in [("pacman:relay", "2.1.0-1"), ("github:relay-app/relay", "1.16.0")] {
            let at = sources.iter().position(|source| source.id == id).expect(id);
            let cell = version.cells.row_data(at).unwrap();
            assert_eq!(cell.text.trim_start_matches('v'), is, "{shell:?}: {id}");
            let mark = if id.starts_with("pacman") { 1 } else { 2 };
            assert_eq!(cell.mark, mark, "{shell:?}: {id}: the newest has the tick, an older one is to be minded");
            if shell == Shell::Tv {
                // The remote goes to it, and its facts are on the right.
                (0..sources.len()).for_each(|_| s.press(Key::UpArrow));
                (0..at).for_each(|_| s.press(Key::DownArrow));
                wait(50);
                assert_eq!(
                    s.ui.root_element()
                        .query_descendants()
                        .match_inherits("TvCompareFact")
                        .find_all()
                        .iter()
                        .filter_map(|fact| fact.accessible_label())
                        .filter(|label| label.starts_with("Version: "))
                        .map(|label| label
                            .trim_start_matches("Version: ")
                            .trim_start_matches('v')
                            .split('.')
                            .next()
                            .unwrap_or_default()
                            .to_string())
                        .collect::<Vec<_>>(),
                    [is.split('.').next().unwrap()],
                    "{id}"
                );
            }
        }
        let names: Vec<String> = shown.iter().map(|row| row.name.to_string()).collect();
        for name in ["Version", "Published by"] {
            let same = s.store().get_compare_same();
            assert!(names.iter().any(|row| row == name) || same.contains(name), "{shell:?}: {name}: {names:?}, {same}");
        }
    }
}

/// A source chosen in Compare is the page's, on a desk, a phone and with a remote.
#[test]
fn a_source_is_chosen_in_compare() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = roomy(shell);
        if shell == Shell::Tv {
            // By the remote: up to the sources, along to their end, OK; down to the last, OK.
            s.app.open_named(&s.ui, "pacman:relay");
            wait(50);
            let here = s.store().get_app().id.to_string();
            s.press(Key::UpArrow);
            for _ in 0..s.store().get_source_tabs().row_count() {
                s.press(Key::RightArrow);
            }
            wait(50);
            s.press(Key::Return);
            let title = format!("Where to get {}", s.store().get_app().name);
            assert!(s.has(&title), "{shell:?}: Compare is open");
            let sources: Vec<_> = s.store().get_compare_sources().iter().collect();
            let to = sources.iter().position(|source| source.id != here.as_str()).expect("another source");
            assert!(to > 0, "the page's own is first, so that the remote has to move: {sources:?}");
            for _ in 0..to {
                s.press(Key::DownArrow);
            }
            s.press(Key::Return);
            assert_eq!(s.store().get_app().id, sources[to].id, "{shell:?}");
            wait(50);
            let title = format!("Where to get {}", s.store().get_app().name);
            assert!(!s.has(&title), "{shell:?}: and it is closed");
            continue;
        }
        let other = relay(&s);
        open_compare(&s);
        let label = tabs(&s).iter().find(|tab| tab.id == other.as_str()).unwrap().label.to_string();
        let press = s.ui.root_element().query_descendants().match_inherits("ComparePanel").find_first().expect("open");
        let head = press
            .query_descendants()
            .match_accessible_label(format!("Switch to {label}"))
            .find_first()
            .expect("the source heads its column");
        head.invoke_accessible_default_action();
        assert_eq!(s.store().get_app().id.as_str(), other, "{shell:?}");
    }
}

/// Android would keep an F-Droid app apart. On a Linux it does not, so Compare does not say
/// it is sandboxed there.
#[test]
fn compare_does_not_say_an_android_app_is_sandboxed_on_a_linux() {
    // (Nobody answers for these: what kind of place each source is, is known all the same.)
    let androids = ["fdroid:org.halyard.tidebook", "obtainium:org.halyard.tidebook"];
    let member = |id: &str, label: &str| crumpet_fetch::merge::Member {
        id: id.into(),
        label: label.into(),
        named_by: Vec::new(),
    };
    crumpet_fetch::merge::restore(vec![vec![
        member(androids[0], "F-Droid"),
        member(androids[1], "Obtainium"),
        member("flathub:org.halyard.Tidebook", "Flathub"),
    ]]);
    let s = start("linux-x64-arch+android", Shell::Desktop);
    s.app.open(&s.ui, androids[0]);
    s.store().invoke_open_compare();
    let sources: Vec<String> = s.store().get_compare_sources().iter().map(|source| source.id.to_string()).collect();
    let rows = rows(&s);
    // (Said of both, it would be in the line of what is the same at each, and no row.)
    let sandbox = rows.iter().find(|row| row.name == "Sandbox").expect("it is said of Flathub's alone");
    for android in androids {
        let at = sources.iter().position(|id| id == android).unwrap_or_else(|| panic!("no {android}: {sources:?}"));
        assert_eq!(sandbox.cells.row_data(at).unwrap().text, "", "{android}");
    }
}

/// As many sources are tabs as there is room for, by the width they really take, with
/// what each asks: "N more" is for those that do not fit, and never there beside room for
/// them. The one the page is on is always among them.
#[test]
fn a_source_is_left_to_more_only_where_it_does_not_fit() {
    let source = |at: usize, on: bool| SourceTab {
        id: format!("made-up:{at}").into(),
        label: format!("S{at}").into(),
        fact: "Free".into(),
        price: "Free".into(),
        on,
        ..Default::default()
    };
    for shell in [Shell::Desktop, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        // (Under test every letter is as wide as the widest: fewer on a TV.)
        let n = if shell == Shell::Tv { 4 } else { 6 };
        let mut most = 0;
        for width in if shell == Shell::Tv { vec![1280.0, 1920.0] } else { vec![820.0, 1000.0, 1280.0, 1600.0, 2000.0] }
        {
            for on in [0, n - 1] {
                let height = if shell == Shell::Tv { width * 0.5625 } else { 1100.0 };
                s.ui.window().set_size(slint::LogicalSize::new(width, height));
                let all = || {
                    slint::ModelRc::new(slint::VecModel::from(
                        (0..n).map(|at| source(at, at == on)).collect::<Vec<_>>(),
                    ))
                };
                s.store().set_source_at(on as i32);
                s.store().set_source_tabs(all());
                s.store().set_source_list(all());
                wait(50);
                let what = format!("{shell:?}, {width} wide, on the {on}th");
                let words = |label: &str, on: bool| match (shell, on) {
                    (Shell::Tv, true) => format!("From {label}"),
                    (Shell::Tv, false) => format!("Show it from {label}"),
                    (_, true) => format!("Installing from {label}"),
                    (_, false) => format!("Switch to {label}"),
                };
                let tab = |at: usize| s.labelled(&words(&source(at, false).label, at == on)).into_iter().next();
                let drawn: Vec<usize> = (0..n).filter(|at| tab(*at).is_some()).collect();
                assert!(drawn.contains(&on), "{what}: the page's own is there: {drawn:?}");
                let more = match shell {
                    Shell::Tv => {
                        format!("{} more source{}", n - drawn.len(), if drawn.len() + 1 == n { "" } else { "s" })
                    }
                    _ => format!("{} more", n - drawn.len()),
                };
                let last = if drawn.len() == n { "Compare".to_string() } else { more };
                let end = s.labelled(&last).into_iter().next();
                let end = end.unwrap_or_else(|| panic!("{what}: {drawn:?} and no {last:?}"));
                // Nothing runs under the column beside it, or out of the window.
                let right = end.absolute_position().x + end.size().width;
                let things = format!("All {} things about it", s.store().get_glance_all().row_count());
                let edge = match s.labelled(&things).first().filter(|_| width > 1200.0) {
                    Some(column) => column.absolute_position().x,
                    None => width,
                };
                assert!(right <= edge + 0.5, "{what}: the row ends at {right}, past {edge}");
                // (All these names are as long as each other: one more would need as much
                // room again as one of those that are there.)
                let wide = tab(drawn[0]).unwrap().size().width;
                // (And "Compare" is longer than "1 more", and the row keeps clear of the
                // column, whose words begin inside it.)
                let spare = if shell == Shell::Tv { 80.0 } else { 40.0 };
                assert!(
                    drawn.len() == n || right + wide > edge - spare,
                    "{what}: room for one more: {right} of {edge}"
                );
                most = most.max(drawn.len());
            }
        }
        assert_eq!(most, n, "{shell:?}: where there is room, all of them are there");
    }
}

/// At one place only, that place says what it asks too, a sale whole.
#[test]
fn the_only_source_says_its_price() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        s.app.open(&s.ui, "steam:4100010");
        assert_eq!(s.store().get_source_tabs().row_count(), 0, "{shell:?}: Steam alone has it");
        // (Without Steam here the main button is for getting Steam, and says no price.)
        assert!(s.has("$5.99") && s.has("Usually $19.99") && s.has("−70%"), "{shell:?}");
    }
}

fn made_up(n: usize, on: usize) -> slint::ModelRc<SourceTab> {
    let one = |at: usize| SourceTab {
        id: format!("made-up:{at}").into(),
        label: format!("S{at}").into(),
        fact: "Free".into(),
        price: "Free".into(),
        why: format!("Why S{at}").into(),
        on: at == on,
        ..Default::default()
    };
    slint::ModelRc::new(slint::VecModel::from((0..n).map(one).collect::<Vec<_>>()))
}

/// With a remote: along the row, where the page's own source stands in the last place there
/// is room for, OK asks for the one the remote is on and no other, and the row's end opens
/// Compare. There the remote stays on its source when the list comes in another order.
#[test]
fn the_remote_is_on_the_source_it_shows() {
    let s = start("linux-x64-arch", Shell::Tv);
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 720.0));
    let asked: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = asked.clone();
    s.store().on_switch_source(move |id| into.borrow_mut().push(id.to_string()));
    // (More than there is room for with any system's letters.)
    let n = 14;
    s.store().set_source_at(n - 1);
    s.store().set_source_tabs(made_up(n as usize, n as usize - 1));
    s.store().set_source_list(made_up(n as usize, n as usize - 1));
    wait(50);
    let drawn = (0..n - 1).filter(|at| s.has(&format!("Show it from S{at}"))).count();
    assert!(drawn > 0 && drawn < n as usize - 1, "some of them fit, and not all: {drawn}");
    s.press(Key::UpArrow);
    // On the page's own, OK does nothing; to its left is the last of those before it.
    s.press(Key::Return);
    assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
    s.press(Key::LeftArrow);
    s.press(Key::Return);
    assert_eq!(*asked.borrow(), [format!("made-up:{}", drawn - 1)]);
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    s.press(Key::Return);
    wait(50);
    assert!(s.has("Where to get Tidewave"), "the row's end opens Compare");
    s.press(Key::DownArrow);
    wait(50);
    assert!(s.has("S1. Why S1"), "the remote is on the second");
    // The second has become the last.
    let mut other: Vec<SourceTab> = made_up(n as usize, n as usize - 1).iter().collect();
    let second = other.remove(1);
    other.push(second);
    s.store().set_source_list(slint::ModelRc::new(slint::VecModel::from(other)));
    wait(50);
    assert!(s.has("S1. Why S1"), "and still is, wherever it stands now");
    s.press(Key::Return);
    assert_eq!(asked.borrow().last().unwrap(), "made-up:1");
}

/// With a keyboard: the column it is on keeps it when the columns change places, and one
/// out of sight to the side comes into view for it.
#[test]
fn the_keyboard_stays_on_its_source_in_compare() {
    let s = start("linux-x64-arch", Shell::Desktop);
    // (A search is what tells which entries are one app: it has tabs only after one.)
    s.app.search(&s.ui, "relay");
    s.app.open_named(&s.ui, "pacman:relay");
    s.ui.window().set_size(slint::LogicalSize::new(1280.0, 1600.0));
    wait(50);
    open_compare(&s);
    wait(50);
    let sources = s.store().get_compare_sources();
    let (first, second) = (sources.row_data(0).unwrap(), sources.row_data(1).unwrap());
    let name = format!("Switch to {}", second.label);
    let column = |s: &Session| {
        let panel = s.ui.root_element().query_descendants().match_inherits("ComparePanel").find_first().unwrap();
        panel.query_descendants().match_accessible_label(&name).find_first().unwrap().absolute_position().x
    };
    // (The tab above has the same name: on past it, to the one in Compare.)
    let mut on = 0;
    for _ in 0..200 {
        s.press(Key::Tab);
        on += usize::from(s.focused().as_deref() == Some(name.as_str()));
        if on == 2 {
            break;
        }
    }
    assert_eq!(on, 2, "the keyboard gets to its column");
    let was = column(&s);
    sources.set_row_data(0, second);
    sources.set_row_data(1, first);
    wait(50);
    assert!(column(&s) < was, "it stands before the other now");
    assert_eq!(s.focused().as_deref(), Some(name.as_str()), "and has the keyboard still");
    s.press(Key::Return);
    assert!(name.ends_with(tabs(&s).iter().find(|tab| tab.on).unwrap().label.as_str()), "OK takes that one");
}

/// One store and torrents: Compare tells what the store has, and names the torrents apart.
#[test]
fn one_store_beside_torrents_is_told_of_too() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = roomy(shell);
        s.app.open(&s.ui, "github:tidewave/tidewave");
        let both = || {
            slint::ModelRc::new(slint::VecModel::from(vec![
                SourceTab {
                    id: "github:tidewave/tidewave".into(),
                    label: "GitHub".into(),
                    fact: "Free".into(),
                    price: "Free".into(),
                    on: true,
                    ..Default::default()
                },
                SourceTab {
                    id: "torrent:0123456789012345678901234567890123456789".into(),
                    label: "Torrents".into(),
                    fact: "2".into(),
                    torrents: 2,
                    ..Default::default()
                },
            ]))
        };
        s.store().set_source_list(both());
        s.store().set_source_tabs(both());
        wait(50);
        open_compare(&s);
        assert_eq!(s.store().get_compare_sources().row_count(), 1, "{shell:?}: a torrent is no store's offer");
        assert!(rows(&s).iter().any(|row| row.name == "Version"), "{shell:?}");
        let said = s.ui.root_element();
        let said = said
            .query_descendants()
            .match_predicate(|one| one.accessible_label().is_some_and(|label| label.contains("Version: ")));
        assert!(said.find_first().is_some(), "{shell:?}: and what it has is on screen");
    }
}

/// Much the same apps are like it, whichever source it comes from: their pictures stay, and
/// are not taken down to be fetched and put back. One that was not there has none yet.
#[test]
fn the_pictures_of_similar_apps_stay_when_the_source_is_changed() {
    // (Two entries with similar apps, made one for this test: no other opens them.)
    let (first, other) = ("web:luna.amazon.com", "web:play.geforcenow.com");
    let member = |id: &str| crumpet_fetch::merge::Member { id: id.into(), label: "Web".into(), named_by: Vec::new() };
    crumpet_fetch::merge::restore(vec![vec![member(first), member(other)]]);
    let s = start("linux-x64-arch", Shell::Desktop);
    s.app.open(&s.ui, first);
    wait(50);
    let before: Vec<AppCard> = s.store().get_similar().iter().collect();
    let picture = |width| slint::Image::from_rgba8(slint::SharedPixelBuffer::new(width, 4));
    // (Each a width of its own, to tell them apart.)
    let pictures: Vec<slint::Image> = (0..before.len()).map(|row| picture(4 + row as u32)).collect();
    s.store().set_similar_pictures(slint::ModelRc::new(slint::VecModel::from(pictures)));
    s.store().invoke_switch_source(other.into());
    assert_eq!(s.store().get_app().id, other);
    let pictures = s.store().get_similar_pictures();
    let mut stayed = 0;
    for (row, card) in s.store().get_similar().iter().enumerate() {
        let width = pictures.row_data(row).unwrap_or_default().size().width;
        let was = before.iter().position(|old| old.id == card.id);
        assert_eq!(width, was.map_or(0, |was| 4 + was as u32), "{}", card.id);
        stayed += u32::from(was.is_some());
    }
    assert!(stayed > 0, "some are like both");
    // Another app's page has none of them.
    s.app.open(&s.ui, "flathub:org.sundial.Sundial");
    assert!(s.store().get_similar_pictures().iter().all(|picture| picture.size().width == 0));
}
