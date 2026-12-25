//! The title row's own menus, for a window too narrow for its parts (HIG
//! `01:A17`: larger text makes more windows narrow):
//!
//! - "»", at the toolbar's end, holds the buttons the row has no room for,
//!   as a Mac toolbar's own overflow does (HIG "Toolbars").
//! - The view switcher's one button, named for the view that shows, when
//!   even the toolbar's "»" has no room beside its four.
//!
//! Where the title has no room either, the first of them that shows has the
//! active blyg at its top, to switch it, as the title does.
//!
//! An item says what the control it stands for would: its icon, its key, a
//! tick when it is on, and why it can't be used.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Button, Fit, ICON, PAD_ICON, Screen, TOGGLES, icon_color, icon_svg, item_h};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::theme::MENU_PAD;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleMenu {
    /// "»".
    Tools,
    Views,
}

/// The open menu. One for the app, as there is one main window.
#[derive(Default)]
struct Open(Option<OpenMenu>);

struct OpenMenu {
    menu: TitleMenu,
    /// Its window.
    window: AnyWindowHandle,
    /// The view it was opened over.
    view: Screen,
    /// Its watch for Esc, which closes it before anything else sees the key
    /// (the omnibar's field would take it).
    _esc: Subscription,
}

impl Global for Open {}

fn open_menu(cx: &App) -> Option<TitleMenu> {
    let open = cx.try_global::<Open>()?.0.as_ref()?;
    cx.windows().contains(&open.window).then_some(open.menu)
}

/// Whether one is open, and so drawn: each frame closes one whose button
/// isn't there ([`MainView::title_menu_frame`]), and a closed window has
/// none.
pub(crate) fn is_open(cx: &App) -> bool {
    open_menu(cx).is_some()
}

fn close(window: &mut Window, cx: &mut App) {
    cx.set_global(Open(None));
    window.refresh();
}

/// Closes the menu on Esc in its own window, with no modifier held.
fn watch_esc(menu_in: AnyWindowHandle, cx: &mut App) -> Subscription {
    cx.intercept_keystrokes(move |ev, window, cx| {
        let k = &ev.keystroke;
        let bare = !(k.modifiers.control || k.modifiers.alt || k.modifiers.shift);
        if bare && k.key == "escape" && window.window_handle() == menu_in {
            close(window, cx);
            cx.stop_propagation();
        }
    })
}

/// A click on the button of `which`.
fn toggle(which: TitleMenu, view: Screen) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |_, window, cx| {
        cx.stop_propagation();
        if open_menu(cx) == Some(which) {
            return close(window, cx);
        }
        let menu_in = window.window_handle();
        let esc = watch_esc(menu_in, cx);
        cx.set_global(Open(Some(OpenMenu {
            menu: which,
            window: menu_in,
            view,
            _esc: esc,
        })));
        window.refresh();
    }
}

type Run = Rc<dyn Fn(&mut MainView, &mut Window, &mut Context<MainView>)>;

/// One item: a tool's or a view's.
struct Entry {
    /// Its accessibility id, and its `debug_selector`.
    id: String,
    label: SharedString,
    /// It stands apart from those under it.
    apart: bool,
    icon: Option<&'static str>,
    key: Option<String>,
    on: bool,
    /// One of a choice, as the views are, not a command.
    choice: bool,
    /// Something new is there.
    new: bool,
    /// Why it can't be used.
    reason: Option<String>,
    run: Run,
}

/// How wide the one button for the views is around its `label`.
/// (With room for the dot that says something is new.)
pub(super) fn views_width(label: f32, scale: f32) -> f32 {
    label + 18. + 4. + CHEVRON * scale + 9.
}

const CHEVRON: f32 = 10.;

impl MainView {
    /// Each frame, before the web views are placed (an open menu hides
    /// them): closes the open menu if its button isn't drawn now, or the
    /// user is at something else (another view, a sheet, another window).
    pub(crate) fn title_menu_frame(&self, window: &Window, cx: &mut App) {
        let Some(open) = cx.try_global::<Open>().and_then(|o| o.0.as_ref()) else {
            return;
        };
        let has_button = match open.menu {
            TitleMenu::Tools => {
                let fit = self.toolbar_fit(window, cx).filter(|_| !self.focus_on());
                matches!(fit, Some((Fit::More { .. }, _)))
            }
            TitleMenu::Views => self.views_fold(window),
        };
        let sheet = self.sheet.is_open()
            || self.cmd_palette.open.is_some()
            || self.ai.has_overlay()
            || self.ext.has_overlay()
            || self.reading.sheet.is_some()
            || self.onboarding.flow.is_some()
            || self.profile_sheet_open();
        let stays = has_button
            && !sheet
            && open.view == self.reading.view
            && open.window == window.window_handle()
            && crate::theme_inactive::active(window);
        if !stays {
            cx.set_global(Open(None));
        }
    }

    /// The mark of a view with something new in it.
    fn new_dot(ink: Hsla, selector: String) -> Div {
        let dot = div().size(px(5.)).flex_none().capsule().bg(ink);
        dot.debug_selector(move || selector)
    }

    /// What the title would be: the active blyg, to switch it.
    fn blyg_entry(&self, menu: &str, cx: &App) -> Option<Entry> {
        let host = crate::app::switcher::active_host(cx)?;
        Some(Entry {
            id: format!("{menu}.blyg"),
            label: format!("Blyg: {host}…").into(),
            apart: true,
            icon: None,
            key: crate::keymap::action_glyphs("ShowBlygSwitcher"),
            on: false,
            choice: false,
            new: false,
            reason: None,
            run: Rc::new(|this, window, cx| this.toggle_blyg_switcher(false, window, cx)),
        })
    }

    /// "»", with the tools `hidden` from the row. (It shows only where the
    /// title doesn't: `Fit::title`.)
    pub(super) fn render_more_tools(
        &self,
        hidden: Vec<Button>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tools = hidden.into_iter().map(|b| Entry {
            id: format!("more-tools.{}", b.action),
            label: b.name.into(),
            apart: false,
            icon: Some(b.icon),
            key: crate::keymap::action_glyphs(b.key_action),
            on: b.active && TOGGLES.contains(&b.action),
            choice: false,
            new: false,
            reason: b.reason,
            run: Rc::new(move |this, window, cx| this.toolbar_click(b.action, window, cx)),
        });
        let entries = self.blyg_entry("more-tools", cx).into_iter().chain(tools);
        let button = crate::a11y::button("toolbar.more", "More tools")
            .on_click(toggle(TitleMenu::Tools, self.reading.view))
            .debug_selector(|| "tb-more".into())
            .px(px(PAD_ICON))
            .ui_text(TextSize::Emphasis)
            .child(div().w(len(ICON)).flex().justify_center().child("»"));
        let menu = crate::a11y::menu("more-tools.menu", "More tools");
        self.title_menu(TitleMenu::Tools, button, menu, entries.collect(), cx)
    }

    /// The views as one button, named for the one that shows.
    pub(crate) fn render_views_button(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.reading.view;
        let toolbar = self.toolbar_fit(window, cx).filter(|_| !self.focus_on());
        let more = matches!(toolbar, Some((Fit::More { .. }, _)));
        let title = self.title_shown(toolbar.as_ref(), window, cx);
        let blyg = (!more && !title).then(|| self.blyg_entry("views", cx));
        let views = Screen::ALL.iter().map(|&v| Entry {
            id: format!("views.{}", v.label().to_lowercase()),
            label: v.label().into(),
            apart: false,
            icon: None,
            key: crate::keymap::action_glyphs(v.action()),
            on: v == now,
            choice: true,
            new: self.view_has_new(v),
            reason: None,
            run: Rc::new(move |this, window, cx| {
                if this.reading.view != v {
                    this.show_view(v, window, cx);
                }
            }),
        });
        let entries = blyg.flatten().into_iter().chain(views);
        // On the window's ground, as the views' tabs are (HIG 03:L-B).
        let dot_ink = self.palette.on_page().accent;
        let new = Screen::ALL.iter().any(|&v| self.view_has_new(v));
        let button = crate::a11y::button("view.menu", format!("View: {}", now.label()))
            .on_click(toggle(TitleMenu::Views, now))
            .debug_selector(|| "view-menu".into())
            .when(new, |d| d.aria_description("new"))
            .px(px(9.))
            .gap(px(4.))
            .child(now.label())
            .when(new, |d| {
                d.child(Self::new_dot(dot_ink, "view-menu-new".into()))
            })
            .child(
                crate::a11y::decorative()
                    .w(len(CHEVRON))
                    .flex()
                    .justify_center()
                    .child(super::chevron(true, 10., self.palette.ink)),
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
        // "»" sits on the toolbar's last group; the views' button on the
        // window's own ground (HIG 03:L-B).
        let (p, hover, corner) = match which {
            TitleMenu::Tools => {
                let p = self.palette.on_bar();
                (p, p.bar_hover(), self.theme.radii().bar_item)
            }
            TitleMenu::Views => {
                let p = self.palette.on_page();
                (p, p.hover(), self.theme.radii().bar_group)
            }
        };
        let open = open_menu(cx) == Some(which);
        let button_at = Rc::new(Cell::new(Bounds::default()));
        let pressed_at = button_at.clone();
        let menu = open.then(|| {
            let menu = menu
                .occlude()
                .p(px(MENU_PAD))
                .map(|d| crate::theme_ext::popover(d, &self.theme))
                .font_family(self.prefs.ui().family)
                .ui_text(TextSize::CalloutLarge)
                // A press on the button is left to the button, which closes
                // the menu too: closed here, its click would open it again.
                .on_mouse_down_out(move |ev, window, cx| {
                    if !pressed_at.get().contains(&ev.position) {
                        close(window, cx);
                    }
                })
                .children(entries.into_iter().flat_map(|e| {
                    let rule = e.apart.then(|| {
                        let rule = div().mx(px(8.)).my(px(4.)).h(px(crate::theme::RULE_W));
                        rule.bg(self.palette.divider).into_any_element()
                    });
                    let item = self.title_menu_item(e, cx).into_any_element();
                    [Some(item), rule].into_iter().flatten()
                }));
            self.drop_menu(None, menu)
        });
        div()
            .flex_none()
            .relative()
            .child(
                button
                    .aria_expanded(open)
                    .h(px(item_h(self.prefs.ui_scale)))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .corner(corner)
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
                let gap = (self.titlebar_h() - item_h(self.prefs.ui_scale)) / 2.;
                div().absolute().top_full().left_0().pt(px(gap)).child(m)
            }))
            .into_any_element()
    }

    fn title_menu_item(&self, e: Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.palette.on_page();
        let enabled = e.reason.is_none();
        let icon_ink = icon_color(&p, enabled, e.on);
        let (id, dot_id, run) = (e.id.clone(), format!("{}-new", e.id), e.run);
        crate::a11y::menu_item(SharedString::from(e.id), e.label.clone())
            .debug_selector(move || id.clone())
            .when(e.choice, |d| d.role(Role::MenuItemRadio))
            .when(e.on || e.choice, |d| d.aria_toggled(e.on.into()))
            .when(e.new, |d| d.aria_description("new"))
            .ax_disabled(!enabled)
            .when_some(e.reason, |d, why| d.aria_description(why))
            .when_some(e.key.clone(), |d, k| d.aria_keyshortcuts(k))
            .px(px(8.))
            .py(px(4.))
            // An address can be wider than the window, less the menu's
            // margin, padding and edge on both sides.
            .max_w(self.nearby.window.width - px(2. * (8. + MENU_PAD + 1.)))
            .corner(self.theme.radii().menu_row)
            .flex()
            .items_center()
            .gap(px(6.))
            .text_color(if enabled { p.ink } else { p.muted })
            .when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(p.hover())))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if enabled {
                    close(window, cx);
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
            .child(
                div()
                    .flex_1()
                    .when(e.apart, |d| {
                        d.min_w_0()
                            .truncate()
                            .debug_selector(|| "title-menu-words".into())
                    })
                    .whitespace_nowrap()
                    .child(e.label),
            )
            .when(e.new, |d| d.child(Self::new_dot(p.accent, dot_id)))
            .when_some(e.key, |d, k| {
                let key = div().flex_none().pl(px(16.)).text_color(p.muted);
                d.child(
                    key.child(k)
                        .when(e.apart, |d| d.debug_selector(|| "title-menu-key".into())),
                )
            })
    }
}
