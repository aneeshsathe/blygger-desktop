section: Development

- **Sample data: client access follows studio 0.84.** The fake blyg's
  browser sign-ins (`BLYGGER_FAKE=1`, the `aa-access` scene) say "last
  renewed" and end about 90 days out, and its manual token keeps a fixed
  30-day "expires"; Burrow's own sign-in said "ends if unused in 17 days",
  the old 30-day rule (`fake/access_ai_seed.rs`).
