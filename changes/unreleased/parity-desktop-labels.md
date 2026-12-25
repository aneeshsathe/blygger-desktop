section: Changed

- **Labels: Burrow uses Blygger Studio 0.83's words for the acts both
  name.** Blyg › Feeds › Check All Feeds Now is **Resync All Feeds** (a
  subscription's Check Now is **Resync**); Post › Put in Hopper… is **Add
  to Hopper…**; Delete Draft… is **Discard Draft…** (beside Discard
  Changes…, as the studio pairs them; its sheet asks "Discard this
  draft?"); Open on the Web is **Open Public Permalink**; Copy Link is
  **Copy URL**; Blyg › Contacts… is **Address Book…** and Add Author to
  Contacts… is **Add Author to Address Book…**; Blyg › Disconnect… and the
  switcher's Sign out… are **Log Out…** (it still forgets the token on
  this computer and can delete the local copy); Responses' Received / Sent
  are **Inbound / Outbound**; the publish sheet's version note is an
  **edit note**; Client access lists **Authorizations**, with **Create a
  Manual Token…** and "Revoke all client access?". Only labels changed:
  every action keeps its name, so a keybinding config that names one still
  works, and the command palette still finds each command by its old name.
  `crates/blyg-app/src/menu_bar.rs`, `keymap.rs`, `palette.rs`,
  `studio_words_tests.rs`.
