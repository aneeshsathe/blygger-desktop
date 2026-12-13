section: Fixed

- **Command line: a `blygger:` link never runs an action.** When a
  `blygger:` URL reached Burrow split into several arguments (a link
  registration that leaves the URL unquoted, or a quote inside the URL),
  a `+action` after it, such as `+import-opml`, ran instead of the app
  starting. A command line holding a `blygger:` URL now always starts the
  app and runs nothing else; `--version`, `--help` and the `+actions`
  work as before without one.
