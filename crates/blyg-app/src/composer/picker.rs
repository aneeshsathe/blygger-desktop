//! The `[[` (link) / `![[` (quote) picker (studio 0.29), the parts both
//! of its forms share: when typing opens it, the query typed after the
//! brackets, what a pick inserts, the remembered filters, and the filter
//! chips and result rows.
//!
//! Where the query is typed is the blyg's `picker_typing` setting: in the
//! editor after the brackets (`auto` on a Mac, and `editor`), where the
//! picker is a popup under the caret run by `Assist`; or in the picker's
//! own box (`panel`), the sheet in `reading/quote_picker.rs`, which ⌘K
//! always opens. The search is local: `Backend::pick_search`.

use std::rc::Rc;

use blyg_core::{
    Kind, PickQuery, PickSort, PickSource, Pickable, SubId, Subscription, SubscriptionKind,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::text::{in_code_fence, in_inline_code};
use crate::a11y::A11y as _;
use crate::theme::{Palette, Radii};
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _};

/// What the picker inserts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    /// `[[id | label]]`, inline: a link that declares nothing on the wire.
    Link,
    /// `![[id | note]]` on its own line: a transclusion (threads only).
    Quote,
}

impl PickKind {
    pub fn open(self) -> &'static str {
        match self {
            PickKind::Link => "[[",
            PickKind::Quote => "![[",
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            PickKind::Link => "Link to a post",
            PickKind::Quote => "Quote in this thread",
        }
    }

    pub fn enter_hint(self) -> &'static str {
        match self {
            PickKind::Link => "inserts [[… | label]]",
            PickKind::Quote => "inserts ![[… | note]] on its own line",
        }
    }
}

/// `bracket-picker`: which typed brackets open the picker. ⌘K always
/// opens it; this only decides whether plain typing can (issue #53: a run
/// of brackets in prose, `[TK]…[[…`, shouldn't pop anything up).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BracketPicker {
    /// `[[` anywhere outside code (a link) and a line-leading `![[` (a quote).
    On,
    /// Only a line-leading `![[`; `[[` is plain text. The default since
    /// 0.21.0 (#53), so brackets in prose and TK scopes never pop anything up.
    #[default]
    Quotes,
    /// Neither: typed brackets are always plain text.
    Off,
}

impl BracketPicker {
    pub fn from_value(v: Option<&str>) -> Self {
        match v {
            Some("on") => BracketPicker::On,
            Some("off") => BracketPicker::Off,
            _ => BracketPicker::Quotes,
        }
    }

    /// Whether typing this kind's brackets may open the picker.
    pub fn allows(self, kind: PickKind) -> bool {
        match self {
            BracketPicker::On => true,
            BracketPicker::Quotes => kind == PickKind::Quote,
            BracketPicker::Off => false,
        }
    }
}

/// The filters, remembered while the app runs (upstream keeps them per
/// device): one for every editor and both forms of the picker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub source: PickSource,
    pub sort: PickSort,
    /// Only this subscription's posts (with `Imported`).
    pub sub: Option<SubId>,
}

impl Global for Filters {}

impl Filters {
    /// The filters in effect: this run's, else a fresh set with the order
    /// last chosen on this device (`state.json`'s `pick_sort`).
    pub fn get(cx: &App) -> Filters {
        cx.try_global::<Filters>()
            .cloned()
            .unwrap_or_else(|| Filters {
                sort: remembered_sort(crate::app::command_palette::data_dir(cx).as_deref()),
                ..Filters::default()
            })
    }

    /// Use `self` from now on; a changed order is remembered across
    /// restarts.
    pub fn set(self, cx: &mut App) {
        if Filters::get(cx).sort != self.sort {
            remember_sort(
                crate::app::command_palette::data_dir(cx).as_deref(),
                self.sort,
            );
        }
        cx.set_global(self);
    }

    pub fn query(&self, text: &str, exclude: Option<String>) -> PickQuery {
        PickQuery {
            text: text.to_string(),
            source: self.source,
            sub: self
                .sub
                .clone()
                .filter(|_| self.source == PickSource::Imported),
            sort: self.sort,
            exclude,
            limit: 0,
        }
    }
}

/// --- picker sort --- The order last chosen on this device (newest when
/// none was, or there's no data dir).
pub(crate) fn remembered_sort(data_dir: Option<&std::path::Path>) -> PickSort {
    data_dir
        .map(blyg_core::state::AppState::load)
        .and_then(|s| s.pick_sort)
        .unwrap_or_default()
}

/// --- picker sort --- Remember `sort` on this device (best effort: an
/// order that comes back as newest is no loss).
pub(crate) fn remember_sort(data_dir: Option<&std::path::Path>, sort: PickSort) {
    if let Some(d) = data_dir {
        let _ = blyg_core::state::AppState::update(d, |s| s.pick_sort = Some(sort));
    }
}

/// If `old -> new` typed one `[` at `cursor` that makes a `[[` (not `![[`,
/// not `[[[`), outside code, the byte offset of that `[[` in `new`. A
/// paste never opens it.
pub fn link_trigger(old: &str, new: &str, cursor: usize) -> Option<usize> {
    if new.len() != old.len() + 1 || cursor < 2 || cursor > new.len() {
        return None;
    }
    if !new.is_char_boundary(cursor) || !new[..cursor].ends_with("[[") {
        return None;
    }
    if new[..cursor - 1] != old[..cursor - 1] || new[cursor..] != old[cursor - 1..] {
        return None;
    }
    let at = cursor - 2;
    if new[..at].ends_with('!') || new[..at].ends_with('[') || written(new, cursor) {
        return None;
    }
    let line_start = new[..at].rfind('\n').map_or(0, |i| i + 1);
    if in_code_fence(&new[..line_start]) || in_inline_code(&new[line_start..at]) {
        return None;
    }
    Some(at)
}

/// Whether the brackets the caret (just after them, or in their query) is in
/// are already written, so being edited rather than typed: a `]]` closes
/// them later on the line, before any new `[[` (studio 0.66, #157,
/// palette.ts `written`). Retyping a bracket of a finished `[[id | label]]`
/// then opens no picker. Clicking or moving into one types nothing, so it
/// never did here.
pub fn written(text: &str, caret: usize) -> bool {
    let line = text
        .get(caret..)
        .and_then(|rest| rest.split('\n').next())
        .unwrap_or("");
    line.find("]]")
        .is_some_and(|close| line.find("[[").is_none_or(|reopen| close < reopen))
}

/// The query typed after the brackets that start at `at`, while the caret
/// is still there: on the same line, with no `]` yet, and not past a
/// label's `|` (studio 0.66, #157: there the author writes words, not a
/// search). A `+` right after the brackets is tangling's `[[+ …]]` /
/// `![[+ …]]` (studio 0.63), not a search: the picker closes.
pub fn query(text: &str, at: usize, kind: PickKind, cursor: usize) -> Option<&str> {
    let open = kind.open();
    if text.get(at..at + open.len()) != Some(open) {
        return None;
    }
    let start = at + open.len();
    if cursor < start || cursor > text.len() {
        return None;
    }
    let q = text.get(start..cursor)?;
    (!q.starts_with('+') && !q.contains(['\n', ']', '[', '|']) && q.chars().count() <= 80)
        .then_some(q)
}

/// Replace the typed brackets and query (`at..cursor`, plus a `]]` the
/// editor may already hold after it) with the pick. A link goes inline; a
/// quote takes its line. With a label (studio 0.47, #70) the pick is
/// written long, `[[id | label]]` / `![[id | label]]`: the picker passes
/// the text the link would show anyway, so nothing changes until it's
/// edited. Returns the new text and the caret.
pub fn insert(
    text: &str,
    at: usize,
    cursor: usize,
    kind: PickKind,
    id: &str,
    label: Option<&str>,
) -> (String, usize) {
    let at = at.min(text.len());
    let mut end = cursor.min(text.len()).max(at);
    if text[end..].starts_with("]]") {
        end += 2;
    }
    let directive = match kind {
        PickKind::Link => blyg_core::grammar::link_source(id, label),
        PickKind::Quote => blyg_core::grammar::directive_source(id, label),
    };
    let mut out = String::with_capacity(text.len() + directive.len() + 1);
    out.push_str(&text[..at]);
    out.push_str(&directive);
    let mut caret = out.len();
    if kind == PickKind::Quote && !text[end..].starts_with('\n') {
        out.push('\n');
        caret += 1;
    } else if kind == PickKind::Quote {
        caret += 1;
    }
    out.push_str(&text[end..]);
    let caret = caret.min(out.len());
    (out, caret)
}

/// The blyg subscriptions, for the "from" chip: (id, title).
pub fn blyg_subs(subs: &[Subscription]) -> Vec<(SubId, String)> {
    subs.iter()
        .filter(|s| s.kind == SubscriptionKind::Blyg)
        .map(|s| {
            let t = s.title.trim();
            let t = if t.is_empty() {
                crate::vm::url_host(&s.origin).unwrap_or_else(|| s.origin.clone())
            } else {
                t.to_string()
            };
            (s.id.clone(), t)
        })
        .collect()
}

/// The row's second line: `yours · thread · v2 · 3d` / `Rue · fragment · v1`.
pub fn meta(p: &Pickable, now: chrono::DateTime<chrono::Utc>) -> String {
    let who = match p.source {
        PickSource::Mine => "yours".to_string(),
        _ => p.source_title.clone().unwrap_or_default(),
    };
    let kind = match p.kind {
        Kind::Fragment => "fragment",
        Kind::Thread => "thread",
    };
    let when = crate::vm::relative_time(&p.at, now);
    format!("{who} · {kind} · v{} · {when}", p.version)
}

/// Sets the filters (and searches again).
pub type OnFilters = Rc<dyn Fn(Filters, &mut Window, &mut App)>;
/// Picks row `i`.
pub type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// `pick-x` (a debug selector's text) as an AX identifier, `picker.x`.
fn ax_id(id: &str) -> ElementId {
    ElementId::Name(id.replacen("pick-", "picker.", 1).into())
}

/// One of a choice's chips (the source): a radio, on when chosen.
fn chip(p: Palette, r: Radii, id: SharedString, label: String, on: bool) -> Stateful<Div> {
    crate::a11y::radio(ax_id(&id), label.clone(), on).map(|d| chip_look(d, p, r, label, on))
}

/// A chip that steps a setting on (the sort, the source): named in words
/// (`name`, no glyph), drawn as `label`, accented while `on`.
fn chip_button(
    p: Palette,
    r: Radii,
    id: SharedString,
    name: String,
    label: String,
    on: bool,
) -> Stateful<Div> {
    crate::a11y::button(ax_id(&id), name).map(|d| chip_look(d, p, r, label, on))
}

/// A tab of the tab row, named by its source (data).
fn tab_chip(p: Palette, r: Radii, id: SharedString, label: String, on: bool) -> Stateful<Div> {
    crate::a11y::tab(ax_id(&id), label.clone(), on).map(|d| chip_look(d, p, r, label, on))
}

fn chip_look(d: Stateful<Div>, p: Palette, r: Radii, label: String, on: bool) -> Stateful<Div> {
    d.px(px(7.))
        .py(px(1.5))
        .corner(r.button)
        .border_1()
        .border_color(if on { p.accent } else { p.edge() })
        .when(on, |d| d.text_color(p.accent_text()))
        .when(!on, |d| d.text_color(p.muted))
        .cursor_pointer()
        .hover(|s| s.bg(p.hover()))
        .child(label)
}

/// Source (all · mine · imported), the subscription under imported (a
/// click steps through them), and sort.
pub fn filter_row(
    p: Palette,
    r: Radii,
    f: &Filters,
    subs: &[(SubId, String)],
    set: OnFilters,
) -> Div {
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(5.))
        .ui_text(TextSize::Small);
    let mut sources = crate::a11y::radio_group("picker.source", "Source")
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(5.));
    for (src, label) in [
        (PickSource::All, "all"),
        (PickSource::Mine, "mine"),
        (PickSource::Imported, "imported"),
    ] {
        let set = set.clone();
        let next = Filters {
            source: src,
            ..f.clone()
        };
        sources = sources.child(
            chip(
                p,
                r,
                format!("pick-src-{}", src.as_str()).into(),
                label.into(),
                f.source == src,
            )
            .on_click(move |_, window, cx| set(next.clone(), window, cx)),
        );
    }
    row = row.child(sources);
    if f.source == PickSource::Imported && !subs.is_empty() {
        let at = f
            .sub
            .as_ref()
            .and_then(|s| subs.iter().position(|(id, _)| id == s));
        let name = match at {
            Some(i) => format!("from {}", subs[i].1),
            None => "from every source".into(),
        };
        let label = format!("{name} ▸");
        let next_sub = match at {
            None => Some(subs[0].0.clone()),
            Some(i) => subs.get(i + 1).map(|(id, _)| id.clone()),
        };
        let next = Filters {
            sub: next_sub,
            ..f.clone()
        };
        let set = set.clone();
        row = row.child(
            chip_button(p, r, "pick-sub".into(), name, label, at.is_some())
                .aria_description("steps through the subscriptions")
                .on_click(move |_, window, cx| set(next.clone(), window, cx)),
        );
    }
    let (label, other) = match f.sort {
        PickSort::Newest => ("newest first", PickSort::Oldest),
        PickSort::Oldest => ("oldest first", PickSort::Newest),
    };
    let next = Filters {
        sort: other,
        ..f.clone()
    };
    row.child(div().flex_1()).child(
        chip_button(
            p,
            r,
            "pick-sort".into(),
            label.to_string(),
            format!("{label} ⇅"),
            false,
        )
        .on_click(move |_, window, cx| set(next.clone(), window, cx)),
    )
}

/// What a result row says above its meta line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowText {
    /// The post's title, what people scan for.
    pub title: String,
    /// A link's `links as “…”`: the label a pick writes, when it isn't the
    /// title. A quote has none (its label is a note readers never see).
    pub links_as: Option<String>,
    /// The excerpt after the title (it usually starts with it), unless the
    /// label already says it.
    pub excerpt: Option<String>,
}

/// A row's text: title first, then what the link will show, then the
/// excerpt.
pub fn row_text(r: &Pickable, kind: PickKind) -> RowText {
    let title = match r.title.trim() {
        "" | "…" => r.label.clone(),
        t => t.to_string(),
    };
    let links_as =
        (kind == PickKind::Link && r.label != title).then(|| format!("links as {}", r.label));
    let rest = r
        .excerpt
        .strip_prefix(r.title.as_str())
        .unwrap_or(&r.excerpt)
        .trim();
    // The label's own words, quotes and ellipsis off.
    let said = r
        .label
        .trim_start_matches('“')
        .trim_end_matches('”')
        .trim_end_matches('…');
    let probe: String = rest.trim_end_matches('…').chars().take(24).collect();
    let repeats = links_as.is_some() && said.contains(probe.as_str());
    let excerpt = (!rest.is_empty() && !repeats).then(|| rest.to_string());
    RowText {
        title,
        links_as,
        excerpt,
    }
}

/// --- excerpts as written --- A row's opening as the author wrote it
/// (studio 0.80): the post's own Markdown after its title, quotes left
/// out (`crate::excerpt`). Empty for a post held only as HTML: the plain
/// excerpt shows then.
pub fn row_blocks(r: &Pickable) -> Vec<blyg_render::Block> {
    let title = match r.title.trim() {
        "" | "…" => r.label.as_str(),
        t => t,
    };
    crate::excerpt::after_title(crate::excerpt::blocks(&r.md, "", r.kind), title)
}

/// The result rows: title, what a link shows, excerpt, and where it's from.
/// `around` is the ground they lie on (a popup's, or the sheet's).
pub fn rows(
    p: Palette,
    radii: Radii,
    around: Hsla,
    kind: PickKind,
    rows: &[Pickable],
    sel: usize,
    pick: OnPick,
) -> Vec<AnyElement> {
    let now = chrono::Utc::now();
    let count = rows.len();
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let pick = pick.clone();
            let RowText {
                title,
                links_as,
                excerpt,
            } = row_text(r, kind);
            // The keyboard is in the editor: the chosen row is only
            // selected (`a11y.rs`, core wave).
            crate::a11y::row(
                crate::a11y::keyed("picker.row", r.id.clone()),
                title.clone(),
                i == sel,
            )
            .in_set(i, count)
            .px(px(8.))
            .py(px(4.))
            .corner(radii.button)
            .cursor_pointer()
            .when(i == sel, |d| d.selected_over(&p, around, p.pick()))
            .when(i != sel, |d| d.hover(|s| s.bg(p.hover())))
            .on_click(move |_, window, cx| pick(i, window, cx))
            // --- title marks --- the title's own words drawn with
            // their marks as styles; a stand-in (a label) as it is.
            .child(div().truncate().map(|d| {
                match (title == r.title.trim())
                    .then(|| crate::title_marks::spans(&r.md, true))
                    .flatten()
                {
                    Some(t) => d.child(crate::excerpt::styled(
                        &t,
                        &crate::excerpt::look(p, 13., 1., p.ink),
                    )),
                    None => d.child(title),
                }
            }))
            .children(links_as.map(|l| {
                div()
                    .ui_text(TextSize::Label)
                    .text_color(p.muted)
                    .italic()
                    .truncate()
                    .child(l)
            }))
            .children(excerpt.map(|e| {
                // --- excerpts as written --- as the author wrote it.
                let b = row_blocks(r);
                if b.is_empty() {
                    return div()
                        .ui_text(TextSize::Label)
                        .text_color(p.muted)
                        .truncate()
                        .child(e);
                }
                crate::excerpt::view(&b, &crate::excerpt::look(p, 11.5, 2., p.muted))
            }))
            .child(
                div()
                    .ui_text(TextSize::CaptionLarge)
                    .text_color(p.muted)
                    .truncate()
                    .child(meta(r, now)),
            )
            .into_any_element()
        })
        .collect()
}

// ------------------------------------------------------------ extension tabs

/// --- picker sources --- The extension tabs (studio 0.71's
/// `pickerSource`, `blyg_ext::picker`): with any offered for the form, a
/// row of tabs heads the picker, Burrow's own search ("items") first, then
/// each extension's in order. The extension finds; the picker lists, moves
/// through and inserts its results as it does its own.
pub use blyg_ext::picker::{PickerForm, PickerResult, PickerTab};

/// The extension form a picker kind is (`![[` here is always a quote).
pub fn form_of(kind: PickKind) -> PickerForm {
    match kind {
        PickKind::Link => PickerForm::Link,
        PickKind::Quote => PickerForm::Transclude,
    }
}

/// The tab chosen last, by (extension, source), remembered while the app
/// runs as the filters are. `None` is Burrow's own search. A remembered
/// tab that isn't offered now falls back to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChosenTab(pub Option<(String, String)>);

impl Global for ChosenTab {}

impl ChosenTab {
    pub fn get(cx: &App) -> ChosenTab {
        cx.try_global::<ChosenTab>().cloned().unwrap_or_default()
    }

    pub fn set(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// The chosen tab's place among `tabs`, if it's one of them.
    pub fn index_in(&self, tabs: &[PickerTab]) -> Option<usize> {
        let (ext, source) = self.0.as_ref()?;
        tabs.iter()
            .position(|t| &t.ext == ext && &t.source.id == source)
    }

    pub fn of(tabs: &[PickerTab], i: Option<usize>) -> ChosenTab {
        ChosenTab(
            i.and_then(|i| tabs.get(i))
                .map(|t| (t.ext.clone(), t.source.id.clone())),
        )
    }
}

/// What an extension tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabRows {
    /// Asked, not answered yet (or not asked yet: a pause first).
    Searching,
    Found(Vec<PickerResult>),
    /// The extension's error, in words.
    Failed(String),
}

impl TabRows {
    pub fn rows(&self) -> &[PickerResult] {
        match self {
            TabRows::Found(r) => r,
            _ => &[],
        }
    }

    /// The line over the results (the studio's count, or its error line).
    pub fn status(&self) -> String {
        match self {
            TabRows::Searching => "searching…".into(),
            TabRows::Found(r) if r.len() == 1 => "1 result".into(),
            TabRows::Found(r) => format!("{} results", r.len()),
            TabRows::Failed(e) => format!("Couldn't search: {e}"),
        }
    }
}

impl TabRows {
    /// An extension's answer, its error in its own name's words.
    pub fn of(r: Result<Vec<PickerResult>, blyg_ext::ExtError>, ext: &str) -> TabRows {
        match r {
            Ok(rows) => TabRows::Found(rows),
            Err(e) => TabRows::Failed(e.message(ext)),
        }
    }
}

/// A picker's extension tabs: those offered for its form, the one open
/// (`None`: Burrow's own search), and what that one shows.
#[derive(Debug, Clone)]
pub struct TabState {
    pub tabs: Vec<PickerTab>,
    pub tab: Option<usize>,
    pub rows: TabRows,
}

impl TabState {
    /// The tabs `host`'s extensions offer for `kind`, opened on the one
    /// chosen last if it's among them.
    pub fn open(host: Option<&blyg_ext::Host>, kind: PickKind, cx: &App) -> TabState {
        let tabs = host
            .map(|h| h.picker_tabs(form_of(kind)))
            .unwrap_or_default();
        let tab = ChosenTab::get(cx).index_in(&tabs);
        TabState {
            tabs,
            tab,
            rows: TabRows::Searching,
        }
    }

    /// The extension tab that's open, if one is.
    pub fn on_ext(&self) -> Option<&PickerTab> {
        self.tab.and_then(|i| self.tabs.get(i))
    }

    /// Open `tab` and remember it.
    pub fn choose(&mut self, tab: Option<usize>, cx: &mut App) {
        self.tab = tab.filter(|i| *i < self.tabs.len());
        self.rows = TabRows::Searching;
        ChosenTab::of(&self.tabs, self.tab).set(cx);
    }

    /// The tab row (see [`tab_row`]).
    pub fn row(&self, p: Palette, r: Radii, set: OnTab) -> Option<Div> {
        tab_row(p, r, &self.tabs, self.tab, set)
    }
}

/// How long the query rests before a tab's extension is asked (the
/// studio's pause, so a source isn't asked once per keystroke).
pub const TAB_PAUSE: std::time::Duration = std::time::Duration::from_millis(150);

/// Chooses tab `None` (items) or `Some(i)`.
pub type OnTab = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;

/// The tab row: "items", then each extension's tab. Nothing when no
/// extension offers one here.
pub fn tab_row(
    p: Palette,
    r: Radii,
    tabs: &[PickerTab],
    on: Option<usize>,
    set: OnTab,
) -> Option<Div> {
    if tabs.is_empty() {
        return None;
    }
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(5.))
        .ui_text(TextSize::Small);
    let n = tabs.len() + 1;
    let items = set.clone();
    row = row.child(
        tab_chip(p, r, "pick-tab-items".into(), "items".into(), on.is_none())
            .in_set(0, n)
            .debug_selector(|| "pick-tab-items".into())
            .on_click(move |_, window, cx| items(None, window, cx)),
    );
    for (i, t) in tabs.iter().enumerate() {
        let set = set.clone();
        row = row.child(
            tab_chip(
                p,
                r,
                format!("pick-tab-{i}").into(),
                t.source.label.clone(),
                on == Some(i),
            )
            .in_set(i + 1, n)
            .debug_selector(move || format!("pick-tab-{i}"))
            .on_click(move |_, window, cx| set(Some(i), window, cx)),
        );
    }
    Some(row)
}

/// An extension tab's rows: the excerpt, and its note below.
/// `around` as for [`rows`].
pub fn tab_rows(
    p: Palette,
    radii: Radii,
    around: Hsla,
    rows: &[PickerResult],
    sel: usize,
    pick: OnPick,
) -> Vec<AnyElement> {
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let pick = pick.clone();
            crate::a11y::row(
                crate::a11y::keyed("picker.ext-row", r.id.clone()),
                r.excerpt.clone(),
                i == sel,
            )
            .in_set(i, rows.len())
            .px(px(8.))
            .py(px(4.))
            .corner(radii.button)
            .cursor_pointer()
            .when(i == sel, |d| d.selected_over(&p, around, p.pick()))
            .when(i != sel, |d| d.hover(|s| s.bg(p.hover())))
            .on_click(move |_, window, cx| pick(i, window, cx))
            .child(div().truncate().child(r.excerpt.clone()))
            .children(r.meta.clone().map(|m| {
                div()
                    .ui_text(TextSize::CaptionLarge)
                    .text_color(p.muted)
                    .truncate()
                    .child(m)
            }))
            .into_any_element()
        })
        .collect()
}

#[cfg(test)]
#[path = "picker_written_tests.rs"]
mod written_tests;

// --- picker sort --- the order survives a restart.
#[cfg(test)]
#[path = "picker_sort_tests.rs"]
mod sort_tests;

#[cfg(test)]
mod tests {
    use super::{BracketPicker, Filters, PickKind, insert, link_trigger, query, row_text};
    use blyg_core::{PickSort, PickSource};

    fn typed(before: &str, after: &str) -> Option<usize> {
        let old = format!("{}{after}", &before[..before.len() - 1]);
        let new = format!("{before}{after}");
        link_trigger(&old, &new, before.len())
    }

    #[test]
    fn link_trigger_fires_on_a_typed_bracket_pair() {
        assert_eq!(typed("[[", ""), Some(0));
        assert_eq!(typed("see [[", " there"), Some(4));
        assert_eq!(typed("mid[[", ""), Some(3));
        assert_eq!(typed("![[", ""), None, "that's a quote");
        assert_eq!(typed("[[[", ""), None);
        assert_eq!(typed("[", ""), None);
        assert_eq!(typed("`code [[", "`"), None, "inline code");
        assert_eq!(typed("```\n[[", "\n```"), None, "fenced code");
        assert_eq!(link_trigger("", "[[x]]", 2), None, "a paste");
    }

    #[test]
    fn bracket_picker_reads_the_config_value() {
        use PickKind::{Link, Quote};
        assert_eq!(BracketPicker::from_value(None), BracketPicker::Quotes);
        let on = BracketPicker::from_value(Some("on"));
        assert!(on.allows(Link) && on.allows(Quote));
        let quotes = BracketPicker::from_value(Some("quotes"));
        assert!(!quotes.allows(Link) && quotes.allows(Quote));
        let off = BracketPicker::from_value(Some("off"));
        assert!(!off.allows(Link) && !off.allows(Quote));
        assert_eq!(
            BracketPicker::from_value(Some("bogus")),
            BracketPicker::Quotes
        );
    }

    #[test]
    fn the_query_is_what_follows_the_brackets() {
        let t = "see [[garden be";
        assert_eq!(query(t, 4, PickKind::Link, t.len()), Some("garden be"));
        assert_eq!(query(t, 4, PickKind::Link, 6), Some(""));
        assert_eq!(query(t, 4, PickKind::Link, 5), None, "caret left");
        assert_eq!(query("see [[a]] b", 4, PickKind::Link, 11), None);
        assert_eq!(query("[[a\nb", 0, PickKind::Link, 5), None);
        assert_eq!(query("![[ti", 0, PickKind::Quote, 5), Some("ti"));
        assert_eq!(query("![[ti", 0, PickKind::Link, 5), None);
        // --- tangle --- `[[+` and `![[+` are a new item, not a pick.
        assert_eq!(query("see [[+", 4, PickKind::Link, 7), None);
        assert_eq!(query("see [[+ an idea", 4, PickKind::Link, 15), None);
        assert_eq!(query("![[+ ", 0, PickKind::Quote, 5), None);
        assert_eq!(query("see [[a+b", 4, PickKind::Link, 9), Some("a+b"));
    }

    #[test]
    fn a_pick_replaces_the_typed_text() {
        let (t, c) = insert("see [[gar more", 4, 9, PickKind::Link, "01ABC", None);
        assert_eq!(t, "see [[01ABC]] more");
        assert_eq!(&t[..c], "see [[01ABC]]");
        let (t, _) = insert("see [[gar]] more", 4, 9, PickKind::Link, "01ABC", None);
        assert_eq!(t, "see [[01ABC]] more", "a closing ]] isn't doubled");
        let (t, c) = insert("One.\n![[tid", 5, 11, PickKind::Quote, "01Q", None);
        assert_eq!(t, "One.\n![[01Q]]\n");
        assert_eq!(c, t.len());
        let (t, c) = insert("One.\n![[t\nTwo.", 5, 9, PickKind::Quote, "01Q", None);
        assert_eq!(t, "One.\n![[01Q]]\nTwo.");
        assert_eq!(&t[..c], "One.\n![[01Q]]\n");
    }

    #[test]
    fn a_pick_writes_the_long_form_with_its_label() {
        let (t, c) = insert(
            "see [[gar]] more",
            4,
            9,
            PickKind::Link,
            "01ABC",
            Some("Garden beds"),
        );
        assert_eq!(t, "see [[01ABC | Garden beds]] more");
        assert_eq!(&t[..c], "see [[01ABC | Garden beds]]");
        let (t, _) = insert(
            "One.\n![[t",
            5,
            9,
            PickKind::Quote,
            "01Q",
            Some("“Two\nlines ]] here”"),
        );
        assert_eq!(t, "One.\n![[01Q | “Two lines ] ] here”]]\n");
        let (t, _) = insert("[[", 0, 2, PickKind::Link, "01ABC", Some("  "));
        assert_eq!(t, "[[01ABC]]", "an empty label is no label");
    }

    /// The footer names the labelled form a pick writes (studio 0.47).
    #[test]
    fn the_footer_says_what_a_pick_writes() {
        assert_eq!(PickKind::Link.enter_hint(), "inserts [[… | label]]");
        assert_eq!(
            PickKind::Quote.enter_hint(),
            "inserts ![[… | note]] on its own line"
        );
    }

    #[test]
    fn a_row_leads_with_its_title() {
        let row = |kind: PickKind, label: &str, title: &str, excerpt: &str| {
            let t = row_text(
                &blyg_core::Pickable {
                    id: "x".into(),
                    title: title.into(),
                    excerpt: excerpt.into(),
                    md: String::new(),
                    label: label.into(),
                    source: PickSource::Mine,
                    kind: blyg_core::Kind::Fragment,
                    version: 1,
                    at: String::new(),
                    subscription_id: None,
                    source_title: None,
                },
                kind,
            );
            (t.title, t.links_as, t.excerpt)
        };
        let s = |t: &str| Some(t.to_string());
        // Labelled with its title: no "links as" line, then the body.
        assert_eq!(
            row(
                PickKind::Link,
                "Garden beds",
                "Garden beds",
                "Garden beds Raised, this year."
            ),
            ("Garden beds".into(), None, s("Raised, this year."))
        );
        // A quoted excerpt as the label: the title first, then "links as",
        // and the excerpt isn't said twice.
        let label = "“Gardens, not streams A note on how I write in public: slowly…”";
        let excerpt = "Gardens, not streams A note on how I write in public: slowly, in beds";
        assert_eq!(
            row(PickKind::Link, label, "Gardens, not streams", excerpt),
            (
                "Gardens, not streams".into(),
                s(&format!("links as {label}")),
                None
            )
        );
        // A quote: title, then the excerpt (its label is only a note).
        assert_eq!(
            row(PickKind::Quote, label, "Gardens, not streams", excerpt),
            (
                "Gardens, not streams".into(),
                None,
                s("A note on how I write in public: slowly, in beds")
            )
        );
        // No title of its own: the label stands in.
        assert_eq!(
            row(PickKind::Link, "a thread", "…", ""),
            ("a thread".into(), None, None)
        );
    }

    #[test]
    fn filters_make_the_query() {
        let f = Filters {
            source: PickSource::Mine,
            sort: PickSort::Oldest,
            sub: Some("s1".into()),
        };
        let q = f.query("beds", Some("X".into()));
        assert_eq!(q.sub, None, "a subscription only with imported");
        assert_eq!(q.sort, PickSort::Oldest);
        assert_eq!(q.exclude.as_deref(), Some("X"));
        let f = Filters {
            source: PickSource::Imported,
            ..f
        };
        assert_eq!(f.query("", None).sub.as_deref(), Some("s1"));
    }
}
