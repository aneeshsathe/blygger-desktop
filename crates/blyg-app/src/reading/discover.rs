//! --- discover --- Blyg › Discover Blygs… (and Discover… on the
//! Subscriptions screen): the blygs listed on blygger.com that you don't
//! follow yet, newest listing first, five at a time (studio 0.60's ✦ sheet;
//! `blyg_core::discover` holds the rules).
//!
//! Opening the sheet reads the directory off the main thread, once per
//! visit, and moves `discoverSeenAt` to the newest listing shown; rows
//! listed since the last visit say "new". j/k move, ⏎ subscribes (the same
//! `Backend::subscribe` as Subscribe…), o opens the blyg's home page in the
//! browser, a and c its author's and its client's page (studio 0.75's "by
//! … · client …" line, when the directory gave the link), m shows more,
//! esc closes.
//!
//! Every text in a row is remote input and is drawn as plain text; links
//! are https only (`discover::safe_url`).

use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::type_scale::{TextSize, UiText as _};
use std::collections::{HashMap, HashSet};

use blyg_core::CoreError;
use blyg_core::discover::{self, DirectoryBlyg, PAGE_SIZE, Visit};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::RSheet;
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::theme_ext::Selected;

gpui_kit::actions!(blygger, [ShowDiscover]);

/// A name on a row's "by … · client …" line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    Author,
    Client,
}

impl About {
    fn id(self) -> &'static str {
        match self {
            About::Author => "author",
            About::Client => "client",
        }
    }

    fn key(self) -> &'static str {
        match self {
            About::Author => "a",
            About::Client => "c",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            About::Author => "author's page",
            About::Client => "client's page",
        }
    }

    /// Its link on `b`, when the directory gave a safe one.
    fn url(self, b: &DirectoryBlyg) -> Option<String> {
        match self {
            About::Author => &b.author,
            About::Client => &b.generator,
        }
        .as_ref()
        .and_then(|n| n.url.clone())
    }
}

/// What one Subscribe in this visit came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowState {
    Working,
    Added,
    /// The blyg said you already follow it (409).
    Exists,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Failed(String),
    Ready(Visit),
}

/// The Discover sheet.
pub struct Sheet {
    pub phase: Phase,
    /// What you follow, as the visit began (`discover::subscribed_keys`).
    pub keys: HashSet<String>,
    /// Rows subscribed during this visit, by origin.
    pub rows: HashMap<String, RowState>,
    /// How many of the list are shown.
    pub limit: usize,
    pub sel: usize,
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
}

impl Sheet {
    pub fn new(subs: &[blyg_core::Subscription], focus: FocusHandle) -> Self {
        Sheet {
            phase: Phase::Loading,
            keys: discover::subscribed_keys(subs),
            rows: HashMap::new(),
            limit: PAGE_SIZE,
            sel: 0,
            focus,
            scroll: ScrollHandle::new(),
        }
    }

    fn visit(&self) -> Option<&Visit> {
        match &self.phase {
            Phase::Ready(v) => Some(v),
            _ => None,
        }
    }

    /// Every blyg not followed (and the ones touched this visit), newest
    /// listing first.
    pub fn list(&self) -> Vec<&DirectoryBlyg> {
        let Some(v) = self.visit() else {
            return vec![];
        };
        discover::unfollowed(&v.blygs, &self.keys, &|b| self.rows.contains_key(&b.origin))
    }

    /// The rows on screen: the first `limit` of [`list`](Self::list).
    pub fn shown(&self) -> Vec<&DirectoryBlyg> {
        let mut l = self.list();
        l.truncate(self.limit);
        l
    }

    /// How many "show more" adds.
    pub fn more(&self) -> usize {
        self.list().len().saturating_sub(self.limit).min(PAGE_SIZE)
    }

    pub fn followed(&self, b: &DirectoryBlyg) -> bool {
        discover::is_subscribed(b, &self.keys)
            || matches!(
                self.rows.get(&b.origin),
                Some(RowState::Added | RowState::Exists)
            )
    }

    pub fn busy(&self) -> bool {
        self.rows.values().any(|r| *r == RowState::Working)
    }

    pub fn selected(&self) -> Option<DirectoryBlyg> {
        self.shown().get(self.sel).map(|b| (*b).clone())
    }

    pub fn show_more(&mut self) {
        self.limit += self.more();
    }

    pub fn step(&mut self, by: isize) {
        let n = self.shown().len();
        if n == 0 {
            return;
        }
        self.sel = (self.sel as isize + by).clamp(0, n as isize - 1) as usize;
        self.scroll.scroll_to_item(self.sel);
    }
}

impl MainView {
    /// Hook: the Discover action on the root element.
    pub(super) fn discover_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(
            cx.listener(|this, _: &ShowDiscover, window, cx| this.open_discover(window, cx)),
        )
    }

    /// Discover Blygs…: the sheet, then the directory (off the main thread).
    pub(crate) fn open_discover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.sheet.is_some() {
            return;
        }
        if crate::connection::mode(cx) == Some(crate::connection::Mode::Disconnected) {
            self.show_toast(
                "Connect a blyg first",
                Some("Subscriptions live on your blyg".into()),
                cx,
            );
            return;
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subs = self.backend.subscriptions();
        self.open_reading_sheet(RSheet::Discover(Box::new(Sheet::new(&subs, focus))), cx);
        let gen_ = self.reading.sheet_gen;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { discover::open(backend.as_ref()) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                if v.reading.sheet_gen != gen_ {
                    return;
                }
                if let Some(s) = v.discover_sheet() {
                    s.phase = match r {
                        Ok(visit) => Phase::Ready(visit),
                        Err(e) => Phase::Failed(match e {
                            CoreError::Offline => "Could not reach your blyg.".into(),
                            e => e.to_string(),
                        }),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn discover_sheet(&mut self) -> Option<&mut Sheet> {
        match self.reading.sheet.as_mut() {
            Some(RSheet::Discover(s)) => Some(s),
            _ => None,
        }
    }

    /// ⏎ / Subscribe: follow the row, through the same path as Subscribe….
    /// One at a time, as the studio paces them.
    pub(crate) fn discover_subscribe(&mut self, origin: &str, cx: &mut Context<Self>) {
        let gen_ = self.reading.sheet_gen;
        let Some(s) = self.discover_sheet() else {
            return;
        };
        let Some(b) = s.list().into_iter().find(|b| b.origin == origin).cloned() else {
            return;
        };
        if s.busy() || s.followed(&b) {
            return;
        }
        s.rows.insert(b.origin.clone(), RowState::Working);
        let backend = self.backend.clone();
        let url = b.origin.clone();
        let task = cx.background_spawn(async move { backend.subscribe(&url, None) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                let state = match r {
                    Ok(_) => RowState::Added,
                    Err(CoreError::Rejected { status: 409, .. }) => RowState::Exists,
                    Err(CoreError::Offline) => RowState::Failed("couldn't reach your blyg".into()),
                    Err(e) => RowState::Failed(e.to_string()),
                };
                v.reading.subs = v.backend.subscriptions();
                if v.reading.sheet_gen == gen_
                    && let Some(s) = v.discover_sheet()
                {
                    s.rows.insert(b.origin.clone(), state);
                } else if state == RowState::Added {
                    // Closed meanwhile: say so outside the sheet.
                    v.show_toast(format!("Discover: subscribed to {}", b.title), None, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// o: the blyg's home page in the browser (https only, checked when
    /// the directory was read).
    fn discover_open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.discover_sheet().and_then(|s| s.selected()) {
            cx.open_url(&b.home);
        }
    }

    /// a / c: the selected row's author's or client's page in the browser,
    /// when the directory gave one.
    fn discover_open_about(&mut self, kind: About, cx: &mut Context<Self>) {
        if let Some(url) = self
            .discover_sheet()
            .and_then(|s| s.selected())
            .and_then(|b| kind.url(&b))
        {
            cx.open_url(&url);
        }
    }

    /// j/k (↓/↑) move, ⏎ subscribe, o open, a / c the author's or client's
    /// page, m more, esc close.
    fn discover_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &ev.keystroke;
        let m = k.modifiers;
        if m.secondary(cx) || m.alt || m.control {
            return false;
        }
        let Some(s) = self.discover_sheet() else {
            return false;
        };
        match k.key.as_str() {
            "escape" => self.close_reading_sheet(window, cx),
            "j" | "down" => s.step(1),
            "k" | "up" => s.step(-1),
            "m" => s.show_more(),
            "o" => self.discover_open_selected(cx),
            "a" => self.discover_open_about(About::Author, cx),
            "c" => self.discover_open_about(About::Client, cx),
            "enter" => {
                if let Some(b) = s.selected() {
                    self.discover_subscribe(&b.origin, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // ------------------------------------------------------------ render

    /// A row's "by Ada · client blygger-studio/0.75.0": plain text, each
    /// name the directory gave a safe link for opening it in the browser
    /// (a click, or a / c on the selected row).
    fn discover_about(&self, row: usize, b: &DirectoryBlyg) -> impl IntoElement {
        let p = self.palette.on_page();
        let mut line = div()
            .id(("discover-about", row))
            .debug_selector(move || format!("discover-about-{row}"))
            .flex()
            .flex_wrap()
            .gap_y(px(2.)) // what two wrapped links grow by
            .ui_text(TextSize::Label)
            .text_color(p.muted);
        // `about_parts` gives the author first, then the client.
        let kinds = b
            .author
            .iter()
            .map(|_| About::Author)
            .chain(b.generator.iter().map(|_| About::Client));
        for ((lead, n), kind) in b.about_parts().into_iter().zip(kinds) {
            line = line.child(div().whitespace_nowrap().child(lead));
            let id = SharedString::from(format!("discover.{}-{row}", kind.id()));
            let selector = move || format!("discover-{}-{row}", kind.id());
            // --- a11y --- a name with a page is a link to it.
            line = line.child(match n.url.clone() {
                Some(url) => crate::a11y::link(id, n.name.clone())
                    .aria_description(kind.hint())
                    .debug_selector(selector)
                    .child(n.name.clone())
                    .underline()
                    .cursor_pointer()
                    .hit_tall(18.5)
                    .hover(|s| s.text_color(p.ink))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element(),
                None => div()
                    .id(id)
                    .debug_selector(selector)
                    .child(n.name.clone())
                    .into_any_element(),
            });
        }
        line
    }

    pub(super) fn render_discover_sheet(&self, s: &Sheet, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let now = chrono::Utc::now().timestamp_millis();
        let body: AnyElement = match &s.phase {
            Phase::Loading => div()
                .id("discover-loading")
                .text_color(p.muted)
                .child("Reading the directory at blygger.com…")
                .into_any_element(),
            Phase::Failed(msg) => div()
                .id("discover-error")
                .debug_selector(|| "discover-error".into())
                .text_color(p.over_text())
                .child(msg.clone())
                .into_any_element(),
            Phase::Ready(visit) => {
                let shown = s.shown();
                if shown.is_empty() {
                    div()
                        .text_color(p.muted)
                        .child("You follow every blyg listed on blygger.com.")
                        .into_any_element()
                } else {
                    let busy = s.busy();
                    let count = shown.len();
                    // --- a11y --- a list box of the blygs (HIG 01:A3).
                    let mut list = crate::a11y::list("discover.list", "Blygs to discover")
                        .debug_selector(|| "discover-list".into())
                        .flex()
                        .flex_col()
                        .max_h(px(380.))
                        .scrolls_y()
                        .track_scroll(&s.scroll);
                    // Read once, not per row.
                    let (over, green) = (p.over_text(), p.green_text());
                    for (i, b) in shown.iter().enumerate() {
                        let followed = s.followed(b);
                        let state = s.rows.get(&b.origin);
                        let new = discover::badge_new(b, visit.baseline.as_deref(), followed);
                        let selected = i == s.sel;
                        let status: Option<(String, Hsla)> = match state {
                            Some(RowState::Working) => Some(("adding…".into(), p.muted)),
                            Some(RowState::Added) => Some(("added".into(), green)),
                            Some(RowState::Exists) => Some(("subscribed".into(), p.muted)),
                            Some(RowState::Failed(r)) => Some((format!("failed: {r}"), over)),
                            None if followed => Some(("subscribed".into(), p.muted)),
                            None => None,
                        };
                        let can_subscribe =
                            !followed && state.is_none_or(|r| matches!(r, RowState::Failed(_)));
                        let (o1, o2, home) = (b.origin.clone(), b.origin.clone(), b.home.clone());
                        let level = b.activity.level.map(|l| l.label());
                        list = list.child(
                            crate::a11y::row(
                                crate::a11y::keyed("discover.row", &b.origin),
                                b.title.clone(),
                                selected,
                            )
                            .in_set(i, count)
                            .keyboard_cursor(selected)
                            .when(followed, |d| d.aria_description("subscribed"))
                            .debug_selector(move || format!("discover-row-{i}"))
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .px(px(6.))
                            .py(px(5.))
                            .rounded(px(5.))
                            .when(selected, |d| d.selected_on(&p, p.sel))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(s) = this.discover_sheet()
                                    && let Some(i) = s.shown().iter().position(|b| b.origin == o1)
                                {
                                    s.sel = i;
                                    cx.notify();
                                }
                            }))
                            // A screen reader's press selects it, as a click does.
                            .map(|d| {
                                let o = b.origin.clone();
                                super::on_ax(
                                    d,
                                    gpui_kit::accesskit::Action::Click,
                                    cx,
                                    move |this, _, cx| {
                                        if let Some(s) = this.discover_sheet()
                                            && let Some(i) =
                                                s.shown().iter().position(|b| b.origin == o)
                                        {
                                            s.sel = i;
                                            cx.notify();
                                        }
                                    },
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(b.title.clone()),
                                            )
                                            .when(new, |d| {
                                                d.child(
                                                    div()
                                                        .flex_none()
                                                        .px(px(5.))
                                                        .rounded(px(4.))
                                                        .ui_text(TextSize::CaptionLarge)
                                                        .bg(p.pick())
                                                        .text_color(p.accent_text())
                                                        .child("new"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .ui_text(TextSize::Label)
                                            .text_color(p.muted)
                                            .truncate()
                                            .child(b.home_label()),
                                    )
                                    // --- discover --- who writes it and
                                    // which client publishes it, each a
                                    // link when the directory gave one
                                    // (studio 0.75, `discover.tsx`).
                                    .when(b.author.is_some() || b.generator.is_some(), |d| {
                                        d.child(self.discover_about(i, b))
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .ui_text(TextSize::Label)
                                            .text_color(p.muted)
                                            .when_some(level, |d, l| {
                                                d.child(
                                                    div()
                                                        .px(px(5.))
                                                        .rounded(px(4.))
                                                        .border_1()
                                                        .border_color(p.line)
                                                        .ui_text(TextSize::CaptionLarge)
                                                        .child(l),
                                                )
                                            })
                                            .map(|d| {
                                                let line = discover::activity_line(b, now);
                                                match self.prefs.ui_scale.is_large() {
                                                    true => d
                                                        .flex_wrap()
                                                        .child(div().max_w_full().child(line)),
                                                    false => d.child(line),
                                                }
                                            }),
                                    )
                                    .when_some(status, |d, (text, color)| {
                                        d.child(
                                            div()
                                                .ui_text(TextSize::Label)
                                                .text_color(color)
                                                .child(text),
                                        )
                                    }),
                            )
                            .child(
                                crate::a11y::link(
                                    crate::a11y::keyed("discover.open", &b.origin),
                                    format!("Open {} in browser", b.title),
                                )
                                .map(|d| self.chip_on(d, "open ↗"))
                                .flex_none()
                                .on_click(move |_, _, cx| cx.open_url(&home)),
                            )
                            .when(can_subscribe, |d| {
                                d.child(
                                    crate::a11y::button(
                                        crate::a11y::keyed("discover.subscribe", &b.origin),
                                        format!("Subscribe to {}", b.title),
                                    )
                                    .ax_disabled(busy)
                                    .map(|d| {
                                        if busy {
                                            self.chip_disabled_on(d, "subscribe")
                                        } else {
                                            self.chip_on(d, "subscribe")
                                        }
                                    })
                                    .flex_none()
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if !busy {
                                                this.discover_subscribe(&o2, cx)
                                            }
                                        },
                                    )),
                                )
                            }),
                        );
                    }
                    list.into_any_element()
                }
            }
        };
        let (count, more) = match &s.phase {
            Phase::Ready(_) => (Some(s.list().len()), s.more()),
            _ => (None, 0),
        };
        let mut keys = vec![
            self.key_hint("j/k", "move").into_any_element(),
            self.key_hint("⏎", "subscribe").into_any_element(),
            self.key_hint("o", "open in browser").into_any_element(),
        ];
        // a / c, when the selected row has the link.
        let selected = s.selected();
        for kind in [About::Author, About::Client] {
            if let Some(url) = selected.as_ref().and_then(|b| kind.url(b)) {
                keys.push(
                    crate::a11y::link(
                        SharedString::from(format!("discover.key-{}", kind.id())),
                        kind.hint(),
                    )
                    .map(|d| self.key_hint_on(d, kind.key(), kind.hint()))
                    .debug_selector(move || format!("discover-key-{}", kind.id()))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element(),
                );
            }
        }
        if more > 0 {
            keys.push(
                crate::a11y::button("discover.more", "Show more")
                    .map(|d| self.key_hint_on(d, "m", "show more"))
                    .debug_selector(|| "discover-more".into())
                    .cursor_pointer()
                    .text_color(p.accent_text())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.discover_sheet() {
                            s.show_more();
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        keys.push(
            crate::platform::key_button(
                self.key_hint("esc", "close"),
                "discover.close",
                "Close",
                cx.listener(|this, _, window, cx| this.close_reading_sheet(window, cx)),
            )
            .into_any_element(),
        );
        let note = match s.visit() {
            Some(v) if v.seen_error.is_some() => Some(
                "Burrow couldn't save which blygs you've seen; they may show as new again."
                    .to_string(),
            ),
            _ => None,
        };
        let shown_n = s.shown().len();
        // In the tree, so the list's cursor row can be the keyboard's.
        crate::a11y::sheet_body("discover.body")
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.discover_key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(self.sheet_heading("Discover blygs"))
            .child(div().mb(px(8.)).text_color(p.muted).child(match count {
                Some(n) => format!(
                    "Blygs on blygger.com you don't follow yet, newest listing first · {shown_n} of {n}"
                ),
                None => "Blygs on blygger.com you don't follow yet".to_string(),
            }))
            .child(body)
            .when_some(note, |d, n| {
                d.child(div().mt(px(8.)).ui_text(TextSize::Callout).text_color(p.muted).child(n))
            })
            .child(
                div()
                    .id("discover-status")
                    .mt(px(10.))
                    .ui_text(TextSize::Callout)
                    .line_height(relative(1.45))
                    .text_color(p.muted)
                    .child("Subscribing doesn't add a blyg to your public blogroll."),
            )
            .child(self.keys_row(vec![]).children(keys))
            .into_any_element()
    }
}
