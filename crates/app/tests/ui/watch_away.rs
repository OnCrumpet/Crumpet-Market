//! Movies and TV where those who are asked do not answer, or have more than one page to
//! give: the demo, with a hand on the line.

use super::remote::settle;
use super::*;
use crumpet_fetch::demo::{self, watch as made, DemoHttp};
use crumpet_fetch::http::Http;
use crumpet_fetch::{Catalog, Error, Result};
use crumpet_market::{CatalogFactory, Watch};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

const HERE: &str = r#"{"settings":{"welcomed":true,"reduce_motion":true}}"#;

/// The line to everybody who is asked.
#[derive(Default)]
struct Line {
    /// Nobody answers.
    down: AtomicBool,
    /// Each page of a service's list has only the first title of it, and says that there is
    /// more, until that many were given.
    pages: AtomicUsize,
    /// How many pictures the person's own server was asked for, where it is reached over https.
    from_home: AtomicUsize,
}

/// The demo's server, at an address like that of anybody's pictures.
const OVER_HTTPS: &str = "https://home.example.org";

fn at_demo(url: &str) -> String {
    url.replacen(OVER_HTTPS, made::SERVER, 1)
}

struct Held(Arc<Line>);

thread_local! {
    /// What happens while the next picture of the person's own server is on its way.
    static MEANWHILE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

impl Held {
    fn up(&self) -> Result<()> {
        match self.0.down.load(Ordering::SeqCst) {
            true => Err(Error::Network("No connection. Check your internet connection.".into())),
            false => Ok(()),
        }
    }
}

impl Http for Held {
    fn get(&self, url: &str) -> Result<String> {
        self.up()?;
        DemoHttp.get(&at_demo(url))
    }
    fn get_private(&self, url: &str) -> Result<String> {
        self.up()?;
        DemoHttp.get_private(&at_demo(url))
    }
    fn get_signed(&self, url: &str, authorization: &str) -> Result<String> {
        self.up()?;
        DemoHttp.get_signed(&at_demo(url), authorization)
    }
    fn get_with_key(&self, url: &str, header: &str, key: &str) -> Result<String> {
        self.up()?;
        let said = DemoHttp.get_with_key(url, header, key)?;
        let left = self.0.pages.load(Ordering::SeqCst);
        if left == 0 || !url.contains("/shows/search/filters") {
            return Ok(said);
        }
        self.0.pages.store(left - 1, Ordering::SeqCst);
        let mut page: serde_json::Value = serde_json::from_str(&said).unwrap();
        page["shows"].as_array_mut().unwrap().truncate(1);
        page["hasMore"] = true.into();
        page["nextCursor"] = format!("{left}:next").into();
        Ok(page.to_string())
    }
    fn post_signed(&self, url: &str, authorization: &str, body: &str) -> Result<String> {
        self.up()?;
        DemoHttp.post_signed(&at_demo(url), authorization, body)
    }
    fn download(&self, url: &str, dest: &Path, progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<String> {
        self.up()?;
        let from_home = url.starts_with(OVER_HTTPS);
        if from_home {
            self.0.from_home.fetch_add(1, Ordering::SeqCst);
        }
        if let Some(meanwhile) = MEANWHILE.with(|next| next.borrow_mut().take_if(|_| from_home)) {
            meanwhile();
            // (Its folder may be gone, and be made again for the next one just then.)
            std::fs::create_dir_all(dest.parent().unwrap())?;
        }
        DemoHttp.download(&at_demo(url), dest, progress)
    }
}

fn start_held(shell: Shell) -> (Session, Arc<Line>) {
    let line = Arc::new(Line::default());
    let held = line.clone();
    let factory: CatalogFactory = Arc::new(move |platform, _settings, _token, _dirs| {
        Arc::new(Catalog::new(platform.clone(), Arc::new(Held(held.clone())), demo::index()))
    });
    ANSWERS.with(|answers| *answers.borrow_mut() = Some(factory));
    let preset = if shell == Shell::Tv { "linux-tv" } else { "linux-x64-arch" };
    let s = start_with(preset, shell, Some(HERE));
    ANSWERS.with(|answers| *answers.borrow_mut() = None);
    settle();
    (s, line)
}

fn to_the_tab(s: &Session, shell: Shell) {
    match shell {
        Shell::Tv => s.tv_tab("Movies & TV"),
        _ => s.click("Movies & TV"),
    }
    settle();
}

/// The remote goes down until it is on `name`.
fn down_to(s: &Session, name: &str) {
    for _ in 0..12 {
        if s.focused().is_some_and(|on| on.starts_with(name)) {
            return;
        }
        s.press(Key::DownArrow);
        settle();
    }
    panic!("{name} was not reached: on {:?}", s.focused());
}

const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];

/// Nobody answers: the rows say so, and are there once somebody does and it is tried again.
#[test]
fn rows_nobody_answers_for_say_so_and_can_be_tried_again() {
    for shell in SHELLS {
        let (s, line) = start_held(shell);
        line.down.store(true, Ordering::SeqCst);
        to_the_tab(&s, shell);
        let states = || s.ui.global::<Watch>().get_rows().iter().map(|row| row.state).collect::<Vec<_>>();
        assert!(states().contains(&2), "{shell:?}: {:?}", states());
        assert!(s.has("Try again"), "{shell:?}");
        line.down.store(false, Ordering::SeqCst);
        if shell == Shell::Tv {
            down_to(&s, "Try again");
            s.press(Key::Return);
        } else {
            s.labelled("Try again")[0].invoke_accessible_default_action();
        }
        settle();
        assert!(states().contains(&0), "{shell:?}: {:?}", states());
        assert!(!s.watch_cards().is_empty(), "{shell:?}");
        // The others are asked again by coming back to the tab.
        s.ui.global::<Watch>().invoke_here();
        settle();
        assert!(!states().contains(&2), "{shell:?}: {:?}", states());
    }
}

/// On a title's page: who has it is not known, rather than nobody, and what was known stays.
#[test]
fn a_title_nobody_answers_for_can_be_tried_again() {
    for shell in SHELLS {
        let (s, line) = start_held(shell);
        to_the_tab(&s, shell);
        line.down.store(true, Ordering::SeqCst);
        if shell == Shell::Tv {
            down_to(&s, "Second Moon");
            s.press(Key::Return);
        } else {
            let card = s.watch_cards().into_iter().find(|card| card.name == "Second Moon").unwrap();
            s.ui.global::<Watch>().invoke_open(card.key);
        }
        settle();
        let watch = s.ui.global::<Watch>();
        assert_eq!((watch.get_view(), watch.get_title().name.as_str()), (3, "Second Moon"), "{shell:?}");
        assert!(watch.get_title_failed() && watch.get_ways().row_count() == 0, "{shell:?}");
        let marked = || watch.get_title().marked;
        if shell == Shell::Tv {
            down_to(&s, "Try again");
            // Still nobody: it is on the same button afterwards.
            s.press(Key::Return);
            settle();
            assert_eq!(s.focused().as_deref(), Some("Try again"));
            // OK twice: the second is meant for the button that was there, not for what has
            // come in its place.
            line.down.store(false, Ordering::SeqCst);
            let gone = || (s.opened.lock().unwrap().len(), s.web_opened.lock().unwrap().len());
            let before = gone();
            s.press(Key::Return);
            s.press(Key::Return);
            assert_eq!((gone(), marked(), watch.get_view()), (before, false, 3));
            settle();
            assert!(s.focused().is_some_and(|on| on.starts_with("Everyone")), "{:?}", s.focused());
            s.press(Key::Return);
            assert_ne!(gone(), before, "after a moment OK is OK again");
        } else {
            s.click("Try again");
            assert!(watch.get_title_failed() && s.has("Try again"), "{shell:?}: and once more");
            line.down.store(false, Ordering::SeqCst);
            s.click("Try again");
        }
        settle();
        assert!(!watch.get_title_failed() && watch.get_ways().row_count() > 0, "{shell:?}");
        assert!(!s.has("Try again"), "{shell:?}");
    }
}

/// One service's list, page by page: more comes by itself, a page nobody gives is asked for
/// again by hand, and where page after page brings next to nothing it is for the person to say.
#[test]
fn a_services_list_goes_on_page_by_page() {
    for shell in SHELLS {
        let (s, line) = start_held(shell);
        s.plugin_page("watch:key");
        let watch = s.ui.global::<Watch>();
        watch.invoke_save_key(made::KEY.into());
        assert_eq!(watch.get_said(), "");
        s.store().set_page(0);
        settle();
        line.pages.store(40, Ordering::SeqCst);
        s.store().invoke_browse_source("watch:netflix".into());
        settle();
        let state = || (watch.get_list_state(), watch.get_list_rests());
        // (As when the end of the list comes into view: with every answer here at once, the
        // page does not see that it is there again.)
        for _ in 0..10 {
            if !watch.get_list_rests() {
                watch.invoke_more();
                settle();
            }
        }
        assert_eq!((watch.get_view(), state()), (1, (0, true)), "{shell:?}: it does not go on by itself for ever");
        let left = line.pages.load(Ordering::SeqCst);
        assert!((25..39).contains(&left), "{shell:?}: {left}");
        // Asked for, and nobody there.
        line.down.store(true, Ordering::SeqCst);
        let press = |words: &str| match shell {
            Shell::Tv => {
                // (Under the words at the top, and after the last cover.)
                for _ in 0..3 {
                    s.press(Key::DownArrow);
                }
                for _ in 0..8 {
                    s.press(Key::RightArrow);
                }
                settle();
                assert_eq!(s.focused().as_deref(), Some(words));
                s.press(Key::Return);
                settle();
            }
            _ => {
                s.click(words);
                settle();
            }
        };
        press("Show more");
        assert_eq!(state().0, 2, "{shell:?}");
        line.down.store(false, Ordering::SeqCst);
        line.pages.store(0, Ordering::SeqCst);
        press("Try again");
        assert_eq!(state(), (0, false), "{shell:?}");
        assert!(!watch.get_list_more() && watch.get_list().row_count() > 1, "{shell:?}: all of it is there");
        assert!(!s.has("Try again") && !s.has("Show more"), "{shell:?}");
    }
}

/// On a TV: Back from a title is the cover it was opened from, in a service's list as well.
#[test]
fn a_remote_comes_back_to_its_place_in_a_list() {
    let (s, _line) = start_held(Shell::Tv);
    to_the_tab(&s, Shell::Tv);
    s.store().invoke_browse_source("watch:netflix".into());
    settle();
    let watch = s.ui.global::<Watch>();
    let list: Vec<String> = watch.get_list().iter().map(|card| card.name.to_string()).collect();
    assert!(watch.get_view() == 1 && list.len() > 2, "{list:?}");
    down_to(&s, &list[0]);
    s.press(Key::RightArrow);
    s.press(Key::RightArrow);
    settle();
    assert!(s.focused().unwrap().starts_with(&list[2]), "{:?}", s.focused());
    s.press(Key::Return);
    settle();
    assert_eq!((watch.get_view(), watch.get_title().name.as_str()), (3, list[2].as_str()));
    s.press(Key::Escape);
    settle();
    assert_eq!(watch.get_view(), 1);
    assert!(s.focused().unwrap().starts_with(&list[2]), "{:?}", s.focused());
}

/// Marked while nobody answers: what is known of it is written down, and no address at home.
#[test]
fn what_is_marked_does_not_keep_an_address_at_home() {
    let (s, line) = start_held(Shell::Desktop);
    s.sign_in_at_home();
    s.store().set_page(0);
    to_the_tab(&s, Shell::Desktop);
    let watch = s.ui.global::<Watch>();
    let own = watch.get_rows().iter().find(|row| row.key.starts_with("own")).expect("their own row");
    // (With somebody to ask, a public picture takes the place of the one at home.)
    line.down.store(true, Ordering::SeqCst);
    for card in own.cards.iter() {
        watch.invoke_open(card.key.clone());
        settle();
        watch.invoke_mark();
        assert!(watch.get_title().marked, "{}", card.name);
        watch.invoke_back();
        settle();
    }
    let list = std::fs::read_to_string(s.dirs.config.join("demo-watchlist.json")).unwrap();
    assert!(list.contains("The Lantern Keeper") && !list.contains("192.168.1.20"), "{list}");
}

/// Signed out while one of the server's pictures is on its way: that one comes too late and is
/// not kept, and the others are not asked for as if they were anybody's, now or later.
#[test]
fn a_servers_pictures_are_nobodys_after_signing_out() {
    let (s, line) = start_held(Shell::Desktop);
    s.sign_in_at(OVER_HTTPS);
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    let ui = s.ui.as_weak();
    MEANWHILE.with(|next| {
        *next.borrow_mut() = Some(Box::new(move || ui.unwrap().global::<Watch>().invoke_sign_out_server(id)));
    });
    s.store().set_page(0);
    to_the_tab(&s, Shell::Desktop);
    assert!(MEANWHILE.with(|next| next.borrow().is_none()), "a picture of theirs was asked for");
    assert_eq!(s.watch().get_servers().row_count(), 0, "and they signed out meanwhile");
    // Away, and back again.
    s.click("Movies & TV");
    settle();
    assert_eq!(s.store().get_home_tab(), 0);
    to_the_tab(&s, Shell::Desktop);
    assert_eq!(s.store().get_home_tab(), 3);
    assert_eq!(line.from_home.load(Ordering::SeqCst), 1, "only the one that was on its way");
    let kept = std::fs::read_dir(s.dirs.cache.join("watch-pictures")).expect("the others are kept").flatten();
    let theirs: Vec<_> =
        kept.map(|entry| entry.file_name()).filter(|name| name.to_string_lossy().starts_with("own-")).collect();
    assert!(theirs.is_empty(), "{theirs:?}");
}

/// The same of the covers of their music.
#[test]
fn a_servers_covers_are_nobodys_after_signing_out() {
    let (s, line) = start_held(Shell::Desktop);
    s.sign_in_at(OVER_HTTPS);
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    let ui = s.ui.as_weak();
    MEANWHILE.with(|next| {
        *next.borrow_mut() = Some(Box::new(move || ui.unwrap().global::<Watch>().invoke_sign_out_server(id)));
    });
    s.store().set_page(0);
    let to_music = || {
        s.store().invoke_show_home_tab(4);
        settle();
    };
    to_music();
    assert!(MEANWHILE.with(|next| next.borrow().is_none()), "a cover of theirs was asked for");
    assert_eq!(s.watch().get_servers().row_count(), 0, "and they signed out meanwhile");
    // Away, and back again.
    s.store().invoke_show_home_tab(0);
    settle();
    to_music();
    assert_eq!(line.from_home.load(Ordering::SeqCst), 1, "only the one that was on its way");
    let kept = std::fs::read_dir(s.dirs.cache.join("watch-pictures")).into_iter().flatten().flatten();
    let theirs: Vec<_> =
        kept.map(|entry| entry.file_name()).filter(|name| name.to_string_lossy().starts_with("own-")).collect();
    assert!(theirs.is_empty(), "{theirs:?}");
}

/// A title's page that was open when they signed out may still have the picture at home: marked
/// then, the list does not keep that address either.
#[test]
fn what_is_marked_after_signing_out_keeps_no_address_at_home() {
    let (s, line) = start_held(Shell::Desktop);
    s.sign_in_at(OVER_HTTPS);
    let id = s.watch().get_servers().row_data(0).unwrap().id;
    s.store().set_page(0);
    to_the_tab(&s, Shell::Desktop);
    let own = s.watch().get_rows().iter().find(|row| row.key.starts_with("own")).expect("their own row");
    line.down.store(true, Ordering::SeqCst);
    s.watch().invoke_open(own.cards.row_data(0).unwrap().key);
    settle();
    s.watch().invoke_sign_out_server(id);
    settle();
    assert_eq!(s.watch().get_servers().row_count(), 0);
    s.watch().invoke_mark();
    assert!(s.watch().get_title().marked);
    let list = std::fs::read_to_string(s.dirs.config.join("demo-watchlist.json")).unwrap();
    assert!(list.contains(s.watch().get_title().name.as_str()) && !list.contains("home.example.org"), "{list}");
}
