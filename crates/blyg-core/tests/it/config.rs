//! The Ghostty-style config file: parser, includes, write-back, locations,
//! migration from the old TOML files, and `+show-config` output.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use blyg_core::config::edit::{self, Change};
use blyg_core::config::keys::KEYS;
use blyg_core::config::migrate::migrate_legacy_files;
use blyg_core::config::parse::{self, Disk};
use blyg_core::config::paths::{ConfigFiles, data_dir_with, migrate_data_dir};
use blyg_core::config::show::{ShowOptions, show_config};
use blyg_core::config::{ConfigStore, Layout, Severity};
use blyg_core::state::AppState;

fn load_text(text: &str) -> blyg_core::config::Loaded {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("config");
    std::fs::write(&p, text).unwrap();
    parse::load(&[p], &Disk)
}

#[test]
fn comments_blank_lines_and_quotes() {
    let l = load_text(
        "# a comment\n\
         \n\
         \x20 # indented comment\n\
         theme = dark\n\
         font-family-writing = \"Source Serif 4\"\n\
         ai-style-prompt = \"  keep my spaces \\\"quoted\\\" \\n next  \"\n\
         cloudflare-account-id = #not-a-comment\n\
         font-size=21\n",
    );
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    let c = &l.config;
    assert_eq!(c.theme(), "dark");
    assert_eq!(c.font_family_writing(), "Source Serif 4");
    assert_eq!(
        c.ai_style_prompt(),
        Some("  keep my spaces \"quoted\" \n next  ")
    );
    assert_eq!(c.cloudflare_account_id(), Some("#not-a-comment"));
    assert_eq!(c.font_size(), 21.0);
    // Untouched keys keep their defaults.
    assert_eq!(c.layout(), Layout::Side);
    assert_eq!(c.capture_hotkey(), "ctrl+alt+b");
    assert_eq!(c.blyg_url(), None, "there is no default blyg");
    assert!(!c.tutorial_on_launch());
}

#[test]
fn later_values_win_and_empty_resets() {
    let l = load_text("theme = dark\ntheme = light\nlayout = stacked\nlayout =\n");
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    assert_eq!(l.config.theme(), "light");
    assert_eq!(l.config.layout(), Layout::Side, "empty value resets");
}

#[test]
fn repeatable_keys_make_lists() {
    let l = load_text(
        "ai-enable = anthropic\n\
         ai-enable = OpenAI\n\
         ai-provider-model = anthropic=claude-sonnet-5\n\
         ai-provider-model = cloudflare = @cf/some/model\n",
    );
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    // The first user value replaces the default list (empty: AI is opt-in).
    assert_eq!(l.config.ai_enabled(), vec!["anthropic", "openai"]);
    assert_eq!(
        l.config.ai_provider_models(),
        vec![
            ("anthropic".to_string(), "claude-sonnet-5".to_string()),
            ("cloudflare".to_string(), "@cf/some/model".to_string()),
        ]
    );
    assert!(
        load_text("").config.ai_enabled().is_empty(),
        "no AI provider is on by default"
    );
    assert!(
        load_text("ai-enable =\n").config.ai_enabled().is_empty(),
        "an empty value clears the list"
    );
}

#[test]
fn errors_carry_line_numbers_and_the_rest_still_loads() {
    let l = load_text(
        "theme = dark\n\
         this line has no equals sign\n\
         font-size = huge\n\
         ai-style-prompt = \"unterminated\n\
         layout = diagonal\n\
         font-size = 99\n\
         blyg-url = ftp://example.com\n\
         edited-posts = stay\n",
    );
    let got: Vec<(usize, Severity)> = l.diagnostics.iter().map(|d| (d.line, d.severity)).collect();
    assert_eq!(
        got,
        vec![
            (2, Severity::Error),
            (4, Severity::Error),
            (3, Severity::Error),
            (5, Severity::Error),
            (6, Severity::Warning),
            (7, Severity::Error),
        ],
        "{:#?}",
        l.diagnostics
    );
    assert!(l.diagnostics[0].message.contains("key = value"));
    assert!(l.diagnostics[3].message.contains("side, stacked"));
    assert_eq!(l.config.font_size(), 38.0, "out of range is clamped");
    assert_eq!(l.config.theme(), "dark");
    assert_eq!(
        l.config.edited_posts(),
        blyg_core::config::EditedPosts::Stay
    );
    assert!(
        l.diagnostics[0]
            .short()
            .ends_with("config:2: expected `key = value`, found `this line has no equals sign`")
    );
}

#[test]
fn unknown_keys_are_warnings_with_a_hint() {
    let l = load_text("fnot-size = 20\nmystery = 1\ntheme = light\n");
    assert_eq!(l.diagnostics.len(), 2);
    assert!(
        l.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Warning)
    );
    assert_eq!(l.diagnostics[0].line, 1);
    assert!(
        l.diagnostics[0]
            .message
            .contains("did you mean `font-size`"),
        "{}",
        l.diagnostics[0].message
    );
    assert!(!l.diagnostics[1].message.contains("did you mean"));
    assert_eq!(l.config.theme(), "light");
}

/// A config written for an older Burrow, with the keys of the #thicket chat
/// tab and the terminal pane (removed in 0.26.0), loads without a warning.
#[test]
fn retired_keys_load_quietly() {
    let l = load_text(
        "chat-tab = false\nchat-nick = ada_example\nchat-server = irc.libera.chat:6697\n\
         chat-notifications = false\nterminal = false\nterminal-shell = /bin/zsh -l\n\
         theme = light\nchat-tabb = true\n",
    );
    assert_eq!(l.config.theme(), "light");
    // Only the typo is reported, and it isn't steered to a retired key.
    assert_eq!(l.diagnostics.len(), 1, "{:?}", l.diagnostics);
    assert_eq!(l.diagnostics[0].line, 8);
    assert!(!l.diagnostics[0].message.contains("did you mean `chat"));
    for k in blyg_core::config::keys::RETIRED_KEYS {
        assert!(blyg_core::config::keys::spec(k).is_none(), "{k} is retired");
    }
}

#[test]
fn config_file_includes() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("config");
    std::fs::create_dir_all(dir.path().join("more")).unwrap();
    std::fs::write(
        &main,
        "theme = dark\n\
         config-file = more/fonts\n\
         config-file = ?missing-is-fine\n\
         config-file = missing-is-not\n\
         layout = stacked\n",
    )
    .unwrap();
    // Included after the including file, so it overrides it.
    std::fs::write(
        dir.path().join("more/fonts"),
        "font-family-ui = Menlo\ntheme = light\nconfig-file = ../config\n",
    )
    .unwrap();
    let l = parse::load(std::slice::from_ref(&main), &Disk);
    assert_eq!(l.config.font_family_ui(), "Menlo");
    assert_eq!(l.config.theme(), "light");
    assert_eq!(l.config.layout(), Layout::Stacked);
    assert_eq!(l.files.len(), 2);
    let msgs: Vec<String> = l.diagnostics.iter().map(|d| d.short()).collect();
    assert_eq!(l.diagnostics.len(), 2, "{msgs:#?}");
    // The cycle back to the main file, reported where it's named.
    assert!(l.diagnostics[0].file.ends_with("more/fonts"));
    assert_eq!(l.diagnostics[0].line, 3);
    assert!(l.diagnostics[0].message.contains("already loaded"));
    // A required include that's missing, reported at its line.
    assert_eq!(l.diagnostics[1].line, 4);
    assert!(l.diagnostics[1].message.contains("doesn't exist"));
    assert!(
        l.diagnostics
            .iter()
            .all(|d| !d.message.contains("missing-is-fine"))
    );
}

// ------------------------------------------------------------ write-back

const USER_FILE: &str = "\
# My Blygger settings
theme = dark

# fonts
font-family-writing = Literata
font-family-writing = Charter
my-own-key = kept

ai-enable = anthropic
# between list entries
ai-enable = openai
# trailing comment";

#[test]
fn write_back_preserves_comments_and_ordering() {
    let out = edit::apply(
        USER_FILE,
        &[
            ("theme", Change::Set("light".into())),
            ("font-family-writing", Change::Set("Source Serif 4".into())),
            ("ai-enable", Change::List(vec!["codex".into()])),
            ("layout", Change::Set("stacked".into())),
            ("ai-style-prompt", Change::Set("  two  spaces".into())),
        ],
    );
    assert_eq!(
        out,
        "\
# My Blygger settings
theme = light

# fonts
font-family-writing = Literata
font-family-writing = Source Serif 4
my-own-key = kept

ai-enable = codex
# between list entries
# trailing comment

layout = stacked
ai-style-prompt = \"  two  spaces\"
"
    );
    // What was written reads back as intended.
    let l = load_text(&out);
    assert_eq!(l.config.theme(), "light");
    assert_eq!(l.config.font_family_writing(), "Source Serif 4");
    assert_eq!(l.config.ai_enabled(), vec!["codex"]);
    assert_eq!(l.config.ai_style_prompt(), Some("  two  spaces"));

    let removed = edit::apply(&out, &[("font-family-writing", Change::Remove)]);
    assert!(!removed.contains("font-family-writing"));
    assert!(removed.contains("# fonts\nmy-own-key = kept"));
    let cleared = edit::apply(&out, &[("ai-enable", Change::List(vec![]))]);
    assert!(cleared.contains("\nai-enable =\n"));
    assert!(load_text(&cleared).config.ai_enabled().is_empty());
}

#[test]
fn store_writes_each_key_where_it_was_set() {
    let dir = tempfile::tempdir().unwrap();
    let xdg = dir.path().join("xdg/config");
    let support = dir.path().join("support/config");
    std::fs::create_dir_all(xdg.parent().unwrap()).unwrap();
    std::fs::write(&xdg, "# xdg\ntheme = dark\nconfig-file = ?fonts\n").unwrap();
    std::fs::write(xdg.with_file_name("fonts"), "font-size = 17\n").unwrap();
    let files = ConfigFiles {
        load: vec![xdg.clone(), support.clone()],
        primary: xdg.clone(),
    };
    let mut store = ConfigStore::open(files);
    assert_eq!(store.config().font_size(), 17.0);
    store
        .set(&[
            ("theme", Change::Set("light".into())),
            ("font-size", Change::Set("20".into())),
            ("layout", Change::Set("stacked".into())),
        ])
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&xdg).unwrap(),
        "# xdg\ntheme = light\nconfig-file = ?fonts\nlayout = stacked\n"
    );
    assert_eq!(
        std::fs::read_to_string(xdg.with_file_name("fonts")).unwrap(),
        "font-size = 20\n"
    );
    assert!(!support.exists());
    assert_eq!(store.config().theme(), "light");
    assert_eq!(store.config().font_size(), 20.0);

    // A missing primary file is created with a commented header.
    let fresh = dir.path().join("new/config");
    let mut s = ConfigStore::open(ConfigFiles::single(fresh.clone()));
    s.set(&[("blyg-url", Change::Set("https://blyg.example.com".into()))])
        .unwrap();
    let text = std::fs::read_to_string(&fresh).unwrap();
    assert!(text.starts_with("# Burrow configuration."), "{text}");
    assert!(
        text.ends_with("\nblyg-url = https://blyg.example.com\n"),
        "{text}"
    );
    assert_eq!(s.config().blyg_url(), Some("https://blyg.example.com"));
}

#[test]
fn in_memory_store_uses_the_same_write_back() {
    let mut s = ConfigStore::in_memory("# mine\ntheme = dark\n");
    s.set(&[("theme", Change::Set("light".into()))]).unwrap();
    assert_eq!(s.text(), Some("# mine\ntheme = light\n"));
    assert_eq!(s.config().theme(), "light");
}

// ------------------------------------------------------------ locations

fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |k| {
        vars.iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| OsString::from(v))
    }
}

#[test]
fn xdg_then_app_support_in_that_order() {
    let none = |_: &Path| false;
    let f = ConfigFiles::discover_with(&env(&[("HOME", "/home/u")]), &none);
    assert_eq!(
        f.load,
        vec![
            PathBuf::from("/home/u/.config/blygger/config"),
            PathBuf::from("/home/u/Library/Application Support/org.blygger.desktop/config"),
        ]
    );
    assert_eq!(
        f.primary, f.load[0],
        "nothing exists: write to the XDG file"
    );

    let f = ConfigFiles::discover_with(
        &env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/xdg")]),
        &none,
    );
    assert_eq!(f.load[0], PathBuf::from("/xdg/blygger/config"));
    // A relative XDG_CONFIG_HOME is ignored, per the spec.
    let f = ConfigFiles::discover_with(
        &env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "rel")]),
        &none,
    );
    assert_eq!(f.load[0], PathBuf::from("/home/u/.config/blygger/config"));

    // The later existing file is the primary (it wins on conflicts).
    let both = |_: &Path| true;
    let f = ConfigFiles::discover_with(&env(&[("HOME", "/home/u")]), &both);
    assert_eq!(f.primary, f.load[1]);

    let f = ConfigFiles::discover_with(
        &env(&[("HOME", "/home/u"), ("BLYGGER_CONFIG", "/tmp/scratch")]),
        &both,
    );
    assert_eq!(f, ConfigFiles::single(PathBuf::from("/tmp/scratch")));

    assert_eq!(
        data_dir_with(&env(&[("HOME", "/home/u")])),
        PathBuf::from("/home/u/Library/Application Support/org.blygger.desktop")
    );
    assert_eq!(
        data_dir_with(&env(&[("HOME", "/home/u"), ("BLYGGER_DATA_DIR", "/d")])),
        PathBuf::from("/d")
    );
}

#[test]
fn later_location_overrides_earlier() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    std::fs::write(&a, "theme = dark\nlayout = stacked\n").unwrap();
    std::fs::write(&b, "theme = light\n").unwrap();
    let l = parse::load(&[a, b], &Disk);
    assert_eq!(l.config.theme(), "light");
    assert_eq!(l.config.layout(), Layout::Stacked);
}

// ------------------------------------------------------------ migration

#[test]
fn data_dir_is_moved_not_copied() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("Blygger");
    let new = dir.path().join("org.blygger.desktop");
    std::fs::create_dir_all(old.join("media")).unwrap();
    std::fs::write(old.join("blygger.db"), "db").unwrap();
    std::fs::write(old.join("media/a.png"), "png").unwrap();
    let moved = migrate_data_dir(&old, &new).unwrap();
    assert_eq!(moved.len(), 2);
    assert_eq!(
        std::fs::read_to_string(new.join("blygger.db")).unwrap(),
        "db"
    );
    assert!(new.join("media/a.png").exists());
    assert!(!old.exists(), "the emptied old dir is removed");
    assert!(migrate_data_dir(&old, &new).unwrap().is_empty());
}

#[test]
fn legacy_toml_files_become_one_config() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let target = dir.path().join("xdg/blygger/config");
    std::fs::write(
        data.join("ui.toml"),
        "# my fonts\nwriting_font = \"Source Serif 4\"\nui_font = \"Inter\"\nfont_size = 21.0\ntheme = \"dark\"\nhotkey = \"ctrl+alt+B\"\n",
    )
    .unwrap();
    std::fs::write(
        data.join("config.toml"),
        "base_url = \"https://blyg.example.com\"\n[ui]\nsomething_else = 1\n",
    )
    .unwrap();
    std::fs::write(
        data.join("ai.toml"),
        "default_provider = \"anthropic-api\"\ncloudflare_account_id = \"acc123\"\nchatgpt_notice_shown = true\n\n[providers.anthropic-api]\nenabled = true\nmodel = \"claude-sonnet-5\"\n\n[providers.local-codex]\nenabled = false\n\n[providers.openai-api]\nmodel = \"gpt-x\"\n",
    )
    .unwrap();

    let r = migrate_legacy_files(data, &target).unwrap().unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(r.migrated.len(), 3);
    for f in ["ui.toml", "ai.toml", "config.toml"] {
        assert!(!data.join(f).exists());
        assert!(data.join(format!("{f}.migrated")).exists());
    }
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.starts_with("# Burrow configuration."));
    assert!(
        text.contains("# Migrated from ui.toml\n# my fonts\n"),
        "{text}"
    );
    assert!(
        text.contains("# not migrated: [ui] something_else = 1"),
        "{text}"
    );
    let l = parse::load(std::slice::from_ref(&target), &Disk);
    assert!(l.diagnostics.is_empty(), "{:?}\n{text}", l.diagnostics);
    let c = &l.config;
    assert_eq!(c.blyg_url(), Some("https://blyg.example.com"));
    assert_eq!(c.font_family_writing(), "Source Serif 4");
    assert_eq!(c.font_size(), 21.0);
    assert_eq!(c.theme(), "dark");
    assert_eq!(c.capture_hotkey(), "ctrl+alt+b");
    assert_eq!(c.ai_provider(), Some("anthropic"));
    assert_eq!(c.ai_model(), Some("claude-sonnet-5"));
    assert_eq!(
        c.ai_provider_models(),
        vec![("openai".to_string(), "gpt-x".to_string())]
    );
    assert_eq!(c.ai_enabled(), vec!["claude-code", "anthropic"]);
    assert_eq!(c.cloudflare_account_id(), Some("acc123"));
    assert!(
        AppState::load(data).chatgpt_notice_shown,
        "state, not config"
    );
    assert!(!text.contains("chatgpt"), "{text}");

    // Once only.
    assert!(migrate_legacy_files(data, &target).unwrap().is_none());
}

#[test]
fn migration_keeps_existing_settings_and_skips_broken_files() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let target = data.join("config");
    std::fs::write(&target, "theme = light\n").unwrap();
    std::fs::write(data.join("ui.toml"), "theme = \"dark\"\nfont_size = 15\n").unwrap();
    std::fs::write(data.join("ai.toml"), "default_provider = [").unwrap();
    let r = migrate_legacy_files(data, &target).unwrap().unwrap();
    assert_eq!(r.migrated.len(), 1);
    assert_eq!(r.problems.len(), 1);
    assert!(data.join("ai.toml").exists(), "a broken file is left alone");
    let l = parse::load(std::slice::from_ref(&target), &Disk);
    assert_eq!(l.config.theme(), "light", "the new file wins");
    assert_eq!(l.config.font_size(), 15.0);
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("# already set above: theme = dark"), "{text}");
}

// ------------------------------------------------------------ show-config

#[test]
fn show_config_default_docs_lists_every_key() {
    let out = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default", "--docs"]).unwrap(),
    );
    for k in KEYS {
        assert!(
            out.lines().any(|l| l.starts_with(&format!("{} =", k.name))),
            "{} missing:\n{out}",
            k.name
        );
    }
    assert!(out.starts_with("# The blyg this app writes to"), "{out}");
    assert!(out.contains("\nblyg-url =\n"), "no default blyg");
    assert!(out.contains("\ntheme = system\n"));
    assert!(out.contains("\ncapture-hotkey = ctrl+alt+b\n"));
    assert!(out.contains("\nai-enable =\n"), "AI is opt-in");
    assert!(out.contains("\nai-disclose = always\n"));
    // Every doc line is a comment and short enough to read in a terminal.
    for l in out.lines().filter(|l| l.starts_with('#')) {
        assert!(l.chars().count() <= 80, "too long: {l}");
    }
    // What it prints is itself a valid config file.
    let l = load_text(&out);
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);

    let plain = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default"]).unwrap(),
    );
    assert!(!plain.contains('#'));
    assert_eq!(
        plain.lines().count(),
        out.lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .count()
    );
    assert!(ShowOptions::from_args(["--bogus"]).is_err());
}

#[test]
fn show_config_prints_the_effective_changes() {
    let l = load_text("# c\ntheme = dark\nai-style-prompt = \" padded \"\nbogus = 1\n");
    let out = show_config(&l.config, ShowOptions::default());
    assert_eq!(out, "theme = dark\nai-style-prompt = \" padded \"\n");
    let all = show_config(
        &l.config,
        ShowOptions::from_args(["--changes-only=false"]).unwrap(),
    );
    assert!(all.contains("theme = dark\n") && all.contains("layout = side\n"));
}

// ------------------------------------------------------------ scratch notes

#[test]
fn capture_default_and_new_note_parse() {
    use blyg_core::config::{CaptureDefault, NewNote};
    let l = load_text("");
    assert_eq!(l.config.capture_default(), CaptureDefault::Scratch);
    assert_eq!(l.config.new_note(), NewNote::Draft);
    // Unset, ⌘N starts a scratch note while the omnibar still makes drafts.
    assert_eq!(l.config.new_post(), NewNote::Scratch);

    let l = load_text("new-note = draft\n");
    assert_eq!(l.config.new_note(), NewNote::Draft);
    assert_eq!(l.config.new_post(), NewNote::Draft);

    let l = load_text("capture-default = Draft\nnew-note = scratch\n");
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    assert_eq!(l.config.capture_default(), CaptureDefault::Draft);
    assert_eq!(l.config.new_note(), NewNote::Scratch);
    assert_eq!(l.config.new_post(), NewNote::Scratch);

    let l = load_text("capture-default = publish\nnew-note = later\n");
    assert_eq!(l.diagnostics.len(), 2, "{:?}", l.diagnostics);
    assert!(l.diagnostics.iter().all(|d| d.severity == Severity::Error));
    assert!(l.diagnostics[0].message.contains("scratch, draft"));
    assert_eq!(l.config.capture_default(), CaptureDefault::Scratch);
    assert_eq!(l.config.new_note(), NewNote::Draft);

    let out = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default", "--docs"]).unwrap(),
    );
    assert!(out.contains("\ncapture-default = scratch\n"), "{out}");
    assert!(out.contains("\nnew-note =\n"), "{out}");
}

// ------------------------------------------------------------ spellcheck

#[test]
fn spellcheck_defaults_on_and_is_documented() {
    assert!(load_text("").config.spellcheck(), "default true");
    let l = load_text("spellcheck = false\n");
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    assert!(!l.config.spellcheck());
    let l = load_text("spellcheck = sometimes\n");
    assert_eq!(l.diagnostics.len(), 1, "{:?}", l.diagnostics);
    assert!(l.config.spellcheck(), "a bad value keeps the default");
    let out = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default", "--docs"]).unwrap(),
    );
    assert!(out.contains("\nspellcheck = true\n"), "{out}");
    assert!(out.contains("Check Spelling While Typing"), "{out}");
}

// ------------------------------------------------------------ buttons

#[test]
fn show_buttons_defaults_on_and_is_documented() {
    assert!(load_text("").config.show_buttons(), "default true");
    let l = load_text("show-buttons = FALSE\n");
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    assert!(!l.config.show_buttons());
    let l = load_text("show-buttons = maybe\n");
    assert_eq!(l.diagnostics.len(), 1, "{:?}", l.diagnostics);
    assert!(l.config.show_buttons(), "a bad value keeps the default");
    let out = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default", "--docs"]).unwrap(),
    );
    assert!(out.contains("\nshow-buttons = true\n"), "{out}");
    assert!(out.contains("tooltip shows its shortcut"), "{out}");
}

// ------------------------------------------------------------ extensions

#[test]
fn extension_keys_parse_into_names_grants_and_settings() {
    let l = load_text(
        "extension = markdown-notes\n\
         extension = word-count\n\
         extension = markdown-notes\n\
         extension-allow = markdown-notes items.read\n\
         extension-allow =   markdown-notes    items.write\n\
         extension-allow = markdown-notes hooks:itemPublished\n\
         extension-allow = markdown-notes fs:~/My Notes\n\
         extension-allow = word-count ui\n\
         extension-allow = markdown-notes items.read\n\
         extension-setting = markdown-notes vault=~/Notes\n\
         extension-setting = markdown-notes export-dir = Burrow\n\
         extension-setting = markdown-notes vault=~/Vault\n\
         extension-setting = markdown-notes query=a=b\n\
         extension-setting = word-count goal=\n",
    );
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    let c = &l.config;
    assert_eq!(c.extensions_enabled(), vec!["markdown-notes", "word-count"]);

    let allows = c.extension_allows();
    assert_eq!(allows.len(), 2);
    let notes: Vec<&str> = allows["markdown-notes"]
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(
        notes,
        vec![
            "fs:~/My Notes",
            "hooks:itemPublished",
            "items.read",
            "items.write"
        ]
    );
    assert_eq!(allows["word-count"].len(), 1);

    let s = c.extension_settings("markdown-notes");
    assert_eq!(
        s.get("vault").map(String::as_str),
        Some("~/Vault"),
        "later wins"
    );
    assert_eq!(s.get("export-dir").map(String::as_str), Some("Burrow"));
    assert_eq!(s.get("query").map(String::as_str), Some("a=b"));
    assert_eq!(s.len(), 3);
    assert_eq!(
        c.extension_settings("word-count")
            .get("goal")
            .map(String::as_str),
        Some("")
    );
    assert!(c.extension_settings("nobody").is_empty());

    // Stored normalised, so write-back and +show-config print one form.
    assert!(
        c.list("extension-allow")
            .contains(&"markdown-notes items.write".to_string())
    );
    assert!(
        c.list("extension-setting")
            .contains(&"markdown-notes export-dir=Burrow".to_string())
    );
}

#[test]
fn extensions_are_off_by_default() {
    let c = load_text("").config;
    assert!(
        c.extensions_enabled().is_empty(),
        "nothing runs unless named"
    );
    assert!(c.extension_allows().is_empty());
    assert!(c.extension_settings("markdown-notes").is_empty());
    let c = load_text("extension = markdown-notes\nextension =\n").config;
    assert!(
        c.extensions_enabled().is_empty(),
        "an empty value clears it"
    );
}

#[test]
fn bad_extension_lines_are_errors_and_the_rest_loads() {
    let l = load_text(
        "extension = Markdown_Notes\n\
         extension = markdown-notes\n\
         extension-allow = markdown-notes\n\
         extension-allow = markdown-notes publish\n\
         extension-allow = markdown-notes hooks:itempublished\n\
         extension-allow = markdown-notes fs:\n\
         extension-allow = -bad- items.read\n\
         extension-allow = markdown-notes items.read\n\
         extension-setting = markdown-notes vault\n\
         extension-setting = markdown-notes Vault=x\n\
         extension-setting = markdown-notes\n\
         extension-setting = markdown-notes =x\n\
         extension-setting = markdown-notes vault=~/Notes\n",
    );
    let lines: Vec<usize> = l.diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(
        lines,
        vec![1, 3, 4, 5, 6, 7, 9, 10, 11, 12],
        "{:?}",
        l.diagnostics
    );
    assert!(l.diagnostics.iter().all(|d| d.severity == Severity::Error));
    let msg = |line: usize| {
        l.diagnostics
            .iter()
            .find(|d| d.line == line)
            .unwrap()
            .message
            .clone()
    };
    assert!(msg(1).starts_with("extension: "), "{}", msg(1));
    assert!(msg(1).contains("kebab-case"), "{}", msg(1));
    assert!(
        msg(4).contains("unknown capability `publish`"),
        "{}",
        msg(4)
    );
    assert!(msg(4).contains("fs:<path>"), "{}", msg(4));
    assert!(
        msg(5).contains("did you mean `hooks:itemPublished`"),
        "{}",
        msg(5)
    );
    // The good lines still count.
    let c = &l.config;
    assert_eq!(c.extensions_enabled(), vec!["markdown-notes"]);
    assert_eq!(c.extension_allows()["markdown-notes"].len(), 1);
    assert_eq!(c.extension_settings("markdown-notes").len(), 1);
}

#[test]
fn every_fixed_capability_is_accepted() {
    use blyg_core::config::keys::EXTENSION_CAPABILITIES;
    use blyg_core::config::parse::{valid_capability, valid_extension_name};
    let text: String = EXTENSION_CAPABILITIES
        .iter()
        .map(|c| format!("extension-allow = x1 {c}\n"))
        .collect();
    let l = load_text(&text);
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    assert_eq!(
        l.config.extension_allows()["x1"].len(),
        EXTENSION_CAPABILITIES.len()
    );
    assert!(valid_capability("fs:/tmp/x") && valid_capability("fs:~/Notes"));
    assert!(!valid_capability("fs:") && !valid_capability("fs: x") && !valid_capability("NET"));
    assert!(valid_extension_name("markdown-notes") && valid_extension_name("a2"));
    for bad in ["", "-a", "a-", "a--b", "A", "a_b", "a.b", "a b"] {
        assert!(!valid_extension_name(bad), "{bad:?}");
    }
}

#[test]
fn browser_capabilities_parse_and_origins_normalise() {
    use blyg_core::config::parse::{normalize_origin, url_origin, valid_capability};
    let l = load_text(
        "extension-allow = x1 browser.capture\n\
         extension-allow = x1 browser.automate:HTTPS://Social.Example.com:443/\n\
         extension-allow = x1 browser.automate:http://127.0.0.1:8123\n\
         extension-allow = x1 browser.automate:https://social.example.com/notes\n\
         extension-allow = x1 browser.automate:ftp://social.example.com\n\
         extension-allow = x1 browser.automate:\n\
         extension-allow = x1 browser.automate:https://*.example.com\n\
         extension-allow = x1 Browser.Capture\n",
    );
    let lines: Vec<usize> = l.diagnostics.iter().map(|d| d.line).collect();
    assert_eq!(lines, vec![4, 5, 6, 7, 8], "{:?}", l.diagnostics);
    let msg = |line: usize| {
        l.diagnostics
            .iter()
            .find(|d| d.line == line)
            .unwrap()
            .message
            .clone()
    };
    assert!(msg(4).contains("no path"), "{}", msg(4));
    assert!(msg(5).contains("https://"), "{}", msg(5));
    assert!(
        msg(8).contains("did you mean `browser.capture`"),
        "{}",
        msg(8)
    );
    let allows = &l.config.extension_allows()["x1"];
    let got: Vec<&str> = allows.iter().map(String::as_str).collect();
    assert_eq!(
        got,
        [
            "browser.automate:http://127.0.0.1:8123",
            "browser.automate:https://social.example.com",
            "browser.capture",
        ],
        "stored normalised"
    );

    for (raw, want) in [
        ("https://social.example.com", "https://social.example.com"),
        ("https://social.example.com/", "https://social.example.com"),
        ("HTTPS://SOCIAL.Example.COM", "https://social.example.com"),
        (
            "https://social.example.com:443",
            "https://social.example.com",
        ),
        ("http://social.example.com:80/", "http://social.example.com"),
        (
            "https://social.example.com:8443",
            "https://social.example.com:8443",
        ),
        ("http://127.0.0.1:8123", "http://127.0.0.1:8123"),
        ("http://[::1]:8123", "http://[::1]:8123"),
        ("https://bücher.example", "https://xn--bcher-kva.example"),
        (
            "  https://social.example.com  ",
            "https://social.example.com",
        ),
    ] {
        assert_eq!(normalize_origin(raw).as_deref(), Ok(want), "{raw}");
    }
    for bad in [
        "",
        "social.example.com",
        "ftp://social.example.com",
        "file:///tmp",
        "https://",
        "https://social.example.com/notes",
        "https://social.example.com/?q=1",
        "https://social.example.com/#top",
        "https://social.example.com?",
        "https://me@social.example.com",
        "https://me:pw@social.example.com",
        "about:blank",
    ] {
        assert!(normalize_origin(bad).is_err(), "accepted {bad:?}");
    }
    assert!(valid_capability(
        "browser.automate:https://social.example.com"
    ));
    assert!(!valid_capability(
        "browser.automate: https://social.example.com"
    ));
    assert!(!valid_capability("browser.automate:"));
    assert_eq!(
        url_origin("https://Social.Example.com:443/notes?x=1#y").as_deref(),
        Some("https://social.example.com")
    );
    assert_eq!(url_origin("javascript:alert(1)"), None);
}

#[test]
fn consent_write_back_round_trips_the_grants() {
    let mut s = ConfigStore::in_memory("# mine\nextension = markdown-notes\n");
    s.set(&[(
        "extension-allow",
        Change::List(vec![
            "markdown-notes items.read".into(),
            "markdown-notes fs:~/My Notes".into(),
        ]),
    )])
    .unwrap();
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    let text = s.text().unwrap();
    assert!(
        text.starts_with("# mine\nextension = markdown-notes\n"),
        "{text}"
    );
    assert!(
        text.contains("extension-allow = markdown-notes fs:~/My Notes\n"),
        "{text}"
    );
    assert_eq!(s.config().extension_allows()["markdown-notes"].len(), 2);
    assert_eq!(s.extensions_dir(), None, "in-memory stores have no folder");
}

#[test]
fn extensions_dir_sits_beside_the_first_config_file() {
    use blyg_core::config::paths::EXTENSIONS_DIR_NAME;
    let none = |_: &Path| false;
    let f = ConfigFiles::discover_with(&env(&[("HOME", "/home/u")]), &none);
    assert_eq!(
        f.extensions_dir_with(&env(&[])),
        PathBuf::from("/home/u/.config/blygger").join(EXTENSIONS_DIR_NAME)
    );
    assert_eq!(
        f.extensions_dir_with(&env(&[("BLYGGER_EXTENSIONS_DIR", "/ext")])),
        PathBuf::from("/ext")
    );
    assert_eq!(
        f.extensions_dir_with(&env(&[("BLYGGER_EXTENSIONS_DIR", "")])),
        PathBuf::from("/home/u/.config/blygger/extensions"),
        "an empty override is ignored"
    );
    let single = ConfigFiles::single(PathBuf::from("/tmp/x/config"));
    assert_eq!(
        single.extensions_dir_with(&env(&[])),
        PathBuf::from("/tmp/x/extensions")
    );
}

#[test]
fn extension_keys_are_documented() {
    let out = show_config(
        &Default::default(),
        ShowOptions::from_args(["--default", "--docs"]).unwrap(),
    );
    assert!(out.contains("\nextension =\n"), "{out}");
    assert!(out.contains("\nextension-allow =\n"), "{out}");
    assert!(out.contains("\nextension-setting =\n"), "{out}");
    assert!(out.contains("not a sandbox"), "{out}");
    assert!(out.contains("never publish"), "{out}");
}

/// --- agentic writer --- Burrow's own AI writes the Agentic feed's edition:
/// off by default; `after-sync` with a provider (or the writing default), a
/// model (or that provider's) and a gap in hours (3 by default).
#[test]
fn the_agentic_writer_is_off_until_chosen() {
    let l = load_text("");
    let c = &l.config;
    assert!(!c.agentic_writer());
    assert_eq!(c.agentic_writer_provider(), None, "the writing default");
    assert_eq!(c.agentic_writer_model(), None);
    assert_eq!(c.agentic_writer_gap_hours(), 3.0);
    let l = load_text(
        "agentic-writer = after-sync\n\
         agentic-writer-provider = codex\n\
         agentic-writer-model = invented-model-2\n\
         agentic-writer-gap = 6\n",
    );
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    let c = &l.config;
    assert!(c.agentic_writer());
    assert_eq!(c.agentic_writer_provider(), Some("codex"));
    assert_eq!(c.agentic_writer_model(), Some("invented-model-2"));
    assert_eq!(c.agentic_writer_gap_hours(), 6.0);
    let l = load_text("agentic-writer-provider = default\nagentic-writer-gap = 0.1\n");
    assert_eq!(l.config.agentic_writer_provider(), None);
    assert_eq!(l.config.agentic_writer_gap_hours(), 0.5, "clamped");
    let l = load_text("agentic-writer = sometimes\n");
    assert!(!l.diagnostics.is_empty(), "an unknown value is said");
    assert!(!l.config.agentic_writer());
}

/// Is the run on a data dir and config of its own? Set isn't enough: an
/// empty `BLYGGER_DATA_DIR` or `BLYGGER_CONFIG` means the default, and the
/// default named outright is still the default.
#[test]
fn own_dirs_are_neither_empty_nor_the_default() {
    use blyg_core::config::paths::{data_dir_with, own_config_with, own_data_dir_with};
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let env = |data: Option<&std::path::Path>, config: &str| {
        let (data, config, home) = (
            data.map(|d| d.as_os_str().to_owned()),
            config.to_owned(),
            home.clone(),
        );
        move |k: &str| match k {
            "HOME" | "LOCALAPPDATA" | "APPDATA" => Some(home.clone().into_os_string()),
            "BLYGGER_DATA_DIR" => data.clone(),
            "BLYGGER_CONFIG" => Some(config.clone().into()),
            _ => None,
        }
    };
    let own = |d: &std::path::Path| own_data_dir_with(&env(Some(d), ""));
    let default = data_dir_with(&env(None, ""));
    assert!(!own_data_dir_with(&env(None, "")));
    assert!(!own(std::path::Path::new("")));
    // Named outright, before and after it exists, and a folder inside it.
    assert!(!own(&default));
    std::fs::create_dir_all(default.join("inside")).unwrap();
    assert!(!own(&default));
    assert!(!own(&default.join(".")));
    assert!(!own(&default.join("inside").join("..")));
    assert!(!own(&default.join("inside")));
    #[cfg(unix)]
    {
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&default, &link).unwrap();
        assert!(!own(&link));
    }
    assert!(own(&tmp.path().join("run").join("data")));
    assert!(!own_config_with(&env(None, "")));
    assert!(own_config_with(&env(None, "/run/config")));
}

/// 0.36.0 removed the Windows bold-key hint, and its `state.json` flag
/// went with it (0.36.1). A state file an older Burrow wrote still holds the
/// flag: it loads with everything else in it intact (`AppState` reads
/// unknown fields and drops them, no `deny_unknown_fields`), and the next
/// save doesn't write the flag back.
#[test]
fn an_old_state_file_with_the_bold_hint_flag_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    std::fs::write(
        data.join(blyg_core::state::STATE_FILE),
        r#"{ "launched_before": true, "onboarded": true, "bold_key_hint_shown": true,
             "tours_done": ["writing"] }"#,
    )
    .unwrap();
    let s = AppState::load(data);
    assert!(s.launched_before && s.onboarded, "{s:?}");
    assert_eq!(s.tours_done, ["writing"]);
    s.save(data).unwrap();
    let text = std::fs::read_to_string(data.join(blyg_core::state::STATE_FILE)).unwrap();
    assert!(!text.contains("bold_key_hint"), "{text}");
    assert!(text.contains("launched_before"), "{text}");
}
