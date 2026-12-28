section: Fixed

- **AI: the "no disclosure" notice appears only where it is true.** On a blyg
  that records disclosure itself (studio 0.73 and later), Burrow said text
  generated here would publish with no model and no sources. Since 0.36 that
  text is written in the form those blygs read (`[TK]impyrt …[/TK]`), so it
  is disclosed with its model, and from studio 0.83 with its sources too. The
  notice now comes only on a blyg before 0.83, once a save shows it didn't
  read the sources Burrow named, and says what is really lost there: text
  generated from other posts or pages publishes with no model and no
  sources, while text from its instruction alone keeps its model
  (`crates/blyg-app/src/server_notice.rs`, `Engine::sources_unread` in
  `crates/blyg-core/src/sync/mod.rs`).
