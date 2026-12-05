section: Fixed

- **Burrow web: Drafts no longer lists private posts.** A private post's
  public version stays 0, so the Posts list's Drafts filter counted it as
  never published; it was published, to the notebook. Drafts now holds
  drafts and notes only, and All still lists private posts
  (`crates/blyg-web/src/parity/filters.rs`).
