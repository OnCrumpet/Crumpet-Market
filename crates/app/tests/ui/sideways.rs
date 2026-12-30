//! Rows that are longer than the page is wide: an app's pictures and videos, and the large
//! cards of similar apps. That they are seen to go on, and that a mouse with no sideways
//! wheel, the keyboard and a remote all get along them.

use super::*;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, LogicalSize, ModelRc, VecModel};

fn list<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn settle() {
    // (More than once: what a row is told to look for it finds a moment later, and only
    // then does it move.)
    for _ in 0..4 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
    }
}

fn picture(width: u32, height: u32) -> slint::Image {
    slint::Image::from_rgba8(slint::SharedPixelBuffer::new(width, height))
}

/// An app's page in a window of this width, high enough for all of it.
fn page(shell: Shell, width: f32) -> Session {
    let s = start("linux-x64-arch", shell);
    s.ui.window().set_size(LogicalSize::new(width, 2400.0));
    s.app.open(&s.ui, "github:tidewave/tidewave");
    s
}

/// The row that this is in, from its left edge to its right.
fn row(s: &Session, at: usize) -> (f32, f32) {
    let found = s.ui.root_element().query_descendants().match_inherits("Strip").find_all();
    let row = found.get(at).unwrap_or_else(|| panic!("{} rows, none at {at}", found.len()));
    (row.absolute_position().x, row.absolute_position().x + row.size().width)
}

/// Whether the thing with this label is in the row from edge to edge. (One that is out of
/// the window altogether is not found at all.)
fn whole(s: &Session, at: usize, label: &str) -> bool {
    let (left, right) = row(s, at);
    s.labelled(label).first().is_some_and(|one| {
        let from = one.absolute_position().x;
        from >= left - 1.0 && from + one.size().width <= right + 1.0
    })
}

#[test]
fn a_row_of_pictures_is_seen_to_go_on_and_a_mouse_takes_it_along() {
    let s = page(Shell::Desktop, 1400.0);
    // Pictures of several shapes, as people upload them.
    let shapes = [(1600, 900), (900, 900), (1600, 900), (600, 900), (1600, 900), (1280, 800), (1600, 900), (1600, 700)];
    s.store().set_videos(list(vec![]));
    s.store().set_similar(list(vec![]));
    s.store().set_screenshots(list(shapes.iter().map(|(w, h)| picture(*w, *h)).collect()));
    settle();
    assert!(s.has("Scroll right") && !s.has("Scroll left"), "at its start it goes on to the right alone");
    let name = |i: usize| format!("Picture {} of {}", i + 1, shapes.len());
    let mut first = 0;
    let mut presses = 0;
    while s.has("Scroll right") {
        // The one that is cut off now is the first in view after the press: none is passed over.
        let cut = (first..shapes.len()).find(|i| !whole(&s, 0, &name(*i))).expect("one is cut off");
        s.click("Scroll right");
        settle();
        assert!(whole(&s, 0, &name(cut)), "{} came in whole", name(cut));
        first = cut;
        presses += 1;
        assert!(presses < shapes.len(), "it comes to an end");
    }
    assert!(presses >= 2 && whole(&s, 0, &name(shapes.len() - 1)), "the last is there in the end");
    assert!(s.has("Scroll left"));
    // Back takes about as many: a page of the row each.
    for _ in 0..presses + 2 {
        if s.has("Scroll left") {
            s.click("Scroll left");
            settle();
        }
    }
    assert!(!s.has("Scroll left"), "and back to the start");
    assert!(whole(&s, 0, &name(0)));
    // A press between them opens the picture, as it did.
    s.click(&name(0));
    assert_eq!(s.store().get_picture(), 0);
}

/// A press of the mouse at this place, whatever is there, and no time after it.
fn press_at(s: &Session, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    s.ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    s.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    s.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(60));
}

#[test]
fn presses_too_quick_or_too_many_do_what_was_meant() {
    let filled = || {
        let s = page(Shell::Desktop, 1400.0);
        s.store().set_videos(list(vec![]));
        s.store().set_similar(list(vec![]));
        s.store().set_screenshots(list(vec![picture(1600, 900); 12]));
        settle();
        let arrow = s.labelled("Scroll right").remove(0);
        let (at, size) = (arrow.absolute_position(), arrow.size());
        (s, LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0))
    };
    let (slow, arrow) = filled();
    for _ in 0..2 {
        press_at(&slow, arrow);
        settle();
    }
    let (quick, arrow) = filled();
    press_at(&quick, arrow);
    press_at(&quick, arrow);
    settle();
    // Where the first is, wherever it has gone: told from one that is in view, as they are all
    // of one size.
    let first = |s: &Session| {
        let seen = (0..12).find_map(|i| {
            let one = s.labelled(&format!("Picture {} of 12", i + 1)).into_iter().next()?;
            Some(one.absolute_position().x - i as f32 * (one.size().width + 12.0))
        });
        seen.expect("one of them is in view")
    };
    assert!(
        first(&slow) < -700.0 && (first(&slow) - first(&quick)).abs() < 1.0,
        "{} and {}",
        first(&slow),
        first(&quick)
    );
    // On to the end and past it, with the mouse where it is: no picture opens.
    for _ in 0..12 {
        press_at(&quick, arrow);
        settle();
    }
    assert!(!quick.has("Scroll right"));
    assert!(whole(&quick, 0, "Picture 12 of 12"));
    assert_eq!(quick.store().get_picture(), -1, "nothing under the arrow was opened");
    // Once the mouse has left it, the arrow is gone and what it stood over is there again.
    press_at(&quick, LogicalPosition::new(arrow.x - 200.0, arrow.y));
    assert!(quick.store().get_picture() >= 0);
    quick.store().set_picture(-1);
    press_at(&quick, arrow);
    assert_eq!(quick.store().get_picture(), 11);
}

#[test]
fn a_row_that_fits_has_no_arrows_and_a_phone_has_none_at_all() {
    let s = page(Shell::Desktop, 1400.0);
    s.store().set_videos(list(vec![]));
    s.store().set_similar(list(vec![]));
    s.store().set_screenshots(list(vec![picture(1600, 900)]));
    settle();
    assert!(!s.has("Scroll right") && !s.has("Scroll left"), "one picture");
    let s = page(Shell::Mobile, 412.0);
    s.store().set_screenshots(list(vec![picture(1600, 900); 6]));
    settle();
    assert!(!s.has("Scroll right"), "a finger moves it there");
}

#[test]
fn the_arrow_keys_go_along_a_row_and_keep_what_they_are_on_in_view() {
    let s = page(Shell::Desktop, 1400.0);
    s.store().set_videos(list(vec![]));
    s.store().set_similar(list(vec![]));
    s.store().set_screenshots(list(vec![picture(1600, 900); 7]));
    settle();
    for _ in 0..200 {
        if s.focused().as_deref() == Some("Picture 1 of 7") {
            break;
        }
        s.press(Key::Tab);
    }
    for i in 1..7 {
        s.press(Key::RightArrow);
        settle();
        let name = format!("Picture {} of 7", i + 1);
        assert_eq!(s.focused().as_deref(), Some(name.as_str()));
        assert!(whole(&s, 0, &name), "{name} is in view");
        // With a part of the next one beside it: Slint by itself stops at the edge.
        let one = &s.labelled(&name)[0];
        let to = one.absolute_position().x + one.size().width;
        assert!(i == 6 || to + 40.0 <= row(&s, 0).1, "something shows after {name}");
    }
    // And back; and Tab keeps what it comes to in view as well.
    for i in (0..6).rev() {
        s.press(Key::LeftArrow);
        settle();
        assert!(whole(&s, 0, &format!("Picture {} of 7", i + 1)));
    }
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Tab);
    settle();
    assert_eq!(s.focused().as_deref(), Some("Picture 4 of 7"));
    assert!(whole(&s, 0, "Picture 4 of 7"));
}

/// Six made-up apps: with a word of caution, with a long name, on sale, with none of the facts.
fn alike() -> Vec<AppCard> {
    let one = |name: &str| AppCard {
        id: format!("flathub:org.example.{name}").into(),
        name: name.into(),
        source: "Flathub".into(),
        source_hue: 1,
        ..Default::default()
    };
    vec![
        AppCard { summary: "Draws.".into(), rating: "4.2".into(), rating_mark: "★ 4.2".into(), rating_said: "★ 4.2 · 1.2k ratings".into(), ..one("Alpha") },
        AppCard { alert: "No longer maintained".into(), installed: true, ..one("Epsilon") },
        AppCard { name: "An app whose name runs on for a good while longer than its card".into(), ..one("Gamma") },
        AppCard { price: "CDN$ 39.98".into(), was: "CDN$ 79.98".into(), discount: "−51%".into(), rating: "4".into(), rating_mark: "97%".into(), rating_said: "97% · 139k reviews".into(), ..one("Delta") },
        one("Beta"),
        AppCard { icon: picture(616, 353), summary: "A game with wide art, and a description that takes more than the two lines there are for it on a card of this size.".into(), ..one("Zeta") },
    ]
}

#[test]
fn similar_apps_stand_beside_each_other_with_the_next_one_cut_off() {
    for (shell, width) in
        [(Shell::Desktop, 1400.0), (Shell::Desktop, 1000.0), (Shell::Desktop, 760.0), (Shell::Mobile, 412.0)]
    {
        let s = page(shell, width);
        s.store().set_screenshots(list(vec![]));
        s.store().set_videos(list(vec![]));
        s.store().set_similar(list(alike()));
        settle();
        let cards = s.ui.root_element().query_descendants().match_inherits("AppArtCard").find_all();
        assert!(cards.len() >= 2, "{shell:?} {width}");
        let (top, size) = (cards[0].absolute_position().y, cards[0].size());
        for card in &cards {
            assert_eq!(card.absolute_position().y, top, "{shell:?} {width}: in one row");
            assert!((card.size().height - size.height).abs() < 0.5, "{shell:?} {width}: as high as each other");
        }
        // A caution is there in words, on an app that is installed as well.
        let caution = cards[1].query_descendants().match_accessible_label("No longer maintained").find_all();
        assert!(!caution.is_empty(), "{shell:?} {width}: the caution");
        let (left, right) = row(&s, 0);
        assert!((cards[0].absolute_position().x - left).abs() < 1.0);
        let cut = cards.iter().filter(|card| {
            let at = card.absolute_position().x;
            at < right && at + card.size().width > right + 1.0
        });
        let shown: Vec<f32> = cut.map(|card| (right - card.absolute_position().x) / card.size().width).collect();
        assert!(matches!(shown[..], [part] if part > 0.12), "{shell:?} {width}: a part of the next: {shown:?}");
    }
}

#[test]
fn a_similar_app_far_along_is_come_to_and_opened() {
    let s = page(Shell::Desktop, 1400.0);
    s.store().set_screenshots(list(vec![]));
    s.store().set_videos(list(vec![]));
    let mut cards = alike();
    cards[5].id = "flathub:org.sundial.Sundial".into();
    s.store().set_similar(list(cards));
    settle();
    assert!(!whole(&s, 0, "Open Zeta"));
    s.click("Scroll right");
    settle();
    assert!(whole(&s, 0, "Open Zeta"));
    s.click("Open Zeta");
    assert_eq!(s.store().get_app().id, "flathub:org.sundial.Sundial");
}

#[test]
fn a_similar_app_shows_a_picture_of_itself_at_work_once_it_is_in_view() {
    for shell in [Shell::Desktop, Shell::Mobile, Shell::Tv] {
        let s = start("linux-x64-arch", shell);
        // (Low enough that they are below its edge at first.)
        let size = match shell {
            Shell::Mobile => (412.0, 400.0),
            Shell::Tv => (1920.0, 1080.0),
            _ => (1920.0, 400.0),
        };
        s.ui.window().set_size(LogicalSize::new(size.0, size.1));
        // (Its one similar app, Quillpad, has screenshots at Flathub.)
        s.app.open(&s.ui, "flathub:org.sundial.Sundial");
        assert_eq!(s.store().get_similar().row_count(), 1, "{shell:?}");
        settle();
        let early = s.store().get_similar_pictures().row_data(0).is_some_and(|picture| picture.size().width > 0);
        // (A TV may have room for it under so short a page.)
        let cards = s.ui.root_element().query_descendants().match_inherits("AppArtCard").find_all();
        let y = cards.first().map(|card| card.absolute_position().y);
        let on_screen = y.is_some_and(|y| y < size.1);
        assert!(shell == Shell::Tv || !on_screen, "{shell:?}: the window is low enough");
        assert!(!early || on_screen, "{shell:?}: not before it is in view, and it is at {y:?}");
        for _ in 0..12 {
            if shell == Shell::Tv {
                s.press(Key::DownArrow);
            } else {
                let position = LogicalPosition::new(size.0 / 2.0, 300.0);
                s.ui.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -300.0 });
            }
            settle();
        }
        let shown = s.store().get_similar_pictures();
        let width = shown.row_data(0).map(|picture| picture.size().width);
        assert!(width.is_some_and(|width| width > 0 && width <= 960), "{shell:?}: {width:?}");
        // Another app's page starts without it.
        s.app.open(&s.ui, "github:tidewave/tidewave");
        assert!(s.store().get_similar_pictures().row_data(0).is_none_or(|picture| picture.size().width == 0));
    }
}

/// What is for adults keeps its cover: no picture of it is even asked for.
#[test]
fn a_covered_similar_app_has_no_picture() {
    let s = page(Shell::Desktop, 1400.0);
    let covered = AppCard {
        id: "flathub:io.quillpad.Quillpad".into(),
        name: "Quillpad".into(),
        adult: true,
        ..Default::default()
    };
    s.store().set_similar_pictures(list(vec![]));
    s.store().set_similar(list(vec![covered]));
    s.store().invoke_similar_seen(0);
    settle();
    assert_eq!(s.store().get_similar_pictures().row_data(0).unwrap_or_default().size().width, 0);
}

#[test]
fn a_remote_goes_along_similar_apps_with_each_whole_on_the_screen() {
    for (width, height) in [(1920.0, 1080.0), (1280.0, 800.0)] {
        let s = start("linux-x64-arch", Shell::Tv);
        s.ui.window().set_size(LogicalSize::new(width, height));
        s.app.open(&s.ui, "github:tidewave/tidewave");
        let cards = alike();
        let names: Vec<String> = cards.iter().map(|card| card.name.to_string()).collect();
        s.store().set_similar(list(cards));
        settle();
        for _ in 0..14 {
            if s.focused().as_deref() == Some("Open Alpha") {
                break;
            }
            s.press(Key::DownArrow);
            settle();
        }
        for name in &names {
            let label = format!("Open {name}");
            assert_eq!(s.focused().as_deref(), Some(label.as_str()), "{width}");
            let card = s.ui.root_element().query_descendants().match_inherits("AppArtCard").find_all();
            let card = card.iter().find(|card| card.accessible_label().as_deref() == Some(label.as_str())).unwrap();
            let (at, size) = (card.absolute_position(), card.size());
            assert!(at.x >= 0.0 && at.x + size.width <= width, "{width}: {name} from {} on", at.x);
            assert!(at.y >= 0.0 && at.y + size.height <= height, "{width}: {name} at {} is {} high", at.y, size.height);
            s.press(Key::RightArrow);
            settle();
        }
    }
}
