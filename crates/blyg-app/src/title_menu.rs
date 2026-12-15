//! The title row's own menus, for a window too narrow for its parts (HIG
//! `01:A17`: larger text makes more windows narrow):
//!
//! - "»", at the toolbar's end, holds the buttons the row has no room for,
//!   as a Mac toolbar's own overflow does (HIG "Toolbars").
//! - The view switcher's one button, named for the view that shows, when
//!   even the toolbar's "»" has no room beside its four.
//!
//! An item says what the control it stands for would: its icon, its key, a
//! tick when it is on, and why it can't be used.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BUTTON_H, Button, ICON, PAD_ICON, Screen, TOGGLES, icon_color, icon_svg};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::type_scale::{TextSize, UiText as _, len};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleMenu {
    /// "»".
    Tools,
    Views,
}

/// The open menu, and its watch for Esc, which closes it before anything
/// else sees the key (the omnibar's field would take it). One for the app,
/// as there is one main window.
#[derive(Default)]
struct Open(Option<(TitleMenu, Subscription)>);

impl Global for Open {}

fn open_menu(cx: &App) -> Option<TitleMenu> {
    cx.try_global::<Open>()?.0.as_ref().map(|(m, _)| *m)
}

pub(crate) fn is_open(cx: &App) -> bool {
    open_menu(cx).is_some()
}

fn set_open(menu: Option<TitleMenu>, window: &mut Window, cx: &mut App) {
    let open = menu.map(|m| {
        let esc = cx.intercept_keystrokes(|ev, window, cx| {
            if ev.keystroke.key == "escape" {
                set_open(None, window, cx);
                cx.stop_propagation();
            }
        });
        (m, esc)
    });
    cx.set_global(Open(open));
    window.refresh();
}

/// A click on the button of `which`.
fn toggle(which: TitleMenu) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |_, window, cx| {
        cx.stop_propagation();
        let open = open_menu(cx) == Some(which);
        set_open((!open).then_some(which), window, cx);
    }
}

type Run = Rc<dyn Fn(&mut MainView, &mut Window, &mut Context<MainView>)>;

/// One item: a tool's or a view's.
struct Entry {
    /// Its accessibility id, and its `debug_selector`.
    id: String,
    label: &'static str,
    icon: Option<&'static str>,
    key: Option<String>,
    on: bool,
    /// Why it can't be used.
    reason: Option<String>,
    run: Run,
}

/// How wide the one button for the views is around its `label`.
pub(super) fn views_width(label: f32, scale: f32) -> f32 {
    label + 18. + 4. + CHEVRON * scale
}

const CHEVRON: f32 = 10.;

impl MainView {
    /// "»", with the tools `hidden` from the row.
    pub(super) fn render_more_tools(
        &self,
        hidden: Vec<Button>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entries = hidden.into_iter().map(|b| Entry {
            id: format!("more-tools.{}", b.action),
            label: b.label,
            icon: Some(b.icon),
            key: crate::keymap::action_glyphs(b.action),
            on: b.active && TOGGLES.contains(&b.action),
            reason: b.reason,
            run: Rc::new(move |this, window, cx| this.toolbar_click(b.action, window, cx)),
        });
        let button = crate::a11y::button("toolbar.more", "More tools")
            .on_click(toggle(TitleMenu::Tools))
            .debug_selector(|| "tb-more".into())
            .px(px(PAD_ICON))
            .ui_text(TextSize::Emphasis)
            .child(div().w(len(ICON)).flex().justify_center().child("»"));
        let menu = crate::a11y::menu("more-tools.menu", "More tools");
        self.title_menu(TitleMenu::Tools, button, menu, entries.collect(), cx)
    }

    /// The views as one button, named for the one that shows.
    pub(crate) fn render_views_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.reading.view;
        let entries = Screen::ALL.iter().map(|&v| Entry {
            id: format!("views.{}", v.label().to_lowercase()),
            label: v.label(),
            icon: None,
            key: crate::keymap::action_glyphs(v.action()),
            on: v == now,
            reason: None,
            run: Rc::new(move |this, window, cx| {
                if this.reading.view != v {
                    this.show_view(v, window, cx);
                }
            }),
        });
        let button = crate::a11y::button("view.menu", format!("View: {}", now.label()))
            .on_click(toggle(TitleMenu::Views))
            .debug_selector(|| "view-menu".into())
            .px(px(9.))
            .gap(px(4.))
            .child(now.label())
            .child(
                crate::a11y::decorative()
                    .w(len(CHEVRON))
                    .text_center()
                    .ui_text(TextSize::Caption)
                    .child("▾"),
            );
        let menu = crate::a11y::menu("views.menu", "Views");
        self.title_menu(TitleMenu::Views, button, menu, entries.collect(), cx)
    }

    /// `button`, dressed for the title row, opening `menu` under itself.
    fn title_menu(
        &self,
        which: TitleMenu,
        button: Stateful<Div>,
        menu: Stateful<Div>,
        entries: Vec<Entry>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_bar();
        let open = open_menu(cx) == Some(which);
        let hover = p.bar_hover();
        let button_at = Rc::new(Cell::new(Bounds::default()));
        let pressed_at = button_at.clone();
        let menu = open.then(|| {
            let menu = menu
                .occlude()
                .p(px(4.))
                .map(|d| crate::theme_ext::popover(d, &self.theme))
                .font_family(self.prefs.ui().family)
                .ui_text(TextSize::CalloutLarge)
                // A press on the button is left to the button, which closes
                // the menu too: closed here, its click would open it again.
                .on_mouse_down_out(move |ev, window, cx| {
                    if !pressed_at.get().contains(&ev.position) {
                        set_open(None, window, cx);
                    }
                })
                .children(entries.into_iter().map(|e| self.title_menu_item(e, cx)));
            self.drop_menu(None, menu)
        });
        div()
            .flex_none()
            .relative()
            .child(
                button
                    .aria_expanded(open)
                    .h(len(BUTTON_H))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(p.ink)
                    .when(open, |d| d.bg(hover))
                    .hover(|s| s.bg(hover))
                    .child(
                        canvas(move |b, _, _| button_at.set(b), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    ),
            )
            .children(menu.map(|m| {
                // From the title bar's foot, which is under the button's by
                // half of what the bar is higher.
                let gap = (self.titlebar_h() - BUTTON_H * self.prefs.ui_scale.get()) / 2.;
                div().absolute().top_full().left_0().pt(px(gap)).child(m)
            }))
            .into_any_element()
    }

    fn title_menu_item(&self, e: Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.palette.on_page();
        let enabled = e.reason.is_none();
        let icon_ink = icon_color(&p, enabled, e.on);
        let (id, run) = (e.id.clone(), e.run);
        crate::a11y::menu_item(SharedString::from(e.id), e.label)
            .debug_selector(move || id.clone())
            .when(e.on, |d| d.aria_toggled(gpui_kit::accesskit::Toggled::True))
            .ax_disabled(!enabled)
            .when_some(e.reason, |d, why| d.aria_description(why))
            .when_some(e.key.clone(), |d, k| d.aria_keyshortcuts(k))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(self.theme.corner(5.)))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_color(if enabled { p.ink } else { p.muted })
            .when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(p.hover())))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if enabled {
                    set_open(None, window, cx);
                    run(this, window, cx);
                }
            }))
            .child(
                crate::a11y::decorative()
                    .w(len(10.))
                    .flex_none()
                    .child(if e.on { "✓" } else { "" }),
            )
            .children(e.icon.and_then(icon_svg).map(|bytes| {
                svg()
                    .data(bytes)
                    .size(len(ICON))
                    .flex_none()
                    .text_color(icon_ink)
            }))
            .child(div().flex_1().whitespace_nowrap().child(e.label))
            .when_some(e.key, |d, k| {
                d.child(div().flex_none().pl(px(16.)).text_color(p.muted).child(k))
            })
    }
}
