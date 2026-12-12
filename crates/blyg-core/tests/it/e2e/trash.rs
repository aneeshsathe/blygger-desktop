//! Studio 0.78 e2e: the unsubscribe trash (`listSubscriptionTrash`,
//! `restoreSubscription`, `purgeSubscriptionTrash`, contract 7.5.0) and
//! the same blyg under two addresses (`same-blyg`).
//!
//! Each subscription is bound to an `Unsub`/`ApiUnsub`, which on drop
//! unsubscribes and then deletes it from the trash, so the next test
//! subscribing to the same source starts clean, not restored.

use super::*;

/// A source on `b` with one published post, and a fresh subscriber on `a`.
fn followed(t: &str) -> (tempfile::TempDir, tempfile::TempDir, LiveBackend, String) {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &url_b(), cred_b(), false);
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} kept"), None);
    (d1, d2, me, rid)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn skip_without_trash(me: &LiveBackend) -> bool {
    me.sync_now().unwrap();
    if me.subscription_trash().is_none() {
        eprintln!("skipped: this studio keeps no unsubscribe trash (before 0.78)");
        return true;
    }
    false
}

/// Unsubscribe: the source leaves Sources and Reading, and the trash lists
/// it with what it keeps; the studio's own list says the same.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn unsubscribing_lists_the_source_in_the_trash() {
    let t = tag("trash-list");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let sub = me.subscribe(&url_b(), Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    me.signal(&sub.id, &RemoteId::from(&rid), Some(1)).unwrap();
    me.sync_now().unwrap();

    me.unsubscribe(&sub.id).unwrap();
    assert!(!me.subscriptions().iter().any(|s| s.id == sub.id));
    assert!(reading_item(&me, &rid).is_none(), "its posts leave Reading");
    let trash = me.subscription_trash().expect("a trash");
    let entry = trash
        .entries
        .iter()
        .find(|e| e.id == sub.id)
        .expect("listed in the trash");
    assert!(trash.writes, "the e2e token may restore");
    me.sync_now().unwrap();
    let after = me.subscription_trash().unwrap();
    let listed = after
        .entries
        .iter()
        .find(|e| e.id == sub.id)
        .expect("the studio's list names it");
    assert_eq!(listed.kept.read_marks, 1, "{listed:?}");
    assert_eq!(listed.kept.signals, 1, "{listed:?}");
    assert_eq!(listed.days_left(now_ms()), 30);
    assert_eq!(entry.title, listed.title);
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    assert!(
        api.list_subscription_trash()
            .unwrap()
            .iter()
            .any(|e| e.id == sub.id)
    );
    // purgeSubscriptionTrash, as the studio answers it: `{"ok": true}`.
    let path = format!("/api/subscription-trash/{}", sub.id);
    let (status, v) = owner("DELETE", &e.url, &path, None);
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["ok"], true, "{v}");
}

/// Restore: the same id, back in Sources; its posts come back with the
/// read mark and thumb they had.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn restoring_brings_the_source_and_its_marks_back() {
    let t = tag("trash-restore");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let sub = me.subscribe(&url_b(), Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    me.signal(&sub.id, &RemoteId::from(&rid), Some(1)).unwrap();
    me.sync_now().unwrap();
    me.unsubscribe(&sub.id).unwrap();

    let back = me.restore_subscription(&sub.id).unwrap();
    assert_eq!(back.id, sub.id, "the same id");
    assert!(me.subscriptions().iter().any(|s| s.id == sub.id));
    assert!(
        !me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id)
    );
    sync_until_held(&me, &[&rid]);
    let r = reading_item(&me, &rid).unwrap();
    assert_eq!(r.read_version, Some(1), "its read mark came back");
    assert_eq!(r.thumb, Some(1), "its thumb came back");
    // Restoring what isn't there: not found.
    assert!(matches!(
        me.restore_subscription(&sub.id),
        Err(CoreError::NotFound) | Err(CoreError::Rejected { status: 404, .. })
    ));
}

/// Subscribing again to a trashed source restores it: the same id, its
/// marks back.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn subscribing_again_restores_from_the_trash() {
    let t = tag("trash-resub");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let sub = me.subscribe(&url_b(), Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    me.sync_now().unwrap();
    me.unsubscribe(&sub.id).unwrap();

    let again = me.subscribe(&url_b(), None).unwrap();
    let _again = Unsub(&me, again.id.clone());
    assert_eq!(again.id, sub.id, "the trashed subscription, restored");
    assert!(
        !me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id)
    );
    sync_until_held(&me, &[&rid]);
    assert_eq!(reading_item(&me, &rid).unwrap().read_version, Some(1));
}

/// Delete now: gone from the trash for good; subscribing again starts
/// fresh, under a new id, with nothing read.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn deleting_now_forgets_the_source_and_its_marks() {
    let t = tag("trash-purge");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let sub = me.subscribe(&url_b(), Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    me.sync_now().unwrap();
    me.unsubscribe(&sub.id).unwrap();

    me.purge_subscription(&sub.id).unwrap();
    assert!(
        !me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id)
    );
    me.sync_now().unwrap();
    assert!(
        !me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id),
        "the studio's list agrees"
    );
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    assert!(matches!(
        api.purge_subscription_trash(&sub.id),
        Err(CoreError::NotFound) | Err(CoreError::Rejected { status: 404, .. })
    ));

    let fresh = me.subscribe(&url_b(), None).unwrap();
    let _fresh = Unsub(&me, fresh.id.clone());
    assert_ne!(fresh.id, sub.id, "a new subscription");
    sync_until_held(&me, &[&rid]);
    assert_eq!(reading_item(&me, &rid).unwrap().read_version, None);
}

/// Unsubscribed by another client: the next sync moves it into this
/// Burrow's trash; restored there, it comes back here.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_trash_follows_another_clients_unsubscribe() {
    let t = tag("trash-elsewhere");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    let sub = me.subscribe(&url_b(), Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);

    api.delete_subscription(&sub.id).unwrap();
    me.sync_now().unwrap();
    assert!(!me.subscriptions().iter().any(|s| s.id == sub.id));
    assert!(reading_item(&me, &rid).is_none());
    assert!(
        me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id)
    );

    api.restore_subscription(&sub.id).unwrap();
    me.sync_now().unwrap();
    assert!(me.subscriptions().iter().any(|s| s.id == sub.id));
    assert!(
        !me.subscription_trash()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == sub.id)
    );
}

/// The same blyg under a second address: the studio refuses it and says
/// which subscription already follows it; Burrow shows that text.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_same_blyg_under_another_address_is_refused_with_its_reason() {
    let t = tag("same-blyg");
    let (_d1, _d2, me, rid) = followed(&t);
    if skip_without_trash(&me) {
        return;
    }
    let first = url_b();
    let sub = me.subscribe(&first, Some(&t)).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let other = if first.contains("127.0.0.1") {
        first.replace("127.0.0.1", "localhost")
    } else {
        first.replace("localhost", "127.0.0.1")
    };
    match me.preview_subscription(&other) {
        Err(e) => {
            let said = e.to_string();
            assert!(said.contains("same blyg"), "{said}");
            assert!(said.contains(&t), "it names the subscription: {said}");
        }
        Ok(p) => panic!("a second address of a followed blyg was offered: {p:?}"),
    }
}
