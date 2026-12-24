//! Main-window sheets. At most one is open (`MainView::sheet`, a
//! [`SheetSlot`]). Each kind is a struct that owns its state and implements
//! [`SheetView`]: how it draws, what its keys do (`esc`, `⏎` and the rest
//! are in its render's key handlers), which text fields it has, and what
//! ⌘⏎ does while it is up. The sheets that belong to a feature live with
//! it (`shelf.rs`, `contacts/`, `upkeep/`, …); the core ones live here.
//!
//! The registry below is the one list of kinds, and its `view` is the one
//! `match` on them. The enum is private to this module, so code elsewhere
//! can't match a variant: it asks the slot (`is::<T>()`, `get::<T>()`,
//! `take::<T>()`, `open(..)`, `inputs()`, …) instead.

use crate::a11y::Scrolls as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::theme::{Palette, Theme};
use crate::type_scale::{TextSize, UiText as _, len};

pub(crate) mod conflict;
pub(crate) mod connect;
pub(crate) mod publish;

/// Declares the kinds: the private enum (one boxed variant per kind), the
/// slot's dispatch `view`, and each kind's typed access ([`SheetKind`]).
macro_rules! sheets {
    ($($(#[$m:meta])* $name:ident($ty:ty) = $title:literal,)*) => {
        enum Sheet {
            $($(#[$m])* $name(Box<$ty>),)*
        }

        impl Sheet {
            /// The one dispatch on the kinds.
            fn view(&self) -> &dyn SheetView {
                match self {
                    $(Sheet::$name(s) => &**s,)*
                }
            }

            /// What a screen reader calls it (HIG 01:A4): the kind's own
            /// title, else the registry's.
            fn title(&self) -> SharedString {
                match self {
                    $(Sheet::$name(s) => s.title().unwrap_or($title.into()),)*
                }
            }

            /// What a screen reader reads after the title: a confirm
            /// sheet's body copy.
            fn description(&self) -> Option<SharedString> {
                self.view().description()
            }
        }

        $(
            impl SheetKind for $ty {
                fn peek(slot: &SheetSlot) -> Option<&Self> {
                    match &slot.open {
                        Some(Sheet::$name(s)) => Some(s),
                        _ => None,
                    }
                }
                fn peek_mut(slot: &mut SheetSlot) -> Option<&mut Self> {
                    match &mut slot.open {
                        Some(Sheet::$name(s)) => Some(s),
                        _ => None,
                    }
                }
                fn take_from(slot: &mut SheetSlot) -> Option<Self> {
                    match slot.open.take() {
                        Some(Sheet::$name(s)) => Some(*s),
                        _ => None,
                    }
                }
                fn put_in(self, slot: &mut SheetSlot) {
                    slot.open = Some(Sheet::$name(Box::new(self)));
                }
            }
        )*
    };
}

sheets! {
    Publish(publish::PublishSheet) = "Publish",
    /// Publishing labelled links to a blyg below studio 0.47.
    HeldLabels(publish::HeldLabelsSheet) = "Publish labelled links",
    /// --- tangle --- a thread's spans would publish new items: confirm.
    Tangle(publish::TangleSheet) = "Publish the thread",
    Conflict(conflict::ConflictSheet) = "This post was also edited elsewhere",
    /// Not a sheet: the Settings page over the whole window.
    Settings(super::settings_page::SettingsSheet) = "Settings",
    Connect(connect::ConnectSheet) = "Connect your blyg",
    Disconnect(connect::DisconnectSheet) = "Disconnect",
    // --- delete & withdraw --- (discard.rs)
    DeleteDraft(super::discard::DeleteDraftSheet) = "Delete draft",
    Withdraw(super::discard::WithdrawSheet) = "Withdraw",
    DiscardChanges(super::discard::DiscardChangesSheet) = "Discard changes",
    // --- browser macros --- (browser/automation)
    MacroPreview(super::browser::automation::PreviewSheet) = "Macro preview",
    MacroPost(super::browser::automation::PostSheet) = "Post from the browser",
    // --- blyg switcher ---
    Blygs(super::switcher::BlygSheet) = "Switch blyg",
    // --- shelf ---
    Shelf(super::shelf::ShelfSheet) = "Saved",
    // --- access-ai ---
    ClientAccess(super::access::ClientAccessSheet) = "Client access",
    ServerAi(super::server_ai::ServerAiSheet) = "AI on your blyg",
    Dictionary(super::server_ai::dictionary::DictionarySheet) = "Dictionary", // --- dictionary ---
    // --- contacts ---
    Contacts(super::reading::contacts::ContactsSheet) = "Contacts",
    // --- upkeep ---
    StaleQuotes(super::upkeep::StaleSheet) = "Stale quotes",
    Signals(super::upkeep::SignalsSheet) = "Signals",
    AltText(super::upkeep::AltSheet) = "Alt text",
    // --- syndication ---
    Copies(super::syndication::CopiesSheet) = "Copies",
    /// --- studio 0.71 --- ⌃⌘G on the blyg: links it couldn't read.
    TkCheckpoint(super::ai_view::checkpoint::TkCheckpointSheet) = "Links it could not read",
}

/// What a sheet draws.
pub(crate) enum Shown {
    /// A sheet of this width under the title bar.
    Sheet(f32, AnyElement),
    /// A page over the whole window (Settings).
    Page(AnyElement),
}

impl From<(f32, AnyElement)> for Shown {
    fn from((w, el): (f32, AnyElement)) -> Self {
        Shown::Sheet(w, el)
    }
}

/// ⌘⏎ (the Publish action) while a sheet is up.
pub(crate) type Submit = fn(&mut MainView, &mut Window, &mut Context<MainView>);

/// One kind of sheet's behaviour.
pub(crate) trait SheetView {
    /// The sheet's content, with its key handlers (`esc`, `⏎`, …).
    fn render(&self, v: &MainView, kit: &Kit, cx: &mut Context<MainView>) -> Shown;
    /// Its title, when it changes with its state (the registry has the
    /// usual one).
    fn title(&self) -> Option<SharedString> {
        None
    }
    /// Its body copy, for a sheet that asks a question (the dialog's
    /// description, HIG 01:A4).
    fn description(&self) -> Option<SharedString> {
        None
    }
    /// What ⌘⏎ does; `None`: nothing (it never publishes under a sheet).
    fn submit(&self) -> Option<Submit> {
        None
    }
}

/// Typed access to a kind in the slot. Written by `sheets!` for each kind
/// in the registry; call it through [`SheetSlot`].
pub(crate) trait SheetKind: SheetView + Sized {
    fn peek(slot: &SheetSlot) -> Option<&Self>;
    fn peek_mut(slot: &mut SheetSlot) -> Option<&mut Self>;
    fn take_from(slot: &mut SheetSlot) -> Option<Self>;
    fn put_in(self, slot: &mut SheetSlot);
}

/// The main window's sheet: none, or one of the registry's kinds.
#[derive(Default)]
pub(crate) struct SheetSlot {
    open: Option<Sheet>,
    /// Counts opens: keys the slide-in animation, and tells a reply for an
    /// earlier sheet from one for this one.
    generation: usize,
}

impl SheetSlot {
    /// A sheet (or the Settings page) is up.
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The open sheet is a `T`.
    pub(crate) fn is<T: SheetKind>(&self) -> bool {
        T::peek(self).is_some()
    }

    pub(crate) fn get<T: SheetKind>(&self) -> Option<&T> {
        T::peek(self)
    }

    pub(crate) fn get_mut<T: SheetKind>(&mut self) -> Option<&mut T> {
        T::peek_mut(self)
    }

    /// Closes whatever is open, and hands it back if it was a `T`.
    pub(crate) fn take<T: SheetKind>(&mut self) -> Option<T> {
        T::take_from(self)
    }

    /// Opens `sheet` in place of any other.
    pub(crate) fn open<T: SheetKind>(&mut self, sheet: T) {
        self.generation += 1;
        sheet.put_in(self);
    }

    /// Closes the open sheet. `MainView::close_sheet` also puts focus back.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }

    /// Bumped by every `open`.
    pub(crate) fn generation(&self) -> usize {
        self.generation
    }

    /// What ⌘⏎ does under the open sheet (`None` also when none is open).
    pub(crate) fn submit(&self) -> Option<Submit> {
        self.open.as_ref().and_then(|s| s.view().submit())
    }
}

/// The pieces sheets share: keys drawn as caps, hints, headings, fields.
pub(crate) struct Kit<'a> {
    pub p: Palette,
    pub theme: &'a Theme,
    pub ui_font: &'a SharedString,
    pub body_font: &'a SharedString,
    /// The text is larger than designed: a row of keys wraps.
    pub large: bool,
}

impl Kit<'_> {
    pub(crate) fn kbd(&self, k: &'static str) -> Div {
        crate::theme_ext::kbd(div(), self.theme)
            .px(px(6.))
            .py(px(1.))
            .min_w(px(20.))
            .flex()
            .justify_center()
            .font_weight(FontWeight::MEDIUM)
            .ui_text(TextSize::Label)
            .child(k)
    }

    pub(crate) fn key_hint(&self, k: &'static str, label: &'static str) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(self.kbd(k))
            .map(|d| match self.large {
                true => d.child(div().min_w_0().child(label)),
                false => d.child(label),
            })
    }

    /// [`Kit::key_hint`] for what the sheet is for: the one its key does,
    /// in the accent beside the plain ones.
    pub(crate) fn main_hint(&self, k: &'static str, label: &'static str) -> Div {
        self.key_hint(k, label)
            .text_color(self.p.accent_text())
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// [`Kit::key_hint`]'s look on a control the caller made, so a click
    /// target has its role and name (HIG 01:A6):
    /// `a11y::button("sheet.delete", "Delete").map(|d| kit.key_button(d, "⏎", "delete"))`.
    pub(crate) fn key_button(
        &self,
        d: Stateful<Div>,
        k: &'static str,
        label: &'static str,
    ) -> Stateful<Div> {
        d.flex()
            .items_center()
            .gap(px(5.))
            .cursor_pointer()
            .child(self.kbd(k))
            .map(|d| match self.large {
                true => d.child(div().min_w_0().child(label)),
                false => d.child(label),
            })
    }

    pub(crate) fn keys_row(&self, items: Vec<Div>) -> Div {
        div()
            .mt(px(12.))
            .flex()
            .when(self.large, |d| d.flex_wrap())
            .gap(px(14.))
            .text_color(self.p.muted)
            .children(items)
    }

    pub(crate) fn heading(&self, s: String) -> Div {
        div()
            .mb(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .ui_text(TextSize::Body)
            .child(s)
    }

    pub(crate) fn input_box(&self, el: AnyElement) -> Div {
        crate::theme_ext::field_box(div(), self.theme)
            .px(px(10.))
            .py(px(8.))
            .ui_text(TextSize::Emphasis)
            .font_family(self.ui_font.clone())
            .child(el)
    }
}

impl MainView {
    /// The room a sheet leaves under itself, at most: the status bar stays
    /// in view (--- ux 0.29 --- AI on your blyg's keys sat on it).
    pub(crate) fn sheet_bottom_gap(&self) -> f32 {
        self.status_h() + 8.
    }

    /// The open sheet in its frame (or the Settings page), if one is up.
    pub(super) fn render_sheet(
        &self,
        ui_font: &SharedString,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.sheet.open.as_ref()?;
        let kit = Kit {
            p: self.palette,
            theme: &self.theme,
            ui_font,
            body_font,
            large: self.prefs.ui_scale.is_large(),
        };
        let (width, content) = match sheet.view().render(self, &kit, cx) {
            Shown::Sheet(width, content) => (width, content),
            Shown::Page(page) => return Some(page),
        };

        let generation = self.sheet.generation;
        let mark = self.tour_mark(&self.onboarding.sheet_at, cx);
        Some(
            div()
                // --- onboarding --- the tour's ring goes round it.
                .on_children_prepainted(move |bounds, _, cx| {
                    if let Some(b) = bounds.first() {
                        mark(*b, cx);
                    }
                })
                .absolute()
                .top(px(self.titlebar_h()))
                .left_0()
                // --- browser macros --- beside the side pane, not over it
                .right(self.macro_sheet_right().unwrap_or(px(0.)))
                // A tall sheet stops short of the window's bottom and
                // scrolls, so its keys stay reachable.
                .bottom(px(self.sheet_bottom_gap()))
                .flex()
                .justify_center()
                .items_start()
                .child(crate::app::delight::sheet_in(
                    crate::a11y::dialog("sheet.dialog", sheet.title())
                        .map(|d| crate::a11y::keeps_tab(d, &self.tab.sheet)) // --- tab order ---
                        .when_some(sheet.description(), |d, s| d.aria_description(s))
                        .debug_selector(|| "sheet".into())
                        .occlude()
                        .w(len(width))
                        .max_w(relative(0.92))
                        .max_h_full()
                        .scrolls_y()
                        // A sheet whose body scrolls on its own (`min_h_0`)
                        // shrinks to fit, so its keys stay in view.
                        .flex()
                        .flex_col()
                        .map(|d| crate::theme_ext::sheet(d, &self.theme))
                        .px(px(18.))
                        .py(px(16.))
                        .font_family(ui_font.clone())
                        .ui_text(TextSize::Body)
                        .child(content),
                    ("sheet-in", generation),
                    "sheet",
                ))
                .into_any_element(),
        )
    }
}
