//! Your own published posts as reading rows, for every client's Reading
//! list (the app's `reading/own.rs`). A row is
//! keyed `("~own", server id)` ([`OWN_SUBSCRIPTION`], blygger-studio 0.45's
//! own-items marker). It is never a subscription: read at its version (so
//! never unread), never thumbed, and nothing about it is sent as read state
//! or a signal. It takes its place in the list by [`crate::order`].

use std::cmp::Ordering;

use crate::model::{Item, OWN_SUBSCRIPTION, ReadingItem, RemoteId, Status, StubOf};
use crate::order;

/// One of your own rows (never sent anywhere as a reading row).
pub fn is_own_row(r: &ReadingItem) -> bool {
    r.subscription_id == OWN_SUBSCRIPTION
}

/// An origin as a citation spells it: absolute, with a trailing slash
/// (blygger-studio's `normalizeOrigin`, which a reference is compared in).
pub fn citation_origin(origin: &str) -> String {
    // The one spelling of §12.2 (`crate::origin`); a string that isn't a
    // URL keeps the old shape.
    crate::origin::canonical(origin).unwrap_or_else(|| format!("{}/", origin.trim_end_matches('/')))
}

/// When your post was last published, the time the studio's reader places
/// it by (`reading-data.ts`: `i.updated`; the pace-layered order reads the
/// same publish as `versions.published_at`): the blyg's own `updated`
/// ([`Item::server_updated`]), which a publish sets and saving a working
/// copy doesn't move. Not yet read from the blyg: the local `updated` while
/// the working copy is the published text, else when it was made. The one
/// answer for every client's Reading.
pub fn published_at(item: &Item) -> &str {
    match &item.server_updated {
        Some(s) if !s.is_empty() => s,
        _ if !item.dirty => &item.updated,
        _ => &item.created,
    }
}

/// Your published post as a reading row; `None` for a draft, a scratch
/// note, a withdrawn post, or one the server hasn't numbered yet. Read at
/// its version (so never unread), at [`published_at`] in either order: its
/// `updated` and `observed_at` both say it, and so does `created` for a
/// first version (the pace-layered order enters a post at its first
/// version; for a later one, `created` is the blyg's: from studio 0.82.3
/// its first publish, before that when its draft was made, so it enters no
/// later than its first publish, and climbs at its latest).
pub fn row(item: &Item, origin: &str) -> Option<ReadingItem> {
    if item.status != Status::Public || item.version == 0 {
        return None;
    }
    let sid = item.server_id.as_ref()?.0.clone();
    let at = published_at(item).to_string();
    Some(ReadingItem {
        subscription_id: OWN_SUBSCRIPTION.into(),
        remote_id: RemoteId::from(sid),
        subscription_title: "You".into(),
        origin: citation_origin(origin),
        kind: item.kind,
        state: "current".into(),
        version: item.version,
        created: Some(if item.version <= 1 {
            at.clone()
        } else {
            item.created.clone()
        }),
        updated: Some(at.clone()),
        observed_at: at,
        content_md: item.content_md.clone(),
        content_html: String::new(),
        author: None,
        page: item.permalink.clone(),
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: Some(item.version),
        stub_of: item.stub_of.as_ref().map(|s| StubOf {
            origin: Some(s.origin.clone()),
            id: Some(s.id.clone()),
            version: Some(s.version),
            url: None,
            cited: s.cited.clone(),
        }),
        forked_from: item.forked_from.clone(),
        transclusions: vec![],
        lineage_known: true,
        source_url: item.permalink.clone(),
        generated: None,
        background: None,
    })
}

/// --- background --- Your withdrawn post as a row for the Background
/// lens: a tombstone without its text (as blygger-studio shows an endcap),
/// read at its version, dated by the withdrawal. `None` for anything not
/// withdrawn.
pub fn withdrawn_row(item: &Item, origin: &str) -> Option<ReadingItem> {
    if item.status != Status::Withdrawn {
        return None;
    }
    let public = Item {
        status: Status::Public,
        dirty: false,
        ..item.clone()
    };
    let mut r = row(&public, origin)?;
    r.state = "tombstone".into();
    r.content_md.clear();
    r.stub_of = None;
    r.forked_from = None;
    Some(r)
}

/// Every published post of yours as a row, in `items`' order.
pub fn rows(items: &[Item], origin: &str) -> Vec<ReadingItem> {
    items.iter().filter_map(|i| row(i, origin)).collect()
}

/// One private post of yours as a reading row; `None` for anything the
/// blyg doesn't call private. It has no public version (never unread) and
/// no public page, so nothing can offer a link the blyg wouldn't serve.
pub fn private_row(item: &Item, origin: &str) -> Option<ReadingItem> {
    if item.status != Status::Private {
        return None;
    }
    let numbered = Item {
        status: Status::Public,
        version: 1,
        ..item.clone()
    };
    let mut r = row(&numbered, origin)?;
    r.version = 0;
    r.read_version = Some(0);
    r.page = None;
    r.source_url = None;
    Some(r)
}

/// Your rows in Reading's foreground, in `items`' order: every published
/// post and every private one, as the studio's reader lists your own
/// (`reading-data.ts` `identitySql`: status public, withdrawn or private,
/// a withdrawn one in Background, which [`withdrawn_row`] builds). The one
/// answer for every client, and for a test that models one.
pub fn reading_rows(items: &[Item], origin: &str) -> Vec<ReadingItem> {
    items
        .iter()
        .filter_map(|i| row(i, origin).or_else(|| private_row(i, origin)))
        .collect()
}

/// The reading rows with yours among them in list order
/// ([`order::reading_cmp`]). `theirs` is already in that order (as a store
/// or [`order::sort_reading`] leaves it) and keeps it; each of yours goes
/// before the first row it sorts ahead of.
pub fn merge(theirs: Vec<ReadingItem>, mut own: Vec<ReadingItem>) -> Vec<ReadingItem> {
    if own.is_empty() {
        return theirs;
    }
    order::sort_reading(&mut own);
    let mut out = Vec::with_capacity(theirs.len() + own.len());
    let mut own = own
        .into_iter()
        .map(|r| (r.sort_at(), r))
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    for r in theirs {
        let t = r.sort_at();
        while own
            .peek()
            .is_some_and(|(o_at, o)| order::reading_cmp_at(o_at, o, &t, &r) == Ordering::Less)
        {
            out.extend(own.next().map(|(_, o)| o));
        }
        out.push(r);
    }
    out.extend(own.map(|(_, o)| o));
    out
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
