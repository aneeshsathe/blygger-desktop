//! The UI's view of the config file: fonts, size, theme, layout and the
//! capture hotkey. Built from `blyg_core::Config`; changes are written back
//! to the config file as just the keys that changed (see `crate::settings`).

use blyg_core::config::{CaptureDefault, Change, Config, Layout, NewNote};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutPref {
    /// List to the left of the editor.
    #[default]
    Side,
    /// List above the editor.
    Stacked,
}

impl LayoutPref {
    pub const ALL: [LayoutPref; 2] = [LayoutPref::Side, LayoutPref::Stacked];
    pub fn label(self) -> &'static str {
        match self {
            LayoutPref::Side => "Side by side",
            LayoutPref::Stacked => "Stacked",
        }
    }
    pub fn value(self) -> &'static str {
        match self {
            LayoutPref::Side => "side",
            LayoutPref::Stacked => "stacked",
        }
    }
}

impl From<Layout> for LayoutPref {
    fn from(l: Layout) -> Self {
        match l {
            Layout::Side => LayoutPref::Side,
            Layout::Stacked => LayoutPref::Stacked,
        }
    }
}

// --- auto-update ---
/// `auto-update`: what the app does about new releases (see `crate::update`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoUpdate {
    /// Download and verify in the background, then offer "Restart to update".
    #[default]
    Install,
    /// Only say a new release is available.
    Notify,
    /// Never check on its own (Check for Updates… still does).
    Off,
}

impl AutoUpdate {
    pub fn from_value(v: Option<&str>) -> Self {
        match v {
            Some("notify") => AutoUpdate::Notify,
            Some("off") => AutoUpdate::Off,
            _ => AutoUpdate::Install,
        }
    }
}

/// A font the user can pick. `family` is what GPUI resolves; `bundled` says
/// which embedded files (if any) must be registered first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontChoice {
    pub label: &'static str,
    pub family: &'static str,
    pub bundled: Option<crate::fonts::Bundle>,
}

/// A system font: the macOS one, or on Windows the nearest one Windows
/// ships (the macOS fonts aren't there).
const fn system(
    mac: (&'static str, &'static str),
    win: (&'static str, &'static str),
) -> FontChoice {
    let (label, family) = if cfg!(target_os = "windows") {
        win
    } else {
        mac
    };
    FontChoice {
        label,
        family,
        bundled: None,
    }
}

/// The system's New York, as GPUI finds it. CoreText has no family "New York"
/// for it, nor for the name in its file (".New York"); like SF Pro's
/// `.AppleSystemUIFont`, which GPUI calls `.SystemUIFont`, it goes by this.
/// `real_fonts_tests` holds every offered family to what the Mac has.
pub const NEW_YORK: &str = ".AppleSystemUIFontSerif";

pub const WRITING_FONTS: &[FontChoice] = &[
    FontChoice {
        label: "Literata",
        family: "Literata",
        bundled: Some(crate::fonts::Bundle::Literata),
    },
    FontChoice {
        label: "Source Serif 4",
        family: "Source Serif 4",
        bundled: Some(crate::fonts::Bundle::SourceSerif),
    },
    FontChoice {
        label: "iA Writer Quattro",
        family: "iA Writer Quattro S",
        bundled: Some(crate::fonts::Bundle::Quattro),
    },
    system(("New York", NEW_YORK), ("Georgia", "Georgia")),
    system(("Charter", "Charter"), ("Cambria", "Cambria")),
    FontChoice {
        label: "ET Book",
        family: "ETBembo",
        bundled: Some(crate::fonts::Bundle::EtBook),
    },
    system(("SF Pro", ".SystemUIFont"), ("Segoe UI", "Segoe UI")),
    FontChoice {
        label: "Inter",
        family: "Inter",
        bundled: Some(crate::fonts::Bundle::Inter),
    },
    system(("Menlo", "Menlo"), ("Consolas", "Consolas")),
];

pub const UI_FONTS: &[FontChoice] = &[
    FontChoice {
        label: "Inter",
        family: "Inter",
        bundled: Some(crate::fonts::Bundle::Inter),
    },
    system(("SF Pro", ".SystemUIFont"), ("Segoe UI", "Segoe UI")),
    FontChoice {
        label: "Literata",
        family: "Literata",
        bundled: Some(crate::fonts::Bundle::Literata),
    },
    FontChoice {
        label: "Source Serif 4",
        family: "Source Serif 4",
        bundled: Some(crate::fonts::Bundle::SourceSerif),
    },
    FontChoice {
        label: "iA Writer Quattro",
        family: "iA Writer Quattro S",
        bundled: Some(crate::fonts::Bundle::Quattro),
    },
    system(("New York", NEW_YORK), ("Georgia", "Georgia")),
    system(("Charter", "Charter"), ("Cambria", "Cambria")),
    FontChoice {
        label: "ET Book",
        family: "ETBembo",
        bundled: Some(crate::fonts::Bundle::EtBook),
    },
    system(("Menlo", "Menlo"), ("Consolas", "Consolas")),
];

pub const DEFAULT_SIZE: f32 = 19.0;
pub const MIN_SIZE: f32 = 12.0;
pub const MAX_SIZE: f32 = 38.0;
pub const DEFAULT_HOTKEY: &str = "ctrl+alt+b";

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// A font label from `WRITING_FONTS` (or whatever the config says).
    pub writing_font: String,
    pub ui_font: String,
    /// Whether the config sets `font-family-writing` / `font-family-ui`:
    /// when it doesn't, the theme's fonts are used.
    pub writing_font_set: bool,
    pub ui_font_set: bool,
    /// The theme's suggested fonts (from `crate::theme`, not the config).
    pub theme_writing: Option<FontChoice>,
    pub theme_ui: Option<FontChoice>,
    pub font_size: f32,
    /// How much larger than designed the interface's text is (HIG 01:A17):
    /// `ui-text-size`.
    pub ui_scale: crate::type_scale::UiScale,
    /// `theme`: `system`, `light`, `dark`, or a theme's name.
    pub theme: String,
    /// `theme-dark`: the theme while macOS is dark.
    pub theme_dark: Option<String>,
    /// `color-accent`: the accent over the theme's (read-only here: set in
    /// the config file). `None`: each theme's choice.
    pub accent: Option<blyg_core::config::theme::AccentChoice>,
    pub layout: LayoutPref,
    pub hotkey: String,
    // --- scratch notes --- (read-only here: set in the config file)
    pub capture_default: CaptureDefault,
    pub new_note: NewNote,
    /// What ⌘N starts (`Config::new_post`): scratch unless `new-note = draft`.
    pub new_post: NewNote,
    // --- buttons ---
    /// `show-buttons`: the title-bar toolbar and quick capture's button row.
    pub show_buttons: bool,
    // --- auto-update --- (read-only here: set in the config file)
    pub auto_update: AutoUpdate,
    // --- spellcheck --- (read-only here: Edit › Spelling writes the file)
    pub spellcheck: bool,
    /// `bracket-picker`: which typed brackets open the `[[` / `![[` picker
    /// (read-only here: set in the config file).
    pub bracket_picker: crate::composer::picker::BracketPicker,
    // --- browser --- (read-only here: set in the config file)
    pub open_links: crate::app::browser::OpenLinks,
    pub content_blocking: bool,
    // --- lang --- (read-only here: set in the config file)
    /// `lang`: the `lang` of the preview and reader pages (default `en`).
    pub lang: String,
    // --- reader view / changelog ---
    /// `open-posts-on-site`: an opened post shows its own page, as its
    /// author styled it, instead of Burrow's reader (off by default).
    pub author_site: bool,
    // --- end reader view / changelog ---
}

// --- lang ---
static PAGE_LANG: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// The `lang` setting, for the pages the WebViews show (`en` until the
/// config is read). Kept beside the prefs, like the reader theme, so the
/// page builders need no prefs of their own.
pub fn page_lang() -> String {
    let l = PAGE_LANG.read().map(|l| l.clone()).unwrap_or_default();
    if l.is_empty() { "en".into() } else { l }
}

/// `lang` as the config gives it: trimmed, `en` when unset or empty.
fn lang_of(v: Option<&str>) -> String {
    v.map(str::trim)
        .filter(|l| !l.is_empty())
        .unwrap_or("en")
        .to_string()
}
// --- end lang ---

/// The interface's text size: the config's, unless a debug build has
/// `BLYGGER_UI_SCALE` (percent), to look at another.
fn ui_scale(c: &Config) -> crate::type_scale::UiScale {
    let asked = crate::dev_flags::get().ui_scale;
    let asked = asked.filter(|_| cfg!(debug_assertions));
    crate::type_scale::UiScale::from_percent(asked.unwrap_or_else(|| c.ui_text_size()))
}

impl Default for Prefs {
    fn default() -> Self {
        Self::from_config(&Config::default())
    }
}

impl Prefs {
    /// `BLYGGER_THEME=<name>`: a dev/screenshot override (any theme name,
    /// and it beats `theme-dark`), not persisted unless a setting is changed.
    pub fn apply_theme_override(&mut self) {
        if let Some(t) = &crate::dev_flags::get().theme {
            let t = t.trim().to_ascii_lowercase();
            if blyg_core::config::theme::valid_name(&t) {
                self.theme = t;
                self.theme_dark = None;
            }
        }
    }

    /// Take the theme's suggested fonts (used where the config sets none).
    pub fn adopt_theme_fonts(&mut self, theme: &crate::theme::Theme) {
        self.theme_writing = theme.font_writing;
        self.theme_ui = theme.font_ui;
    }

    pub fn from_config(c: &Config) -> Self {
        // --- lang ---
        let lang = lang_of(c.get("lang"));
        if let Ok(mut l) = PAGE_LANG.write() {
            l.clone_from(&lang);
        }
        Self {
            lang, // --- lang ---
            writing_font: c.font_family_writing().to_string(),
            ui_font: c.font_family_ui().to_string(),
            writing_font_set: c.is_set("font-family-writing"),
            ui_font_set: c.is_set("font-family-ui"),
            theme_writing: None,
            theme_ui: None,
            font_size: clamp_size(c.font_size()),
            ui_scale: ui_scale(c),
            theme: c.theme().to_string(),
            theme_dark: c.theme_dark().map(str::to_string),
            accent: c.color_accent(),
            layout: c.layout().into(),
            hotkey: c.capture_hotkey().to_string(),
            capture_default: c.capture_default(),
            new_note: c.new_note(),
            new_post: c.new_post(),
            show_buttons: c.show_buttons(), // --- buttons ---
            auto_update: AutoUpdate::from_value(c.get("auto-update")), // --- auto-update ---
            spellcheck: c.spellcheck(),     // --- spellcheck ---
            bracket_picker: crate::composer::picker::BracketPicker::from_value(
                c.get("bracket-picker"),
            ),
            // --- browser ---
            open_links: crate::app::browser::OpenLinks::from_value(c.get("open-links")),
            content_blocking: c.get("content-blocking") != Some("false"),
            // --- reader view / changelog ---
            author_site: c.get("open-posts-on-site") == Some("true"),
            // --- end reader view / changelog ---
        }
    }

    /// The config keys to rewrite to get from `old` to `self`.
    pub fn changes_from(&self, old: &Prefs) -> Vec<(&'static str, Change)> {
        let mut out = Vec::new();
        if self.writing_font != old.writing_font || (self.writing_font_set && !old.writing_font_set)
        {
            out.push((
                "font-family-writing",
                Change::Set(self.writing_font.clone()),
            ));
        }
        if self.ui_font != old.ui_font || (self.ui_font_set && !old.ui_font_set) {
            out.push(("font-family-ui", Change::Set(self.ui_font.clone())));
        }
        if self.font_size != old.font_size {
            out.push((
                "font-size",
                Change::Set(blyg_core::config::parse::fmt_num(self.font_size)),
            ));
        }
        if self.ui_scale != old.ui_scale {
            out.push((
                "ui-text-size",
                Change::Set(self.ui_scale.percent().to_string()),
            ));
        }
        if self.theme != old.theme {
            out.push(("theme", Change::Set(self.theme.clone())));
        }
        // Settings' dark slot: a theme, or "Same as light" (no line).
        if self.theme_dark != old.theme_dark {
            out.push((
                "theme-dark",
                match &self.theme_dark {
                    Some(d) => Change::Set(d.clone()),
                    None => Change::Remove,
                },
            ));
        }
        if self.layout != old.layout {
            out.push(("layout", Change::Set(self.layout.value().into())));
        }
        if self.hotkey != old.hotkey {
            out.push((
                "capture-hotkey",
                Change::Set(self.hotkey.trim().to_ascii_lowercase()),
            ));
        }
        // --- buttons ---
        if self.show_buttons != old.show_buttons {
            out.push(("show-buttons", Change::Set(self.show_buttons.to_string())));
        }
        // --- reader view / changelog ---
        if self.author_site != old.author_site {
            out.push((
                "open-posts-on-site",
                Change::Set(self.author_site.to_string()),
            ));
        }
        // --- end reader view / changelog ---
        out
    }

    /// The writing font: the config's, else the theme's, else Literata.
    pub fn writing(&self) -> FontChoice {
        match self.theme_writing {
            Some(f) if !self.writing_font_set => f,
            _ => find(WRITING_FONTS, &self.writing_font).unwrap_or(WRITING_FONTS[0]),
        }
    }

    /// The interface font: the config's, else the theme's, else Inter.
    pub fn ui(&self) -> FontChoice {
        match self.theme_ui {
            Some(f) if !self.ui_font_set => f,
            _ => find(UI_FONTS, &self.ui_font).unwrap_or(UI_FONTS[0]),
        }
    }

    pub fn bigger(&mut self) {
        self.font_size = clamp_size(self.font_size + 1.0);
    }
    pub fn smaller(&mut self) {
        self.font_size = clamp_size(self.font_size - 1.0);
    }
    pub fn reset_size(&mut self) {
        self.font_size = DEFAULT_SIZE;
    }

    /// List font size tracks the writing size the way the mock does (15 at 19).
    pub fn list_size(&self) -> f32 {
        (self.font_size * 15.0 / 19.0).round().clamp(11.0, 22.0)
    }
}

/// The macOS system fonts `system` swaps on Windows, by their macOS label or
/// family, and what Windows uses instead: so a theme or a config file that
/// names "Menlo" gets Consolas there.
const WINDOWS_SUBSTITUTES: &[(&str, &str)] = &[
    ("New York", "Georgia"),
    ("Charter", "Cambria"),
    ("SF Pro", "Segoe UI"),
    (".SystemUIFont", "Segoe UI"),
    ("Menlo", "Consolas"),
];

/// A font by label or family name, ignoring case. On Windows a macOS system
/// font's name finds its substitute.
pub fn find(list: &[FontChoice], name: &str) -> Option<FontChoice> {
    let mut n = name.trim();
    if cfg!(target_os = "windows")
        && let Some((_, win)) = WINDOWS_SUBSTITUTES
            .iter()
            .find(|(mac, _)| mac.eq_ignore_ascii_case(n))
    {
        n = win;
    }
    list.iter()
        .find(|f| f.label.eq_ignore_ascii_case(n) || f.family.eq_ignore_ascii_case(n))
        .copied()
}

fn clamp_size(s: f32) -> f32 {
    if s.is_finite() {
        s.clamp(MIN_SIZE, MAX_SIZE)
    } else {
        DEFAULT_SIZE
    }
}

/// Validate a hotkey string (`ctrl+alt+b`, `cmd+shift+space`, …).
pub fn parse_hotkey(s: &str) -> Option<global_hotkey::hotkey::HotKey> {
    s.trim().parse().ok()
}

/// Pretty form for display: `Ctrl+Alt+B` on Windows.
#[cfg(target_os = "windows")]
pub fn hotkey_glyphs(s: &str) -> String {
    crate::keymap::windows_label(s)
}

/// Pretty form for display: `⌃⌥B`.
#[cfg(not(target_os = "windows"))]
pub fn hotkey_glyphs(s: &str) -> String {
    let mut mods = String::new();
    let mut key = String::new();
    for part in s.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods.push('⌃'),
            "alt" | "option" => mods.push('⌥'),
            "shift" => mods.push('⇧'),
            "cmd" | "command" | "super" | "meta" => mods.push('⌘'),
            "space" => key = "Space".into(),
            other => key = other.trim_start_matches("key").to_ascii_uppercase(),
        }
    }
    // Conventional macOS order: ⌃⌥⇧⌘
    let order = ['⌃', '⌥', '⇧', '⌘'];
    let mut sorted: String = order.iter().filter(|c| mods.contains(**c)).collect();
    sorted.push_str(&key);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use blyg_core::ConfigStore;

    #[test]
    fn from_config_and_defaults() {
        let p = Prefs::default();
        assert_eq!(p.writing_font, "Literata");
        assert_eq!(p.ui_font, "Inter");
        assert_eq!(p.font_size, DEFAULT_SIZE);
        assert_eq!(p.theme, "system");
        assert_eq!(p.theme_dark, None);
        assert_eq!(p.layout, LayoutPref::Side);
        assert_eq!(p.hotkey, DEFAULT_HOTKEY);
        assert!(p.show_buttons, "buttons are on by default");
        let s = ConfigStore::in_memory(
            "font-size = 99\ntheme = dark\nlayout = stacked\nfont-family-ui = menlo\n",
        );
        let menlo = if cfg!(target_os = "windows") {
            "Consolas" // no Menlo on Windows: its substitute
        } else {
            "Menlo"
        };
        let p = Prefs::from_config(s.config());
        assert_eq!(p.font_size, MAX_SIZE);
        assert_eq!(p.theme, "dark");
        assert!(p.ui_font_set && !p.writing_font_set);
        assert_eq!(p.layout, LayoutPref::Stacked);
        assert_eq!(p.ui().family, menlo, "fonts match by label, any case");
    }

    #[test]
    fn only_changed_keys_are_written() {
        let mut s = ConfigStore::in_memory("# mine\ntheme = dark\n\n# fonts\nfont-size = 17\n");
        let old = Prefs::from_config(s.config());
        let mut new = old.clone();
        assert!(new.changes_from(&old).is_empty());
        new.bigger();
        new.layout = LayoutPref::Stacked;
        s.set(&new.changes_from(&old)).unwrap();
        assert_eq!(
            s.text().unwrap(),
            "# mine\ntheme = dark\n\n# fonts\nfont-size = 18\nlayout = stacked\n"
        );
        assert_eq!(Prefs::from_config(s.config()), new);
        // --- buttons ---
        let old = new.clone();
        new.show_buttons = false;
        s.set(&new.changes_from(&old)).unwrap();
        assert!(
            s.text()
                .unwrap()
                .ends_with("layout = stacked\nshow-buttons = false\n")
        );
        assert_eq!(Prefs::from_config(s.config()), new);
    }

    /// Settings' dark slot writes `theme-dark`, and "Same as light" removes it.
    #[test]
    fn the_dark_slot_writes_and_removes_theme_dark() {
        let mut s = ConfigStore::in_memory("theme = cutaway\n");
        let old = Prefs::from_config(s.config());
        let mut new = old.clone();
        new.theme_dark = Some("fortress".into());
        s.set(&new.changes_from(&old)).unwrap();
        assert_eq!(
            s.text().unwrap(),
            "theme = cutaway\ntheme-dark = fortress\n"
        );
        let old = new.clone();
        new.theme_dark = None;
        s.set(&new.changes_from(&old)).unwrap();
        assert_eq!(s.text().unwrap(), "theme = cutaway\n");
    }

    // --- lang ---
    #[test]
    fn lang_defaults_to_en() {
        assert_eq!(Prefs::default().lang, "en");
        assert_eq!(lang_of(Some("  ")), "en");
        assert_eq!(lang_of(Some(" pt-BR ")), "pt-BR");
        let s = ConfigStore::in_memory("lang = fr\n");
        assert_eq!(Prefs::from_config(s.config()).lang, "fr");
        // Back to the default, for the other tests' pages (`page_lang`).
        let _ = Prefs::default();
    }
    // --- reader view / changelog ---
    #[test]
    fn author_site_is_off_by_default_and_written_when_changed() {
        assert!(!Prefs::default().author_site);
        let mut s = ConfigStore::in_memory("theme = dark\n");
        let old = Prefs::from_config(s.config());
        let mut new = old.clone();
        new.author_site = true;
        s.set(&new.changes_from(&old)).unwrap();
        assert_eq!(
            s.text().unwrap(),
            "theme = dark\nopen-posts-on-site = true\n"
        );
        assert!(Prefs::from_config(s.config()).author_site);
    }
    // --- end reader view / changelog ---

    // --- auto-update ---
    #[test]
    fn auto_update_defaults_to_install() {
        assert_eq!(Prefs::default().auto_update, AutoUpdate::Install);
        for (text, want) in [
            ("auto-update = notify\n", AutoUpdate::Notify),
            ("auto-update = OFF\n", AutoUpdate::Off),
            ("auto-update = install\n", AutoUpdate::Install),
            ("auto-update = sometimes\n", AutoUpdate::Install),
        ] {
            let s = ConfigStore::in_memory(text);
            assert_eq!(Prefs::from_config(s.config()).auto_update, want, "{text}");
        }
    }

    #[test]
    fn font_lookup_falls_back() {
        let p = Prefs {
            writing_font: "Comic Sans".into(),
            ..Prefs::default()
        };
        assert_eq!(p.writing().label, "Literata");
        let p = Prefs {
            writing_font: "ET Book".into(),
            ..Prefs::default()
        };
        assert_eq!(p.writing().family, "ETBembo");
    }

    #[test]
    fn theme_fonts_apply_unless_the_config_sets_fonts() {
        let themes = crate::theme::builtins();
        let mut p = Prefs::default();
        p.adopt_theme_fonts(&themes.get("portolan"));
        assert_eq!(p.writing().family, "ETBembo");
        assert_eq!(p.ui().family, "ETBembo");
        let s = ConfigStore::in_memory("font-family-writing = Charter\n");
        let mut p = Prefs::from_config(s.config());
        p.adopt_theme_fonts(&themes.get("portolan"));
        // Windows has no Charter: the setting gets its substitute.
        let charter = if cfg!(target_os = "windows") {
            "Cambria"
        } else {
            "Charter"
        };
        assert_eq!(p.writing().family, charter, "the user's setting wins");
        assert_eq!(p.ui().family, "ETBembo");
        // Choosing a font in Settings writes it, even when it's the default.
        let old = Prefs::default();
        let mut new = old.clone();
        new.writing_font_set = true;
        assert_eq!(
            new.changes_from(&old),
            vec![("font-family-writing", Change::Set("Literata".into()))]
        );
    }

    #[test]
    fn theme_names_round_trip() {
        let s = ConfigStore::in_memory("theme = Cutaway\ntheme-dark = fortress\n");
        let p = Prefs::from_config(s.config());
        assert_eq!(p.theme, "cutaway");
        assert_eq!(p.theme_dark.as_deref(), Some("fortress"));
        let mut new = p.clone();
        new.theme = "konkan".into();
        assert_eq!(
            new.changes_from(&p),
            vec![("theme", Change::Set("konkan".into()))]
        );
    }

    #[test]
    fn sizes_clamp() {
        let mut p = Prefs {
            font_size: MAX_SIZE,
            ..Prefs::default()
        };
        p.bigger();
        assert_eq!(p.font_size, MAX_SIZE);
        p.reset_size();
        assert_eq!(p.font_size, DEFAULT_SIZE);
        assert_eq!(p.list_size(), 15.0);
    }

    #[test]
    fn hotkeys() {
        assert!(parse_hotkey(DEFAULT_HOTKEY).is_some());
        assert!(parse_hotkey("ctrl+alt+B").is_some());
        assert!(parse_hotkey("cmd+shift+space").is_some());
        assert!(parse_hotkey("nonsense+").is_none());
        #[cfg(not(target_os = "windows"))]
        {
            assert_eq!(hotkey_glyphs("ctrl+alt+b"), "⌃⌥B");
            assert_eq!(hotkey_glyphs("cmd+alt+ctrl+KeyK"), "⌃⌥⌘K");
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(hotkey_glyphs("ctrl+alt+b"), "Ctrl+Alt+B");
            assert_eq!(hotkey_glyphs("cmd+alt+ctrl+KeyK"), "Ctrl+Alt+Win+K");
        }
    }
}
