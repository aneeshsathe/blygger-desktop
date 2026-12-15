//! A screen reader reaches a control that is out of view (HIG 01): "scroll
//! this into view" scrolls to it, and a press shows it and then presses it.
//!
//! GPUI has no answer to the first, and for a press clicks the middle of
//! where the control is laid out. Out of view that is a press on whatever
//! else is drawn there.
//!
//! # Shape: scrollers say they are, controls look around them
//!
//! - What scrolls is made to with [`Scrolls::scrolls_y`] (never GPUI's
//!   `.overflow_y_scroll()`, which clippy refuses), and a virtual list is
//!   put in [`in_list`] or [`in_uniform_list`]. While one lays out what is
//!   in it, it is on a stack.
//! - Every control constructor of `a11y` ends in [`reachable`], which notes
//!   where the control is, what clips it and that stack, and answers the
//!   two requests from them. So a new control or a new scroller has nothing
//!   more to do.
//! - All of it only while a screen reader reads the window ([`frame`], at
//!   the top of each window's `render`): otherwise a control costs a look at
//!   a flag, and nothing is added to it.
//!
//! A press is still a click, at the control's middle or, where something in
//! the control or its scroller covers that, at a part of it that can be
//! clicked. One that shows none after scrolling (under a sheet) isn't
//! pressed.
//!
//! # What it doesn't do
//!
//! - A text field isn't a constructor's element ([`crate::a11y::text_field`]
//!   names the editor's own), so it doesn't answer "scroll this into view".
//! - A row of a virtual list leaves "scroll into view" to the list
//!   (`ax_reveal`), which also shows a strip of its neighbours.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::accesskit::Action;
use gpui_kit::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, InteractiveElement, Interactivity, LayoutId, ListState, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement, Pixels, PlatformInput, Point, ScrollHandle,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, UniformListScrollHandle, Window,
    WindowId, canvas, point, px,
};

thread_local! {
    /// The window being drawn is read by a screen reader.
    static READ: Cell<bool> = const { Cell::new(false) };
    /// What scrolls around the element being prepainted, outermost first.
    static AROUND: RefCell<Vec<Around>> = const { RefCell::new(Vec::new()) };
    /// A press waiting for the frame that shows its control.
    static NEXT: RefCell<Option<(WindowId, ElementId)>> = const { RefCell::new(None) };
    #[cfg(test)]
    static NOTED: Cell<usize> = const { Cell::new(0) };
    /// Windows are drawn as if no screen reader read them.
    #[cfg(test)]
    static UNREAD: Cell<bool> = const { Cell::new(false) };
}

/// Goes at the top of each window's `render`, before its controls are made.
pub fn frame(window: &Window) {
    let read = window.is_a11y_active();
    #[cfg(test)]
    let read = read && !UNREAD.get();
    READ.set(read);
}

/// While `draw` runs, controls offer what GPUI has them offer: a press for
/// a click handler.
#[cfg(test)]
pub(crate) fn unanswered<R>(draw: impl FnOnce() -> R) -> R {
    UNREAD.set(true);
    let out = draw();
    UNREAD.set(false);
    out
}

/// How many controls' places have been noted.
#[cfg(test)]
pub(crate) fn noted() -> usize {
    NOTED.get()
}

/// What scrolls around a control, and how far it had when that was drawn:
/// known once it is laid out (a list can't be asked while it is).
#[derive(Clone)]
struct Around {
    scroll: Scroll,
    drawn: Rc<Cell<Point<Pixels>>>,
}

/// Something that scrolls.
#[derive(Clone)]
enum Scroll {
    Area {
        handle: ScrollHandle,
        down: bool,
    },
    /// Rows of one height.
    Rows(UniformListScrollHandle),
    List(ListState),
}

impl Scroll {
    fn offset(&self) -> Point<Pixels> {
        match self {
            Scroll::Area { handle, .. } => handle.offset(),
            Scroll::Rows(h) => h.0.borrow().base_handle.offset(),
            Scroll::List(l) => l.scroll_px_offset_for_scrollbar(),
        }
    }

    /// Where its contents show.
    fn view(&self) -> Bounds<Pixels> {
        match self {
            Scroll::Area { handle, .. } => handle.bounds(),
            Scroll::Rows(h) => h.0.borrow().base_handle.bounds(),
            Scroll::List(l) => l.viewport_bounds(),
        }
    }

    /// Scrolls as far as it takes to show `at`.
    fn show(&self, at: Bounds<Pixels>) {
        let view = self.view();
        let (x, y) = (
            crate::ax_reveal::by(
                at.left() - view.left(),
                at.right() - view.left(),
                view.size.width,
            ),
            crate::ax_reveal::by(
                at.top() - view.top(),
                at.bottom() - view.top(),
                view.size.height,
            ),
        );
        let area = |handle: &ScrollHandle, x, y| {
            let (off, most) = (handle.offset(), handle.max_offset());
            handle.set_offset(point(
                (off.x - x).clamp(-most.x, px(0.)),
                (off.y - y).clamp(-most.y, px(0.)),
            ));
        };
        match self {
            Scroll::Area { handle, down: true } => area(handle, px(0.), y),
            Scroll::Area { handle, .. } => area(handle, x, px(0.)),
            Scroll::Rows(h) => area(&h.0.borrow().base_handle, px(0.), y),
            Scroll::List(l) => l.scroll_by(y),
        }
    }

    /// Draws `contents` as what is in it.
    fn around<R>(scroll: Option<&Scroll>, contents: impl FnOnce() -> R) -> R {
        let Some(scroll) = scroll.filter(|_| READ.get()) else {
            return contents();
        };
        let drawn: Rc<Cell<Point<Pixels>>> = Rc::default();
        let around = Around {
            scroll: scroll.clone(),
            drawn: drawn.clone(),
        };
        AROUND.with_borrow_mut(|a| a.push(around));
        let out = contents();
        AROUND.with_borrow_mut(|a| a.pop());
        drawn.set(scroll.offset());
        out
    }
}

/// A control's border, which what notes its place is laid out inside of.
const BORDER: Pixels = px(1.);

/// Where a control was drawn.
struct Place {
    /// Within its border.
    at: Bounds<Pixels>,
    hitbox: Hitbox,
    /// What scrolls around it, outermost first.
    around: Vec<Around>,
}

impl Place {
    /// Scrolls what is around it, from the inside, to show it. Whether that
    /// moved anything. (It may have scrolled since it was drawn.)
    fn reveal(&self) -> bool {
        let (mut at, mut moved) = (self.at, false);
        for Around { scroll, drawn } in self.around.iter().rev() {
            let (before, drawn) = (scroll.offset(), drawn.get());
            at.origin += before - drawn;
            let view = scroll.view();
            if at.intersect(&view) != at {
                scroll.show(at.dilate(BORDER));
            }
            let by = scroll.offset() - before;
            moved |= by.x.abs() > px(0.5) || by.y.abs() > px(0.5) || before != drawn;
            at.origin += by;
            // What is around that shows as much of it as that does.
            at = at.intersect(&view);
        }
        moved
    }

    /// Where a click lands on it: its middle, or else a part that nothing
    /// covers.
    fn clickable(&self, window: &Window) -> Option<Point<Pixels>> {
        let shown = self.at.intersect(&self.hitbox.content_mask.bounds);
        let within = |b: Bounds<Pixels>, x: f32, y: f32| {
            b.origin + point(b.size.width * x, b.size.height * y)
        };
        let middle = within(self.at, 0.5, 0.5);
        let parts = [0.5, 0.1, 0.9].map(|y| [0.5, 0.1, 0.9].map(|x| within(shown, x, y)));
        std::iter::once(middle)
            .chain(parts.into_iter().flatten())
            .find(|p| self.hitbox.is_hovered_at(*p, window))
    }

    fn click(&self, window: &mut Window, cx: &mut App) {
        let Some(position) = self.clickable(window) else {
            return;
        };
        let (button, click_count) = (MouseButton::Left, 1);
        let down = MouseDownEvent {
            button,
            position,
            click_count,
            ..Default::default()
        };
        let up = MouseUpEvent {
            button,
            position,
            click_count,
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    }
}

/// Presses the control `id`, at `place`, or once it shows there.
fn press(id: &ElementId, place: &Place, window: &mut Window, cx: &mut App) {
    NEXT.set(None);
    let shows = place
        .hitbox
        .content_mask
        .bounds
        .contains(&place.at.center());
    if shows || !place.reveal() {
        return place.click(window, cx);
    }
    let next = (window.window_handle().window_id(), id.clone());
    NEXT.set(Some(next.clone()));
    window.refresh();
    // Gone by the next frame: it isn't pressed when it comes back.
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, _| {
            NEXT.with_borrow_mut(|n| n.take_if(|n| *n == next));
        });
    });
}

/// Notes a control's place as it is drawn, and presses it if it was waited
/// for.
fn note(
    id: ElementId,
    place: Rc<RefCell<Option<Place>>>,
) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) {
    move |at, window, cx| {
        #[cfg(test)]
        NOTED.set(NOTED.get() + 1);
        let around = AROUND.with_borrow(Clone::clone);
        let hitbox = window.insert_hitbox(at, HitboxBehavior::Normal);
        place.replace(Some(Place { at, hitbox, around }));
        let here = window.window_handle().window_id();
        let due = NEXT.with_borrow_mut(|n| n.take_if(|n| n.0 == here && n.1 == id).is_some());
        if due {
            let place = place.clone();
            window.defer(cx, move |window, cx| {
                if let Some(place) = &*place.borrow() {
                    place.click(window, cx);
                }
            });
        }
    }
}

/// What a control answers of a screen reader's requests.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Answers {
    /// Both.
    All,
    /// A row's: its list shows it, when that is a virtual one.
    Row,
    /// What its own handler does is its press.
    Shown,
}

/// `el`, the control `id`, answering a screen reader's requests when one
/// reads the window.
pub(super) fn reachable(el: Stateful<Div>, id: ElementId, answers: Answers) -> Stateful<Div> {
    if !READ.get() {
        return el;
    }
    let place: Rc<RefCell<Option<Place>>> = Rc::default();
    let (noted, shown, pressed) = (note(id.clone(), place.clone()), place.clone(), place);
    let show = move |window: &mut Window, _: &mut App| {
        let place = shown.borrow();
        let Some(place) = place.as_ref() else { return };
        let listed = matches!(
            place.around.last().map(|a| &a.scroll),
            Some(Scroll::Rows(_) | Scroll::List(_))
        );
        if !(answers == Answers::Row && listed) && place.reveal() {
            window.refresh();
        }
    };
    #[cfg(test)]
    let show = crate::app::reading::ax_sent::keep(Some(&id), Action::ScrollIntoView, show);
    let el = el
        .child(
            canvas(move |b, window, cx| noted(b, window, cx), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .on_a11y_action(Action::ScrollIntoView, move |_, window, cx| {
            show(window, cx)
        });
    if answers == Answers::Shown {
        return el;
    }
    #[cfg(test)]
    let key = id.clone();
    let go = move |window: &mut Window, cx: &mut App| {
        if let Some(place) = &*pressed.borrow() {
            press(&id, place, window, cx);
        }
    };
    #[cfg(test)]
    let go = crate::app::reading::ax_sent::keep(Some(&key), Action::Click, go);
    el.on_a11y_action(Action::Click, move |_, window, cx| go(window, cx))
}

// ---------------------------------------------------------------- scrollers

/// What makes an element scroll.
pub trait Scrolls {
    /// Scrolls down when its contents are higher than it.
    fn scrolls_y(self) -> Scroller;
    /// Scrolls sideways when its contents are wider than it.
    fn scrolls_x(self) -> Scroller;
    /// [`Scrolls::scrolls_y`] when `on`.
    fn scrolls_y_when(self, on: bool) -> Scroller;
}

impl Scrolls for Stateful<Div> {
    #[expect(clippy::disallowed_methods, reason = "the one place that calls it")]
    fn scrolls_y(self) -> Scroller {
        Scroller::new(self.overflow_y_scroll(), Some(true))
    }

    #[expect(clippy::disallowed_methods, reason = "the one place that calls it")]
    fn scrolls_x(self) -> Scroller {
        Scroller::new(self.overflow_x_scroll(), Some(false))
    }

    fn scrolls_y_when(self, on: bool) -> Scroller {
        if on {
            self.scrolls_y()
        } else {
            Scroller::new(self, None)
        }
    }
}

/// An element that scrolls ([`Scrolls`]); styled and filled as before.
pub struct Scroller {
    /// There but while it is being given its handle.
    el: Option<Stateful<Div>>,
    /// Down, or sideways; `None` doesn't scroll.
    down: Option<bool>,
    own: Option<ScrollHandle>,
    scroll: Option<Scroll>,
}

impl Scroller {
    fn new(el: Stateful<Div>, down: Option<bool>) -> Self {
        Self {
            el: Some(el),
            down,
            own: None,
            scroll: None,
        }
    }

    /// Scrolls by `handle`. Without one it keeps its own, for as long as it
    /// is drawn.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.own = Some(handle.clone());
        self
    }

    fn el(&mut self) -> &mut Stateful<Div> {
        self.el.as_mut().expect("it is given back at once")
    }
}

impl Styled for Scroller {
    fn style(&mut self) -> &mut StyleRefinement {
        self.el().style()
    }
}

impl InteractiveElement for Scroller {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.el().interactivity()
    }
}

impl StatefulInteractiveElement for Scroller {}

impl ParentElement for Scroller {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.el().extend(elements);
    }
}

type Of<E> = <E as Element>::RequestLayoutState;
type Pre<E> = <E as Element>::PrepaintState;

impl Element for Scroller {
    type RequestLayoutState = Of<Stateful<Div>>;
    type PrepaintState = Pre<Stateful<Div>>;

    fn id(&self) -> Option<ElementId> {
        self.el.as_ref()?.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.el.as_ref()?.source_location()
    }

    fn a11y_role(&self) -> Option<gpui_kit::Role> {
        self.el.as_ref()?.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui_kit::accesskit::Node) {
        if let Some(el) = &self.el {
            el.write_a11y_info(node);
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui_kit::A11ySubtreeBuilder,
    ) {
        self.el().a11y_synthetic_children(prepaint, builder);
    }

    #[expect(clippy::disallowed_methods, reason = "the one place that gives it one")]
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if let Some(down) = self.down {
            let handle = match (self.own.clone(), id) {
                (Some(handle), _) => handle,
                // Where it was scrolled to goes when it isn't drawn.
                (None, Some(id)) => window.with_element_state(id, |kept, _| {
                    let Kept(handle) = kept.unwrap_or_default();
                    (handle.clone(), Kept(handle))
                }),
                (None, None) => ScrollHandle::new(),
            };
            self.el = self.el.take().map(|el| el.track_scroll(&handle));
            self.scroll = Some(Scroll::Area { handle, down });
        }
        self.el().request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let scroll = self.scroll.clone();
        Scroll::around(scroll.as_ref(), || {
            self.el()
                .prepaint(id, inspector_id, bounds, layout, window, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.el()
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }
}

#[derive(Default)]
struct Kept(ScrollHandle);

/// `list`, a virtual list scrolled by `state`.
pub fn in_list<E: Element>(state: &ListState, list: E) -> Listed<E> {
    Listed {
        el: list,
        scroll: Scroll::List(state.clone()),
    }
}

/// `list`, a virtual list of rows of one height scrolled by `handle`.
pub fn in_uniform_list<E: Element>(handle: &UniformListScrollHandle, list: E) -> Listed<E> {
    Listed {
        el: list,
        scroll: Scroll::Rows(handle.clone()),
    }
}

/// A virtual list ([`in_list`], [`in_uniform_list`]).
pub struct Listed<E> {
    el: E,
    scroll: Scroll,
}

impl<E: Element> Element for Listed<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.el.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.el.source_location()
    }

    fn a11y_role(&self) -> Option<gpui_kit::Role> {
        self.el.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui_kit::accesskit::Node) {
        self.el.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui_kit::A11ySubtreeBuilder,
    ) {
        self.el.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.el.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let el = &mut self.el;
        Scroll::around(Some(&self.scroll), || {
            el.prepaint(id, inspector_id, bounds, layout, window, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.el
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }
}
