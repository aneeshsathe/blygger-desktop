//! --- list width --- The posts list's draggable right edge (HIG plan
//! 03:L-F, M11: split views have dividers people can drag, with minimum
//! and maximum pane sizes).
//!
//! - Until it is dragged, the list is a share of the row (38%, or 24% with
//!   the preview beside the editor), as it always was. A drag, the arrow
//!   keys or a screen reader's adjustments set a width in points, kept in
//!   `state.json` (`list_width`); a double-click (or a screen reader's
//!   press) forgets it.
//! - A chosen width stays in [`range`]: at least [`MIN_PT`] at 100% text,
//!   growing with the interface's text so titles aren't cut to a few
//!   letters; at most [`MAX_SHARE`] of the row, and never so wide that the
//!   pane beside it loses its own minimum (or the list would make way,
//!   `side::list_fits`, and its divider with it, mid-drag).
//! - The divider is `super::focusable_edge`: a vertical `a11y::splitter`
//!   whose value is the width in points, said as words ("593 points"). It
//!   is no Tab stop (a pane's divider isn't one on the Mac either); a
//!   screen reader focuses it, and then ← and → move it by [`STEP_PT`] and
//!   esc gives the keys back to where they were. Its press says "Width
//!   reset" as it puts the usual width back. A click or a drag leaves the
//!   keys in the editor.
//! - View › Wider List and Narrower List ([`WiderList`], [`NarrowerList`];
//!   no keys, as the HIG's standard keys leave none free for them) move it
//!   a step too, so the keyboard can size it without a screen reader.
//!
//! It doesn't change the stacked layout (`layout = stacked`), whose list
//! is a share of the height.

use super::*;

gpui_kit::actions!(blygger, [WiderList, NarrowerList]);

/// What a screen reader hears when the divider's press (or a double-click)
/// puts the usual width back.
pub const RESET_SAID: &str = "Width reset";

/// The list's narrowest when dragged, at 100% text (it grows with the
/// text).
pub const MIN_PT: f32 = 180.;
/// The most of the row a dragged list takes.
pub const MAX_SHARE: f32 = 0.6;
/// What one press of ← or → (or a screen reader's adjustment) moves it, at
/// 100% text.
pub const STEP_PT: f32 = 16.;

/// The list's width before any drag: a share of the row `content_w` wide.
pub fn default_width(content_w: f32, preview: bool) -> f32 {
    (content_w * if preview { 0.24 } else { 0.38 }).round()
}

/// The range a chosen width keeps in a row `content_w` wide, beside a pane
/// that needs `pane_min`, at the interface's text `scale`.
pub fn range(content_w: f32, pane_min: f32, scale: f32) -> (f32, f32) {
    let min = MIN_PT * scale;
    let max = (content_w * MAX_SHARE).min(content_w - pane_min - 1.);
    (min, max.max(min))
}

/// The list's width: `chosen` in its [`range`], or the [`default_width`].
pub fn width(chosen: Option<f32>, content_w: f32, preview: bool, pane_min: f32, scale: f32) -> f32 {
    match chosen {
        None => default_width(content_w, preview),
        Some(w) => {
            let (min, max) = range(content_w, pane_min, scale);
            w.clamp(min, max).round()
        }
    }
}

impl MainView {
    /// What the pane beside the list needs: ⌘Y's history and the version,
    /// the editor and the preview, or the editor.
    pub(crate) fn list_pane_min(&self, preview: bool) -> f32 {
        if self.reading.own.is_some() {
            super::VERSIONS_DOC_MIN_PX + super::VERSIONS_SIDE_PX
        } else if preview && !self.split.is_open() {
            super::EDITOR_MIN_PX + super::PREVIEW_MIN_PX
        } else {
            super::EDITOR_MIN_PX
        }
    }

    /// The list's width in a row `content_w` wide.
    pub(crate) fn list_width(&self, content_w: f32, preview: bool) -> f32 {
        width(
            self.side.list_w,
            content_w,
            preview,
            self.list_pane_min(preview),
            self.prefs.ui_scale.get(),
        )
    }

    /// The range a chosen width keeps, in a row `content_w` wide.
    fn list_range(&self, content_w: f32, preview: bool) -> (f32, f32) {
        range(
            content_w,
            self.list_pane_min(preview),
            self.prefs.ui_scale.get(),
        )
    }

    /// Hook: the list's width this frame, in a row `content_w` wide (the
    /// divider's keys are made here, once).
    pub(in crate::app) fn list_frame(
        &mut self,
        content_w: Pixels,
        preview: bool,
        cx: &mut App,
    ) -> Pixels {
        if self.side.list_focus.is_none() {
            self.side.list_focus = Some(cx.focus_handle());
        }
        px(self.list_width(f32::from(content_w), preview))
    }

    /// The row the list sits in, and whether the preview is beside it.
    fn list_row(&self, window: &Window) -> (f32, bool) {
        let content = (window.viewport_size().width - self.side_room()).max(px(0.));
        (f32::from(content), self.studio.view.preview_visible())
    }

    /// A chosen width (none: the proportional one), saved once it stops
    /// changing.
    pub(crate) fn set_list_w(&mut self, w: Option<f32>, cx: &mut Context<Self>) {
        if w == self.side.list_w {
            return;
        }
        self.side.list_w = w;
        self.side.list_gen += 1;
        let gen_ = self.side.list_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(super::SAVE_MS))
                .await;
            let _ = this.update(cx, |v, _| {
                if v.side.list_gen == gen_ {
                    v.side.save();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The divider's press or double-click: the usual width, said.
    fn reset_list_w(&mut self, cx: &mut Context<Self>) {
        self.set_list_w(None, cx);
        crate::a11y::announce(RESET_SAID, crate::a11y::Priority::Polite, cx);
    }

    /// View › Wider List and Narrower List.
    pub(in crate::app) fn list_width_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &WiderList, window, cx| {
            this.nudge_list(1., window, cx)
        }))
        .on_action(cx.listener(|this, _: &NarrowerList, window, cx| {
            this.nudge_list(-1., window, cx)
        }))
    }

    /// Esc on the divider: the keys go back to where they were before a
    /// screen reader moved them onto it (the editor, if that's gone).
    fn leave_list_divider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let back = self.side.list_return.borrow_mut().take();
        match back {
            Some(h) if h.is_rendered(window) => window.focus(&h, cx),
            _ => self.focus_after_sheet(window, cx),
        }
        cx.notify();
    }

    /// ← / → or a screen reader's adjustment: `steps` steps wider.
    fn nudge_list(&mut self, steps: f32, window: &Window, cx: &mut Context<Self>) {
        let (content, preview) = self.list_row(window);
        let (min, max) = self.list_range(content, preview);
        let now = self.list_width(content, preview);
        let step = STEP_PT * self.prefs.ui_scale.get();
        self.set_list_w(Some((now + steps * step).clamp(min, max)), cx);
    }

    /// The divider is dragged (`e.bounds`: the list's column, from its left).
    fn list_drag(
        &mut self,
        e: &DragMoveEvent<super::DraggedEdge>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let (content, preview) = self.list_row(window);
        let (min, max) = self.list_range(content, preview);
        let x = f32::from(e.event.position.x - e.bounds.left());
        self.set_list_w(Some(x.clamp(min, max).round()), cx);
    }

    /// Hook: the posts list, with its divider down its right edge (none in
    /// the stacked layout).
    pub(in crate::app) fn list_col(
        &self,
        len: ListLength,
        ui_font: &SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = self.render_list(len, ui_font, cx);
        let (ListLength::Width(w), Some(focus)) = (len, self.side.list_focus.as_ref()) else {
            return list;
        };
        let p = self.palette;
        let (content, preview) = self.list_row(window);
        let (min, max) = self.list_range(content, preview);
        let focused = focus.is_focused(window);
        // Where the keys are while the divider hasn't them: where esc on it
        // gives them back.
        if !focused {
            *self.side.list_return.borrow_mut() = window.focused(cx);
        }
        let step = STEP_PT * self.prefs.ui_scale.get();
        let view = cx.entity().downgrade();
        let adjust = move |steps: f32| {
            let view = view.clone();
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.nudge_list(steps, window, cx))
                    .ok();
            }
        };
        let divider = super::focusable_edge(
            "list-divider",
            super::Which::List,
            &p,
            focus,
            cx.listener(|this, _, _, cx| this.reset_list_w(cx)),
        )
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .when(focused, |d| d.bg(p.accent))
        .aria_numeric_value(f32::from(w).into())
        .aria_value(format!("{} points", f32::from(w).round()))
        .aria_min_numeric_value(min.into())
        .aria_max_numeric_value(max.into())
        .aria_numeric_value_step(step.into())
        .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
            let steps = match e.keystroke.key.as_str() {
                "left" => -1.,
                "right" => 1.,
                "escape" => {
                    cx.stop_propagation();
                    this.leave_list_divider(window, cx);
                    return;
                }
                _ => return,
            };
            cx.stop_propagation();
            this.nudge_list(steps, window, cx);
        }))
        .map(|d| crate::a11y::on_action(d, gpui_kit::accesskit::Action::Increment, adjust(1.)))
        .map(|d| crate::a11y::on_action(d, gpui_kit::accesskit::Action::Decrement, adjust(-1.)));
        div()
            .id("posts-column")
            .relative()
            .flex_none()
            .h_full()
            .flex()
            .on_drag_move::<super::DraggedEdge>(cx.listener(
                |this, e: &DragMoveEvent<super::DraggedEdge>, window, cx| {
                    if e.drag(cx).0 == super::Which::List {
                        this.list_drag(e, window, cx);
                    }
                },
            ))
            .child(list)
            .child(divider)
            .into_any_element()
    }
}
