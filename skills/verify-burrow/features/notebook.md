# Notebook mode (private posts)

## Sub-features

- **Private** in Reading's sources pane: the owner's private posts, with a
  count, never Background.
- A private card: marked private, with no public link, reply, quote or web
  page; **Make public** asks first and names the public hoppers it joins.
- The Publish button and sheet worded from the blyg's default visibility:
  **Add version** / "Add a private version of “…” (pN)" on a notebook,
  **Publish publicly** on a private post, **Publish privately** beside ⏎ for
  a never-published post on an ordinary blyg.
- The notices and refusals: this sign-in can't see private posts; a publish
  that names a private post, or whose text came from one, is refused and
  never offered as public.

## How to get to it (user POV)

Reading (⌘R) › sources pane › **Private**, then open a post. Writing: open a
post and press ⌘⏎ for the publish sheet. The blyg's owner turns Notebook mode
on in the studio; Burrow follows it.

## Driving it with burrow-verify

Run with `BLYGGER_FAKE_NOTEBOOK=1` to make the sample blyg a notebook with one
private post; without it the sample blyg is an ordinary one.

| Scene | Shows |
|---|---|
| `rd-own` + `BLYGGER_FAKE_NOTEBOOK=1` | Private picked in the sources pane and its post open: the badge, and the actions a private card does and doesn't offer |
| `publish` + `BLYGGER_FAKE_NOTEBOOK=1` | the publish sheet on a notebook: "Add a private version of …" and its note |
| `publish` | the sheet on an ordinary blyg, with **Publish privately** for a never-published post |
| `private-hidden` | the notice when this sign-in can't see private posts |

```sh
scripts/verify/burrow-verify.sh run rd-own BLYGGER_FAKE_NOTEBOOK=1
```

## Gotchas

- On the ordinary sample blyg, `rd-own`'s notebook step does nothing: set
  `BLYGGER_FAKE_NOTEBOOK=1` or there's no Private source to see.
- The fake decides what a publish does the same way the live backend does,
  so a publish in a scene never reaches a server.
