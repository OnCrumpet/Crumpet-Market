use super::*;
use Control::{Gamepad, Remote};

const BOTH: &[Control] = &[Remote, Gamepad];

fn here(id: &str, name: &str, version: &str, updated: bool) -> Here {
    Here { id: AppId::parse(id).unwrap(), name: name.into(), version: version.into(), updated }
}

fn answered(id: &str, version: &str, said: &[(Control, Option<Word>)]) -> Answered {
    let mut one = Answered { app: id.into(), version: version.into(), device: "linux-tv".into(), ..Default::default() };
    said.iter().for_each(|(control, word)| one.say(*control, *word));
    one
}

#[test]
fn what_was_updated_since_is_asked_about_first_and_then_by_name() {
    let apps = vec![
        here("github:a/zebra", "Zebra", "1", false),
        here("github:a/apple", "apple", "1", false),
        here("github:a/new", "New", "2", true),
    ];
    let names: Vec<String> = in_order(apps).into_iter().map(|app| app.name).collect();
    assert_eq!(names, ["New", "apple", "Zebra"]);
}

#[test]
fn the_next_app_is_one_with_a_question_left_and_after_the_last_comes_the_first() {
    let apps = [
        here("github:a/one", "One", "1.0", false),
        here("github:a/two", "Two", "1.0", false),
        here("github:a/three", "Three", "1.0", false),
    ];
    let one = "github:a/one".to_string();
    let half = [answered("github:a/one", "1.0", &[(Remote, Some(Word::Yes))])];
    assert_eq!(next_app(&apps, &half, BOTH, None), Some((one.clone(), 1)), "its other question");
    let all = |id: &str| answered(id, "1.0", &[(Remote, Some(Word::No)), (Gamepad, None)]);
    assert_eq!(next_app(&apps, &[all("github:a/three")], BOTH, Some("github:a/two")), Some((one, 0)), "round again");
    let every: Vec<Answered> = apps.iter().map(|app| all(&app.id.to_string())).collect();
    assert_eq!(next_app(&apps, &every, BOTH, Some("github:a/two")), None);
    assert_eq!(next_app(&[], &[], BOTH, None), None);
}

#[test]
fn an_app_is_asked_about_again_once_its_version_is_another() {
    let said = [answered("github:a/one", "v1.4.2", &[(Remote, Some(Word::Yes)), (Gamepad, None)])];
    let now = |version: &str| said_of(&said, &here("github:A/One", "One", version, false)).is_some();
    assert!(now("1.4.9"), "a small change");
    assert!(!now("1.5.0"));
    assert!(now(""), "nobody knows which it is");
}

#[test]
fn only_what_github_does_not_have_waits() {
    let mut one = answered("github:a/one", "1", &[(Gamepad, None)]);
    assert!(!one.waiting, "nothing was said, and nothing was sent before");
    one.say(Gamepad, Some(Word::Yes));
    assert!(one.waiting);
    one.say(Gamepad, None);
    assert!(!one.waiting, "taken back before it went out");
    (one.issue, one.waiting) = (7, false);
    one.say(Gamepad, Some(Word::Partly));
    one.waiting = false;
    one.say(Gamepad, Some(Word::Partly));
    assert!(!one.waiting, "the same word again");
    one.say(Gamepad, None);
    assert!(one.waiting, "what was sent has to be taken back there too");
    assert!(one.answer().unwrap().said.is_empty());
}

#[test]
fn the_app_the_person_is_at_is_not_sent_yet() {
    let said = [
        answered("github:a/one", "1", &[(Remote, Some(Word::Yes))]),
        answered("github:a/two", "1", &[(Remote, Some(Word::No))]),
    ];
    let next = |at: Option<&str>| next_to_send(&said, at).map(|one| one.app);
    assert_eq!(next(Some("github:a/one")).as_deref(), Some("github:a/two"));
    assert_eq!(next(None).as_deref(), Some("github:a/one"));
    assert_eq!(next_to_send(&said[..1], Some("github:a/one")), None);
}

#[test]
fn an_answer_a_later_version_wrote_is_passed_over_and_the_rest_kept() {
    let kept = r#"{"app":"github:a/one","device":"linux-tv","version":"1","waiting":true,
        "said":[{"asked":"voice","word":"yes"},{"asked":"tv-remote","word":"mostly"},{"asked":"gamepad","word":"no"}]}"#;
    let one: Answered = serde_json::from_str(kept).unwrap();
    assert_eq!(one.answer().unwrap().said, [(Gamepad, Word::No)]);
}

#[test]
fn an_older_failure_is_told_as_that_and_whose_word_it_is() {
    let mut said = Said {
        control: Remote,
        verdict: Verdict::Fails,
        so: 9,
        of: 10,
        version: "2.6".into(),
        age: Age::Older,
        last: "2026-12-20".into(),
        newer: Some((1, 2)),
    };
    let told = whole(&said, "2.8");
    for part in [
        "Older version · 9 of 10",
        "This is 2.8, so it may work now.",
        "Of the 2 who tried 2.8 so far, 1 say",
        "Neither its makers nor Crumpet checked it.",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
    (said.age, said.newer) = (Age::Current, None);
    assert!(!whole(&said, "2.6").contains("version"), "{}", whole(&said, "2.6"));
}

#[test]
fn the_counts_are_fetched_only_where_they_are_shown_and_there_are_any() {
    let (on, off) = (Settings::default(), Settings { hide_people: true, ..Settings::default() });
    assert!(may_fetch(&on, true, false));
    assert!(!may_fetch(&off, true, false) && !may_fetch(&on, false, false) && !may_fetch(&on, true, true));
}
