//! --- private items --- The notebook (schema v23, contract 7.0.0, studio
//! 0.73): what the store holds about a private item, and its private history.
//!
//! An item the blyg calls private is already here: `items.status` keeps the
//! blyg's own word verbatim (`merge_one`, `insert_wire`), `private`
//! included. A private item's `Item.status` reads as `Status::Draft`, because
//! contract 7's fifth status has no local variant yet
//! (`model::PrivateState`), so **every question about privacy is asked
//! here**: [`Store::private_state`] for one item, [`Store::private_items`]
//! for the notebook's list.
//!
//! The private version counter is not on the item wire at all — a publish
//! answers it (`privateVersion`), and the history read says what the latest
//! is — so it is kept in a column of its own.

use rusqlite::{OptionalExtension, params};

use super::{ITEM_COLS, Store, row_to_item};
use crate::api::wire::{PRIVATE_STATUS, WireItem};
use crate::backend::Result;
use crate::model::{Item, LocalId, PrivateState, PrivateVersion};

impl Store {
    /// What one of your items is to the private surface. Local, instant; a
    /// default (nothing private, nothing marked) for an id no item has.
    pub fn private_state(&self, id: &LocalId) -> PrivateState {
        let c = self.rconn();
        c.prepare_cached(
            "SELECT status, private_version, private_taint FROM items WHERE local_id = ?1",
        )
        .and_then(|mut st| {
            st.query_row([&id.0], |r| {
                Ok(PrivateState {
                    private: r.get::<_, String>(0)? == PRIVATE_STATUS,
                    version: r.get::<_, Option<i64>>(1)?.map(|v| v as u32),
                    tainted: r.get(2)?,
                })
            })
            .optional()
        })
        .ok()
        .flatten()
        .unwrap_or_default()
    }

    /// The notebook's list: every item the blyg calls private, newest
    /// updated first, as `Store::items` orders them. Local, instant.
    pub fn private_items(&self) -> Vec<Item> {
        let c = self.rconn();
        let sql = format!(
            "SELECT {ITEM_COLS} FROM items WHERE status = ?1 ORDER BY updated DESC, rid DESC"
        );
        c.prepare_cached(&sql)
            .and_then(|mut st| {
                st.query_map([PRIVATE_STATUS], row_to_item)
                    .and_then(Iterator::collect)
            })
            .unwrap_or_default()
    }

    /// One item's private history, oldest first (p1, p2, …), as the panel
    /// reads it. Local, instant; empty until a history read has happened.
    pub fn private_versions(&self, id: &LocalId) -> Vec<PrivateVersion> {
        let c = self.rconn();
        c.prepare_cached(
            "SELECT i.server_id, p.version, p.published_at, p.note, p.content_md, p.content_html \
             FROM private_versions p JOIN items i ON i.local_id = p.local_id \
             WHERE p.local_id = ?1 ORDER BY p.version",
        )
        .and_then(|mut st| {
            st.query_map([&id.0], |r| {
                Ok(PrivateVersion {
                    item_id: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    version: r.get::<_, i64>(1)? as u32,
                    published_at: r.get(2)?,
                    note: r.get(3)?,
                    content_md: r.get(4)?,
                    content_html: r.get(5)?,
                })
            })
            .and_then(Iterator::collect)
        })
        .unwrap_or_default()
    }

    /// Hold the private history the blyg served (`GET
    /// /items/{id}/private-versions`). The blyg's list replaces what's held
    /// here only when its lists may remove (`api::Prune`,
    /// [`Store::lists_prune`]): a sign-in without `owner:private` reads a
    /// private item as absent altogether, so a short list is not a shortened
    /// history. The newest version held becomes the item's private counter.
    pub fn put_private_versions(&self, id: &LocalId, rows: &[PrivateVersion]) -> Result<()> {
        let removal = self.lists_prune_now();
        let mut c = self.conn();
        let tx = c.transaction()?;
        let held: Vec<u32> = tx
            .prepare_cached("SELECT version FROM private_versions WHERE local_id = ?1")?
            .query_map([&id.0], |r| Ok(r.get::<_, i64>(0)? as u32))?
            .collect::<rusqlite::Result<_>>()?;
        let drops = held.iter().any(|h| !rows.iter().any(|r| r.version == *h));
        if !drops || removal.may(self) {
            tx.execute("DELETE FROM private_versions WHERE local_id = ?1", [&id.0])?;
        }
        {
            let mut st = tx.prepare_cached(
                "INSERT OR REPLACE INTO private_versions \
                 (local_id, version, published_at, note, content_md, content_html) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for v in rows {
                st.execute(params![
                    id.0,
                    v.version,
                    v.published_at,
                    v.note,
                    v.content_md,
                    v.content_html
                ])?;
            }
        }
        set_latest(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    /// A private publish landed: the item is private as of private version
    /// `version`, and `published` is the text that went into it (so the
    /// working copy is clean until it is edited again). No public version
    /// and no permalink: no public route serves it.
    pub fn after_private_publish(&self, id: &LocalId, version: u32, published: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET status = ?2, private_version = ?3, base_content = ?4, \
             dirty = (content_md <> ?4) WHERE local_id = ?1",
            params![id.0, PRIVATE_STATUS, version, published],
        )?;
        Ok(())
    }
}

/// Take the private taint from a served item, inside a transaction that is
/// already holding the row. Called from both intake paths (`insert_wire` for
/// a row new here, `merge_one` for one already held).
///
/// `None` in the wire means the item carried no `provenance` member at all,
/// which is *unknown* rather than "no": nothing changes. The mark is the
/// blyg's, and never Burrow's to invent.
pub(super) fn follow_taint_tx(
    tx: &rusqlite::Connection,
    id: &LocalId,
    w: &WireItem,
) -> rusqlite::Result<()> {
    if let Some(t) = w.private_taint() {
        tx.execute(
            "UPDATE items SET private_taint = ?2 WHERE local_id = ?1",
            params![id.0, t],
        )?;
    }
    Ok(())
}

/// The item's private counter is the newest private version held for it: a
/// fact about the history, not about the item's status, so an item raised to
/// public still shows the p-numbers it had.
fn set_latest(tx: &rusqlite::Connection, id: &LocalId) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE items SET private_version = \
         (SELECT MAX(version) FROM private_versions WHERE local_id = ?1) \
         WHERE local_id = ?1",
        params![id.0],
    )?;
    Ok(())
}
