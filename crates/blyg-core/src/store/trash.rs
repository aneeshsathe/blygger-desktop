//! --- trash --- The unsubscribe trash, as held here (`crate::trash`;
//! schema v24).
//!
//! A trashed subscription's reading rows and hopper picks live in
//! `trash_reading` and `trash_hopper_items`, column for column as they were
//! in `reading` and `hopper_items`, read marks and thumbs included. Nothing
//! that reads the reading list or a hopper reads these tables, so a trashed
//! source shows nowhere; a restore moves the very rows back.
//!
//! Every move is keyed by the subscription (`trash_reading_sub`, the
//! primary keys), so its cost is that source's rows, not the list's
//! (`trash_tests.rs`, `trashing_costs_the_sources_rows_not_the_list`).

use std::collections::HashSet;

use rusqlite::{OptionalExtension, Transaction, params};

use super::Store;
use crate::api::Prune;
use crate::backend::{CoreError, Result};
use crate::model::{ReadingItem, SubId, Subscription};
use crate::trash::{Kept, TrashedSubscription, sort};

fn to_json<T: serde::Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|e| CoreError::Storage(e.to_string()))
}

/// What one subscription's rows keep: hopper picks, thumbs and read marks.
fn kept_of(tx: &Transaction, sub: &SubId) -> Result<Kept> {
    let picks: i64 = tx.query_row(
        "SELECT COUNT(*) FROM trash_hopper_items WHERE subscription_id = ?1",
        [sub],
        |r| r.get(0),
    )?;
    let read: i64 = tx.query_row(
        "SELECT COUNT(*) FROM trash_reading WHERE subscription_id = ?1 AND read_version IS NOT NULL",
        [sub],
        |r| r.get(0),
    )?;
    let thumbs: i64 = tx.query_row(
        "SELECT COUNT(*) FROM trash_reading WHERE subscription_id = ?1 \
         AND json_extract(json, '$.thumb') IS NOT NULL",
        [sub],
        |r| r.get(0),
    )?;
    Ok(Kept {
        hopper_items: picks as u32,
        signals: thumbs as u32,
        read_marks: read as u32,
    })
}

/// Move one subscription's held rows and hopper picks into the trash
/// tables (a row already there under the same key is replaced). True when
/// anything moved.
fn move_out(tx: &Transaction, sub: &SubId) -> Result<bool> {
    tx.execute(
        "DELETE FROM trash_reading WHERE subscription_id = ?1 AND remote_id IN \
         (SELECT remote_id FROM reading WHERE subscription_id = ?1)",
        [sub],
    )?;
    let rows = tx.execute(
        "INSERT INTO trash_reading SELECT * FROM reading WHERE subscription_id = ?1",
        [sub],
    )?;
    tx.execute("DELETE FROM reading WHERE subscription_id = ?1", [sub])?;
    tx.execute("DELETE FROM reading_refs WHERE subscription_id = ?1", [sub])?;
    tx.execute(
        "DELETE FROM trash_hopper_items WHERE subscription_id = ?1 AND rowid IN \
         (SELECT t.rowid FROM trash_hopper_items t JOIN hopper_items h \
          ON h.subscription_id = t.subscription_id AND h.hopper_id = t.hopper_id \
          AND h.remote_id = t.remote_id WHERE t.subscription_id = ?1)",
        [sub],
    )?;
    let picks = tx.execute(
        "INSERT INTO trash_hopper_items SELECT * FROM hopper_items WHERE subscription_id = ?1",
        [sub],
    )?;
    tx.execute("DELETE FROM hopper_items WHERE subscription_id = ?1", [sub])?;
    Ok(rows + picks > 0)
}

/// Move them back (a row the list has meanwhile is kept as the list has
/// it; a pick in a hopper deleted meanwhile goes with the hopper, as the
/// studio's restore does). True when anything moved.
fn move_back(tx: &Transaction, sub: &SubId) -> Result<bool> {
    let rows = tx.execute(
        "INSERT OR IGNORE INTO reading SELECT * FROM trash_reading WHERE subscription_id = ?1",
        [sub],
    )?;
    // The references come from each row's JSON (`reading_refs`).
    let jsons: Vec<String> = {
        let mut st = tx.prepare("SELECT json FROM trash_reading WHERE subscription_id = ?1")?;
        st.query_map([sub], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for json in jsons {
        if let Ok(it) = serde_json::from_str::<ReadingItem>(&json) {
            super::reading::put_refs(tx, &it)?;
        }
    }
    let picks = tx.execute(
        "INSERT OR IGNORE INTO hopper_items SELECT * FROM trash_hopper_items t \
         WHERE t.subscription_id = ?1 AND EXISTS (SELECT 1 FROM hoppers h WHERE h.id = t.hopper_id)",
        [sub],
    )?;
    drop_trash(tx, sub)?;
    Ok(rows + picks > 0)
}

/// Forget one trashed subscription and everything it kept.
fn drop_trash(tx: &Transaction, sub: &SubId) -> Result<bool> {
    let mut n = tx.execute(
        "DELETE FROM trash_reading WHERE subscription_id = ?1",
        [sub],
    )?;
    n += tx.execute(
        "DELETE FROM trash_hopper_items WHERE subscription_id = ?1",
        [sub],
    )?;
    n += tx.execute("DELETE FROM trash_subscriptions WHERE id = ?1", [sub])?;
    Ok(n > 0)
}

/// Put `entry` in the trash, its held rows and picks with it, and take its
/// subscription off the list (kept beside the entry, for a restore here).
fn put_in_trash(tx: &Transaction, entry: &TrashedSubscription) -> Result<bool> {
    let sub: Option<String> = tx
        .query_row(
            "SELECT json FROM subscriptions WHERE id = ?1",
            [&entry.id],
            |r| r.get(0),
        )
        .optional()?;
    let moved = move_out(tx, &entry.id)?;
    let gone = tx.execute("DELETE FROM subscriptions WHERE id = ?1", [&entry.id])?;
    let mut entry = entry.clone();
    if entry.kept == Kept::default() {
        entry.kept = kept_of(tx, &entry.id)?;
    }
    tx.execute(
        "INSERT INTO trash_subscriptions (id, json, sub) VALUES (?1, ?2, ?3) \
         ON CONFLICT (id) DO UPDATE SET json = ?2, sub = COALESCE(?3, sub)",
        params![entry.id, to_json(&entry)?, sub],
    )?;
    Ok(moved || gone > 0)
}

impl Store {
    /// The trash as held here, newest first.
    pub fn trash(&self) -> Vec<TrashedSubscription> {
        let c = self.conn();
        let Ok(mut st) = c.prepare_cached("SELECT json FROM trash_subscriptions") else {
            return vec![];
        };
        let mut v: Vec<TrashedSubscription> = st
            .query_map([], |r| r.get::<_, String>(0))
            .map(|it| {
                it.filter_map(|s| s.ok())
                    .filter_map(|s| serde_json::from_str(&s).ok())
                    .collect()
            })
            .unwrap_or_default();
        sort(&mut v);
        v
    }

    /// The reading rows the trash keeps for `sub` (what a restore brings
    /// back here), read marks and thumbs as they were.
    pub fn trashed_rows(&self, sub: &SubId) -> Vec<ReadingItem> {
        let c = self.conn();
        let Ok(mut st) = c.prepare(
            "SELECT json, read_version FROM trash_reading WHERE subscription_id = ?1 \
             ORDER BY remote_id",
        ) else {
            return vec![];
        };
        st.query_map([sub], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<u32>>(1)?))
        })
        .map(|it| {
            it.filter_map(|r| r.ok())
                .filter_map(|(json, read)| {
                    let mut it: ReadingItem = serde_json::from_str(&json).ok()?;
                    it.read_version = read;
                    Some(it)
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// The hopper picks the trash keeps for `sub`: `(hopper, remote id)`.
    pub fn trashed_picks(&self, sub: &SubId) -> Vec<(String, String)> {
        let c = self.conn();
        let Ok(mut st) = c.prepare(
            "SELECT hopper_id, remote_id FROM trash_hopper_items WHERE subscription_id = ?1 \
             ORDER BY hopper_id, remote_id",
        ) else {
            return vec![];
        };
        st.query_map([sub], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|it| it.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// Unsubscribed here, on a blyg that keeps a trash: the subscription
    /// leaves the list, and its held rows and hopper picks move into the
    /// trash with their read marks and thumbs. Nothing is deleted. True
    /// when anything changed.
    pub fn trash_subscription(&self, entry: &TrashedSubscription) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let changed = put_in_trash(&tx, entry)?;
        tx.commit()?;
        Ok(changed)
    }

    /// Unsubscribed here (the blyg answered the `DELETE`). Where the blyg
    /// keeps a trash (`keeps_trash`), the subscription goes to the trash
    /// here as it did there, its rows and hopper picks with it
    /// ([`Store::trash_subscription`]). Otherwise, as before the trash: it
    /// leaves the list and its rows go now, your removal, not on a list's
    /// word. True when anything changed.
    pub fn unsubscribed(&self, sub_id: &SubId, keeps_trash: bool, now_ms: i64) -> Result<bool> {
        let held = self.subscriptions().into_iter().find(|s| s.id == *sub_id);
        match held {
            Some(sub) if keeps_trash => {
                self.trash_subscription(&TrashedSubscription::here(&sub, now_ms))
            }
            held => {
                self.edit_subscription(sub_id, |_| false)?;
                Ok(self.drop_subscription_rows(sub_id)? | held.is_some())
            }
        }
    }

    /// Restored (here, or by subscribing to the same source again): `sub`
    /// as the blyg answered it joins the list, and what the trash kept for
    /// it comes back. True when anything changed (false when it wasn't in
    /// the trash here and is already listed).
    pub fn restore_trashed(&self, sub: &Subscription) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let listed: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM subscriptions WHERE id = ?1)",
            [&sub.id],
            |r| r.get(0),
        )?;
        let mut changed = false;
        if !listed {
            let pos: i64 = tx.query_row(
                "SELECT COALESCE(MAX(pos), -1) + 1 FROM subscriptions",
                [],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO subscriptions (pos, id, json) VALUES (?1, ?2, ?3)",
                params![pos, sub.id, to_json(sub)?],
            )?;
            changed = true;
        }
        changed |= move_back(&tx, &sub.id)?;
        tx.commit()?;
        Ok(changed)
    }

    /// Deleted now, here (or the blyg answered that it isn't in its trash):
    /// the entry and everything it kept go for good. True when anything
    /// went.
    pub fn purge_trashed(&self, id: &SubId) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let gone = drop_trash(&tx, id)?;
        tx.commit()?;
        Ok(gone)
    }

    /// The blyg lists these subscriptions: any of them held in the trash
    /// here was restored elsewhere (a source is never both listed and
    /// trashed), so what the trash kept for it comes back now, before the
    /// trash list is next read. Costs one read of the trash's ids, plus the
    /// moved source's rows. True when anything moved.
    pub(super) fn restore_listed(&self, subs: &[Subscription]) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let trashed: Vec<SubId> = {
            let mut st = tx.prepare_cached("SELECT id FROM trash_subscriptions")?;
            st.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut changed = false;
        for id in trashed
            .iter()
            .filter(|id| subs.iter().any(|s| s.id == **id))
        {
            changed |= move_back(&tx, id)? | true;
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Lay the blyg's whole trash list (`GET /api/subscription-trash`, one
    /// unpaged read) over what's held, after its subscription list:
    ///
    /// - an entry it lists that isn't held here (unsubscribed elsewhere)
    ///   joins, and takes its rows and picks off the lists; one held here
    ///   takes the blyg's dates and counts;
    /// - an entry held here that it doesn't list was restored elsewhere when
    ///   the subscription list has it again (its rows come back), and
    ///   otherwise deleted or expired there: it goes for good, but only on a
    ///   list that may remove (`prune`, `api::Prune`).
    ///
    /// True when anything changed.
    pub fn hold_trash(&self, served: &[TrashedSubscription], prune: Prune) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let mut changed = false;
        let held: Vec<(SubId, String)> = {
            let mut st = tx.prepare("SELECT id, json FROM trash_subscriptions")?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        for entry in served {
            match held.iter().find(|(id, _)| *id == entry.id) {
                Some((_, json)) if *json == to_json(entry)? => {}
                Some(_) => {
                    tx.execute(
                        "UPDATE trash_subscriptions SET json = ?2 WHERE id = ?1",
                        params![entry.id, to_json(entry)?],
                    )?;
                    changed = true;
                }
                None => changed |= put_in_trash(&tx, entry)? | true,
            }
        }
        let listed: HashSet<&SubId> = served.iter().map(|e| &e.id).collect();
        for (id, _) in held.iter().filter(|(id, _)| !listed.contains(id)) {
            let live: Option<String> = tx
                .query_row("SELECT json FROM subscriptions WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?;
            if live.is_some() {
                changed |= move_back(&tx, id)? | true;
            } else if prune == Prune::Allowed {
                changed |= drop_trash(&tx, id)?;
            }
        }
        tx.commit()?;
        Ok(changed)
    }
}
