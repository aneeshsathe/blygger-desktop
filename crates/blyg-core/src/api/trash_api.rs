//! --- trash --- The owner-API calls of the unsubscribe trash (studio 0.78,
//! contract 7.5.0; the shapes and what the studio keeps are in
//! `crate::trash`). Read only from a studio whose capabilities list
//! `listSubscriptionTrash`; restore and delete-now only where they list
//! `restoreSubscription` and `purgeSubscriptionTrash` too.

use serde::Deserialize;

use super::wire::WireSubscription;
use super::{Api, enc};
use crate::backend::{CoreError, Result};
use crate::model::Subscription;
use crate::trash::{LIST_OPERATION, PURGE_OPERATION, RESTORE_OPERATION, TrashedSubscription};

#[derive(Deserialize)]
struct Listed {
    items: Vec<TrashedSubscription>,
}

impl Api {
    /// Whether this studio keeps an unsubscribe trash that this sign-in may
    /// read (`listSubscriptionTrash`). A studio before 0.78 doesn't.
    pub fn serves_trash(&self) -> Result<bool> {
        self.offers_all(&[LIST_OPERATION])
    }

    /// Whether this sign-in may restore from it and delete from it.
    pub fn takes_trash(&self) -> Result<bool> {
        self.offers_all(&[RESTORE_OPERATION, PURGE_OPERATION])
    }

    /// `GET /api/subscription-trash`: the whole trash (it isn't paged),
    /// newest first.
    pub fn list_subscription_trash(&self) -> Result<Vec<TrashedSubscription>> {
        let v = self.call("GET", "/api/subscription-trash", None)?;
        let listed: Listed = serde_json::from_value(v)
            .map_err(|e| CoreError::Other(format!("unexpected trash answer: {e}")))?;
        Ok(listed.items)
    }

    /// `POST /api/subscription-trash/{id}/restore`: back under its own id,
    /// marks and all; the blyg re-imports its items. 404: not in the trash;
    /// 409: a live subscription follows the same source.
    pub fn restore_subscription(&self, id: &str) -> Result<Subscription> {
        let v = self.call(
            "POST",
            &format!("/api/subscription-trash/{}/restore", enc(id)),
            None,
        )?;
        let w: WireSubscription = serde_json::from_value(v)
            .map_err(|e| CoreError::Other(format!("unexpected subscription answer: {e}")))?;
        Ok(w.into())
    }

    /// `DELETE /api/subscription-trash/{id}` ("delete now"). 404: it isn't
    /// in the trash.
    pub fn purge_subscription_trash(&self, id: &str) -> Result<()> {
        self.call(
            "DELETE",
            &format!("/api/subscription-trash/{}", enc(id)),
            None,
        )
        .map(|_| ())
    }
}
