//! Windows has no global menu bar, so the menus `main::menus` gives macOS
//! would be out of reach there, and with them the actions that have no key
//! (Subscribe…, Site Settings…, Open Config File…). This adds a "Menu"
//! button to the title strip, in the space macOS keeps for the traffic
//! lights, that opens every item of those same menus (read back with
//! `get_menus`) with the key each one is bound to.
//!
//! Windows only; `app.rs` calls it through `crate::platform`.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::app::bars::titlebar_h;
use crate::theme::{Palette, Radius};
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiScale, UiText as _, len};

/// Whether the menu is open (one per app: there is one main window).
#[derive(Default)]
struct MenuOpen(bool);

impl Global for MenuOpen {}

/// Whether the menu is open (`platform::menu_open`).
pub fn is_open(cx: &App) -> bool {
    cx.try_global::<MenuOpen>().is_some_and(|m| m.0)
}

fn set_open(open: bool, window: &mut Window, cx: &mut App) {
    cx.set_global(MenuOpen(open));
    window.refresh();
}

/// Esc closes the open menu, before anything else sees the key (the search
/// field would otherwise take it). Once, at startup (`platform::init`).
pub fn init(cx: &mut App) {
    cx.intercept_keystrokes(|ev, window, cx| {
        let k = &ev.keystroke;
        let bare = !(k.modifiers.control || k.modifiers.alt || k.modifiers.shift);
        if bare && k.key == "escape" && is_open(cx) {
            set_open(false, window, cx);
            cx.stop_propagation();
        }
    })
    .detach();
}

/// The "Menu" button, over the left end of the title strip.
pub fn button(p: Palette, window: &Window, cx: &App) -> AnyElement {
    let open = is_open(cx);
    // It lies on the window's ground: the title row has none of its own
    // (HIG 03:L-B).
    let p = p.on_page();
    div()
        .id("windows-menu-button")
        .absolute()
        .top_0()
        .left(px(8.))
        .h(px(titlebar_h(UiScale::of(window))))
        .flex()
        .items_center()
        .child(
            crate::a11y::toggle("windows_menu.open", "Menu", open)
                .px(px(9.))
                .py(px(3.))
                .corner(Radius::WINDOWS_CONTROL)
                .ui_text(TextSize::Callout)
                .text_color(p.ink)
                .when(open, |d| d.selected_on(&p, p.sel))
                .hover(|s| s.bg(p.hover()))
                .cursor_pointer()
                .child("Menu")
                .on_click(|_, window, cx| set_open(!is_open(cx), window, cx)),
        )
        .into_any_element()
}

/// The open menu: every menu's items under its name, with their keys.
pub fn panel(p: Palette, window: &Window, cx: &App) -> Option<AnyElement> {
    if !is_open(cx) {
        return None;
    }
    let menus = cx.get_menus().unwrap_or_default();
    let top = titlebar_h(UiScale::of(window));
    let viewport = window.viewport_size();
    let max_h = (viewport.height - px(top + 16.)).max(px(120.));
    let mut list = crate::a11y::menu("windows_menu.list", "Menu")
        .flex()
        .flex_col()
        .max_h(max_h)
        .py(px(4.));
    let mut n = 0;
    for menu in &menus {
        list = add_menu(list, menu, p, window, &mut n);
    }
    let panel = div()
        .absolute()
        .top(px(top))
        .left(px(8.))
        .w(len(300.))
        .max_w(viewport.width - px(16.))
        .bg(p.bg)
        .border_1()
        .border_color(p.line)
        .corner(Radius::WINDOWS_MENU)
        .shadow_lg()
        .occlude()
        .ui_text(TextSize::CalloutLarge)
        .on_mouse_down_out(|_, window, cx| set_open(false, window, cx))
        .child(list.scrolls_y());
    Some(deferred(panel).with_priority(2).into_any_element())
}

fn add_menu(
    mut list: Stateful<Div>,
    menu: &OwnedMenu,
    p: Palette,
    window: &Window,
    n: &mut usize,
) -> Stateful<Div> {
    list = list.child(
        div()
            .px(px(12.))
            .pt(px(8.))
            .pb(px(2.))
            .ui_text(TextSize::Small)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .child(menu.name.clone()),
    );
    for item in &menu.items {
        match item {
            OwnedMenuItem::Separator => {
                list = list.child(div().mx(px(12.)).my(px(4.)).h(px(1.)).bg(p.line));
            }
            OwnedMenuItem::Submenu(sub) => list = add_menu(list, sub, p, window, n),
            OwnedMenuItem::SystemMenu(_) => {}
            OwnedMenuItem::Action {
                name,
                action,
                disabled,
                checked,
                ..
            } => {
                *n += 1;
                let key = window
                    .highest_precedence_binding_for_action(&**action)
                    .and_then(|b| {
                        b.keystrokes()
                            .first()
                            .map(|k| crate::keymap::glyphs(&k.unparse(OperatingSystem::Windows)))
                    })
                    .unwrap_or_default();
                let run = action.boxed_clone();
                let disabled = *disabled;
                // A toggle's state (HIG *menus* › Toggled items): a check
                // mark in a column every item keeps, and said as checked.
                let checked = *checked;
                let mark = div()
                    .w(crate::type_scale::len(12.))
                    .flex_none()
                    .child(if checked { "✓" } else { "" });
                list = list.child(
                    crate::a11y::menu_item(("windows_menu.item", *n), name.clone())
                        .when(checked, |d| {
                            d.aria_toggled(gpui_kit::accesskit::Toggled::True)
                        })
                        .ax_disabled(disabled)
                        .mx(px(4.))
                        .px(px(8.))
                        .py(px(4.))
                        .corner(Radius::WINDOWS_CONTROL)
                        .flex()
                        .justify_between()
                        .gap(px(12.))
                        .text_color(if disabled { p.muted } else { p.ink })
                        .when(!disabled, |d| d.cursor_pointer().hover(|s| s.bg(p.hover())))
                        // A disabled item's click does nothing.
                        .on_click(move |_, window, cx| {
                            if disabled {
                                return;
                            }
                            set_open(false, window, cx);
                            window.dispatch_action(run.boxed_clone(), cx);
                        })
                        .child(div().flex().gap(px(4.)).child(mark).child(name.clone()))
                        .child(div().text_color(p.muted).child(key)),
                );
            }
        }
    }
    list
}
