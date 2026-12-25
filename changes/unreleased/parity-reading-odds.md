section: Added

- **Agentic feed: Open as a Thread.** When your blyg also wrote an edition
  as a private draft thread, the masthead offers **Open as a Thread**,
  which opens that draft in Posts, as the studio does
  (blygger-studio 0.83 `agentic.tsx:301-306`).
  `crates/blyg-app/src/reading/agentic.rs`.
- **Search: `is:public`, `is:withdrawn` and `is:changed`.** The studio's
  Writing filters (public, withdrawn, unpublished changes;
  `authoring.tsx:1091-1118`) are operators in the omnibar, beside
  `is:draft`. `crates/blyg-core/src/loose.rs`.
