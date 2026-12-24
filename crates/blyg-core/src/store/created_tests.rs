//! An item's `created` is the blyg's (studio 0.82.3 dates an item from its
//! first publish): a pull takes it, so a draft started earlier and
//! published later is held, sorted and shown by the blyg's date.

use super::Store;
use crate::api::wire::WireItem;

fn wire(status: &str, version: u32, created: &str) -> WireItem {
    WireItem {
        id: "S1".into(),
        kind: "fragment".into(),
        status: status.into(),
        version,
        content_md: "Fog.".into(),
        created: created.into(),
        updated: created.into(),
        ..Default::default()
    }
}

#[test]
fn a_pull_takes_the_blygs_created() {
    let s = Store::open_in_memory().unwrap();
    s.merge_all(&[wire("draft", 0, "2030-01-01T00:00:00Z")])
        .unwrap();
    let id = s.local_id_for_server("S1").unwrap();
    assert_eq!(s.item(&id).unwrap().created, "2030-01-01T00:00:00Z");
    // Published a week later: the blyg dates it from then.
    s.merge_all(&[wire("public", 1, "2030-01-08T00:00:00Z")])
        .unwrap();
    assert_eq!(s.item(&id).unwrap().created, "2030-01-08T00:00:00Z");
    // A blyg that sends none keeps what's held.
    s.merge_all(&[wire("public", 1, "")]).unwrap();
    assert_eq!(s.item(&id).unwrap().created, "2030-01-08T00:00:00Z");
}
