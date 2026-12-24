//! What a screen reader is told on a desk and a phone: what is chosen, what a number
//! means, and what happens without being asked for.

use super::*;
use slint::private_unstable_api::re_exports::{AccessibleLiveness, AccessibleRole};

fn tabs(s: &Session) -> Vec<ElementHandle> {
    s.ui.root_element().query_descendants().match_accessible_role(AccessibleRole::Tab).find_all()
}

/// "Selected" reaches a screen reader only for what says that it can be chosen, and no
/// tab did; the Library's number was read after its name with nothing to say of what.
#[test]
fn the_page_that_is_open_and_the_librarys_number_are_told() {
    for (preset, shell) in [("linux-x64-debian", Shell::Desktop), ("android-arm64", Shell::Mobile)] {
        let s = start(preset, shell);
        s.store().set_updates_waiting(11);
        s.store().set_page(2);
        let tabs = tabs(&s);
        assert!(tabs.iter().all(|tab| tab.accessible_item_selectable() == Some(true)), "{preset}");
        let chosen: Vec<_> = tabs
            .iter()
            .filter(|tab| tab.accessible_item_selected() == Some(true))
            .map(|tab| tab.accessible_label().unwrap_or_default().to_string())
            .collect();
        assert_eq!(chosen, ["Library, 11 updates available"], "{preset}");
        s.store().set_updates_waiting(1);
        assert!(s.has("Library, 1 update available"), "{preset}");
    }
}

/// A chip of a set says whether it is the chosen one; one that only does something is
/// not something to choose.
#[test]
fn a_chip_that_only_does_something_is_not_told_as_unchosen() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_page(1);
    let kind = s.store().get_tv_categories().row_data(0).expect("a kind of app").name;
    let chip = s.labelled(&format!("Browse {kind}")).into_iter().next().expect("its chip");
    assert_eq!(chip.accessible_item_selectable(), Some(false));
    // A set of them is named, so that "Automatic" says what is.
    s.store().set_page(3);
    let group = s.labelled("Layout");
    assert!(group.iter().any(|g| g.accessible_role() == Some(AccessibleRole::Groupbox)));
}

/// A short message is gone again in a few seconds: it is said when it comes, and one
/// about something that went wrong before anything else.
#[test]
fn a_short_message_is_said_when_it_comes() {
    for (preset, shell) in
        [("linux-x64-debian", Shell::Desktop), ("android-arm64", Shell::Mobile), ("linux-tv", Shell::Tv)]
    {
        let s = start(preset, shell);
        s.store().set_toast("It is done".into());
        let live = || s.labelled("It is done").iter().find_map(|toast| toast.accessible_live_region());
        assert_eq!(live(), Some(AccessibleLiveness::Polite), "{preset}");
        s.store().set_toast_is_error(true);
        assert_eq!(live(), Some(AccessibleLiveness::Assertive), "{preset}");
    }
}

/// Where a video is and how loud it is are numbers that can be changed, not only bars
/// to press somewhere along.
#[test]
fn a_videos_loudness_can_be_changed_without_a_pointer() {
    let s = start("linux-x64-debian", Shell::Desktop);
    s.store().set_video_volume(0.5);
    s.store().set_video_open(true);
    let bar = s.labelled("How loud the video is").into_iter().next().expect("the bar");
    assert_eq!(bar.accessible_value().as_deref(), Some("50"));
    assert_eq!((bar.accessible_value_minimum(), bar.accessible_value_maximum()), (Some(0.0), Some(100.0)));
    bar.invoke_accessible_increment_action();
    assert_eq!((s.store().get_video_volume() * 100.0).round(), 60.0);
}
