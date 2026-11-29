section: Fixed

- **Browsing: a link to a page with an oEmbed link names its item again.** A
  page whose CMS offers oEmbed autodiscovery carries
  `<link rel="alternate" type="application/json+oembed" …>`, usually before
  the item link. The probe that classifies a link took any `type` beginning
  with `application/json`, so it read the oEmbed answer, found no blyg item
  in it, and remembered the link as naming none for a week. `type` is now
  compared as a media type with its parameters set aside, as protocol 0.4
  §15.4 step 1 asks: `application/json; charset=utf-8` counts,
  `application/json+oembed` doesn't
  (`crates/blyg-core/src/browse/probe.rs`).
