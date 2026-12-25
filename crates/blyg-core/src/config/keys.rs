//! The one table of configuration keys. Defaults, validation, the
//! `+show-config --default --docs` output and the migration all read from
//! here, so the docs and the defaults can't drift apart.

/// What a key's value must look like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueKind {
    /// Free text (fonts, prompts, ids, models).
    Text,
    /// An `http(s)://` URL with a host.
    Url,
    /// `true` or `false`.
    Bool,
    /// A number, clamped to `min..=max` (with a warning).
    Number { min: f32, max: f32 },
    /// One of a fixed set of words (case-insensitive, stored lowercase).
    Choice(&'static [&'static str]),
    /// A key combination such as `ctrl+alt+b`.
    Hotkey,
    /// A path; `~/` is expanded, relative paths are relative to the file that
    /// names them. A leading `?` marks the file optional.
    Path,
    /// `<provider>=<model>`.
    ProviderModel,
    /// A theme name (lowercase kebab-case); the app checks that it exists.
    ThemeName,
    /// `system`, or an opaque colour (`#rrggbb`).
    Accent,
}

/// One configuration key.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub name: &'static str,
    pub kind: ValueKind,
    /// The default as it would be written in the file. `None` = unset.
    pub default: Option<&'static str>,
    /// For repeatable keys: the default list (empty for none).
    pub default_list: &'static [&'static str],
    /// Repeatable keys collect every value into a list.
    pub repeatable: bool,
    /// Plain text, one paragraph per line; shown as `#` comments.
    pub docs: &'static str,
}

/// Every AI provider name the config understands (`none` only for `ai-provider`).
pub const AI_PROVIDERS: &[&str] = &[
    "claude-code",
    "codex",
    "chatgpt",
    "openai",
    "anthropic",
    "cloudflare",
    "server",
];

/// The fixed extension capabilities `extension-allow` accepts, besides
/// `fs:<path>` ([`EXTENSION_FS_PREFIX`]) and `browser.automate:<origin>`
/// ([`EXTENSION_AUTOMATE_PREFIX`]).
pub const EXTENSION_CAPABILITIES: &[&str] = &[
    "items.read",
    "items.write",
    "reading.read",
    "blyg.identity",
    "ui",
    "hooks:itemPublished",
    "hooks:itemSaved",
    "hooks:itemCreated",
    "browser.capture",
    "net",
];

/// `fs:<path>`: the directory tree an extension declares it reads and writes.
pub const EXTENSION_FS_PREFIX: &str = "fs:";

/// `browser.automate:<origin>`: the one website (scheme, host and port, no
/// path) an extension's macros may fill in and post to.
pub const EXTENSION_AUTOMATE_PREFIX: &str = "browser.automate:";

/// `agentic-writer-provider`'s values: the writing default, or a provider
/// (not the blyg's own generate endpoint, which writes TK spans only).
const AGENTIC_WRITER_PROVIDERS: &[&str] = &[
    "default",
    "claude-code",
    "codex",
    "chatgpt",
    "openai",
    "anthropic",
    "cloudflare",
];

const AI_PROVIDER_CHOICES: &[&str] = &[
    "claude-code",
    "codex",
    "chatgpt",
    "openai",
    "anthropic",
    "cloudflare",
    "server",
    "none",
];

const fn key(name: &'static str, kind: ValueKind, default: Option<&'static str>) -> KeySpec {
    KeySpec {
        name,
        kind,
        default,
        default_list: &[],
        repeatable: false,
        docs: "",
    }
}

const fn docs(mut k: KeySpec, docs: &'static str) -> KeySpec {
    k.docs = docs;
    k
}

const fn list(mut k: KeySpec, default_list: &'static [&'static str]) -> KeySpec {
    k.repeatable = true;
    k.default_list = default_list;
    k
}

pub const KEYS: &[KeySpec] = &[
    docs(
        key("blyg-url", ValueKind::Url, None),
        "The blyg this app writes to, e.g. https://blyg.example.com. There is no default: \
         with no blyg-url the app starts by asking you to connect one.\n\
         Your sign-in for this blyg is kept in the macOS Keychain, never in this file.",
    ),
    // --- blyg switcher ---
    docs(
        list(key("blyg", ValueKind::Url, None), &[]),
        "Every blyg you're signed in to, one line each, e.g. blyg = https://notes.example.org. \
         The blyg switcher (click the blyg's name in the title bar, or Blyg › Switch To) lists \
         them in this order, and ⌃⌘1 to ⌃⌘9 switch to the first nine. blyg-url is the one \
         you're writing to now, and is always in the list whether a line names it or not. \
         Burrow writes these lines when you add a second blyg and removes them when you're \
         back to one. Each blyg keeps its own sign-in in the Keychain and its own posts, \
         drafts and reading on this Mac.",
    ),
    docs(
        key(
            "sync-cadence",
            ValueKind::Choice(&["normal", "low"]),
            Some("normal"),
        ),
        "How often Burrow asks your blyg what changed. normal (the default) asks every \
         minute, reads the head of the reading list again at most once a minute when only \
         it moved, reads the Background lens no oftener than every five minutes and only \
         once a cheap read has shown the list moved, and reads everything whole every 10 \
         minutes as a safety net, backing off to every 2 hours while that finds nothing \
         new. low asks every four minutes, reads the reading list's head at most every 10 \
         minutes and the Background lens at most every 15, and starts the safety net at an \
         hour (up to 6 hours). Use low for a blyg on Cloudflare's free D1 plan with a large \
         reading list: its daily row reads can run out, and the blyg then fails until \
         midnight UTC. Opening a blyg always syncs it at once. Takes effect the next \
         time Burrow opens the blyg.",
    ),
    docs(
        key("theme", ValueKind::ThemeName, Some("system")),
        "Colour theme: system (follow macOS light and dark), light (Paper), dark (Ink), one of \
         the built-in themes (plain: mac-light, mac-dark; woody: cutaway, kumiko, shola, \
         shola-night, fortress; oceanic: portolan, aizome, saltspace, konkan, konkan-night), \
         or the name of a theme file in ~/.config/blygger/themes/. A light theme follows \
         macOS into its dark pair while macOS is dark (Paper into Ink, Cutaway into Fortress; \
         see theme-dark). `blygger +list-themes` lists them all, and `blygger +copy-theme \
         <name>` copies a built-in there to edit. Theme files reload when you save them.",
    ),
    docs(
        key("theme-dark", ValueKind::ThemeName, None),
        "The theme to use while macOS is dark, whatever theme says, e.g. theme = cutaway with \
         theme-dark = portolan. Unset, a light theme follows macOS into its pair (every \
         built-in has one: Cutaway's is Fortress, Shola's Shola at night), theme = system \
         switches to Ink, and a theme with no pair stays as it is. Set it to the light theme \
         itself to keep that one in dark mode too.",
    ),
    docs(
        key("color-accent", ValueKind::Accent, None),
        "The accent colour: links, the caret, marks and selected text. system follows the \
         accent you chose in System Settings › Appearance (on Windows, Settings › \
         Personalisation › Colours), and changes with it; while macOS's is Multicolour, the \
         theme's own accent is used. A colour, e.g. color-accent = #2a6f97, is used in every \
         theme, whatever the system says. Unset, the plain themes (light, dark, mac-light \
         and mac-dark) follow the system, as does a theme of yours built on them that sets \
         no accent, and the other themes keep their own. Burrow darkens or lightens the \
         colour where it wouldn't read.",
    ),
    docs(
        key(
            "layout",
            ValueKind::Choice(&["side", "stacked"]),
            Some("side"),
        ),
        "Window layout: side puts the list to the left of the editor; stacked puts it above.",
    ),
    // --- buttons ---
    docs(
        key("show-buttons", ValueKind::Bool, Some("true")),
        "Show the toolbar buttons in the title bar (New, Make draft, Publish, the views, \
         Versions, Generate, Quick capture) and the Scratch · Draft · Publish row in quick \
         capture. Every button's tooltip shows its shortcut. false keeps the window \
         keyboard-only and minimal. Settings (⌘,) toggles it.",
    ),
    // --- spellcheck ---
    docs(
        key("spellcheck", ValueKind::Bool, Some("true")),
        "Check spelling while you type, with the macOS spell checker (your system languages \
         and the words you've taught it). Misspelled words get a red wavy underline; right-click \
         one for suggestions, Learn Spelling and Ignore. Code, links, addresses and blyg markup \
         are never checked. Edit › Spelling › Check Spelling While Typing toggles it.",
    ),
    docs(
        key(
            "bracket-picker",
            ValueKind::Choice(&["on", "quotes", "off"]),
            Some("quotes"),
        ),
        "Which typed brackets open the post picker. quotes (the default): only ![[ at the start \
         of a line in a thread opens it, for a quote; [[ stays plain text, for brackets in \
         prose and TK scopes. on: typing [[ anywhere outside code also opens it, for a link. \
         off: typed brackets never open it. ⌘K always opens the picker.",
    ),
    // --- notifications --- (HIG 04:T5)
    docs(
        key("notifications", ValueKind::Bool, Some("false")),
        "Notifications: true tells you, while Burrow is in the background, when someone \
         responds to one of your published posts or an agentic edition you asked for is ready. \
         Clicking one opens the post; the Dock icon counts the posts with unread responses. \
         macOS asks for permission when Settings turns it on.",
    ),
    // --- quiet writing ---
    docs(
        key("quiet-writing", ValueKind::Bool, Some("false")),
        "Quiet writing: true hides the layers that sit around the editor on their own, for a \
         plainer page: the lineage line under the editor, the loose-ends line over the list, \
         and Nearby thoughts (its drawer and its side tab; nothing is matched in the \
         background). Each stays one key away: ⌘J still opens the lineage lists or sheet, the \
         omnibar still reads is:orphan and the other operators, and ⌥⌘U opens Nearby for this \
         sitting only. Hover cards, the quote tray and focus mode are unchanged. false (the \
         default) shows them as before; nearby = off still turns Nearby off on its own. \
         View › Quiet Writing and Settings (⌘,) toggle it.",
    ),
    // --- end quiet writing ---
    // --- nearby ---
    docs(
        key(
            "nearby",
            ValueKind::Choice(&["on", "titles", "off"]),
            Some("on"),
        ),
        "Nearby thoughts: a rail beside the editor that shows up to five of your own published \
         posts, and posts you hold from blygs you follow, that say the same thing as the \
         paragraph you're writing. ⌥⌘U shows or hides it; ⌥↑/⌥↓ choose, ⌥⏎ links the \
         matched phrase ([[id | phrase]]), ⌥⇧⏎ quotes the post on a new line (threads only). \
         on matches the whole of each post; titles only their titles; off turns it off. \
         Only what this Mac already holds is offered, and nothing is fetched to suggest.",
    ),
    docs(
        key(
            "nearby-embedder",
            ValueKind::Choice(&["local", "endpoint", "none"]),
            Some("none"),
        ),
        "How Nearby thoughts tells that two paragraphs mean the same thing. none (the default) \
         matches shared phrases through the full-text index. local uses a small embedding \
         model run on this Mac (potion-base-8M, MIT, about 31 MB), downloaded once into \
         Burrow's data folder when you choose it (Settings › Nearby) and checked against a \
         pinned checksum; after that it works offline and nothing leaves this Mac. endpoint \
         sends each paragraph, and the text of the posts being indexed, to the embeddings \
         endpoint in nearby-endpoint (e.g. Ollama on this Mac).",
    ),
    docs(
        key("nearby-endpoint", ValueKind::Url, None),
        "With nearby-embedder = endpoint: an OpenAI-compatible or Ollama server's address, \
         e.g. http://localhost:11434 for Ollama or http://localhost:1234/v1 for an \
         OpenAI-compatible server. Burrow posts to /api/embed (Ollama, when the address has \
         no /v1) or /embeddings. No API key is sent: point it at a server you run. Text goes \
         there only when you set this.",
    ),
    docs(
        key(
            "nearby-endpoint-model",
            ValueKind::Text,
            Some("nomic-embed-text"),
        ),
        "The model nearby-endpoint embeds with, e.g. nomic-embed-text or mxbai-embed-large.",
    ),
    docs(
        key(
            "nearby-rerank",
            ValueKind::Choice(&["off", "on"]),
            Some("off"),
        ),
        "on: after the rail fills, the AI provider you use for writing (ai-provider) puts the \
         best ten in order of how closely each says what your paragraph says. That sends the \
         paragraph, and the titles and an excerpt of those posts, to that provider. off by \
         default.",
    ),
    // --- end nearby ---
    // --- auto-update ---
    docs(
        key(
            "auto-update",
            ValueKind::Choice(&["install", "notify", "off"]),
            Some("install"),
        ),
        "Updates from the project's GitHub releases. install downloads a new release in the \
         background, checks its signature, and shows \"Restart to update\" in the status bar \
         (quitting installs it too); notify only says a new release is available; off never \
         checks on its own. Burrow › Check for Updates… always checks. An update is refused \
         unless it's signed with the project's release key.",
    ),
    // --- browser ---
    docs(
        key(
            "open-links",
            ValueKind::Choice(&["app", "browser"]),
            Some("app"),
        ),
        "Where a link clicked in a post opens: app opens it in Burrow's browser pane (from \
         the right, over the reading view; esc closes it), browser opens your default \
         browser. ⌘-click opens the pane over the whole reading area, and ⌥-click does the \
         other one (the default browser with app, the pane with browser).",
    ),
    docs(
        key("content-blocking", ValueKind::Bool, Some("true")),
        "Block ads and trackers in the browser pane, with uBlock Origin's default filter \
         lists (downloaded about once a week; a small built-in list until then). The shield \
         button turns it off for one site. false turns it off everywhere. macOS only: the \
         Windows pane has no content blocking yet, so this has no effect there.",
    ),
    // --- end browser ---
    // --- lang ---
    docs(
        key("lang", ValueKind::Text, Some("en")),
        "The language your posts are written in, as a language tag (en, fr, pt-BR, ar…). \
         The preview and the reading view mark their pages with it, so a screen reader \
         speaks them in the right voice and the browser hyphenates and spell-checks them \
         as that language. It is not published: a blyg has no field for it.",
    ),
    // --- end lang ---
    // --- reader view / changelog ---
    docs(
        key("open-posts-on-site", ValueKind::Bool, Some("false")),
        "Open a post you read on its author's own site, styled as they styled it, where \
         Burrow's reader would show it (macOS; elsewhere the page opens in your default \
         browser). A post without a page of its own still opens in Burrow's reader. The \
         toggle above an open post switches that one view; a subscription's menu can \
         always or never open its posts this way. Settings (⌘,) toggles it.",
    ),
    // --- end reader view / changelog ---
    // --- flow --- focus mode, serendipity, sounds
    docs(
        key(
            "focus-line",
            ValueKind::Number { min: 0.1, max: 0.9 },
            Some("0.45"),
        ),
        "Focus mode (⌥⌘F, View › Focus) keeps the line you're typing on at this height in the \
         editor, as a fraction from the top: 0.45 is a little above the middle, 0.1 near the \
         top, 0.9 near the bottom. The text scrolls under it.",
    ),
    docs(
        key(
            "focus-fade",
            ValueKind::Choice(&["paragraph", "off"]),
            Some("paragraph"),
        ),
        "In focus mode, paragraph dims every paragraph but the one you're in, so it reads at \
         about a third; off leaves the text as it is.",
    ),
    docs(
        key(
            "serendipity",
            ValueKind::Choice(&["off", "own", "on"]),
            Some("off"),
        ),
        "Serendipity: ⌘N's empty editor shows one of your older posts, an orphan (nothing \
         links to it) or one from this week in another year, never a withdrawn one, and not \
         the same one again within a month. q quotes it, l links it, o opens it, r shows \
         another, until you type. own shows your own posts only; on also shows posts you've \
         read from your subscriptions; off (the default) shows nothing. Settings (⌘,) has \
         it too.",
    ),
    docs(
        key("sounds", ValueKind::Choice(&["off", "quiet"]), Some("off")),
        "quiet plays a soft macOS system sound when a post is published and when quick \
         capture keeps a note; never while you type. off (the default) is silent. Burrow \
         plays no sounds on Windows.",
    ),
    // --- end flow ---
    docs(
        key("font-family-writing", ValueKind::Text, Some("Literata")),
        "Font for the editor and preview. Run `blygger +list-fonts` to see the choices.",
    ),
    docs(
        key("font-family-ui", ValueKind::Text, Some("Inter")),
        "Font for the list, the omnibar and sheets. Run `blygger +list-fonts` to see the choices.",
    ),
    docs(
        key(
            "font-size",
            ValueKind::Number {
                min: 12.0,
                max: 38.0,
            },
            Some("19"),
        ),
        "Writing font size in points, from 12 to 38. ⌘+ and ⌘− change it and write it back here.",
    ),
    docs(
        key(
            "ui-text-size",
            ValueKind::Number {
                min: 100.0,
                max: 200.0,
            },
            Some("100"),
        ),
        "Size of the interface's text (the toolbar, lists, menus drawn by Burrow, sheets and \
         Settings), in percent, from 100 to 200. What you write and read is `font-size`, which \
         this leaves alone.",
    ),
    docs(
        key("capture-hotkey", ValueKind::Hotkey, Some("ctrl+alt+b")),
        "Global hotkey for the quick-capture panel. Modifiers are ctrl, alt (option), shift and \
         cmd, joined with +, e.g. ctrl+alt+b or cmd+shift+space.",
    ),
    // --- scratch notes ---
    docs(
        key(
            "capture-default",
            ValueKind::Choice(&["scratch", "draft"]),
            Some("scratch"),
        ),
        "What quick capture keeps when you press esc or ⌘S, or click away: scratch keeps a \
         scratch note that stays on this Mac (never synced, never published, until you make \
         it a draft with ⌘D or publish it with ⌘⏎); draft saves a draft on your blyg.\n\
         In the capture panel, ⌘D always saves a draft and ⌘⏎ always publishes.",
    ),
    docs(
        key("new-note", ValueKind::Choice(&["draft", "scratch"]), None),
        "What a new post starts as: scratch (a scratch note that stays on this Mac until ⌘D \
         makes it a draft or ⌘⏎ publishes it) or draft (a draft on your blyg).\n\
         It applies to ⌘N (Post › New Post), which opens an empty editor, and to the omnibar's \
         create (⏎ when the search finds nothing). Unset, ⌘N starts a scratch note and the \
         omnibar creates a draft.",
    ),
    docs(
        key(
            "edited-posts",
            ValueKind::Choice(&["top", "stay"]),
            Some("top"),
        ),
        "What happens to a reading-list post when its author edits it: top moves it to the top \
         of the list; stay leaves it where it was.",
    ),
    docs(
        key(
            "ai-provider",
            ValueKind::Choice(AI_PROVIDER_CHOICES),
            Some("none"),
        ),
        "The AI provider the writing helpers use by default: claude-code or codex (your locally \
         installed CLI), chatgpt, openai, anthropic, cloudflare, server (your blyg's own \
         generate endpoint), or none.\n\
         none picks the first ready provider listed in ai-enable, in the order claude-code, \
         anthropic, chatgpt, openai, codex, cloudflare, server.\n\
         API keys and sign-ins live in the macOS Keychain, never in this file.",
    ),
    docs(
        key("ai-model", ValueKind::Text, None),
        "Model for ai-provider. Unset uses that provider's default.",
    ),
    docs(
        list(
            key("ai-provider-model", ValueKind::ProviderModel, None),
            &[],
        ),
        "Model for one particular provider, as provider=model, e.g. \
         anthropic=claude-sonnet-5. Repeat the key for more providers.",
    ),
    docs(
        list(key("ai-enable", ValueKind::Choice(AI_PROVIDERS), None), &[]),
        "Providers that are switched on. Repeat the key for each one. None by default: \
         Burrow uses no AI (not even a locally installed claude or codex CLI) until you \
         enable a provider here or sign in to one in Settings, which updates this list. \
         An empty `ai-enable =` switches every provider off again.",
    ),
    // --- agentic writer ---
    docs(
        key(
            "agentic-writer",
            ValueKind::Choice(&["off", "after-sync"]),
            Some("off"),
        ),
        "Burrow's own AI writes your blyg's Agentic feed edition (a digest of your reading in \
         sections). after-sync writes one in the background after a sync that brings new \
         posts, at most once every agentic-writer-gap hours; off (the default) writes one only \
         when you ask (Write an Edition Now, ⌥⌘E, in the Agentic feed tab). Either way it sends \
         the titles and opening words of up to 60 unread or new posts, and your blyg's Agentic \
         feed prompt, to the provider in agentic-writer-provider, and the edition it writes to \
         your blyg. Settings (⌘,) › Agentic feed has it too.",
    ),
    docs(
        key(
            "agentic-writer-provider",
            ValueKind::Choice(AGENTIC_WRITER_PROVIDERS),
            Some("default"),
        ),
        "The AI provider that writes the Agentic feed edition: default (the one the writing \
         helpers use, ai-provider) or one of claude-code, codex, chatgpt, openai, anthropic, \
         cloudflare. It must be enabled (ai-enable) and signed in.",
    ),
    docs(
        key("agentic-writer-model", ValueKind::Text, None),
        "The model the Agentic feed's writer asks for. Unset uses that provider's model \
         (ai-provider-model, else its default).",
    ),
    docs(
        key(
            "agentic-writer-gap",
            ValueKind::Number {
                min: 0.5,
                max: 168.0,
            },
            Some("3"),
        ),
        "With agentic-writer = after-sync: the fewest hours between two editions, from 0.5 to \
         168 (a week). A sync sooner than that after the last edition writes nothing.",
    ),
    // --- end agentic writer ---
    docs(
        key("cloudflare-account-id", ValueKind::Text, None),
        "Cloudflare account ID for Workers AI. Not a secret; the API token is in the Keychain.",
    ),
    docs(
        key("ai-style-prompt", ValueKind::Text, None),
        "Extra instructions appended to every generation prompt, e.g. \
         \"Write plainly. British spelling.\"",
    ),
    docs(
        key(
            "ai-disclose",
            ValueKind::Choice(&["always"]),
            Some("always"),
        ),
        "Generated text is always disclosed as generated when published. This is fixed: \
         always is the only value.",
    ),
    docs(
        key("tutorial-on-launch", ValueKind::Bool, Some("false")),
        "Show the interactive tutorial every time Burrow opens. The very first launch always \
         shows it; after that it follows this setting.",
    ),
    // --- extensions ---
    docs(
        list(key("extension", ValueKind::Text, None), &[]),
        "An extension to run, by name (lowercase kebab-case), e.g. extension = \
         markdown-notes. Repeat the key for each one. None by default: nothing runs until \
         you name it here. Extensions are the bundled markdown-notes and folders in \
         ~/.config/blygger/extensions/; `blygger +list-extensions` lists them.\n\
         An extension is a separate program that talks to Burrow over its standard input \
         and output. It never sees your blyg sign-in, API keys or the database: Burrow makes \
         every call for it, and only the ones extension-allow grants.",
    ),
    docs(
        list(key("extension-allow", ValueKind::Text, None), &[]),
        "A permission granted to an extension, as <name> <capability>, e.g. \
         extension-allow = markdown-notes items.read. One capability per line. Burrow \
         writes these when you click Allow in the permission sheet.\n\
         Capabilities: items.read (read your posts, drafts and scratch notes), items.write \
         (create drafts and scratch notes and edit their text; an extension can never \
         publish, withdraw, pin or delete), reading.read (read posts from your \
         subscriptions already on this Mac), blyg.identity (your blyg's address, never the \
         token), ui (show messages and open a post), hooks:itemPublished, hooks:itemSaved \
         and hooks:itemCreated (be told when you publish, save or create a post), \
         browser.capture (read the page open in the browser pane when you run one of its \
         commands: address, title, selection and article text, never cookies or sign-ins), \
         browser.automate:<origin> (fill in and, when you confirm, post on that one website, \
         signed in as you, e.g. browser.automate:https://social.example.com; exact origin, \
         no path or wildcards), net (uses the network) and fs:<path> (reads and writes \
         files under path, e.g. fs:~/Notes).\n\
         net and fs: are declarations you agree to, not a sandbox: an extension runs as a \
         program with your user's rights.",
    ),
    docs(
        list(key("extension-setting", ValueKind::Text, None), &[]),
        "A setting for one extension, as <name> key=value, e.g. extension-setting = \
         markdown-notes vault=~/Notes. Keys are lowercase kebab-case. Repeatable; a later \
         line for the same key wins. An extension sees its own settings and no other part of \
         this file. markdown-notes reads one folder of notes per vault key: vault=~/Notes is \
         the first, and each vault-<label>, e.g. extension-setting = markdown-notes \
         vault-work=~/Work/Vault, adds another (Settings › Notes folders writes these). With \
         no vault it uses no folder at all.",
    ),
    // --- end extensions ---
    docs(
        list(key("config-file", ValueKind::Path, None), &[]),
        "Load another config file after this one. Relative paths are relative to this file. \
         A leading ? makes the file optional (no error if it's missing), e.g. \
         config-file = ?local.config. Repeatable.",
    ),
];

pub fn spec(name: &str) -> Option<&'static KeySpec> {
    KEYS.iter().find(|k| k.name == name)
}

/// Keys of features Burrow no longer has. A config file that still sets one
/// loads without a warning: the line is ignored, and left in the file.
pub const RETIRED_KEYS: &[&str] = &[
    // The #thicket chat tab, removed in 0.26.0.
    "chat-tab",
    "chat-nick",
    "chat-server",
    "chat-notifications",
    // The terminal pane, removed in 0.26.0.
    "terminal",
    "terminal-shell",
];

/// Whether `name` is a key of a removed feature (`RETIRED_KEYS`).
pub fn is_retired(name: &str) -> bool {
    RETIRED_KEYS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        let mut names: Vec<_> = KEYS.iter().map(|k| k.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), KEYS.len(), "duplicate key");
        for k in KEYS {
            assert!(!k.docs.is_empty(), "{} has no docs", k.name);
            assert!(
                k.name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{} isn't kebab-case",
                k.name
            );
            assert!(!(k.repeatable && k.default.is_some()), "{}", k.name);
            if let (ValueKind::Choice(opts), Some(d)) = (k.kind, k.default) {
                assert!(opts.contains(&d), "{} default {d} not a choice", k.name);
            }
        }
        assert!(
            spec("blyg-url").unwrap().default.is_none(),
            "no default blyg"
        );
    }
}
