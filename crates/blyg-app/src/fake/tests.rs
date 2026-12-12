use super::*;
use std::sync::mpsc;

fn fake() -> (FakeBackend, mpsc::Receiver<CoreEvent>) {
    let mut b = FakeBackend::with_timing(Timing::instant());
    b.media_dir = None; // don't write into the data dir from tests
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    b.set_event_sink(Box::new(move |e| {
        let _ = tx.lock().unwrap().send(e);
    }));
    (b, rx)
}

fn wait_for(rx: &mpsc::Receiver<CoreEvent>, want: CoreEvent) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(e) if e == want => return true,
            Ok(_) => continue,
            Err(_) => return false,
        }
    }
    false
}

/// --- syndication --- Copies elsewhere belong to one fake blyg: fakes
/// in parallel tests never see each other's, even under the same local
/// id (`local-<n>-<ms>` repeats across tests started in the same
/// millisecond). A shared list once made the auto cross-post test skip
/// a site another test had recorded a copy on.
#[test]
fn copies_elsewhere_belong_to_one_fake() {
    let (a, _) = fake();
    let (b, _) = fake();
    let id = a.create_draft(Kind::Fragment, "Low water.").unwrap();
    a.publish(&id, None).unwrap();
    let copy = blyg_core::syndication::SyndicationEntry::new(
        "https://substack.com/@tidepools/note/c-7",
        1,
    );
    a.set_syndication(&id, &[copy]).unwrap();
    assert_eq!(a.syndication(&id).len(), 1);
    assert!(
        b.syndication(&id).is_empty(),
        "another fake's copies leaked"
    );
}

#[test]
fn seeded_newest_first_and_search() {
    let (b, _) = fake();
    let items = b.items();
    assert_eq!(items.len(), 6);
    assert!(items[0].title().starts_with("A lighthouse"));
    assert_eq!(b.search("HARB").len(), 1);
    assert_eq!(b.search("").len(), 6);
    assert!(b.search("zzz").is_empty());
}

#[test]
fn save_cycles_saving_then_synced() {
    let (b, rx) = fake();
    let id = b.items()[0].local_id.clone();
    b.save(&id, "changed").unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        CoreEvent::SyncStatus(SyncStatus::Saving)
    );
    assert!(wait_for(&rx, CoreEvent::SyncStatus(SyncStatus::Synced)));
    let it = b.item(&id).unwrap();
    assert_eq!(it.content_md, "changed");
    assert!(!it.pending_sync);
    assert_eq!(b.items()[0].local_id, id, "most recently updated first");
}

#[test]
fn editing_public_marks_dirty_and_publish_bumps_version() {
    let (b, _) = fake();
    let id = LocalId("01J9M2A".into());
    b.save(&id, "On friction, revised.").unwrap();
    assert!(b.item(&id).unwrap().dirty);
    let out = b.publish(&id, Some("typo")).unwrap();
    assert_eq!(out.version, 4);
    assert!(out.permalink.contains("/f/"));
    let it = b.item(&id).unwrap();
    assert!(!it.dirty);
    assert_eq!(
        b.versions(&id).unwrap().last().unwrap().note.as_deref(),
        Some("typo")
    );
}

#[test]
fn offline_queues_and_blocks_remote() {
    let (b, rx) = fake();
    b.set_offline(true);
    let id = b.items()[0].local_id.clone();
    b.save(&id, "on a plane").unwrap();
    assert!(wait_for(
        &rx,
        CoreEvent::SyncStatus(SyncStatus::Offline { pending: 1 })
    ));
    assert!(matches!(b.publish(&id, None), Err(CoreError::Offline)));
    b.set_offline(false);
    assert!(wait_for(&rx, CoreEvent::SyncStatus(SyncStatus::Synced)));
}

#[test]
fn over_limit_fragment_rejected() {
    let (b, _) = fake();
    let id = b.create_draft(Kind::Fragment, &"x".repeat(1001)).unwrap();
    assert!(matches!(
        b.publish(&id, None),
        Err(CoreError::Rejected { status: 400, .. })
    ));
    b.set_kind(&id, Kind::Thread).unwrap();
    assert!(b.publish(&id, None).unwrap().permalink.contains("/t/"));
}

#[test]
fn conflict_resolution() {
    let (b, rx) = fake();
    let id = LocalId("01J9K7T".into());
    b.trigger_conflict(&id);
    let mut theirs = None;
    while let Ok(e) = rx.recv_timeout(Duration::from_secs(1)) {
        if let CoreEvent::Conflict { theirs: t, .. } = e {
            theirs = Some(t);
            break;
        }
    }
    let theirs = theirs.expect("conflict event");
    assert!(theirs.starts_with("Notes on Field Guide to Small Gardens, part 1"));
    assert!(b.item(&id).unwrap().conflict);
    let before = b.items().len();
    b.resolve_conflict(&id, Resolution::KeepBoth).unwrap();
    assert_eq!(b.items().len(), before + 1);
    assert_eq!(b.item(&id).unwrap().content_md, theirs);
    assert!(!b.item(&id).unwrap().conflict);
}

#[test]
fn upload_returns_relative_media_url() {
    let (b, _) = fake();
    let m = b
        .upload_media(vec![1, 2, 3], "image/png", None, None)
        .unwrap();
    assert!(m.url.starts_with("media/") && m.url.ends_with(".png"));
}

/// --- shelf sync --- The sample blyg's ceiling is the real one. It refused
/// a 51st saved post long after contract 7 raised the cap to
/// `blyg_core::shelf::SHELF_MAX` (1,000) — unreachable with the sample
/// data, and exactly the kind of number that drifts because nothing reads
/// it (user testing follow-up, 0.29.2).
#[test]
fn the_sample_shelf_refuses_at_the_real_ceiling() {
    let msg = super::shelf::over_capacity();
    assert!(
        msg.contains(&blyg_core::shelf::SHELF_MAX.to_string()),
        "{msg}"
    );
    assert!(!msg.contains("50 posts"), "{msg}");
}

/// --- upkeep --- The studio's freshness list holds public threads only
/// (its `freshness.ts` reads `kind = 'thread'`), so a sample post given
/// quotes is a thread: the list, its rows' posts and the summary's thread
/// count then agree, as they do on a real blyg. Before the fix the
/// `upkeep-needs-you` scene's blocked post was a fragment, a row no studio
/// would list.
#[test]
fn the_sample_stale_list_holds_threads_only() {
    let (b, _) = fake();
    for post in ["01J9E8B", "01J9PX1"] {
        assert_eq!(b.item(&LocalId(post.into())).unwrap().kind, Kind::Fragment);
    }
    b.add_blocked_quote(&LocalId("01J9E8B".into()));
    b.add_stale_quote(&LocalId("01J9PX1".into()));
    let list = b.stale_quotes().unwrap();
    assert_eq!(list.len(), 3, "{list:?}");
    for t in &list {
        let post = b
            .items()
            .into_iter()
            .find(|i| i.server_id.as_ref().map(|s| s.0.as_str()) == Some(t.id.as_str()))
            .expect("a sample post");
        assert_eq!(post.kind, Kind::Thread, "{}", t.id);
        assert!(post.permalink.as_deref().unwrap().contains("/t/"));
    }
    let s = b.cached_stale_summary().expect("a summary");
    assert_eq!(s.affected as usize, list.len());
    let threads = b
        .items()
        .into_iter()
        .filter(|i| i.kind == Kind::Thread && i.status == Status::Public && i.version > 0)
        .count();
    assert_eq!(s.threads as usize, threads, "{s:?}");
}

/// --- upkeep --- Making a sample post a quoting thread tells the app, as a
/// sync would: before, the `upkeep-needs-you` scene's post list still said
/// "fragment" and the status bar counted one thread while the sheet
/// showed two.
#[test]
fn giving_a_sample_post_quotes_says_the_posts_changed() {
    let (b, rx) = fake();
    b.add_blocked_quote(&LocalId("01J9E8B".into()));
    assert!(wait_for(&rx, CoreEvent::ItemsChanged));
}
