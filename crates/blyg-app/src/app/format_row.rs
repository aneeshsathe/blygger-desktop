//! The *Aa* formatting row (studio 0.78, `more-tools.tsx`): a toggle at the
//! end of the editor's top edge opens a second row of buttons for bold,
//! italic, link, strike, superscript, subscript, highlight, a task list, a
//! table, a blockquote and a code block (studio 0.80 has those two on its
//! tool row) and the image size. Each button runs one text edit
//! (`format::text`) through `format_edit`, so undo takes it back in one
//! step, and each is an action in the keymap table (Edit › Format, and the
//! command palette), so the keyboard reaches every one.
//!
//! Whether the row is open is this device's choice, as the studio keeps it
//! in the browser: a marker file in the data dir, never synced.

use super::blocks::{QUOTE_IN_CODE, blockquote_edit, code_block_edit};
use super::text::{
    FormatEdit, ImageSize, Mark, NO_IMAGE, image_size_edit, link_edit, mark_edit, table_edit,
    task_edit,
};
use super::*;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};

gpui_kit::actions!(
    blygger,
    [
        /// Edit › Format › Formatting Buttons: show or hide the *Aa* row.
        ToggleFormatRow,
        FormatLink,
        FormatStrike,
        FormatSuperscript,
        FormatSubscript,
        FormatHighlight,
        /// Add task boxes, tick them, clear them: one step per press.
        TaskList,
        /// A table skeleton, or selected tab-separated lines made a table.
        InsertTable,
        /// `> ` before the lines (studio 0.80); on quoted lines, one level off.
        FormatBlockquote,
        /// The selected lines in a fenced code block, or an empty one.
        InsertCodeBlock,
        ImageSmall,
        ImageMedium,
        ImageFull,
    ]
);

/// The file whose presence says the row is open.
const OPEN_FILE: &str = "format-row-open";

/// Whether the row was left open on this device.
pub(crate) fn remembered(data_dir: Option<&std::path::Path>) -> bool {
    data_dir.is_some_and(|d| d.join(OPEN_FILE).exists())
}

/// Remember the row open or closed on this device.
pub(crate) fn remember(data_dir: Option<&std::path::Path>, open: bool) {
    let Some(d) = data_dir else {
        return;
    };
    let f = d.join(OPEN_FILE);
    // Best effort: a row that opens closed next time is no loss.
    let _ = if open {
        std::fs::write(&f, b"1\n")
    } else if f.exists() {
        std::fs::remove_file(&f)
    } else {
        Ok(())
    };
}

/// One button of the row: what it shows, says and does.
#[derive(Clone, Copy)]
struct Tool {
    id: &'static str,
    glyph: &'static str,
    /// What a screen reader says (studio's `sr-only` label).
    label: &'static str,
    tip: &'static str,
    style: Glyph,
    action: fn() -> Box<dyn Action>,
}

impl Tool {
    /// Its name to a screen reader: the three sizes of an image share a
    /// label, so each says its own.
    fn name(&self) -> String {
        match self.id.strip_prefix("image-") {
            Some(size) => format!("{}: {size}", self.label),
            None => self.label.to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Plain,
    Bold,
    Italic,
    Underline,
    Strike,
    Mark,
}

/// The row, in studio's order. The image sizes are one group.
const TOOLS: &[Tool] = &[
    Tool {
        id: "bold",
        glyph: "B",
        label: "bold",
        tip: "Bold",
        style: Glyph::Bold,
        action: || Box::new(super::FormatBold),
    },
    Tool {
        id: "italic",
        glyph: "I",
        label: "italic",
        tip: "Italic",
        style: Glyph::Italic,
        action: || Box::new(super::FormatItalic),
    },
    Tool {
        id: "link",
        glyph: "a",
        label: "link",
        tip: "Link the selection",
        style: Glyph::Underline,
        action: || Box::new(FormatLink),
    },
    Tool {
        id: "strike",
        glyph: "S",
        label: "strikethrough",
        tip: "Strike through: ~~text~~",
        style: Glyph::Strike,
        action: || Box::new(FormatStrike),
    },
    Tool {
        id: "sup",
        glyph: "x²",
        label: "superscript",
        tip: "Superscript: x^2^ (no spaces inside)",
        style: Glyph::Plain,
        action: || Box::new(FormatSuperscript),
    },
    Tool {
        id: "sub",
        glyph: "x₂",
        label: "subscript",
        tip: "Subscript: H~2~O (no spaces inside)",
        style: Glyph::Plain,
        action: || Box::new(FormatSubscript),
    },
    Tool {
        id: "mark",
        glyph: "H",
        label: "highlight",
        tip: "Highlight: ==text==",
        style: Glyph::Mark,
        action: || Box::new(FormatHighlight),
    },
    Tool {
        id: "task",
        glyph: "☐",
        label: "task list",
        tip: "Make the lines a task list; press again to tick, again to clear",
        style: Glyph::Plain,
        action: || Box::new(TaskList),
    },
    Tool {
        id: "table",
        glyph: "▦",
        label: "table",
        tip: "Insert a table, or turn selected tab-separated lines (a spreadsheet paste) into one",
        style: Glyph::Plain,
        action: || Box::new(InsertTable),
    },
    // --- editor 0.80 --- studio's tool row has these two beside its
    // formula button; here they join the row, before the image size.
    Tool {
        id: "quote",
        glyph: "❝",
        label: "blockquote",
        tip: "Blockquote the selected lines with > : an ordinary quote, not a verified quote of an item. Press again to take it off",
        style: Glyph::Plain,
        action: || Box::new(FormatBlockquote),
    },
    Tool {
        id: "code",
        glyph: "{ }",
        label: "code block",
        tip: "Put the selected lines in a code block, or start an empty one",
        style: Glyph::Plain,
        action: || Box::new(InsertCodeBlock),
    },
    Tool {
        id: "image-small",
        glyph: "⤢ ⅓",
        label: "image size",
        tip: "Size the image under the cursor: small, a third of the width",
        style: Glyph::Plain,
        action: || Box::new(ImageSmall),
    },
    Tool {
        id: "image-medium",
        glyph: "⅔",
        label: "image size",
        tip: "Size the image under the cursor: medium, two thirds",
        style: Glyph::Plain,
        action: || Box::new(ImageMedium),
    },
    Tool {
        id: "image-full",
        glyph: "full",
        label: "image size",
        tip: "Size the image under the cursor: full width",
        style: Glyph::Plain,
        action: || Box::new(ImageFull),
    },
];

/// The toggle's tooltip, open and closed (studio's words).
pub(crate) const TOGGLE_TIP_OPEN: &str = "Fewer formatting buttons";
pub(crate) const TOGGLE_TIP_CLOSED: &str = "More formatting: bold, italic, strike, sup, sub, highlight, tasks, tables, quotes, code blocks, image size";

/// A button's tooltip, with its key when it has one (from the keymap
/// table, so it's this platform's).
fn tool_tip(t: &Tool) -> String {
    let name = (t.action)()
        .name()
        .rsplit("::")
        .next()
        .unwrap_or_default()
        .to_string();
    crate::keymap::table()
        .into_iter()
        .find(|k| k.action == name && !k.key.is_empty())
        .map(|k| format!("{}  {}", t.tip, crate::keymap::glyphs(k.key)))
        .unwrap_or_else(|| t.tip.to_string())
}

impl MainView {
    /// Hook (from `format_actions`): the row's actions.
    pub(super) fn format_row_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mark = |m: Mark| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.row_edit(|t, a, b| mark_edit(t, a, b, m), m.refused(), window, cx)
            }
        };
        let size = |s: ImageSize| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.row_edit(
                    |t, a, _| image_size_edit(t, a, s),
                    Some(NO_IMAGE),
                    window,
                    cx,
                )
            }
        };
        let strike = mark(Mark::Strike);
        let sup = mark(Mark::Superscript);
        let sub = mark(Mark::Subscript);
        let high = mark(Mark::Highlight);
        let (small, medium, full) = (
            size(ImageSize::Small),
            size(ImageSize::Medium),
            size(ImageSize::Full),
        );
        d.on_action(cx.listener(|this, _: &ToggleFormatRow, _, cx| this.toggle_format_row(cx)))
            .on_action(cx.listener(move |this, _: &FormatStrike, w, cx| strike(this, w, cx)))
            .on_action(cx.listener(move |this, _: &FormatSuperscript, w, cx| sup(this, w, cx)))
            .on_action(cx.listener(move |this, _: &FormatSubscript, w, cx| sub(this, w, cx)))
            .on_action(cx.listener(move |this, _: &FormatHighlight, w, cx| high(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ImageSmall, w, cx| small(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ImageMedium, w, cx| medium(this, w, cx)))
            .on_action(cx.listener(move |this, _: &ImageFull, w, cx| full(this, w, cx)))
            .on_action(cx.listener(|this, _: &FormatLink, w, cx| {
                this.row_edit(|t, a, b| Some(link_edit(t, a, b)), None, w, cx)
            }))
            .on_action(cx.listener(|this, _: &TaskList, w, cx| {
                this.row_edit(|t, a, b| Some(task_edit(t, a, b)), None, w, cx)
            }))
            .on_action(cx.listener(|this, _: &InsertTable, w, cx| {
                this.row_edit(|t, a, b| Some(table_edit(t, a, b)), None, w, cx)
            }))
            .on_action(cx.listener(|this, _: &FormatBlockquote, w, cx| {
                this.row_edit(blockquote_edit, Some(QUOTE_IN_CODE), w, cx)
            }))
            .on_action(cx.listener(|this, _: &InsertCodeBlock, w, cx| {
                this.row_edit(|t, a, b| Some(code_block_edit(t, a, b)), None, w, cx)
            }))
    }

    /// A row edit, or the toast saying why it can't be made here.
    fn row_edit(
        &mut self,
        edit: impl Fn(&str, usize, usize) -> Option<FormatEdit>,
        refused: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let (from, to) = (sel.start.min(text.len()), sel.end.min(text.len()));
        let whole = text.is_char_boundary(from) && text.is_char_boundary(to);
        let ready = whole
            && self.current.is_some()
            && self.editor.read(cx).focus_handle(cx).is_focused(window);
        let made = if whole { edit(&text, from, to) } else { None };
        match (ready, made) {
            (true, None) => self.show_toast(refused.unwrap_or_default(), None, cx),
            // `format_edit` says what's missing when the editor isn't ready.
            (_, e) => {
                let e = e.unwrap_or(FormatEdit {
                    from,
                    to,
                    insert: text.get(from..to).unwrap_or_default().to_string(),
                    start: from,
                    end: to,
                });
                self.format_edit(move |_, _, _| e.clone(), window, cx)
            }
        }
    }

    pub(crate) fn format_row_open(&self) -> bool {
        self.studio.guards.format_row_open
    }

    pub(crate) fn toggle_format_row(&mut self, cx: &mut Context<Self>) {
        let open = !self.studio.guards.format_row_open;
        self.studio.guards.format_row_open = open;
        remember(super::super::command_palette::data_dir(cx).as_deref(), open);
        cx.notify();
    }

    /// The row's buttons as a screen reader would name them (tests).
    #[cfg(test)]
    pub(crate) fn format_row_labels(&self) -> Vec<String> {
        if !self.format_row_open() {
            return Vec::new();
        }
        TOOLS.iter().map(Tool::name).collect()
    }

    /// The strip at the top of the editor: the row when open, and the *Aa*
    /// toggle at its end with the buttons on. Nothing without a post open.
    pub(crate) fn render_format_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.format_row_open();
        let toggle = self.prefs.show_buttons;
        if self.current.is_none() || !(open || toggle) {
            return None;
        }
        let p = self.palette.on_page();
        let theme = &self.theme;
        // The look of a button the caller made (`a11y::`, so it has its
        // role and name).
        let button = |d: Stateful<Div>, tip: String| {
            d.min_w(len(28.))
                .h(len(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .corner(theme.radii().chip)
                .cursor_pointer()
                .text_color(p.ink)
                .hover(|s| s.bg(p.sel))
                .tooltip(move |_, cx| cx.new(|_| super::super::reading::Tip(tip.clone())).into())
        };
        let tools = TOOLS.iter().map(|t| {
            let glyph = div().child(t.glyph);
            let glyph = match t.style {
                Glyph::Plain => glyph,
                Glyph::Bold => glyph.font_weight(FontWeight::BOLD),
                Glyph::Italic => glyph.italic(),
                Glyph::Underline => glyph.underline(),
                Glyph::Strike => glyph.line_through(),
                Glyph::Mark => glyph.px(px(2.)).bg(p.sel),
            };
            let make = t.action;
            let id = t.id;
            let tip = tool_tip(t);
            crate::a11y::button(ElementId::Name(format!("format.{id}").into()), t.name())
                .map(|d| button(d, tip))
                .debug_selector(move || format!("fmt-{id}"))
                .child(glyph)
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let focus = this.editor.read(cx).focus_handle(cx);
                    window.focus(&focus, cx);
                    window.dispatch_action(make(), cx);
                }))
                .into_any_element()
        });
        let toggle_button = toggle.then(|| {
            let tip = if open {
                TOGGLE_TIP_OPEN
            } else {
                TOGGLE_TIP_CLOSED
            };
            crate::a11y::toggle("format.more", "Formatting buttons", open)
                .map(|d| button(d, tip.to_string()))
                .debug_selector(|| "fmt-more".into())
                .text_color(p.muted)
                .child(if open { "Aa ▴" } else { "Aa ▾" })
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_format_row(cx)
                }))
        });
        Some(
            crate::a11y::toolbar("format.row", "Formatting")
                .debug_selector(|| "format-row".into())
                .flex_none()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(2.))
                .px(px(20.))
                .pt(px(6.))
                .pb(px(2.))
                .font_family(self.chrome())
                .ui_text(TextSize::CalloutLarge)
                .when(open, |d| {
                    d.border_b_1().border_color(p.line).children(tools)
                })
                .child(div().flex_1())
                .children(toggle_button)
                .into_any_element(),
        )
    }
}
