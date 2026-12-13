//! --- in response to --- The held copy a stub answers
//! (`crate::in_response_to`): another subscription's post, found by its id
//! (index `reading_remote`, schema v26) and checked against its blyg, else
//! one of your own published posts by server id (`items.server_id` is
//! unique). Two indexed lookups, whatever the size of the reading list.

use rusqlite::params;

use super::Store;
use crate::in_response_to::{Held, InResponseTo, OWN_SUB, describe, quotes_target, target};
use crate::model::{ReadingItem, Status, SubId, post_key};

impl Store {
    /// What the reading row `reply` answers, labelled from what is held
    /// now. `None` when it isn't a stub.
    pub fn in_response_to(&self, reply: &ReadingItem) -> Option<InResponseTo> {
        let mut answer = target(reply.stub_of.as_ref()?)?;
        answer.quoted = quotes_target(reply, answer.id.as_deref());
        let held = answer.id.as_deref().and_then(|id| {
            answer
                .origin
                .as_deref()
                .and_then(|origin| self.held_import(origin, id))
                .or_else(|| self.held_own(id))
        });
        Some(describe(answer, held))
    }

    /// A current imported copy of `(origin, id)`, the lowest subscription
    /// id first (the studio's order, less its hopper rule).
    fn held_import(&self, origin: &str, id: &str) -> Option<Held> {
        let want = post_key(origin, id);
        let c = self.rconn();
        let mut st = c
            .prepare_cached(
                "SELECT subscription_id, origin, json FROM reading \
                 WHERE remote_id = ?1 COLLATE NOCASE AND state = 'current' \
                 ORDER BY subscription_id",
            )
            .ok()?;
        let rows = st
            .query_map(params![id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .ok()?;
        for (sub, row_origin, json) in rows.flatten() {
            if post_key(&row_origin, id) != want {
                continue;
            }
            let Ok(item) = serde_json::from_str::<ReadingItem>(&json) else {
                continue;
            };
            return Some(Held {
                sub: SubId::from(sub),
                kind: item.kind,
                html: item.content_html,
                md: item.content_md,
            });
        }
        None
    }

    /// One of your own posts, public, by its server id.
    fn held_own(&self, id: &str) -> Option<Held> {
        let local = self
            .local_id_for_server(id)
            .or_else(|| self.local_id_for_server(&id.to_ascii_lowercase()))?;
        let item = self.item(&local)?;
        if item.status != Status::Public {
            return None;
        }
        Some(Held {
            sub: SubId::from(OWN_SUB),
            kind: item.kind,
            html: String::new(),
            md: item.content_md,
        })
    }
}
