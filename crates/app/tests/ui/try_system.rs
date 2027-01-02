//! "Try it in a window": one press on an operating system's page fetches its image, has it
//! checked, and opens it in Boxes.

use super::*;
use crumpet_fetch::torrent;
use crumpet_fetch_install::try_system::{Machine, Virtual, BOXES};
use std::os::unix::fs::PermissionsExt;

const SYSTEM: &str = "recipe:lantern-os";
const IMAGE: &str = "lantern-os-3.1-amd64.iso";
const SHELLS: [Shell; 3] = [Shell::Desktop, Shell::Mobile, Shell::Tv];
const DEVICE: &str = "linux-x64-debian";

/// What arrived, by what page, is kept for the whole run of the tests, so these take turns.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|held| held.into_inner())
}

/// The image "arrives" for `page` once it is fetched: a real file, and where it is.
fn image_arrives(s: &Session, page: &str) -> PathBuf {
    arrives_as(s, page, IMAGE)
}

/// The same by another name. Only the image's own name makes it the torrent its maker lists.
fn arrives_as(s: &Session, page: &str, name: &str) -> PathBuf {
    std::fs::create_dir_all(&s.dirs.downloads).unwrap();
    let image = s.dirs.downloads.join(name);
    std::fs::write(&image, b"an image").unwrap();
    crumpet_fetch::demo::pretend_arrival(page, &image.to_string_lossy(), &[(name.to_string(), 1_610_612_736)]);
    image
}

fn boxes_is_here(s: &Session) {
    std::fs::create_dir_all(s.dirs.flatpak_roots[0].join("app").join(BOXES)).unwrap();
}

/// A computer that can, with its system's page open. Nothing is known of the image: other
/// tests may have met it.
fn on_its_page(shell: Shell) -> Session {
    torrent::forget(&crumpet_fetch::demo::hash_of_image(IMAGE));
    let s = start(DEVICE, shell);
    s.app.open(&s.ui, SYSTEM);
    assert_eq!(s.store().get_app().name, "Lantern OS", "{shell:?}: {}", s.store().get_details_error());
    s
}

/// The questions before a first torrent, answered with yes.
fn agree(s: &Session) {
    for _ in 0..3 {
        if s.store().get_gate() != 0 {
            s.store().invoke_gate_answer(true);
        }
    }
}

/// What was opened in Boxes, by what it was told.
fn opened_in_boxes(s: &Session) -> Vec<String> {
    let all = s.web_opened.lock().unwrap();
    all.iter().filter(|(_, told)| told.contains(BOXES)).map(|(_, told)| told.clone()).collect()
}

/// Installing asks for the PIN from now on.
fn ask_for_the_pin(s: &Session) {
    s.store().invoke_set_pin();
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_gate_pin("2580".into());
    s.store().invoke_set_pin_for_installs(true);
}

#[test]
fn one_press_fetches_a_system_checks_it_and_opens_it_in_boxes() {
    let _turn = alone();
    for shell in SHELLS {
        let s = on_its_page(shell);
        boxes_is_here(&s);
        let image = image_arrives(&s, SYSTEM);
        assert_eq!(s.store().get_try_state(), 1, "{shell:?}: {}", s.store().get_try_note());
        assert_eq!(s.store().get_torrent_check(), 0, "{shell:?}: nothing was checked yet");
        s.store().invoke_try_system();
        assert!(opened_in_boxes(&s).is_empty(), "{shell:?}: nothing before the questions are answered");
        agree(&s);
        assert_eq!(opened_in_boxes(&s), [format!("run {BOXES} {}", image.display())], "{shell:?}");
        assert_eq!(s.store().get_toast(), "Opening it in Boxes. Press Create there to start it.", "{shell:?}");
        // What arrived was held against its maker's list, and the page says so.
        assert_eq!(s.store().get_torrent_check(), 2, "{shell:?}");
        assert_eq!(s.store().get_torrent_check_said(), "Matches Lantern OS's published checksum", "{shell:?}");
        // It is all here now: the next press opens it at once, and asks nothing.
        assert_eq!(s.store().get_try_state(), 1, "{shell:?}: {}", s.store().get_try_note());
        s.store().invoke_try_system();
        assert_eq!(s.store().get_gate(), 0, "{shell:?}");
        assert_eq!(opened_in_boxes(&s).len(), 2, "{shell:?}");
    }
}

/// The torrent's own page has it too.
#[test]
fn a_makers_own_torrent_is_tried_from_its_page() {
    let _turn = alone();
    let s = start(DEVICE, Shell::Desktop);
    boxes_is_here(&s);
    s.store().invoke_search("lantern os".into());
    let page = format!("torrent:{}", crumpet_fetch::demo::hash_of_image(IMAGE));
    assert!(torrent::remembered(&page["torrent:".len()..]).is_some_and(|t| !t.official.is_empty()), "found");
    let image = image_arrives(&s, &page);
    s.app.open(&s.ui, &page);
    assert_eq!(s.store().get_try_state(), 1, "{}", s.store().get_try_note());
    s.store().invoke_try_system();
    agree(&s);
    assert_eq!(opened_in_boxes(&s), [format!("run {BOXES} {}", image.display())]);
}

#[test]
fn boxes_is_put_in_first_where_it_is_missing() {
    let _turn = alone();
    for shell in SHELLS {
        let s = on_its_page(shell);
        image_arrives(&s, SYSTEM);
        s.app.stand_in("Boxes", "apt:pinecone");
        let here = s.dirs.flatpak_roots[0].join("app").join(BOXES);
        std::fs::write(&s.dirs.elevate, format!("#!/bin/sh\nmkdir -p '{}'\n", here.display())).unwrap();
        std::fs::set_permissions(&s.dirs.elevate, std::fs::Permissions::from_mode(0o755)).unwrap();
        s.store().invoke_try_system();
        agree(&s);
        assert!(here.is_dir(), "{shell:?}: put in. {}", s.store().get_toast());
        assert_eq!(opened_in_boxes(&s).len(), 1, "{shell:?}: and opened. {}", s.store().get_toast());
    }
}

/// It went in, and still is not where it should be: said once, with nothing going round.
#[test]
fn boxes_that_cannot_be_had_is_said() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    image_arrives(&s, SYSTEM);
    s.app.stand_in("Boxes", "apt:pinecone");
    s.store().invoke_try_system();
    agree(&s);
    assert!(opened_in_boxes(&s).is_empty());
    assert_eq!(s.store().get_toast(), "Boxes could not be started.");
    assert_eq!(s.store().get_try_state(), 1, "it can be pressed again");
}

#[test]
fn an_image_that_is_not_its_makers_is_not_opened() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    boxes_is_here(&s);
    let hash = crumpet_fetch::demo::hash_of_image(IMAGE);
    // (Downloaded once, and then found to be another: the demo's own check always matches.)
    image_arrives(&s, SYSTEM);
    s.store().invoke_install(0);
    agree(&s);
    assert!(torrent::note_checked(&hash, torrent::DIFFERS));
    s.store().invoke_try_system();
    assert!(opened_in_boxes(&s).is_empty());
    assert_eq!(s.store().get_try_state(), 2);
    assert_eq!(s.store().get_try_note(), "It doesn't match what its maker published.");
    s.store().invoke_try_system();
    assert!(opened_in_boxes(&s).is_empty(), "nor the second time");
    torrent::note_checked(&hash, "");
}

/// The person went on to another page while it was arriving: it opens all the same.
#[test]
fn a_system_opens_also_when_its_page_was_left() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    boxes_is_here(&s);
    crumpet_fetch::demo::pretend_arrival(SYSTEM, "", &[]); // (None yet: it is on its way.)
    s.store().invoke_try_system();
    agree(&s);
    assert_eq!(s.store().get_try_state(), 3, "{}", s.store().get_try_note());
    assert!(!s.has("Try Lantern OS in a window"), "not to be pressed twice");
    s.app.open(&s.ui, "recipe:bramble");
    assert_eq!(s.store().get_try_state(), 0);
    image_arrives(&s, SYSTEM);
    // (The list of downloads is looked at every moment; here, when one is taken off it.)
    s.store().invoke_forget_download("recipe:another".into());
    assert_eq!(opened_in_boxes(&s).len(), 1, "{}", s.store().get_toast());
    assert_eq!(s.store().get_app().id, "recipe:bramble", "the person stays where they are");
}

/// No to a question on the way (here the PIN's), or Cancel: nothing is fetched, and nothing
/// waits to open.
#[test]
fn a_no_on_the_way_ends_it() {
    let _turn = alone();
    for cancel in [false, true] {
        let s = on_its_page(Shell::Desktop);
        boxes_is_here(&s);
        image_arrives(&s, SYSTEM);
        ask_for_the_pin(&s);
        s.app.open(&s.ui, SYSTEM);
        s.store().invoke_try_system();
        // (Whether to share what is downloaded comes before it, and is no such question.)
        s.store().invoke_gate_answer(false);
        assert_eq!(s.store().get_gate(), 2, "{cancel}: {}", s.store().get_gate_title());
        assert_eq!(s.store().get_try_state(), 3, "{cancel}");
        match cancel {
            true => s.store().invoke_gate_cancel(),
            false => s.store().invoke_gate_answer(false),
        }
        assert_eq!(s.store().get_gate(), 0, "{cancel}: {}", s.store().get_gate_title());
        assert_eq!(s.store().get_try_state(), 1, "{cancel}: {}", s.store().get_try_note());
        // Downloaded after that, by its own button: only downloaded.
        s.store().invoke_install(0);
        s.store().invoke_gate_pin("2580".into());
        assert_eq!(s.store().get_torrent_check(), 2, "{cancel}: it came. {}", s.store().get_gate_title());
        assert!(opened_in_boxes(&s).is_empty(), "{cancel}");
    }
    // Cancel at the very first question, whether to share.
    let s = on_its_page(Shell::Desktop);
    s.store().invoke_try_system();
    assert_eq!(s.store().get_try_state(), 3);
    s.store().invoke_gate_cancel();
    assert_eq!(s.store().get_try_state(), 1, "{}", s.store().get_try_note());
}

/// Its maker lists no such image: it opens, and the person is told that it was not checked.
#[test]
fn one_that_cannot_be_checked_opens_and_says_so() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    boxes_is_here(&s);
    arrives_as(&s, SYSTEM, "lantern-os-3.1-amd64-nightly.iso");
    s.store().invoke_try_system();
    agree(&s);
    assert_eq!(opened_in_boxes(&s).len(), 1, "{}", s.store().get_toast());
    assert!(s.store().get_toast().contains("could not be checked"), "{}", s.store().get_toast());
    assert_eq!(s.store().get_torrent_check(), 0, "and nothing says it was");
}

/// Its maker's list does not fit the signature beside it: not opened, and said.
#[test]
fn one_whose_makers_list_was_altered_is_not_opened() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    boxes_is_here(&s);
    image_arrives(&s, SYSTEM);
    // (A real signature, of Debian's own list.)
    crumpet_fetch::demo::LANTERN_SIGNATURE.set(Some(include_str!("../fixtures/debian-SHA256SUMS.sign")));
    s.store().invoke_try_system();
    agree(&s);
    let said = "Its maker's signature doesn't fit its list of checksums, so it was not opened.";
    assert_eq!((s.store().get_toast().as_str(), opened_in_boxes(&s).len()), (said, 0));
    assert_eq!(s.store().get_try_note(), said);
    // It is looked at anew at the next press, and is right by then.
    crumpet_fetch::demo::LANTERN_SIGNATURE.set(None);
    s.store().invoke_try_system();
    assert_eq!(opened_in_boxes(&s).len(), 1, "{}", s.store().get_toast());
}

/// The release that is here is not the one the page offers any more, or its image was
/// deleted: it is fetched anew. (Told by the PIN, which is asked for before a download.)
#[test]
fn what_is_no_longer_good_is_fetched_anew() {
    let _turn = alone();
    for gone in [false, true] {
        let s = on_its_page(Shell::Desktop);
        boxes_is_here(&s);
        let old = match gone {
            true => image_arrives(&s, SYSTEM),
            false => arrives_as(&s, SYSTEM, "lantern-os-3.0-amd64.iso"),
        };
        s.store().invoke_try_system();
        agree(&s);
        assert_eq!(opened_in_boxes(&s).len(), 1, "gone {gone}: {}", s.store().get_toast());
        ask_for_the_pin(&s);
        s.app.open(&s.ui, SYSTEM);
        if gone {
            std::fs::remove_file(&old).unwrap();
        }
        s.store().invoke_try_system();
        assert_eq!(s.store().get_gate(), 2, "gone {gone}: {}", s.store().get_toast());
        assert_eq!(opened_in_boxes(&s).len(), 1, "gone {gone}: the old one is not opened");
        // Cancel: what is here stays on the list. Then once more.
        s.store().invoke_gate_cancel();
        assert_eq!(s.store().get_try_state(), 1, "gone {gone}: {}", s.store().get_try_note());
        assert_eq!(s.store().get_downloads().iter().count(), 1, "gone {gone}");
        s.store().invoke_try_system();
        assert_eq!(s.store().get_gate(), 2, "gone {gone}: {}", s.store().get_toast());
        // (It is on its way first, and nothing of the old one's check is said of it.)
        crumpet_fetch::demo::pretend_arrival(SYSTEM, "", &[]);
        s.store().invoke_gate_pin("2580".into());
        assert_eq!((s.store().get_try_state(), s.store().get_torrent_check()), (3, 0), "gone {gone}");
        let new = image_arrives(&s, SYSTEM);
        s.store().invoke_forget_download("recipe:another".into());
        let opened = opened_in_boxes(&s);
        assert_eq!(opened.len(), 2, "gone {gone}: {}", s.store().get_toast());
        assert_eq!(opened[1], format!("run {BOXES} {}", new.display()), "gone {gone}");
    }
}

/// Deleted, it is known no more: what comes next is checked again.
#[test]
fn a_deleted_image_is_checked_again_when_it_comes_back() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    let hash = crumpet_fetch::demo::hash_of_image(IMAGE);
    image_arrives(&s, SYSTEM);
    s.store().invoke_install(0);
    agree(&s);
    torrent::note_checked(&hash, torrent::DIFFERS);
    s.app.open(&s.ui, SYSTEM);
    assert_eq!(s.store().get_torrent_check(), 3);
    s.store().invoke_ask_delete_download();
    s.store().invoke_gate_answer(true);
    assert_eq!(s.store().get_toast(), "Deleted");
    assert_eq!(torrent::remembered(&hash).unwrap().checked, "");
    assert_eq!(s.store().get_torrent_check(), 0);
    assert_eq!(s.store().get_try_state(), 1, "{}", s.store().get_try_note());
}

/// Boxes needs the PIN, and another question is on screen by then: that one is not lost.
#[test]
fn setting_up_boxes_waits_for_the_question_on_screen() {
    let _turn = alone();
    let s = on_its_page(Shell::Desktop);
    s.app.stand_in("Boxes", "apt:pinecone");
    crumpet_fetch::demo::pretend_arrival(SYSTEM, "", &[]);
    // (Before it is begun: it opens the page anew, and a made-up download is further on each
    // time it is looked at.)
    ask_for_the_pin(&s);
    s.app.open(&s.ui, SYSTEM);
    s.store().invoke_try_system();
    for _ in 0..4 {
        match s.store().get_gate() {
            0 => break,
            2 => s.store().invoke_gate_pin("2580".into()),
            _ => s.store().invoke_gate_answer(true),
        }
    }
    assert_eq!(s.store().get_try_state(), 3);
    s.store().invoke_set_pin();
    let (gate, title) = (s.store().get_gate(), s.store().get_gate_title());
    assert_ne!(gate, 0);
    image_arrives(&s, SYSTEM);
    s.store().invoke_forget_download("recipe:another".into());
    assert_eq!((s.store().get_gate(), s.store().get_gate_title()), (gate, title), "left as it was");
    s.store().invoke_gate_cancel();
    assert_eq!(s.store().get_gate(), 2, "and then Boxes' own: {}", s.store().get_gate_title());
}

#[test]
fn a_computer_that_cannot_says_why() {
    let _turn = alone();
    let can = Machine::MADE_UP;
    for shell in SHELLS {
        for (machine, why) in [
            (Machine { virtual_machines: Virtual::Off, ..can }, "Virtualization is turned off."),
            (Machine { memory: Some(2 << 30), ..can }, "It needs 4 GB of memory"),
            (Machine { free: Some(1 << 30), ..can }, "It needs 8 GB of free disk space."),
        ] {
            let s = start(DEVICE, shell);
            s.app.pretend_machine(machine);
            s.app.open(&s.ui, SYSTEM);
            assert_eq!(s.store().get_try_state(), 2, "{shell:?}");
            assert!(s.store().get_try_note().starts_with(why), "{shell:?}: {}", s.store().get_try_note());
            s.store().invoke_try_system();
            assert_eq!(s.store().get_gate(), 0, "{shell:?}: nothing is fetched");
        }
    }
}

/// Said of systems only, and only where it is possible at all.
#[test]
fn nothing_is_said_of_it_anywhere_else() {
    let _turn = alone();
    let s = start(DEVICE, Shell::Desktop);
    s.app.open(&s.ui, "recipe:bramble");
    assert_eq!(s.store().get_try_state(), 0);
    let s = start("windows-x64", Shell::Desktop);
    s.app.open(&s.ui, SYSTEM);
    assert_eq!(s.store().get_try_state(), 0);
}

/// Pressed where it stands: the button of the desk and the phone, and the TV's row, with the remote alone.
#[test]
fn it_is_there_to_press_in_every_layout() {
    let _turn = alone();
    for shell in [Shell::Desktop, Shell::Mobile] {
        let s = on_its_page(shell);
        boxes_is_here(&s);
        image_arrives(&s, SYSTEM);
        s.activate("Try Lantern OS in a window");
        agree(&s);
        assert_eq!(opened_in_boxes(&s).len(), 1, "{shell:?}");
    }
    let s = on_its_page(Shell::Tv);
    boxes_is_here(&s);
    image_arrives(&s, SYSTEM);
    for _ in 0..20 {
        if s.tv_on("Try it in a window") {
            break;
        }
        s.press(Key::DownArrow);
    }
    assert!(s.tv_on("Try it in a window"), "on {:?}", s.focused());
    s.press(Key::Return);
    agree(&s);
    assert_eq!(opened_in_boxes(&s).len(), 1);
}
