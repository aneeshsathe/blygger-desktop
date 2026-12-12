section: Added

- **Subscriptions: unsubscribing moves a source to the trash for 30 days
  (studio 0.78).** On a blyg running studio 0.78 or later (contract 7.5.0),
  Unsubscribe moves the source to the trash at the end of the Subscriptions
  screen (⇧⌘S): its posts leave Reading, and its hopper picks, thumbs and
  read marks wait with it. Restore, or subscribing to it again, brings it
  back with its marks; Delete now (asked twice) forgets it for good; the
  blyg deletes it after 30 days. A source unsubscribed or restored from
  another studio follows on the next sync. On an older studio Unsubscribe
  deletes at once, as before. (`blyg_core::trash`, `store/trash.rs`,
  `reading/trash.rs`; `Backend::subscription_trash`, `restore_subscription`,
  `purge_subscription`.)
- **Subscriptions: the same blyg under two addresses.** Subscribing to a
  blyg you already follow under another address shows your blyg's reason,
  naming the subscription that follows it; a subscription the blyg flags
  `same-blyg` says so in full on the Subscriptions screen.
- **Tour: the trash.** A step in the Reading tour (“Unsubscribed, not
  gone”) lands on a sample source in the trash.
