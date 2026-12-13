section: Fixed

- **Command line: hardened ahead of `blygger:` links.** Nothing registers
  the `blygger:` scheme yet, so no link can reach Burrow this way today.
  When one does, a command line holding a `blygger:` URL always starts the
  app and runs nothing else, even if the URL arrives split into several
  arguments that look like a `+action` such as `+import-opml`.
  `--version`, `--help` and the `+actions` work as before without one.
