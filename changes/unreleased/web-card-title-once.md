section: Fixed

- **Burrow web: a thread's card reads its title once.** A card whose title
  held any Markdown ("# A *third* view", a labelled link, inline code) read
  the title again at the start of its excerpt: the excerpt skipped the
  heading only when the line matched the title as written, not as the plain
  text the title is (`crates/blyg-web/src/read_api.rs`).
