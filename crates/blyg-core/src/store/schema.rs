//! Forward-only migrations, tracked with `PRAGMA user_version`.
//! Never edit a shipped migration; append a new one.

use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE items (
        rid             INTEGER PRIMARY KEY,
        local_id        TEXT NOT NULL UNIQUE,
        server_id       TEXT UNIQUE,
        kind            TEXT NOT NULL,
        -- kind of the server-side draft, when known (for set_kind recreation)
        server_kind     TEXT,
        status          TEXT NOT NULL,
        version         INTEGER NOT NULL DEFAULT 0,
        dirty           INTEGER NOT NULL DEFAULT 1,
        content_md      TEXT NOT NULL DEFAULT '',
        created         TEXT NOT NULL,
        updated         TEXT NOT NULL,
        permalink       TEXT,
        stub_of         TEXT,
        forked_from     TEXT,
        show_responses  INTEGER NOT NULL DEFAULT 0,
        conflict        INTEGER NOT NULL DEFAULT 0,
        -- server `updated` / content_md the local copy was last synced against
        base_updated    TEXT,
        base_content    TEXT,
        -- the server's content while `conflict` = 1
        theirs_content  TEXT
    );
    CREATE INDEX items_updated ON items(updated DESC, rid DESC);

    CREATE VIRTUAL TABLE items_fts USING fts5(
        content_md, content='items', content_rowid='rid', tokenize='trigram'
    );
    CREATE TRIGGER items_ai AFTER INSERT ON items BEGIN
        INSERT INTO items_fts(rowid, content_md) VALUES (new.rid, new.content_md);
    END;
    CREATE TRIGGER items_ad AFTER DELETE ON items BEGIN
        INSERT INTO items_fts(items_fts, rowid, content_md) VALUES ('delete', old.rid, old.content_md);
    END;
    CREATE TRIGGER items_au AFTER UPDATE OF content_md ON items BEGIN
        INSERT INTO items_fts(items_fts, rowid, content_md) VALUES ('delete', old.rid, old.content_md);
        INSERT INTO items_fts(rowid, content_md) VALUES (new.rid, new.content_md);
    END;

    CREATE TABLE outbox (
        seq         INTEGER PRIMARY KEY AUTOINCREMENT,
        local_id    TEXT NOT NULL,
        op          TEXT NOT NULL,          -- create | save | recreate
        payload     TEXT NOT NULL DEFAULT '{}',
        not_before  INTEGER NOT NULL,       -- unix ms; debounce
        in_flight   INTEGER NOT NULL DEFAULT 0,
        attempts    INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX outbox_local ON outbox(local_id);

    CREATE TABLE versions (
        local_id      TEXT NOT NULL,
        version       INTEGER NOT NULL,
        published_at  TEXT NOT NULL,
        note          TEXT,
        pinned        INTEGER NOT NULL DEFAULT 0,
        endcap        INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (local_id, version)
    );

    -- One row per post: keyed by (subscription_id, remote_id), upserted on
    -- every pull, never appended. Read state is local-only.
    CREATE TABLE reading (
        subscription_id   TEXT NOT NULL,
        remote_id         TEXT NOT NULL,
        origin            TEXT NOT NULL,
        observed_at       TEXT NOT NULL,
        -- absolute page URL (resolved against origin), for de-duplication
        page_url          TEXT,
        -- 'blyg' | 'rss' | NULL (subscription unknown)
        sub_kind          TEXT,
        state             TEXT NOT NULL,
        version           INTEGER NOT NULL,
        json              TEXT NOT NULL,
        read_version      INTEGER,
        read_snapshot_md  TEXT,
        PRIMARY KEY (subscription_id, remote_id)
    );
    CREATE INDEX reading_observed ON reading(observed_at DESC);
    CREATE INDEX reading_page ON reading(subscription_id, page_url);

    CREATE TABLE subscriptions (
        pos   INTEGER PRIMARY KEY,
        id    TEXT NOT NULL UNIQUE,
        json  TEXT NOT NULL
    );

    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
    "#,
    // v2: versions & pins (spec §8.4, §13.4). Stop retaining the unpinned text
    // of other people's past versions, purge the content of withdrawn posts
    // that no pin backs, and cache public changelogs and pins.
    r#"
    UPDATE reading SET read_snapshot_md = NULL;
    ALTER TABLE reading DROP COLUMN read_snapshot_md;
    UPDATE reading
       SET json = json_set(json, '$.content_md', '', '$.content_html', '')
     WHERE state = 'tombstone'
       AND json_extract(json, '$.pinned_version_retained') IS NULL;

    -- Public changelog of someone else's item, keyed by origin (the same post
    -- can arrive through several subscriptions). Short TTL.
    CREATE TABLE remote_changelog (
        origin      TEXT NOT NULL,
        remote_id   TEXT NOT NULL,
        json        TEXT NOT NULL,
        fetched_at  INTEGER NOT NULL,   -- unix ms
        PRIMARY KEY (origin, remote_id)
    );

    -- Pinned versions (items/{id}/v{n}.json). Pins are immutable, so these
    -- are kept forever, including past withdrawal (§13.4 allows it).
    CREATE TABLE remote_pins (
        origin      TEXT NOT NULL,
        remote_id   TEXT NOT NULL,
        version     INTEGER NOT NULL,
        json        TEXT NOT NULL,
        fetched_at  INTEGER NOT NULL,
        PRIMARY KEY (origin, remote_id, version)
    );
    "#,
    // v3: client-recorded TK provenance (docs/SPEC.md § Client-recorded
    // provenance). `tk_prov` is a JSON array, one entry per TK scope of
    // `tk_prov_md` (the text it's keyed to), NULL = not tracked here.
    // `tk_prov_dirty` = the server's copy needs the combined push.
    r#"
    ALTER TABLE items ADD COLUMN tk_prov TEXT;
    ALTER TABLE items ADD COLUMN tk_prov_md TEXT;
    ALTER TABLE items ADD COLUMN tk_prov_dirty INTEGER NOT NULL DEFAULT 0;
    "#,
    // v4 --- profiles --- (docs/SPEC.md § Profiles): someone's public
    // profile as last fetched, for offline use. Keyed by the URL that was
    // opened and by the resolved origin (both rows hold the same JSON).
    r#"
    CREATE TABLE profiles (
        key         TEXT PRIMARY KEY,
        json        TEXT NOT NULL,
        fetched_at  INTEGER NOT NULL    -- unix ms
    );
    "#,
    // v5: the reading list sorts by the post's own date (issue #6), not by
    // when the server imported it. `sort_at` = `ReadingItem::sort_at()`
    // (updated, else created, else observed_at; normalized UTC), written on
    // every upsert. Existing rows are filled in by `Store::init`
    // (`backfill_sort_at`), which parses dates the way the app does.
    r#"
    ALTER TABLE reading ADD COLUMN sort_at TEXT NOT NULL DEFAULT '';
    CREATE INDEX reading_sort ON reading(sort_at DESC, subscription_id, remote_id);
    "#,
    // v6 --- responses --- (issue #7): what each reading row quotes, stubs
    // or forks (`ReadingItem::references`), so "who responded to this post,
    // in your network" is an index lookup. Derived from `reading.json`,
    // rewritten on every upsert, filled for existing rows by `Store::init`.
    r#"
    CREATE TABLE reading_refs (
        subscription_id  TEXT NOT NULL,
        remote_id        TEXT NOT NULL,
        target_origin    TEXT NOT NULL,   -- normalized (post_key)
        target_id        TEXT NOT NULL,   -- lowercased
        relation         TEXT NOT NULL,   -- quotes | stubs | forks
        version          INTEGER,
        PRIMARY KEY (subscription_id, remote_id, target_origin, target_id, relation)
    );
    CREATE INDEX reading_refs_target ON reading_refs(target_id, target_origin);
    "#,
    // v7 --- reader folders --- the Reader's folders of subscriptions. Local
    // only (never synced; the server's hoppers are something else). One
    // folder per subscription; deleting a folder unfiles its subscriptions.
    // Membership is keyed by subscription id without a foreign key, because
    // `subscriptions` is rewritten on every pull.
    r#"
    CREATE TABLE folders (
        id        TEXT PRIMARY KEY,
        name      TEXT NOT NULL,
        position  INTEGER NOT NULL
    );
    CREATE TABLE folder_members (
        subscription_id  TEXT PRIMARY KEY,
        folder_id        TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE
    );
    CREATE INDEX folder_members_folder ON folder_members(folder_id);
    "#,
    // v8: the item's own responses choice (studio 0.8): 'default' | 'show' |
    // 'hide', NULL when the server hasn't reported one. `show_responses`
    // stays the effective state.
    r#"
    ALTER TABLE items ADD COLUMN responses_mode TEXT;
    "#,
    // v9: one reference per (post, target), the strongest relation winning
    // (fork > stub > quote), and whether the quote is of a passage. The
    // backfill after any migration rebuilds the rows under the new rule.
    r#"
    ALTER TABLE reading_refs ADD COLUMN partial INTEGER NOT NULL DEFAULT 0;
    "#,
    // v10: the item's generated-text highlight (studio 0.27), like v8's
    // responses: `highlight_mode` is its own choice ('default' | 'show' |
    // 'hide', NULL = unreported), `highlight` the effective state.
    r#"
    ALTER TABLE items ADD COLUMN highlight_mode TEXT;
    ALTER TABLE items ADD COLUMN highlight INTEGER NOT NULL DEFAULT 0;
    "#,
    // v11: full-text search over imported posts for the `[[` / `![[`
    // picker (studio 0.29), a trigram index like `items_fts`. Keyed by the
    // reading row's rowid and kept current by triggers, so the reading
    // code never has to think about it. The text is the post's Markdown
    // (an RSS row without any: its HTML).
    r#"
    CREATE VIRTUAL TABLE reading_fts USING fts5(body, tokenize='trigram');
    INSERT INTO reading_fts(rowid, body)
        SELECT rowid, COALESCE(NULLIF(json_extract(json, '$.content_md'), ''),
                               json_extract(json, '$.content_html'), '')
          FROM reading;
    CREATE TRIGGER reading_fts_ai AFTER INSERT ON reading BEGIN
        DELETE FROM reading_fts WHERE rowid = new.rowid;
        INSERT INTO reading_fts(rowid, body) VALUES (new.rowid,
            COALESCE(NULLIF(json_extract(new.json, '$.content_md'), ''),
                     json_extract(new.json, '$.content_html'), ''));
    END;
    CREATE TRIGGER reading_fts_ad AFTER DELETE ON reading BEGIN
        DELETE FROM reading_fts WHERE rowid = old.rowid;
    END;
    CREATE TRIGGER reading_fts_au AFTER UPDATE OF json ON reading BEGIN
        DELETE FROM reading_fts WHERE rowid = old.rowid;
        INSERT INTO reading_fts(rowid, body) VALUES (new.rowid,
            COALESCE(NULLIF(json_extract(new.json, '$.content_md'), ''),
                     json_extract(new.json, '$.content_html'), ''));
    END;
    "#,
    // v12 --- read/unread --- (store/read_sync.rs)
    // `read_at`: when the row was marked read here (unix ms), until the
    //   server confirms it (then NULL). Sent as `read_at` to a server that
    //   can clear read state, so an old read can't undo a newer "unread".
    //   Reads from before this migration have no known time: 0.
    // `read_floor`: the row was marked unread here; server read versions at
    //   or below it are stale and don't re-mark it read.
    // Subscriptions gain `title_follows_source` (studio 0.30): unknown
    //   until the next pull, so false (the name stays as it is).
    r#"
    ALTER TABLE reading ADD COLUMN read_at INTEGER;
    ALTER TABLE reading ADD COLUMN read_floor INTEGER;
    UPDATE reading SET read_at = 0 WHERE read_version IS NOT NULL;
    UPDATE subscriptions SET json = json_insert(json, '$.title_follows_source', json('false'));
    "#,
    // v13 --- browse --- (store/browse.rs; studio 0.49's migration 0033)
    // `browse_log`: the owner's walk through the reader when the blyg
    //   doesn't keep it (a studio before 0.49, or a credential without
    //   `reading:state`). A tree: each step names the step it was reached
    //   from. Private: never sent anywhere.
    // `link_probe`: whether a link names a blyg item, as learned by looking
    //   at the page (§5.8's rel="alternate" item document); misses too, so
    //   a page isn't fetched again on every open. `checked_at` is unix ms.
    r#"
    CREATE TABLE browse_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        at        TEXT NOT NULL,
        trail     TEXT NOT NULL,
        parent_id INTEGER,
        origin    TEXT NOT NULL,
        remote_id TEXT NOT NULL,
        version   INTEGER,
        via       TEXT NOT NULL,
        title     TEXT
    );
    CREATE INDEX browse_log_trail ON browse_log (trail, id);
    CREATE TABLE link_probe (
        url        TEXT PRIMARY KEY,
        origin     TEXT,
        remote_id  TEXT,
        checked_at INTEGER NOT NULL
    );
    "#,
    // v14 --- hoppers --- (store/hoppers.rs)
    // `hoppers`: the blyg's hoppers as last read (a `Hopper` as JSON), in
    //   the server's order, so the sources pane lists them offline.
    // `hopper_items`: every membership, with the pending outbox ops already
    //   applied; `item_json` is the imported item the hopper read returned
    //   (a `ReadingItem`), for a post this Mac doesn't hold. `~own` rows are
    //   your own posts.
    r#"
    CREATE TABLE hoppers (
        id       TEXT PRIMARY KEY,
        json     TEXT NOT NULL,
        position INTEGER NOT NULL
    );
    CREATE TABLE hopper_items (
        hopper_id       TEXT NOT NULL,
        subscription_id TEXT NOT NULL,
        remote_id       TEXT NOT NULL,
        added_at        TEXT NOT NULL DEFAULT '',
        item_json       TEXT,
        PRIMARY KEY (hopper_id, subscription_id, remote_id)
    );
    "#,
    // v15 studio contract 5: an item's private revision as the blyg last
    // reported it with what this Mac holds (`base_content`), sent with every
    // command on it (`expectedRevision`). NULL until the next read: the
    // first command on the item reads it then.
    r#"
    ALTER TABLE items ADD COLUMN revision INTEGER;
    "#,
    // v16 (performance): re-index a reading row's text only when its text
    // changed, not on every write of its JSON (a thumb, a hopper, lineage
    // filled in). Re-indexing a long post in the trigram index costs
    // milliseconds and megabytes of WAL. Only the trigger changes; the
    // index as stored is already right.
    r#"
    DROP TRIGGER reading_fts_au;
    CREATE TRIGGER reading_fts_au AFTER UPDATE OF json ON reading
    WHEN COALESCE(NULLIF(json_extract(old.json, '$.content_md'), ''),
                  json_extract(old.json, '$.content_html'), '')
         IS NOT
         COALESCE(NULLIF(json_extract(new.json, '$.content_md'), ''),
                  json_extract(new.json, '$.content_html'), '')
    BEGIN
        DELETE FROM reading_fts WHERE rowid = old.rowid;
        INSERT INTO reading_fts(rowid, body) VALUES (new.rowid,
            COALESCE(NULLIF(json_extract(new.json, '$.content_md'), ''),
                     json_extract(new.json, '$.content_html'), ''));
    END;
    "#,
    // v17 --- shelf --- (store/shelf.rs) your own posts kept to hand at
    // the top of the Write list, in your order. v22 widens it to others'
    // posts and syncs it (`crate::shelf`). Unrelated to version pins (`versions`,
    // `remote_pins`), which are public and permanent. A post that's deleted
    // here drops out by cascade.
    r#"
    CREATE TABLE shelf (
        local_id  TEXT PRIMARY KEY REFERENCES items(local_id) ON DELETE CASCADE,
        position  INTEGER NOT NULL
    );
    "#,
    // v18 (performance): typing no longer re-indexes the whole post on
    // every keystroke. A change to an item's text only notes the text the
    // trigram index still holds for it (`items_fts_stale`, the first time),
    // and `Store::flush_fts` re-indexes those rows later (after a typing
    // pause, after a pull). Searches treat a noted row as unindexed and
    // check its text directly, so they never miss a word. A write that
    // leaves the text as it was (a pull re-merging an item) notes nothing.
    // And the outbox gets an index on when its ops are due, which the
    // status and the sync worker ask after every save, and permalinks one
    // (`public_origin`, asked by every preview render, scanned every draft).
    r#"
    CREATE TABLE items_fts_stale (
        rid  INTEGER PRIMARY KEY,
        old  TEXT NOT NULL
    );
    DROP TRIGGER items_au;
    CREATE TRIGGER items_au AFTER UPDATE OF content_md ON items
    WHEN old.content_md IS NOT new.content_md
    BEGIN
        INSERT OR IGNORE INTO items_fts_stale(rid, old) VALUES (old.rid, old.content_md);
    END;
    DROP TRIGGER items_ad;
    CREATE TRIGGER items_ad AFTER DELETE ON items BEGIN
        INSERT INTO items_fts(items_fts, rowid, content_md) VALUES ('delete', old.rid,
            COALESCE((SELECT s.old FROM items_fts_stale s WHERE s.rid = old.rid), old.content_md));
        DELETE FROM items_fts_stale WHERE rid = old.rid;
    END;
    CREATE INDEX outbox_due ON outbox(not_before);
    CREATE INDEX items_permalink ON items(permalink)
        WHERE permalink IS NOT NULL AND permalink <> '';
    "#,
    // v19 --- trails --- (store/trails.rs) paths through posts you chose
    // to keep: ordered stops (your published posts as `~own`, and reading
    // rows), each with a one-line "why". Local only: never queued or sent.
    // `title` is the post's title when the stop was added, dropped once the
    // post is withdrawn (the stop stays as a tombstone). Self-contained: it
    // references no other table, so a stop outlives the row it names.
    r#"
    CREATE TABLE trails (
        id        TEXT PRIMARY KEY,
        name      TEXT NOT NULL,
        position  INTEGER NOT NULL,
        created   TEXT NOT NULL
    );
    CREATE TABLE trail_stops (
        trail_id        TEXT NOT NULL REFERENCES trails(id) ON DELETE CASCADE,
        position        INTEGER NOT NULL,
        subscription_id TEXT NOT NULL,
        remote_id       TEXT NOT NULL,
        origin          TEXT NOT NULL DEFAULT '',
        why             TEXT NOT NULL DEFAULT '',
        title           TEXT,
        PRIMARY KEY (trail_id, subscription_id, remote_id)
    );
    CREATE INDEX trail_stops_order ON trail_stops (trail_id, position);
    "#,
    // v20 --- nearby --- (store/nearby.rs) Nearby thoughts' index: one
    // embedding per piece of a post the rail can offer (`doc` is
    // `own:<local_id>` or `reading:<subscription_id>/<remote_id>`, `chunk`
    // its position, 0 the title), stored as little-endian f16 with the
    // model that made it, and a hash of the piece's text so an unchanged
    // piece isn't embedded again. Local only, derived, rebuilt at will.
    // A post that's deleted or withdrawn here loses its vectors at once
    // (the triggers), whatever the app's indexer is doing.
    r#"
    CREATE TABLE nearby_vectors (
        model  TEXT NOT NULL,
        doc    TEXT NOT NULL,
        chunk  INTEGER NOT NULL,
        hash   TEXT NOT NULL,
        vec    BLOB NOT NULL,
        PRIMARY KEY (model, doc, chunk)
    );
    CREATE INDEX nearby_vectors_doc ON nearby_vectors(doc);
    CREATE TRIGGER nearby_items_ad AFTER DELETE ON items BEGIN
        DELETE FROM nearby_vectors WHERE doc = 'own:' || old.local_id;
    END;
    CREATE TRIGGER nearby_items_withdrawn AFTER UPDATE OF status ON items
    WHEN new.status <> 'public' BEGIN
        DELETE FROM nearby_vectors WHERE doc = 'own:' || old.local_id;
    END;
    CREATE TRIGGER nearby_reading_ad AFTER DELETE ON reading BEGIN
        DELETE FROM nearby_vectors
         WHERE doc = 'reading:' || old.subscription_id || '/' || old.remote_id;
    END;
    CREATE TRIGGER nearby_reading_gone AFTER UPDATE OF state ON reading
    WHEN new.state <> 'current' BEGIN
        DELETE FROM nearby_vectors
         WHERE doc = 'reading:' || old.subscription_id || '/' || old.remote_id;
    END;
    "#,
    // v21 --- syndication --- (store/syndication.rs, decision #98) where a
    // post has been copied to on other networks, `[{url, version}]` as
    // JSON (NULL: none). On your own items it's local first: the outbox's
    // `syndication` op writes it to the blyg in place (no new version). On
    // imported reading rows it's what the blyg served with the row.
    r#"
    ALTER TABLE items ADD COLUMN syndication TEXT;
    ALTER TABLE reading ADD COLUMN syndication TEXT;
    "#,
    // v22 --- shelf sync --- (store/shelf.rs, crate::shelf) the shelf now
    // holds imported posts too, as the studio's synced `/api/shelf` does
    // (studio 0.61). A row is one of your own posts (`local_id`; its wire
    // name is `~own` and its server id, looked up when sent), or a post named
    // as the wire names it (`subscription_id`, `remote_id`): someone else's,
    // or one of yours this computer doesn't hold yet. Your posts keep their
    // places. Deleting a post here still drops its row by cascade.
    r#"
    CREATE TABLE shelf_v22 (
        local_id         TEXT UNIQUE REFERENCES items(local_id) ON DELETE CASCADE,
        subscription_id  TEXT,
        remote_id        TEXT,
        position         INTEGER NOT NULL,
        UNIQUE (subscription_id, remote_id),
        CHECK ((local_id IS NULL) <> (subscription_id IS NULL OR remote_id IS NULL))
    );
    INSERT INTO shelf_v22 (local_id, position) SELECT local_id, position FROM shelf;
    DROP TABLE shelf;
    ALTER TABLE shelf_v22 RENAME TO shelf;
    "#,
    // v23 --- private items --- (store/private.rs, contract 7.0.0, studio
    // 0.73) The notebook. An item the blyg calls private is already held:
    // `items.status` keeps the blyg's own word, `private` included. What
    // isn't is how far its private history has got (`private_version`: the
    // latest p-number known here, NULL until one is), and whether its
    // working copy drew on a private item (`private_taint`: the studio's
    // `GenerationProvenance.private`, which bars a public publish).
    //
    // `private_versions` is the history the panel shows (p1, p2, …), one row
    // per private version, replaced from `GET /items/{id}/private-versions`
    // under the prune decision like every other served list.
    r#"
    ALTER TABLE items ADD COLUMN private_version INTEGER;
    ALTER TABLE items ADD COLUMN private_taint INTEGER NOT NULL DEFAULT 0;

    CREATE TABLE private_versions (
        local_id      TEXT NOT NULL REFERENCES items(local_id) ON DELETE CASCADE,
        version       INTEGER NOT NULL,
        published_at  TEXT NOT NULL,
        note          TEXT,
        content_md    TEXT NOT NULL DEFAULT '',
        content_html  TEXT NOT NULL DEFAULT '',
        PRIMARY KEY (local_id, version)
    );
    "#,
    // v24 --- trash --- (store/trash.rs, crate::trash; studio 0.78,
    // contract 7.5.0) The unsubscribe trash. A subscription unsubscribed
    // here (or that the blyg's trash list names) moves its held reading
    // rows and hopper picks into shadow tables, read marks and thumbs with
    // them, so nothing that reads `reading` or `hopper_items` sees it and
    // a restore puts the very rows back. Each shadow table has the columns
    // of its source table, in order (`trash_tables_mirror_their_sources`
    // fails when a later migration adds one to one side only).
    r#"
    CREATE TABLE trash_subscriptions (
        id    TEXT PRIMARY KEY,
        json  TEXT NOT NULL,
        sub   TEXT
    );
    CREATE TABLE trash_reading AS SELECT * FROM reading WHERE 0;
    CREATE INDEX trash_reading_sub ON trash_reading(subscription_id);
    CREATE TABLE trash_hopper_items AS SELECT * FROM hopper_items WHERE 0;
    CREATE INDEX trash_hopper_items_sub ON trash_hopper_items(subscription_id);
    "#,
    // v25: the studio's chronological key (`order::chrono_at`: the earlier
    // of a post's date and its arrival, to the second). Every row is keyed
    // again from its JSON as the store opens (`reading::backfill_sort_at`).
    r#"
    UPDATE reading SET sort_at = '';
    "#,
    // v26 --- in response to --- (store/in_response_to.rs, studio 0.79's
    // `inResponseTo`) a stub's target is found among the held posts by its
    // id, whichever subscription holds it: an index on the id alone, as a
    // blyg spells it in any case, so labelling a reply costs a lookup and
    // not a walk of `reading` (`store/in_response_to_tests.rs`).
    r#"
    CREATE INDEX reading_remote ON reading(remote_id COLLATE NOCASE);
    "#,
];

/// Returns whether any migration ran.
pub fn migrate(conn: &mut Connection) -> rusqlite::Result<bool> {
    migrate_to(conn, MIGRATIONS.len())
}

/// Apply migrations up to (and including) version `target`. Returns whether
/// anything ran. Tests use this to build an old-schema database.
pub(super) fn migrate_to(conn: &mut Connection, target: usize) -> rusqlite::Result<bool> {
    let current: usize =
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    let mut ran = false;
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(current) {
        ran = true;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        tx.commit()?;
    }
    Ok(ran)
}

pub fn latest() -> usize {
    MIGRATIONS.len()
}
