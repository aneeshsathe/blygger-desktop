section: Fixed

- **A private item's version history loads however long it is.** The read
  counted pages against its restart limit, so a history of more than four
  pages never loaded, and a cursor that expired part-way ended the read
  instead of starting it again. It now reads every page and restarts like
  every other list; `crates/blyg-core/src/api/mod.rs` (`private_versions`).
