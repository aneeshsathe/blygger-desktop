//! The optional toolbar (`show-buttons`, docs/SPEC.md § Buttons).
//!
//! Keyboard-first, not keyboard-only: a quiet row of icons and short labels
//! in the title bar, generated from `keymap::TOOLBAR` and the keymap table
//! (icon, label, key), so buttons, menus and shortcuts can't drift. A click
//! dispatches the row's action, exactly as the key does; every tooltip shows
//! the key; a disabled button says why, using the same view-model rules the
//! keys use (`vm::publish_decision`, `vm::make_draft_blocked`).
//!
//! A child module of `app` so it can read `MainView`. `app.rs` keeps only
//! small hooks marked `// --- buttons ---`. With `show-buttons = false`
//! nothing here draws, and the window is the minimal layout.
//!
//! Layout: the row sits between the traffic lights and the reading-view
//! switcher on the right, in at most three groups (HIG 03:L-B,
//! `keymap::TOOLBAR`): the views; what you do to a post; search, the
//! inspector and the one prominent action, Publish, tinted with the accent
//! ([`PROMINENT`], `theme_ext::prominent`). Each group lies on a ground of
//! its own (`theme_ext::bar_group`), its items 28 pt high; the row itself
//! has none. The centred window title shows only when the row leaves it
//! room, and the row drops its labels to keep it; when even the labels
//! don't fit, the row drops to icons, and the
//! icons it has no room for go into "»" (`title_menu`), at the end of the
//! last group shown, from the end but for Publish, which folds last
//! ([`split_shown`]); last, the view switcher folds into one button.

use blyg_core::config::NewNote;
use blyg_core::{Item, Status};

use super::reading::View as Screen;
use super::studio::ViewMode;
use super::*;
use crate::a11y::A11y;
use crate::keymap::{self, Keybind};
use crate::scenes::Scene;
use crate::theme::Radius;
use crate::theme_ext::{Round as _, Selected};
use crate::type_scale::{TextSize, UiScale, UiText as _, len};

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/icons/",
            $name,
            ".svg"
        ))
    };
}

/// The bundled icons (Lucide, ISC; see packaging/THIRD_PARTY.md).
pub const ICONS: &[(&str, &[u8])] = &[
    ("square-pen", icon!("square-pen")),
    ("file-up", icon!("file-up")),
    ("send", icon!("send")),
    ("panel-left", icon!("panel-left")),
    ("columns-3", icon!("columns-3")),
    ("columns-2", icon!("columns-2")),
    ("rotate-ccw-clock", icon!("rotate-ccw-clock")),
    ("sparkles", icon!("sparkles")),
    ("zap", icon!("zap")),
    ("sticky-note", icon!("sticky-note")),
    ("trash-2", icon!("trash-2")),
    ("archive-x", icon!("archive-x")),
    ("eraser", icon!("eraser")), // --- discard changes ---
    ("search", icon!("search")),
    // A disclosure's (`chevron`).
    ("chevron-right", icon!("chevron-right")),
    ("chevron-down", icon!("chevron-down")),
];

pub fn icon_svg(name: &str) -> Option<&'static [u8]> {
    ICONS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// A disclosure's chevron, `size` points square at 100% text: right while
/// closed, down while open (HIG 03:L-E). It is decorative: the control
/// around it carries the name and the expanded state. Two drawings, not a
/// rotation, so nothing turns, with or without Reduce Motion.
pub fn chevron(open: bool, size: f32, color: Hsla) -> Svg {
    let name = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    svg()
        .data(icon_svg(name).unwrap_or_default())
        .size(len(size))
        .flex_none()
        .text_color(color)
}

/// Where the row starts: clear of the traffic lights, 17 pt after the zoom
/// button (which ends at 79), as macOS 27 places a unified toolbar's first
/// group (spike L0). Windows has no lights, and its Menu button there.
const LEFT: f32 = if cfg!(target_os = "windows") {
    78.
} else {
    96.
};
const LABEL: TextSize = TextSize::Label;
const ICON: f32 = 13.;
/// A quick-capture button's height (`button_element`'s).
const BUTTON_H: f32 = 22.;
/// A toolbar item's height at 100%, the HIG's regular control: 28 pt on a
/// 36 pt group (`theme::BAR_GROUP_PAD` above and below). It grows as its
/// label's line does ([`item_h`]), and the icon with the text.
pub(crate) const ITEM_H: f32 = 28.;

/// An item's height at `scale`.
pub(crate) fn item_h(scale: UiScale) -> f32 {
    crate::type_scale::grown(ITEM_H, LABEL, scale).into()
}
/// An item: padding either side, icon, gap, label. An icon alone is
/// square.
const PAD_LABEL: f32 = 8.;
const PAD_ICON: f32 = (ITEM_H - ICON) / 2.;
const ICON_GAP: f32 = 4.;
/// Between two items of a group.
const BUTTON_GAP: f32 = 2.;
/// Between a group's edge and its items.
const GROUP_PAD: f32 = crate::theme::BAR_GROUP_PAD;
/// Between two groups' grounds.
const GROUP_GAP: f32 = 10.;

/// The toolbar's one prominent action (HIG `toolbars § Actions`): its
/// ground is the accent (`theme_ext::prominent`), its symbol one colour.
pub const PROMINENT: &str = "Publish";

/// Each of `keymap::TOOLBAR`'s groups' accessibility id and name.
pub const GROUP_NAMES: &[(&str, &str)] = &[
    ("toolbar.views", "Views"),
    ("toolbar.post", "Post"),
    ("toolbar.search-publish", "Search and Publish"),
];

/// The buttons that are on or off (`rule`'s `active`): the views, and
/// Versions while its list shows. The rest are push buttons.
pub const TOGGLES: &[&str] = &["ViewWrite", "ViewSplit", "ViewStudio", "ShowVersions"];

/// One button as drawn: what it does, and whether (and why not) it can.
#[derive(Debug, Clone)]
pub struct Button {
    pub action: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    /// What a screen reader calls it ([`spoken_name`]): its label, or
    /// longer where the label alone doesn't say what it does.
    pub name: &'static str,
    /// The action whose key it teaches (its own, but for Search on
    /// Reading, which searches Reading: Find's ⌘F).
    pub key_action: &'static str,
    /// "Publish  ⌘⏎".
    pub tooltip: String,
    /// Why it's disabled; `None` = enabled.
    pub reason: Option<String>,
    /// The current view (Write / Preview / Full editor), or the open panel.
    pub active: bool,
    pub group: usize,
    /// The one action tinted with the accent ([`PROMINENT`]).
    pub prominent: bool,
    new_action: fn() -> Box<dyn Action>,
}

impl Button {
    pub fn enabled(&self) -> bool {
        self.reason.is_none()
    }
}

/// Everything the buttons' rules read, so they can be tested without a window.
pub struct Facts<'a> {
    pub current: Option<&'a Item>,
    pub view: ViewMode,
    pub screen: Screen,
    /// Reading screen: a post is open (⌘Y toggles its version list).
    pub reading_opened: bool,
    /// Your own post's version list is showing.
    pub versions_open: bool,
    /// Some AI provider is enabled (or a test provider is set).
    pub ai_enabled: bool,
    pub publishing: bool,
    /// A sheet (publish, settings, connect, …) is up.
    pub sheet_open: bool,
    pub new_note: NewNote,
    /// --- discard changes --- The sync status says offline.
    pub offline: bool,
    /// --- discard changes --- A restore (or discard) of the current post
    /// is on its way.
    pub restoring: bool,
    /// --- private items --- the blyg publishes privately by default
    /// (`Settings::default_visibility`, read from the cached settings): the
    /// Publish button says "Add version" instead.
    pub default_private: bool,
}

pub const NEED_POSTS: crate::platform_text::Text =
    crate::platform_text::ui_text("Back to Posts first (⌘L)");
pub const NEED_POST: &str = "Select a post first";
pub const CLOSE_SHEET: &str = "Close the sheet first (esc)";
pub const TOO_LONG: crate::platform_text::Text =
    crate::platform_text::ui_text("Too long for a fragment. ⌃⌘T makes it a thread");
pub const NEED_AI: &str = "Enable AI in Settings › AI accounts";
pub const NOT_SCRATCH: &str = "Make draft turns a scratch note into one";
pub const ALREADY_WITHDRAWN: &str = "Already withdrawn";

/// Whether `action`'s button shows at all. Delete and Withdraw share a slot
/// (docs/SPEC.md rule 5): a published post shows Withdraw, never Delete.
/// Discard shows only with changes to discard.
pub fn visible(action: &str, f: &Facts) -> bool {
    let published = f
        .current
        .is_some_and(|i| vm::discard(i) != vm::Discard::Delete);
    match action {
        "DeleteDraft" => !published,
        "Withdraw" => published,
        // --- discard changes --- shown when there are changes to discard,
        // as studio 0.78 shows "discard changes" beside "save draft" (its
        // `discardOffer`: a published post with unpublished edits); a
        // draft's "discard draft" is Delete's slot. While a discard runs it
        // stays, saying so; offline it stays, saying why it waits.
        "DiscardChanges" => f
            .current
            .is_some_and(|i| f.restoring || vm::discard_changes(i, false).is_ok()),
        _ => true,
    }
}

/// Why `action`'s button is disabled (`None`: it's enabled), and whether it
/// shows as active.
pub fn rule(action: &str, f: &Facts) -> (Option<String>, bool) {
    let posts = f.screen == Screen::Posts;
    let gate = |r: Option<String>| -> Option<String> {
        if f.sheet_open {
            Some(CLOSE_SHEET.into())
        } else if !posts {
            Some(NEED_POSTS.get().into())
        } else {
            r
        }
    };
    let need_item = |then: &dyn Fn(&Item) -> Option<String>| match f.current {
        None => Some(NEED_POST.to_string()),
        Some(i) => then(i),
    };
    match action {
        "ShowCapture" => (None, false),
        // Search works on every screen (Reading's own search there, the
        // omnibar elsewhere), but not under a sheet.
        "FocusSearch" => (f.sheet_open.then(|| CLOSE_SHEET.to_string()), false),
        "NewDraft" => (gate(None), false),
        "MakeDraft" => (
            gate(need_item(&|i| match vm::make_draft_blocked(i) {
                // Not a scratch note: say what it is, then what the button is for.
                Some(why) if i.status != Status::Scratch => Some(format!("{why}: {NOT_SCRATCH}")),
                other => other.map(str::to_string),
            })),
            false,
        ),
        "Publish" => (
            gate(need_item(&|i| {
                if f.publishing {
                    return Some("Publishing…".into());
                }
                match vm::publish_decision(i) {
                    PublishDecision::Shake => Some(TOO_LONG.get().into()),
                    PublishDecision::Empty => Some("Nothing to publish yet".into()),
                    PublishDecision::AlreadyPublished(v) => {
                        Some(format!("Already published as v{v}, with no edits since"))
                    }
                    PublishDecision::Sheet { .. } => None,
                }
            })),
            false,
        ),
        "ViewWrite" => (gate(None), posts && f.view == ViewMode::Write),
        "ViewSplit" => (gate(None), posts && f.view == ViewMode::Split),
        "ViewStudio" => (
            gate(None),
            posts && matches!(f.view, ViewMode::Studio | ViewMode::Focus),
        ),
        "ShowVersions" => {
            if f.screen == Screen::Reading && !f.sheet_open {
                let r = (!f.reading_opened).then(|| "Open a post first".to_string());
                return (r, false);
            }
            let r = gate(need_item(&|i| {
                (i.version == 0 || i.server_id.is_none())
                    .then(|| "Not published yet, so there's no history".to_string())
            }));
            // The list can close again while it's open.
            if f.versions_open && posts && !f.sheet_open {
                return (None, true);
            }
            (r, false)
        }
        // --- delete & withdraw ---
        "DeleteDraft" => (
            gate(need_item(&|i| {
                (vm::discard(i) != vm::Discard::Delete)
                    .then(|| "Published posts are withdrawn, not deleted".to_string())
            })),
            false,
        ),
        "Withdraw" => (
            gate(need_item(&|i| match vm::discard(i) {
                vm::Discard::Withdraw => None,
                vm::Discard::AlreadyWithdrawn => Some(ALREADY_WITHDRAWN.into()),
                vm::Discard::Delete => Some("Not published: a draft is discarded instead".into()),
            })),
            false,
        ),
        // --- discard changes ---
        "DiscardChanges" => (
            gate(need_item(&|i| {
                if f.restoring {
                    return Some("Discarding…".into());
                }
                vm::discard_changes(i, f.offline).err().map(str::to_string)
            })),
            false,
        ),
        "AiGenerate" => (
            gate(if !f.ai_enabled {
                Some(NEED_AI.into())
            } else {
                need_item(&|_| None)
            }),
            false,
        ),
        _ => (None, false),
    }
}

/// --- private items --- The Publish button's label and tooltip name, which
/// the blyg's default visibility and the post in hand decide
/// (`reading::private::publish_button`). Every other button's label is the
/// keymap's.
fn publish_label(f: &Facts) -> Option<&'static str> {
    let i = f.current?;
    Some(crate::app::reading::private::publish_button(
        if f.default_private {
            blyg_core::Visibility::Private
        } else {
            blyg_core::Visibility::Public
        },
        i.status,
        i.version,
    ))
}

/// What a screen reader calls a button: its label, but for the two whose
/// label doesn't say what they do. Search says what it searches (Reading
/// searches its own list; elsewhere it goes to the posts' omnibar), and
/// Capture is Quick capture, as its tooltip and the File menu name it.
pub fn spoken_name(action: &str, label: &'static str, screen: Screen) -> &'static str {
    match (action, screen) {
        ("FocusSearch", Screen::Reading) => SEARCH_READING,
        ("FocusSearch", _) => SEARCH_POSTS,
        ("ShowCapture", _) => "Quick capture",
        _ => label,
    }
}

const SEARCH_READING: &str = "Search reading";
const SEARCH_POSTS: &str = "Search posts";

/// The action whose key a button teaches on `screen`.
fn key_action(action: &'static str, screen: Screen) -> &'static str {
    match (action, screen) {
        ("FocusSearch", Screen::Reading) => "Find",
        _ => action,
    }
}

/// The tooltip's name for a button (New follows `new-note`).
fn tip_label(k: &Keybind, new_note: NewNote) -> &'static str {
    match (k.action, new_note) {
        ("NewDraft", NewNote::Draft) => "New draft",
        ("NewDraft", NewNote::Scratch) => "New scratch note",
        ("MakeDraft", _) => "Make draft",
        ("ViewSplit", _) => "Preview: list + editor + preview",
        ("ViewStudio", _) => "Full editor: editor + preview",
        ("ViewWrite", _) => "Write: list + editor",
        ("AiGenerate", _) => "Generate (AI)",
        ("ShowCapture", _) => "Quick capture",
        ("DeleteDraft", _) => "Discard draft or scratch note…",
        ("Withdraw", _) => "Withdraw…",
        ("DiscardChanges", _) => "Discard unpublished changes…",
        _ => k.button.unwrap_or(k.label),
    }
}

/// The toolbar's buttons, in order, from the keymap table.
pub fn buttons(f: &Facts, capture_hotkey: &str) -> Vec<Button> {
    let mut out = Vec::new();
    for (group, actions) in keymap::TOOLBAR.iter().enumerate() {
        for action in *actions {
            if !visible(action, f) {
                continue;
            }
            let Some(k) = keymap::button_row(action) else {
                continue;
            };
            let (Some(label), Some(icon), Some(new_action)) = (k.button, k.icon, k.new_action)
            else {
                continue;
            };
            let (reason, active) = rule(action, f);
            // --- private items --- Publish is the one button whose label
            // the blyg's settings decide.
            let private_label = (*action == "Publish").then(|| publish_label(f)).flatten();
            let label = private_label.unwrap_or(label);
            let name = spoken_name(action, label, f.screen);
            let key_action = key_action(k.action, f.screen);
            // Search on Reading teaches Reading's own key.
            let other_row = (key_action != k.action)
                .then(|| keymap::button_row(key_action))
                .flatten();
            let tip_row = other_row.as_ref().unwrap_or(&k);
            let tip_name = match (k.action, name) {
                ("FocusSearch", n) => n,
                _ => private_label.unwrap_or_else(|| tip_label(&k, f.new_note)),
            };
            out.push(Button {
                action: k.action,
                icon,
                label,
                name,
                key_action,
                tooltip: keymap::tooltip(tip_name, tip_row, capture_hotkey),
                reason,
                active,
                group,
                prominent: k.action == PROMINENT,
                new_action,
            });
        }
    }
    out
}

/// The `AXIdentifier` (GPUI's `.accessibility_id`, AccessKit's author id;
/// UIA's `AutomationId` on Windows) a toolbar button is to carry:
/// `toolbar.<Action>`, e.g. `toolbar.Publish`. `burrow-verify.sh ax`
/// looks each button up by it (HIG plan 01, O2), so the `a11y::icon_button`
/// work (A1) must set exactly this on each button it draws here.
pub fn ax_id(action: &str) -> String {
    format!("toolbar.{action}")
}

/// `blygger +toolbar` (development, not in `+help`): what the running
/// window's accessibility tree should name, for `burrow-verify.sh ax` (HIG
/// plan 01, O2). One tab-separated row per toolbar button: the action, when
/// it shows (`always`; `one-of`: the Delete/Withdraw slot, one of which
/// shows; `if-shown`: only with changes to discard, as `visible` says), its
/// `ax_id`, and the names it may go by, `|`-separated: its label, every
/// label `publish_button` can give Publish, and its tooltip's names.
pub fn ax_expectations() -> String {
    use blyg_core::Visibility;
    let mut out = String::from("# action\tpresence\tidentifier\tnames\n");
    for action in keymap::TOOLBAR.iter().flat_map(|g| g.iter()) {
        let Some(k) = keymap::button_row(action) else {
            continue;
        };
        let presence = match *action {
            "DeleteDraft" | "Withdraw" => "one-of",
            "DiscardChanges" => "if-shown",
            _ => "always",
        };
        let mut names: Vec<&str> = k.button.into_iter().collect();
        if let Some(label) = k.button {
            for screen in Screen::ALL {
                names.push(spoken_name(action, label, screen));
            }
        }
        if *action == "Publish" {
            for default in [Visibility::Public, Visibility::Private] {
                for status in [
                    Status::Draft,
                    Status::Scratch,
                    Status::Public,
                    Status::Private,
                    Status::Withdrawn,
                ] {
                    for version in [0, 1] {
                        names.push(crate::app::reading::private::publish_button(
                            default, status, version,
                        ));
                    }
                }
            }
        }
        for new_note in [NewNote::Draft, NewNote::Scratch] {
            names.push(tip_label(&k, new_note));
        }
        let mut seen = Vec::new();
        names.retain(|n| {
            !seen.contains(n) && {
                seen.push(*n);
                true
            }
        });
        out.push_str(&format!(
            "{action}\t{presence}\t{}\t{}\n",
            ax_id(action),
            names.join("|")
        ));
    }
    out
}

/// How the row fits the title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Icons and labels; `title`: the centred window title fits too.
    Labels { title: bool },
    /// Icons only (narrow windows).
    Icons { title: bool },
    /// The first `shown` as icons, and the rest in "»" (`title_menu`).
    More { shown: usize },
}

impl Fit {
    pub fn labels(self) -> bool {
        matches!(self, Fit::Labels { .. })
    }
    pub fn title(self) -> bool {
        match self {
            Fit::Labels { title } | Fit::Icons { title } => title,
            Fit::More { .. } => false,
        }
    }
    /// How many of `n` buttons the row shows.
    pub fn shown(self, n: usize) -> usize {
        match self {
            Fit::More { shown } => shown,
            _ => n,
        }
    }
}

/// How much of the window is free on each side of the title in its middle.
fn title_left(window: f32, title: f32) -> f32 {
    (window - title) / 2. - 16.
}

/// Widths in px: the window, the row from the window's left edge with
/// labels and without, the view switcher on the right (with its margin),
/// and the title in the middle, which shows when it is clear of both.
///
/// The title (and the blyg switcher, drawn with it) outranks the labels:
/// icons with the title beat labels without it, so the title, once shown,
/// stays as the window widens.
pub fn fit(window: f32, labels: f32, icons: f32, switcher: f32, title: f32) -> Fit {
    let title_left = title_left(window, title);
    let title_fits = title_left >= switcher;
    let room = window - switcher - 12.;
    if labels <= title_left && title_fits {
        Fit::Labels { title: true }
    } else if icons <= title_left && title_fits {
        Fit::Icons { title: true }
    } else if labels <= room {
        Fit::Labels { title: false }
    } else {
        Fit::Icons { title: false }
    }
}

/// Each button's place in the row, (its left edge from the row's, its
/// width), with labels (`label_widths` = each button's text) or icons only,
/// the icons `icon` wide; then where the last group's ground ends. Each
/// group's ground has [`GROUP_PAD`] inside its edges, and [`GROUP_GAP`]
/// between it and the next.
fn places(buttons: &[Button], label_widths: Option<&[f32]>, icon: f32) -> (Vec<(f32, f32)>, f32) {
    if buttons.is_empty() {
        return (Vec::new(), 0.);
    }
    let mut out = Vec::with_capacity(buttons.len());
    let mut x = GROUP_PAD;
    for (i, b) in buttons.iter().enumerate() {
        if i > 0 {
            x += if buttons[i - 1].group != b.group {
                GROUP_PAD + GROUP_GAP + GROUP_PAD
            } else {
                BUTTON_GAP
            };
        }
        let w = match label_widths {
            Some(lw) => PAD_LABEL * 2. + icon + ICON_GAP + lw[i],
            None => PAD_ICON * 2. + icon,
        };
        out.push((x, w));
        x += w;
    }
    (out, x + GROUP_PAD)
}

/// The row's width.
pub fn row_width(buttons: &[Button], label_widths: Option<&[f32]>, icon: f32) -> f32 {
    places(buttons, label_widths, icon).1
}

/// The `shown` buttons the row keeps, and the rest, for "»", each in the
/// toolbar's order. The one prominent action ([`PROMINENT`]) is the last to
/// fold (HIG `toolbars § Actions`): it is kept while any tool is, with the
/// first `shown − 1` of the others.
pub fn split_shown(buttons: Vec<Button>, shown: usize) -> (Vec<Button>, Vec<Button>) {
    let has = buttons.iter().any(|b| b.prominent);
    let others = shown.saturating_sub(usize::from(has && shown > 0));
    let mut seen = 0;
    buttons.into_iter().partition(|b| {
        if b.prominent {
            return shown > 0;
        }
        seen += 1;
        seen <= others
    })
}

/// How many icons the row has room for beside "»", in `room` from the
/// window's left.
fn beside_more(buttons: &[Button], icon: f32, left: f32, room: f32) -> usize {
    let more = BUTTON_GAP + PAD_ICON * 2. + icon;
    (1..buttons.len())
        .rev()
        .find(|n| {
            let (kept, _) = split_shown(buttons.to_vec(), *n);
            left + row_width(&kept, None, icon) + more <= room
        })
        .unwrap_or(0)
}

/// Where the row starts. On Windows the "Menu" button left of it
/// (`windows_menu`), a word at 12 pt, grows with the text.
fn left(scale: UiScale) -> f32 {
    let menu = if cfg!(target_os = "windows") { 34. } else { 0. };
    LEFT + menu * (scale.get() - 1.)
}

/// A tooltip: the name and key, and on a second line why it's disabled.
pub struct ButtonTip {
    pub text: String,
    pub reason: Option<String>,
    /// --- themes --- the theme's toast colours and chrome font.
    pub bg: Hsla,
    pub ink: Hsla,
    pub font: &'static str,
}

impl Render for ButtonTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(7.))
            .py(px(3.))
            .corner(crate::theme::tip_style().radius)
            .bg(self.bg)
            .text_color(self.ink)
            .font_family(self.font)
            .ui_text(TextSize::Small)
            .shadow_md()
            .child(self.text.clone())
            .when_some(self.reason.clone(), |d, r| {
                d.child(div().opacity(0.8).child(r))
            })
    }
}

/// A button's icon colour on `p`'s ground. An enabled icon is drawn in the
/// ground's ink, not its muted colour: a thin, antialiased stroke reads
/// fainter than its colour (the 0.29 pass measured 1.6–2.8:1 from pixels
/// for muted icons), so it needs a colour well over 3:1 to read at 3:1.
pub fn icon_color(p: &Palette, enabled: bool, _active: bool) -> Hsla {
    if enabled {
        p.ink
    } else {
        p.muted.opacity(0.45)
    }
}

/// How a button is drawn besides its icon and words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    Plain,
    /// On: the view that shows, the open panel.
    Active,
    /// The toolbar's prominent action, on this ground (its palette's ink
    /// is the one colour of its label and symbol).
    Prominent {
        ground: Hsla,
        /// Its ground under the pointer (`theme_ext::prominent_hover`).
        hover: Hsla,
    },
}

/// One quiet button: icon, and a label unless `icons_only`. Shared with the
/// quick-capture row. It styles `el` (an `a11y::` control, which carries
/// the id, role and name); `selector` is its debug selector for tests.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per field it fills; a struct would only rename them"
)]
pub fn button_element(
    el: Stateful<Div>,
    selector: SharedString,
    icon: &'static str,
    label: Option<&'static str>,
    key_hint: Option<String>,
    tooltip: String,
    reason: Option<String>,
    look: Look,
    p: &Palette,
    corner: Radius,
    font: &'static str,
) -> Stateful<Div> {
    let enabled = reason.is_none();
    let active = look == Look::Active;
    // --- themes --- hover: a wash of the ink, which reads on this ground.
    let (ink, muted, sel, hover) = (p.ink, p.muted, p.sel, p.bar_hover());
    let (tip_bg, tip_ink) = p.tip();
    let color = if !enabled {
        muted.opacity(0.45)
    } else if look != Look::Plain {
        ink
    } else {
        muted
    };
    let hovered = match look {
        Look::Plain => hover,
        Look::Active => sel,
        Look::Prominent { hover, .. } => hover,
    };
    let icon_ink = icon_color(p, enabled, active);
    let pad = if label.is_some() { PAD_LABEL } else { PAD_ICON };
    let tip = (tooltip, reason);
    el.debug_selector(move || selector.to_string())
        .h(len(BUTTON_H))
        .px(px(pad))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(ICON_GAP))
        .corner(corner)
        .ui_text(LABEL)
        .text_color(color)
        .when(active, |d| d.selected_over(p, p.bar, sel))
        .map(|d| match look {
            Look::Prominent { ground, .. } => d.bg(ground),
            _ => d,
        })
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.text_color(ink).bg(hovered))
        })
        .when_some(icon_svg(icon), |d, bytes| {
            d.child(
                svg()
                    .data(bytes)
                    .size(len(ICON))
                    .flex_none()
                    .text_color(icon_ink),
            )
        })
        .when_some(label, |d, l| d.child(l))
        .when_some(key_hint, |d, k| {
            d.child(div().text_color(muted.opacity(0.8)).child(k))
        })
        .tooltip(move |_, cx| {
            cx.new(|_| ButtonTip {
                text: tip.0.clone(),
                reason: tip.1.clone(),
                bg: tip_bg,
                ink: tip_ink,
                font,
            })
            .into()
        })
}

impl MainView {
    pub(crate) fn toolbar_facts(&self, cx: &App) -> Facts<'_> {
        let ai_enabled = cx
            .try_global::<crate::ai::AiGlobal>()
            .is_some_and(|g| g.test_provider.is_some())
            || cx
                .try_global::<crate::settings::AppConfig>()
                .is_some_and(|c| !c.store.config().ai_enabled().is_empty());
        Facts {
            current: self.current.as_ref(),
            view: self.studio.view,
            screen: self.reading.view,
            reading_opened: self.reading.opened.is_some(),
            versions_open: self.reading.own.is_some(),
            ai_enabled,
            publishing: self.publishing,
            sheet_open: self.sheet.is_open() || self.reading.sheet.is_some(),
            new_note: self.prefs.new_post,
            offline: matches!(self.sync, blyg_core::SyncStatus::Offline { .. }),
            restoring: self
                .restoring
                .as_ref()
                .is_some_and(|r| self.current.as_ref().is_some_and(|c| &c.local_id == r)),
            // --- private items --- cached, never fetched: the label is read
            // before the author presses the button.
            default_private: self.backend.default_visibility().is_private(),
        }
    }

    /// The toolbar's buttons as they'd be drawn now (tests read this too).
    pub(crate) fn toolbar_buttons(&self, cx: &App) -> Vec<Button> {
        buttons(&self.toolbar_facts(cx), &self.prefs.hotkey)
    }

    /// A click: the row's action, dispatched the way its key is.
    pub(crate) fn toolbar_click(
        &mut self,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(b) = self
            .toolbar_buttons(cx)
            .into_iter()
            .find(|b| b.action == action)
        else {
            return;
        };
        if !b.enabled() {
            return;
        }
        // Search on Reading searches Reading, as its ⌘F does.
        if action == "FocusSearch" && self.reading.view == Screen::Reading {
            self.focus_reading_search(window, cx);
            return;
        }
        // Dispatch from inside the window's tree, where the handlers are.
        if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        window.dispatch_action((b.new_action)(), cx);
    }

    fn text_width(
        &self,
        text: &str,
        size: TextSize,
        weight: FontWeight,
        family: &str,
        window: &Window,
    ) -> f32 {
        let mut f = font(SharedString::from(family.to_string()));
        f.weight = weight;
        let run = TextRun {
            len: text.len(),
            font: f,
            color: self.palette.ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(
            text.to_string().into(),
            size.px(self.prefs.ui_scale),
            &[run],
            None,
        );
        f32::from(line.width)
    }

    /// The four views' width, with their 12 px margin (reading/mod.rs):
    /// Inter at `Label`, 9 px padding a side, 2 px gaps, a 5 px dot + 4 px
    /// gap on some tabs.
    fn tabs_width(&self, window: &Window) -> f32 {
        let tabs = Screen::ALL.iter().map(|v| {
            self.text_width(v.label(), LABEL, FontWeight::NORMAL, "Inter", window) + 18. + 9.
        });
        tabs.sum::<f32>() + 2. * (Screen::ALL.len() as f32 - 1.) + 12.
    }

    /// Whether the view switcher is one button (`title_menu`): beside its
    /// four there isn't room for what the row keeps, which is a tool and
    /// "»", or with no toolbar nothing, only what the window puts there.
    pub(crate) fn views_fold(&self, window: &Window) -> bool {
        let tool = PAD_ICON * 2. + ICON * self.prefs.ui_scale.get();
        let kept = match self.prefs.show_buttons && !self.focus_on() {
            true => GROUP_PAD + tool + BUTTON_GAP + tool + GROUP_PAD,
            false => 0.,
        };
        let room = f32::from(window.viewport_size().width) - self.tabs_width(window) - 12.;
        left(self.prefs.ui_scale) + kept > room
    }

    /// The view switcher's width as it is drawn, with its margin.
    fn switcher_width(&self, window: &Window) -> f32 {
        if !self.views_fold(window) {
            return self.tabs_width(window);
        }
        let now = self.reading.view.label();
        let label = self.text_width(now, LABEL, FontWeight::NORMAL, "Inter", window);
        title_menu::views_width(label, self.prefs.ui_scale.get()) + 12.
    }

    fn title_width(&self, window: &Window, cx: &App) -> f32 {
        let ui: &str = self.prefs.ui().family;
        self.text_width(
            &self.title,
            TextSize::Callout,
            FontWeight::MEDIUM,
            ui,
            window,
        ) + super::switcher::title_extra(self.prefs.ui_scale, cx) // --- blyg switcher ---
    }

    /// Whether the title shows: only where it is clear of the row's other
    /// parts (`toolbar`: `None` while there isn't one).
    pub(crate) fn title_shown(
        &self,
        toolbar: Option<&(Fit, Vec<Button>)>,
        window: &Window,
        cx: &App,
    ) -> bool {
        match toolbar {
            Some((fit, _)) => fit.title(),
            None => {
                let w = f32::from(window.viewport_size().width);
                (w - self.title_width(window, cx)) / 2. >= self.switcher_width(window)
            }
        }
    }

    /// Hook: how the row fits right now (`None`: no toolbar).
    pub(crate) fn toolbar_fit(&self, window: &Window, cx: &App) -> Option<(Fit, Vec<Button>)> {
        if !self.prefs.show_buttons {
            return None;
        }
        let scale = self.prefs.ui_scale;
        let buttons = self.toolbar_buttons(cx);
        let icon = ICON * scale.get();
        let left = left(scale);
        let labels = left + row_width(&buttons, Some(&self.label_widths(&buttons, window)), icon);
        let icons = left + row_width(&buttons, None, icon);
        let switcher = self.switcher_width(window);
        let title = self.title_width(window, cx);
        let w = f32::from(window.viewport_size().width);
        let room = w - switcher - 12.;
        let mut fit = fit(w, labels, icons, switcher, title);
        if !fit.labels() && icons > room {
            let shown = beside_more(&buttons, icon, left, room);
            fit = Fit::More { shown };
        }
        Some((fit, buttons))
    }

    fn label_widths(&self, buttons: &[Button], window: &Window) -> Vec<f32> {
        let ui: &str = self.prefs.ui().family;
        buttons
            .iter()
            .map(|b| self.text_width(b.label, LABEL, FontWeight::NORMAL, ui, window))
            .collect()
    }

    /// Where the fitted row draws each button it shows, then "»" if it is
    /// there: (x from the window's left, width).
    fn toolbar_places(&self, fit: Fit, buttons: &[Button], window: &Window) -> Vec<(f32, f32)> {
        let scale = self.prefs.ui_scale;
        let icon = ICON * scale.get();
        let (shown, _) = split_shown(buttons.to_vec(), fit.shown(buttons.len()));
        let labels = fit.labels().then(|| self.label_widths(&shown, window));
        let (mut at, end) = places(&shown, labels.as_deref(), icon);
        if let Fit::More { shown } = fit {
            // At the end of the last group shown, or on a ground of its own.
            let x = if shown > 0 {
                end - GROUP_PAD + BUTTON_GAP
            } else {
                GROUP_PAD
            };
            at.push((x, PAD_ICON * 2. + icon));
        }
        at.iter().map(|(x, w)| (left(scale) + x, *w)).collect()
    }

    /// --- onboarding --- Where the button labelled `label` is drawn,
    /// (x, y, w, h), by the same widths as `row_width`, or "»" when it is in
    /// there (`None`: buttons are off, or there's no such button now).
    pub(crate) fn toolbar_button_rect(
        &self,
        label: &str,
        window: &Window,
        cx: &App,
    ) -> Option<(f32, f32, f32, f32)> {
        let (fit, buttons) = self.toolbar_fit(window, cx)?;
        if !buttons.iter().any(|b| b.label == label) {
            return None;
        }
        // One the row has no room for is in "»", its last place.
        let (shown, _) = split_shown(buttons.clone(), fit.shown(buttons.len()));
        let places = self.toolbar_places(fit, &buttons, window);
        let n = shown.iter().position(|b| b.label == label);
        let (x, w) = *n.and_then(|n| places.get(n)).or(places.last())?;
        let h = item_h(self.prefs.ui_scale);
        Some((x, (self.titlebar_h() - h) / 2., w, h))
    }

    /// Hook: the toolbar, over the left of the title bar.
    pub(crate) fn render_toolbar(
        &self,
        fitted: Option<(Fit, Vec<Button>)>,
        ui_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (fit, buttons) = fitted?;
        let n = fit.shown(buttons.len());
        let (buttons, hidden) = split_shown(buttons, n);
        let p = self.palette.on_bar(); // --- themes --- on the groups' ground
        let radii = self.theme.radii();
        let font = self.theme.chrome_font(&self.prefs);
        // The prominent action: its ground, and its label's and symbol's
        // one colour, which stand in for the palette's ink.
        let (lit, lit_ink) = crate::theme_ext::prominent(&p);
        let lit_hover = crate::theme_ext::prominent_hover(&p);
        let on_lit = Palette {
            ink: lit_ink,
            muted: lit_ink,
            bar: lit,
            ..p
        };
        let mut groups: Vec<(usize, Vec<AnyElement>)> = Vec::new();
        let more_group = hidden.first().map(|b| b.group);
        for b in buttons {
            let action = b.action;
            let group = b.group;
            // Tinted only while it can be used: a disabled Publish looks
            // like any disabled item.
            let lit_now = b.prominent && b.enabled();
            let (colours, look) = if lit_now {
                (
                    &on_lit,
                    Look::Prominent {
                        ground: lit,
                        hover: lit_hover,
                    },
                )
            } else if b.active {
                (&p, Look::Active)
            } else {
                (&p, Look::Plain)
            };
            // Named even when only the icon shows; a disabled button is
            // marked disabled and says why.
            // A view's button is a toggle, on while that view shows.
            let el = crate::a11y::action_button(format!("toolbar.{action}"), b.name, b.key_action)
                .when(TOGGLES.contains(&action), |d| {
                    d.aria_toggled(if b.active {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                })
                .ax_disabled(!b.enabled())
                .when_some(b.reason.clone(), |d, why| d.aria_description(why))
                .map(|d| {
                    button_element(
                        d,
                        format!("tb-{action}").into(),
                        b.icon,
                        fit.labels().then_some(b.label),
                        None,
                        b.tooltip.clone(),
                        b.reason.clone(),
                        look,
                        colours,
                        radii.bar_item,
                        font,
                    )
                })
                .h(px(item_h(self.prefs.ui_scale)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.toolbar_click(action, window, cx);
                }))
                .into_any_element();
            match groups.last_mut() {
                Some((g, items)) if *g == group => items.push(el),
                _ => groups.push((group, vec![el])),
            }
        }
        if let Some(g) = more_group {
            let more = self.render_more_tools(hidden, cx);
            match groups.last_mut() {
                Some((_, items)) => items.push(more),
                None => groups.push((g, vec![more])),
            }
        }
        // --- onboarding --- the tour's ring goes round the groups' grounds:
        // each notes its own as it is laid out, and the row's marker, drawn
        // after them, marks all of them (0.39: round the row it stopped at
        // Publish's edge, short of the last ground).
        let grounds: crate::app::onboarding::Mark = Default::default();
        let mark = self.tour_mark(&self.onboarding.toolbar_at, cx);
        let all = grounds.clone();
        let marker = canvas(
            move |b, _, cx| mark(all.get().unwrap_or(b), cx),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let row = crate::a11y::toolbar("toolbar.row", "Toolbar")
            .debug_selector(|| "toolbar".into())
            .absolute()
            .top_0()
            .left(px(left(self.prefs.ui_scale)))
            .h(px(self.titlebar_h()))
            .flex()
            .items_center()
            .gap(px(GROUP_GAP))
            .font_family(ui_font.clone())
            .children(groups.into_iter().map(|(g, items)| {
                // Named, so a screen reader says which group a button is in.
                let (id, name) = GROUP_NAMES
                    .get(g)
                    .copied()
                    .unwrap_or(("toolbar.group", "Tools"));
                let ground = crate::a11y::group(id, name)
                    .debug_selector(move || format!("tb-group-{g}"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(BUTTON_GAP))
                    .p(px(GROUP_PAD))
                    .children(items)
                    .child(ground_marker(&grounds));
                crate::theme_ext::bar_group(ground, &self.theme)
            }))
            .child(marker);
        Some(row.into_any_element())
    }

    /// Hook: Settings › Buttons, a row in the Appearance area.
    pub(crate) fn render_buttons_setting(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette;
        let theme = &*self.theme;
        // A choice of two: each chip is a radio, on when chosen.
        let chip = |id: &'static str, label: &'static str, on: bool| {
            crate::a11y::radio(ElementId::Name(format!("settings.{id}").into()), label, on)
                .debug_selector(move || id.into())
                .px(px(10.))
                .py(px(3.))
                .map(|d| crate::theme_ext::chip(d, theme, on))
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent).bg(p.hover()))
                .child(label)
        };
        let on = self.prefs.show_buttons;
        crate::app::settings_page::row(
            self.prefs.ui_scale,
            &p,
            "BUTTONS",
            crate::app::settings_page::radios("settings.buttons", "Toolbar buttons")
                .child(
                    chip("show-buttons-on", "Show toolbar buttons", on).on_click(
                        cx.listener(|this, _, window, cx| this.set_show_buttons(true, window, cx)),
                    ),
                )
                .child(chip("show-buttons-off", "Keyboard only", !on).on_click(
                    cx.listener(|this, _, window, cx| this.set_show_buttons(false, window, cx)),
                )),
        )
        .into_any_element()
    }

    /// Settings' toggle: `show-buttons`, written to the config file.
    pub(crate) fn set_show_buttons(
        &mut self,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.prefs.show_buttons == on {
            return;
        }
        self.prefs.show_buttons = on;
        self.apply_prefs(window, cx);
    }

    /// `BLYGGER_DEMO=tb-…` (fake mode, screenshots): `tb-settings`, `tb-main` (a draft
    /// open), `tb-long` (an over-limit fragment, Publish's tooltip up),
    /// `tb-capture` (the quick-capture panel's row), `tb-delete` / `tb-withdraw`
    /// (the confirmation sheets). `BLYGGER_SNAPSHOT_WIDTH`
    /// resizes the window first; `BLYGGER_DEMO_HOVER=<action>` points at a
    /// button (an in-app event, not an OS one) so its tooltip shows.
    pub(crate) fn toolbar_demo(
        &mut self,
        scenario: Scene,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if n == 0
            && let Some(w) = crate::dev_flags::get().snapshot.width
        {
            let h = window.viewport_size().height;
            window.resize(size(px(w), h));
        }
        match (scenario, n) {
            (Scene::TbLong, 0) => {
                self.open(&LocalId("01J9QK3".into()), window, cx);
                let extra = " The log keeps the weather so the keeper doesn't have to.".repeat(18);
                self.editor.update(cx, |s, cx| s.insert(extra, window, cx));
                self.after_edit(cx);
            }
            (Scene::TbSettings, 0) => self.open_settings(&OpenSettings, window, cx),
            // --- delete & withdraw --- the confirmation sheets (discard.rs)
            (Scene::TbDelete | Scene::TbWithdraw | Scene::TbDiscard, 0) => {
                self.discard_demo(scenario, window, cx)
            }
            // --- 0.33.0 --- the Aa row open over a draft using its marks,
            // and a hand-written scope typed in front of a generated one.
            (Scene::TbFormatRow, 0) => {
                self.open(&LocalId("01J9QK3".into()), window, cx);
                if !self.format_row_open() {
                    self.toggle_format_row(cx);
                }
                let marks = "\n\nLow water at 06:12, x^2^ and H~2~O, ==high water at noon==.\n\n\
                             - [ ] check the gauge\n- [x] log the wind";
                self.editor.update(cx, |s, cx| s.insert(marks, window, cx));
                self.after_edit(cx);
            }
            (Scene::TbTkWarning, 0) => {
                // A draft whose one scope has the model's words, as opened.
                let id = LocalId("01J9QK3".into());
                let text = "[TK]summarise the tide log[=]The tide turned twice.[/TK]";
                let _ = self.backend.save(&id, text);
                self.current = None;
                self.open(&id, window, cx);
            }
            (Scene::TbTkWarning, 1) => {
                let text = "[TK]an opening, by hand[=]I kept the log.[/TK]\n\n\
                            [TK]summarise the tide log[=]The tide turned twice.[/TK]";
                self.editor
                    .update(cx, |s, cx| s.set_value(text, window, cx));
                self.after_edit(cx);
            }
            (Scene::TbCapture, 0) => crate::capture::toggle(cx),
            (Scene::TbCapture, 1) => crate::capture::demo_fill(
                "An idea on the stairs: tide tables as a writing prompt.",
                cx,
            ),
            (Scene::TbCapture, 2) => {
                if let Some(path) = &crate::dev_flags::get().snapshot.path {
                    crate::capture::demo_snapshot(path, cx);
                }
                return;
            }
            _ => {}
        }
        if n == 2 {
            if let Some(action) = &crate::dev_flags::get().demo.hover {
                self.demo_hover(action, window, cx);
            }
            super::reading::demo::snapshot_later(window, cx);
        }
    }

    /// Move the pointer over a toolbar button, inside the app.
    fn demo_hover(&mut self, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((fit, buttons)) = self.toolbar_fit(window, cx) else {
            return;
        };
        let places = self.toolbar_places(fit, &buttons, window);
        for (b, (x, w)) in buttons.iter().zip(places) {
            if b.action == action {
                let position = point(px(x + w / 2.), px(self.titlebar_h() / 2.));
                // Draw first: an offscreen window may still show an old frame,
                // whose buttons (and tooltips) the pointer would hit.
                cx.spawn_in(window, async move |_, cx| {
                    let _ = cx.update(|window, cx| {
                        window.draw(cx).clear(cx);
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position,
                                pressed_button: None,
                                modifiers: Modifiers::default(),
                            }),
                            cx,
                        );
                    });
                })
                .detach();
                return;
            }
        }
    }
}

/// Where a group's ground is, added to `grounds` as it is laid out (the
/// tour's ring goes round them all).
fn ground_marker(grounds: &crate::app::onboarding::Mark) -> impl IntoElement {
    let grounds = grounds.clone();
    canvas(
        move |b, _, _| grounds.set(Some(grounds.get().map_or(b, |all| all.union(&b)))),
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

#[path = "title_menu.rs"]
pub(crate) mod title_menu;

#[cfg(test)]
#[path = "toolbar_tests.rs"]
pub(crate) mod tests;
