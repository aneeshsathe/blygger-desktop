section: Added

- **File › Download Backup…** The studio's backup (every post, version,
  setting and file, as one .tar; blygger-studio 0.83 `more.tsx:179-191`)
  opens in your browser, where you're signed in to your studio: the studio
  gives it only to that session, never to a token, so Burrow can't fetch it
  itself. Not signed in there, your blyg says "Sign in to download a
  backup."; the message Burrow shows says so first.
  `crates/blyg-app/src/app/backup.rs`.
- **Web app: Download backup** in the Blyg hub, a plain download of
  `{mount}/studio/backup` on the blyg's own address, which the owner's
  session reaches (`crates/blyg-web/www/hub.js`, `api::backup_url`).
