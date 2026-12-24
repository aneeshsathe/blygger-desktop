//! `notify::decide`'s own cases beside the oracle's laws
//! (`tests/it/hig_notifications.rs`): the words, the edition, and what a
//! click opens.

use super::*;

fn behind() -> State {
    let mut s = State::new();
    decide(&mut s, &Event::OptIn(true));
    decide(&mut s, &Event::Active(false));
    s
}

fn response(item: &str, of: Of) -> Event {
    Event::Response {
        item: item.into(),
        of,
        title: "On tides".into(),
        who: "Ada".into(),
    }
}

#[test]
fn starts_in_front_and_opted_out() {
    let s = State::new();
    assert!(s.active());
    assert!(!s.opted_in());
    assert_eq!(s.unseen().count(), 0);
    // Behind but never opted in: nothing.
    let mut s = State::new();
    decide(&mut s, &Event::Active(false));
    assert_eq!(decide(&mut s, &response("a", Of::Published)), vec![]);
}

#[test]
fn a_response_names_the_post_and_who_and_opens_it() {
    let mut s = behind();
    let fx = decide(&mut s, &response("01abc", Of::Published));
    assert_eq!(
        fx,
        vec![
            Effect::Post {
                tag: "response:01abc".into(),
                target: Target::Item("01abc".into()),
                title: "New response to “On tides”".into(),
                body: "Ada responded".into(),
            },
            Effect::Badge(1),
        ]
    );
    assert_eq!(
        target_of("response:01abc"),
        Some(Target::Item("01abc".into()))
    );
    // A second response to the same post replaces it: the same tag, the
    // badge still one.
    let fx = decide(&mut s, &response("01abc", Of::Published));
    assert!(matches!(&fx[0], Effect::Post { tag, .. } if tag == "response:01abc"));
    assert_eq!(fx[1], Effect::Badge(1));
}

#[test]
fn reading_takes_it_away_and_lowers_the_badge() {
    let mut s = behind();
    decide(&mut s, &response("a", Of::Published));
    decide(&mut s, &response("b", Of::Published));
    assert_eq!(s.unseen().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(
        decide(&mut s, &Event::Read("a".into())),
        vec![
            Effect::Dismiss {
                tag: "response:a".into()
            },
            Effect::Badge(1)
        ]
    );
    // Reading one never notified about does nothing.
    assert_eq!(decide(&mut s, &Event::Read("z".into())), vec![]);
}

#[test]
fn a_draft_or_private_post_never_leaves_the_app() {
    let mut s = behind();
    assert_eq!(decide(&mut s, &response("a", Of::Draft)), vec![]);
    assert_eq!(decide(&mut s, &response("a", Of::Private)), vec![]);
}

#[test]
fn an_edition_is_one_notification_and_no_badge() {
    let mut s = behind();
    let fx = decide(
        &mut s,
        &Event::EditionReady {
            title: "Morning edition".into(),
        },
    );
    assert_eq!(
        fx,
        vec![Effect::Post {
            tag: EDITION_TAG.into(),
            target: Target::Reading,
            title: "Morning edition is ready".into(),
            body: "A new edition to read".into(),
        }]
    );
    assert_eq!(target_of(EDITION_TAG), Some(Target::Reading));
    // In front: none.
    decide(&mut s, &Event::Active(true));
    assert_eq!(
        decide(
            &mut s,
            &Event::EditionReady {
                title: String::new()
            }
        ),
        vec![]
    );
}

#[test]
fn words_stay_on_one_short_line() {
    let mut s = behind();
    let long = "word ".repeat(40);
    let fx = decide(
        &mut s,
        &Event::Response {
            item: "a".into(),
            of: Of::Published,
            title: format!("Line one\nline two\u{7} {long}"),
            who: " \n ".into(),
        },
    );
    let Effect::Post { title, body, .. } = &fx[0] else {
        panic!("{fx:?}")
    };
    assert!(!title.contains('\n') && !title.contains('\u{7}'), "{title}");
    assert!(
        title.starts_with("New response to “Line one line two "),
        "{title}"
    );
    assert!(title.chars().count() < 110, "{title}");
    assert_eq!(body, "Someone responded");
}

#[test]
fn a_tag_burrow_didnt_post_opens_nothing() {
    assert_eq!(target_of("response:"), None);
    assert_eq!(target_of("something-else"), None);
}
