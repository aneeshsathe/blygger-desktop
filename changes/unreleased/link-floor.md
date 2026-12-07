section: Fixed

- **Browse: a page's item link is found by protocol 0.4's locating floor.**
  Following a link to a blyg page, Burrow reads the page's `<link>`
  attributes in order, so an `href=` written inside another attribute's
  quoted value (a `title`, say) is no longer taken for the link, and it
  decodes numeric character references in `href`, so a WordPress page that
  writes `&#038;` for `&` names its item document correctly. Spec 0.4
  §15.4 step 1 (decision #124, blygger-spec#48);
  `crates/blyg-core/src/browse/probe.rs`.
