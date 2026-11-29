//! Precise change events: the emitters that hold the changed row send it,
//! with what the row was (`CoreEvent::ItemRows`, `RowChange`).
//!
//! The coarse variants stay and mean "re-pull" (`CoreEvent::ItemsChanged`,
//! `CoreEvent::ReadingChanged`): a sync that doesn't know which rows moved
//! can say nothing else, and a consumer handles both. What the precise
//! ones add is the **previous** value, which is what lets a consumer that
//! keeps a view retract a row from the right group or place rather than
//! guess. `crates/blyg-app/tests/ivm_events.rs` drives a `blyg-ivm`
//! pipeline from nothing but these events and checks its answer against a
//! from-scratch recompute; this file checks the events themselves.

use crate::common::*;
use blyg_core::*;

/// Every item row named by the precise changes emitted so far, in order.
fn item_rows(env: &Env) -> Vec<ItemChange> {
    env.events()
        .into_iter()
        .filter_map(|e| match e {
            CoreEvent::ItemRows(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Whether any coarse "re-pull the items list" event was emitted.
fn said_items_changed(env: &Env) -> bool {
    env.events()
        .iter()
        .any(|e| matches!(e, CoreEvent::ItemsChanged))
}

#[test]
fn a_new_note_arrives_as_a_row_with_no_previous_value() {
    let env = Env::new();
    let b = env.manual();
    let id = b
        .create_scratch(Kind::Fragment, "a half-thought about tide tables")
        .unwrap();

    let rows = item_rows(&env);
    assert_eq!(rows.len(), 1, "one row changed: {:?}", env.events());
    assert_eq!(rows[0].key, id);
    assert_eq!(rows[0].old, None, "it wasn't there before");
    assert_eq!(
        rows[0].new.as_ref().map(|i| i.content_md.as_str()),
        Some("a half-thought about tide tables")
    );
    assert_eq!(
        rows[0].new.as_ref(),
        b.item(&id).as_ref(),
        "the row exactly as a read of it answers"
    );
}

#[test]
fn a_stub_arrives_as_its_own_row() {
    let env = Env::new();
    let b = env.manual();
    let of = RemoteRef {
        origin: "https://else.example/".into(),
        id: "X".repeat(26),
        version: 2,
        cited: None,
    };
    let id = b.create_stub(&of, "a reply about tide tables").unwrap();

    let rows = item_rows(&env);
    assert_eq!(rows.len(), 1, "one row changed: {:?}", env.events());
    assert_eq!(rows[0].key, id);
    assert_eq!(rows[0].old, None);
    assert_eq!(
        rows[0].new.as_ref().and_then(|i| i.stub_of.as_ref()),
        Some(&of)
    );
}

#[test]
fn a_promotion_says_what_the_row_was() {
    let env = Env::new();
    let b = env.manual();
    let id = b.create_scratch(Kind::Fragment, "only on this Mac").unwrap();
    let before = b.item(&id).expect("the note");

    b.promote(&id, Promote::Draft).unwrap();

    let last = item_rows(&env).pop().expect("a precise change");
    assert_eq!(last.key, id);
    assert_eq!(
        last.old.as_ref(),
        Some(&before),
        "the row exactly as it was, not just its id"
    );
    assert_eq!(last.old.map(|i| i.status), Some(Status::Scratch));
    assert_eq!(last.new.map(|i| i.status), Some(Status::Draft));
}

#[test]
fn a_deleted_draft_departs_carrying_the_row_it_was() {
    let env = Env::new();
    let b = env.manual();
    let id = b.create_scratch(Kind::Fragment, "a thought to drop").unwrap();
    let before = b.item(&id).expect("the note");

    b.delete_draft(&id).unwrap();

    let last = item_rows(&env).pop().expect("a precise change");
    assert_eq!(last.key, id);
    assert_eq!(
        last.old.as_ref(),
        Some(&before),
        "a departure carries the row, which is what lets a consumer take \
         it out of the right place"
    );
    assert_eq!(last.new, None);
    assert!(b.item(&id).is_none());
}

#[test]
fn a_withdrawal_says_the_status_and_version_it_moved_from() {
    let env = Env::new();
    let b = env.manual();
    let id = b.create_draft(Kind::Fragment, "a post about tide tables").unwrap();
    b.publish(&id, Some("first")).unwrap();
    let before = b.item(&id).expect("the post");

    b.withdraw(&id, None).unwrap();

    let last = item_rows(&env).pop().expect("a precise change");
    assert_eq!(last.key, id);
    assert_eq!(last.old.as_ref(), Some(&before));
    assert_eq!(last.old.map(|i| i.status), Some(Status::Public));
    assert_eq!(last.new.map(|i| i.status), Some(Status::Withdrawn));
    assert!(
        said_items_changed(&env),
        "publish is still coarse, so this run has both kinds"
    );
}

/// Each `set_responses` and `set_highlight` names the row it moved, with
/// the choice it moved from.
#[test]
fn a_responses_choice_names_the_row_and_the_choice_before_it() {
    let env = Env::new();
    let b = env.manual();
    let id = b
        .fork(&RemoteRef {
            origin: "https://else.example/".into(),
            id: "X".repeat(26),
            version: 1,
            cited: None,
        })
        .unwrap();
    let forked = item_rows(&env).pop().expect("the fork's own row");
    assert_eq!(forked.key, id, "a fork arrives as a row too");
    assert_eq!(forked.old, None);

    let before = b.item(&id).expect("the fork");
    b.set_responses(&id, ResponsesMode::Show).unwrap();

    let last = item_rows(&env).pop().expect("a precise change");
    assert_eq!(last.key, id);
    assert_eq!(last.old.as_ref(), Some(&before));
    assert_eq!(
        last.new.and_then(|i| i.responses_mode),
        Some(ResponsesMode::Show)
    );
}

/// A pull doesn't know which rows moved without diffing the lot, so it
/// still says "re-pull" and says nothing precise. The coarse variants are
/// not going away, and a consumer has to handle both.
#[test]
fn a_pull_that_doesnt_know_what_moved_still_says_items_changed() {
    let env = Env::new();
    {
        let mut st = env.mock.state();
        st.add_item("fragment", "a post that was already on the blyg");
    }
    let b = env.manual();

    b.sync_now().unwrap();

    assert_eq!(b.items().len(), 1);
    assert!(said_items_changed(&env), "{:?}", env.events());
    assert!(
        item_rows(&env).is_empty(),
        "a pull claims nothing precise: {:?}",
        env.events()
    );
}

/// A precise change is also the coarse one, so a consumer that re-reads
/// the list matches on one thing and needn't know which it was handed.
/// `ReadMarked` is not one: it names rows the UI updates in place.
#[test]
fn a_precise_change_is_also_the_coarse_one() {
    let env = Env::new();
    let b = env.manual();
    b.create_scratch(Kind::Fragment, "a note").unwrap();

    let precise = env
        .events()
        .into_iter()
        .find(|e| matches!(e, CoreEvent::ItemRows(_)))
        .expect("a precise change");
    assert_eq!(precise.coarse(), Some(CoreEvent::ItemsChanged));
    assert_eq!(precise.coarsened(), CoreEvent::ItemsChanged);

    assert_eq!(
        CoreEvent::ItemsChanged.coarse(),
        Some(CoreEvent::ItemsChanged)
    );
    assert_eq!(
        CoreEvent::ReadingChanged.coarse(),
        Some(CoreEvent::ReadingChanged)
    );
    assert_eq!(CoreEvent::ReadMarked(vec![]).coarse(), None);
    assert_eq!(CoreEvent::Error("no".into()).coarse(), None);
    assert_eq!(
        CoreEvent::Error("no".into()).coarsened(),
        CoreEvent::Error("no".into()),
        "an event that isn't about a whole list is its own coarse self"
    );
}

/// A row that didn't move is not a change: an event saying so would cost
/// every consumer a step for nothing.
#[test]
fn a_row_that_didnt_move_is_not_a_change() {
    assert_eq!(RowChange::moved("k", Some(1), Some(2)).unwrap().old, Some(1));
    assert!(RowChange::moved("k", Some(1), Some(1)).is_none());
    assert!(RowChange::moved("k", None::<u8>, None).is_none());
    assert!(RowChange::moved("k", None, Some(1)).unwrap().old.is_none());
    assert!(RowChange::moved("k", Some(1), None).unwrap().new.is_none());
}
