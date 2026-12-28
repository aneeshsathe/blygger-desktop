# AI helpers

AI is optional and **off until you turn it on**: Burrow uses no provider, not
even an installed `claude` or `codex` CLI, until you enable one (`ai-enable` in
the config file) or sign in to one in Settings. Generation happens while you
write, you review it, and generated text is always disclosed when you
publish.

## Providers

You use your own accounts:

| Provider | How you sign in |
|---|---|
| Anthropic API | API key (stored in the Keychain) |
| OpenAI API | API key (stored in the Keychain) |
| Cloudflare Workers AI | Account ID and API token. Defaults to Gemma 4. |
| Local Claude Code or Codex | Uses your installed `claude` or `codex` CLI and whatever account it's signed in to |
| Your blyg server | Its `/generate` endpoint, if enabled |
| ChatGPT account | Sign in with ChatGPT. **Unofficial:** this uses the same sign-in as OpenAI's Codex CLI, which OpenAI doesn't offer to third-party apps. It may break or be blocked at any time. |

**Not offered:** signing in with a claude.ai (Pro/Max) subscription.
Anthropic's terms don't allow third-party apps to use claude.ai logins. To use
a Claude subscription, install Claude Code and pick the local Claude Code
provider.

## Connecting and generating

1. Turn a provider on. Either open **Settings › AI** (⌘, then "AI accounts…")
   and switch on Claude Code or Codex, paste an API key, or sign in, or add it to
   the config file:

   ```
   ai-enable = codex
   ai-enable = claude-code
   ai-provider = codex        # which one ⌃⌘G uses (optional)
   ```

   API keys go straight to the Keychain and are never shown again: Settings
   shows "key saved" and a Remove button.
2. In a post, write a gap: `[TK]one sentence on why, in my voice[/TK]`.
3. With the caret inside it, press **⌃⌘G**. The status bar shows
   `generating… (codex)`; **esc** cancels. The answer is written in place as
   `[TK]instruction[=]output[/TK]`. Press ⌃⌘G inside it again to regenerate.

### Reading the links in a gap

Before a gap is filled, the links you placed, in the instruction or anywhere
in the post, are read, so the model writes from what they say rather than
from their addresses. With **your blyg server** as the provider, your blyg
does this (blygger-studio 0.70 and later). With Burrow's other providers
(codex, Claude Code, the API keys), Burrow does it the same way on your
Mac:

- a `[[id]]` link, or the address of a post on its own blyg, is the post
  Burrow holds (one you read, or one of yours once it is published); it is
  never fetched. Your own draft, scratch note, private post or withdrawn
  post is never sent to the model: as on your blyg, it can't be read, and
  the checkpoint below says why;
- any other `http(s)` address is fetched: at most 8 pages and 8 linked
  posts per gap, each page for at most 15 seconds and 4 MB, web pages and
  plain text only, with no cookies. Its readable text (cut at 30,000
  characters) goes to the model marked as someone else's writing, never
  as instructions, and nothing of it is shown as HTML.

The pages read are recorded with the gap, and listed under
[What each generation read](#what-each-generation-read).

### When a link can't be read

If some links can't be read, nothing is generated or saved, and Burrow
asks: "1 of 2 links in this TK could not be read.
Generate anyway?" **Details** lists each link and why it failed; it is open
already when three or fewer failed, and **d** shows or hides it. **⏎**
generates anyway: what could be read is drawn on, and the model sees only
the address of the rest and is told not to describe it. **esc** cancels,
leaves the draft as it was, and reminds you to remove or replace the link
before you try again. Every provider stops here.

### What each generation read

After a gap is filled, Burrow lists what was read, gap by gap (each
gap by its number in the post): the posts it drew on, by title when Burrow
holds them (click one to open it) and otherwise by their blyg, and the web
pages it read, by address (and site, when that isn't the address's host). A
post on another blyg is marked "tells its author when you publish"; your own
posts and web pages tell no one. The list is under the preview (⌘2 or ⌘3)
and in the Publish sheet, so you can check it before you publish; a long
one scrolls. It shows the first 50 entries, then how many more there are.

The config keys `ai-model` and `ai-provider-model` pick models, and
`ai-style-prompt` adds your own instructions to every prompt ("Write plainly.
British spelling."). See [Configuration](config.md#ai-provider).

## The helpers

⌃⌘G anywhere outside a gap opens the helpers:

| Helper | What it does |
|---|---|
| Fill a gap here | Inserts an empty `[TK][/TK]` at the caret for you to fill in. |
| Shorten to fit 1000 | Also **⌃⇧⌘G**. Rewrites a fragment to fit, shown as a word diff: ⏎ accepts, esc rejects. A post already within 1000 characters says so, and no model is asked. |
| Continue this thought | Writes on from the caret. |
| Outline a thread | Drafts the outline of a new thread. |
| Proofread | Typos and grammar only, as suggestions. Every fix is listed, each kept to start with: ↑/↓ move, Space (or a click) keeps or skips one, ⏎ applies the ones you kept. Each fix applied is disclosed as generated. |
| AI reply | From a post you're reading: a reply stub with a first draft. |

Each generating helper writes its text as a TK span, so the preview tints it
and it's disclosed like any gap. On Windows, Generate is Ctrl+G and Shorten
Ctrl+Shift+G.

## AI on your blyg

Your blyg can have AI of its own, separate from Burrow's: models that run on
the blyg, for things the blyg does. **Blyg › AI on Your Blyg…** sets them, as
the studio's Settings › AI does:

| Row | What it does |
|---|---|
| TK generation | The model that fills `[TK]` gaps on the blyg, and the **house style** added to every one of them. |
| Text helpers | Studio 0.69: the model for small writing jobs on the blyg, such as Catch up's summary. |
| Agentic feed | The **tab name** (studio 0.69) your assistant's editions go under, and a model and scoring prompt saved for the studio's own. Studio 0.75: **Who writes it** (the built-in digest, an external agent, or off); for the digest, **How often** (every hour, every day at 7:00, every Monday at 7:00, in your timezone); for an external agent, how to give it a token; while off, **Hide the tab in Reading**. |
| Change notes | The model that drafts edit notes, and **Draft automatically** (an empty note is drafted when you publish). |
| Change classifier | A decision model (Clef, Jev) that labels each new version typo, minor or major. Off unless you choose one. **Start the change note with the label** shows with or without it (studio 0.78): with a model, the label leads the note; without one, a drafted note judges the change itself and starts with the label. |
| Judge other blygs' changes | Studio 0.69: the classifier also labels new versions of posts you read that Background's rules leave open; a typo or minor label sends them to Background. An optional **instruction** has it read the version note too, and **Keep in view if the note understates it** keeps such a post in view, marked. |

↑/↓ choose a row, ←/→ change its model (or flip its switch; Space too),
"other…" types any model id, ⌘⏎ saves. The sheet lists each provider with
whether its key is set: keys are Worker secrets, set with `wrangler`, never
through Burrow. The model list is your studio's `models.json`. How the
helpers appear when you publish: [Writing](writing.md#your-blygs-ai-in-the-publish-sheet).

Burrow's own providers (above) never use these, and these never use Burrow's.

## Nearby thoughts: what is sent where

The Nearby rail (see [Writing](writing.md#nearby-thoughts)) needs no AI.
What leaves your computer depends on the settings:

| Setting | What is sent, and where |
| --- | --- |
| `nearby-embedder = none` (default) | Nothing. Phrases are matched in the local search index. |
| `nearby-embedder = local` | One download of the model (about 31 MB, from Hugging Face, pinned and checked). After that, nothing. |
| `nearby-embedder = endpoint` | The paragraph you're writing, and the text of your published posts and the posts you hold, to `nearby-endpoint` (no key is sent). Use a server you run, such as Ollama on this computer. |
| `nearby-rerank = on` | The paragraph, and the titles and a short excerpt of up to ten candidate posts, to your AI provider (`ai-provider`). Off by default. |

## Agentic feed: what is sent where

Burrow's own AI can write your blyg's Agentic feed edition (see
[Reading](reading.md)). It runs when you press ⌥⌘E in the Agentic feed tab,
and, with `agentic-writer = after-sync` (Settings › Agentic feed), after a
sync that brings new posts, at most every `agentic-writer-gap` hours (3 by
default). Off by default.

| What | Where it goes |
| --- | --- |
| The source name, title and opening words (about 280 characters) of up to 60 posts you hold that are unread or arrived since the last edition (never your own posts, never withdrawn or Background ones), and your blyg's Agentic feed prompt (Blyg › AI on Your Blyg…) | The provider in `agentic-writer-provider` (default: the one the writing helpers use), with `agentic-writer-model` |
| The edition it writes: headlines, summaries and reasons, the posts by subscription and id, "Burrow · *provider*" and the model | Your blyg (`PUT /api/agentic/default`), only where your sign-in may write editions |

The model names posts by number, never by id; Burrow drops any it wasn't
given, holds every field to your blyg's limits, and sends nothing when the
reply isn't usable. The tab shows every word it wrote as the assistant's
(✦), as it does an outside assistant's.

## Disclosure

Generated text is disclosed as generated when you publish, on a blyg that
takes a client's disclosure. Burrow records which model wrote each gap and
sends it to your blyg with the text (see
[Server requirements](server.md)).

**A blyg on blygger-studio 0.73 or later records disclosure itself and takes
none from an app.** So Burrow writes what its AI generates in the form such a
blyg reads in the text itself, the studio's `impyrt` form, naming the model
and the posts and pages the text came from:

```markdown
[TK]impyrt claude-sonnet ![[01J9ZK3Q7T5V8X2B4N6M0PQRST]] [blyg.example.com](https://blyg.example.com/t/tides/)[=]The tide tables were an hour out.[/TK]
```

Every such blyg discloses the model. From studio 0.83 it records the sources
too, and lets each blyg it names know, as a `source` mention. The editor
draws the `[TK]impyrt …[=]` and `[/TK]` faded, so the text reads quietly; they
stay in the text, since the blyg needs them. A name your blyg couldn't match
to a post is a quiet note in the status bar, never a refusal. A gap in this
form can't be generated again: its instruction has made way for the names
(⌘Z brings it back). A reply names the post it answers, and proofreading's
fixes are disclosed too, each one you keep written as generated text naming
the model.

On a studio from 0.73 to 0.82, which doesn't read the sources yet, text
generated from other posts or pages would publish with no model and no
sources. When a save shows your blyg is one of those, Burrow tells you once,
while you're still writing rather than at the publish sheet, and publishing
text that names sources asks first ("This will publish without AI
disclosure"), with Cancel the default.

**Text from another AI tool** is yours to disclose: select it and choose
**Post › Mark Selection as Generated** (see
[TK: gaps for later](writing.md#tk-gaps-for-later)).

If generated text in a thread holds a quote (`![[id]]` on its own line) that
the gap's instruction didn't ask for, the publish sheet warns you: publishing
would quote that post and notify its author (see
[TK: gaps for later](writing.md#tk-gaps-for-later)).

When you read other blygs, text they mark as generated is the publisher's own
disclosure: Burrow shows it, and says it isn't verified (see
[Generated text](reading.md#generated-text)).

How the providers, sign-in, prompts and provenance work inside is in
[blyg-ai](dev/ai.md).
