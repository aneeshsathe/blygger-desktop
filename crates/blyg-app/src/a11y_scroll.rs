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
//! A press is still a click, at the control's middle or, where another
//! control or its scroller covers that, at a part of it that is free. One
//! that has none after scrolling (under a sheet) isn't pressed. What other
//! controls can cover all over (a post, a quote) takes its press itself
//! ([`Answers::press`]), as a row of a virtual list shows itself
//! ([`Answers::show`]).
//!
//! # What it doesn't do
//!
//! - A text field isn't a constructor's element ([`crate::a11y::text_field`]
//!   names the editor's own), so it doesn't answer "scroll this into view".

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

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
    static NEXT: RefCell<Option<Due>> = const { RefCell::new(None) };
    /// The controls of each window's last frame, in the order they were
    /// drawn: a later one is over an earlier one.
    static PLACES: RefCell<Vec<(WindowId, Weak<Control>)>> = const { RefCell::new(Vec::new()) };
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
    // Those a frame no longer draws.
    PLACES.with_borrow_mut(|p| p.retain(|(_, c)| c.strong_count() > 0));
}

/// While `draw` runs, controls offer what GPUI has them offer: a press for
/// a click handler.
#[cfg(all(test, debug_assertions))]
pub(crate) fn unanswered<R>(draw: impl FnOnce() -> R) -> R {
    UNREAD.set(true);
    let out = draw();
    UNREAD.set(false);
    out
}

/// How many controls' places have been noted.
#[cfg(all(test, debug_assertions))]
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
    id: GlobalElementId,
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

    /// What shows of it.
    fn shown(&self) -> Bounds<Pixels> {
        self.at.intersect(&self.hitbox.content_mask.bounds)
    }
}

/// A control's answers to a screen reader, when it does more than the
/// constructor has it do: a press that isn't a click, for one that other
/// controls may cover all over (a post, full of links), and a way of its
/// own into view (a row of a virtual list, which also shows a strip of its
/// neighbours). One of each: what GPUI is given twice, it does twice.
#[derive(Default)]
pub struct Answers {
    press: Press,
    show: Option<Run>,
}

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
enum Press {
    /// A click on it.
    #[default]
    Click,
    /// This, whatever is over it.
    Own(Run),
    /// None of the constructor's.
    Not,
}

impl Answers {
    /// Pressed, it does `press`.
    pub fn press(mut self, press: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.press = Press::Own(Rc::new(press));
        self
    }

    /// Asked into view, it does `show`.
    pub fn show(mut self, show: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.show = Some(Rc::new(show));
        self
    }

    /// The constructor gives it no press.
    pub(super) fn no_press(mut self) -> Self {
        self.press = Press::Not;
        self
    }
}

/// A control as it was drawn last.
struct Control {
    answers: Answers,
    place: RefCell<Option<Place>>,
}

/// A press that waits for its control, which its whole path names: two
/// controls can share an id.
#[derive(Clone, PartialEq)]
struct Due(WindowId, GlobalElementId);

impl Control {
    /// Scrolls it into view. Whether that moved anything.
    fn reveal(&self) -> bool {
        self.place.borrow().as_ref().is_some_and(Place::reveal)
    }

    /// Presses it, once it shows.
    fn press(&self, window: &mut Window, cx: &mut App) {
        NEXT.set(None);
        let Some((shows, id)) = self.place.borrow().as_ref().map(|p| {
            let shows = match self.answers.press {
                Press::Own(_) => !p.shown().is_empty(),
                _ => p.shown().contains(&p.at.center()),
            };
            (shows, p.id.clone())
        }) else {
            return;
        };
        if shows || !self.reveal() {
            return self.act(window, cx);
        }
        let next = Due(window.window_handle().window_id(), id);
        NEXT.set(Some(next.clone()));
        window.refresh();
        // Gone by the next frame: it isn't pressed when it comes back.
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |_, _| {
                NEXT.with_borrow_mut(|n| n.take_if(|n| *n == next));
            });
        });
    }

    /// Does its press where it is, unless something covers it.
    fn act(&self, window: &mut Window, cx: &mut App) {
        let Some(at) = self.free(window) else { return };
        match &self.answers.press {
            Press::Own(run) => run(window, cx),
            _ => click(at, window, cx),
        }
    }

    /// Where a click lands on it and on no other control: its middle, or
    /// else another part. (For a press of its own, where it isn't covered.)
    fn free(&self, window: &Window) -> Option<Point<Pixels>> {
        let place = self.place.borrow();
        let place = place.as_ref()?;
        let shown = place.shown();
        let own = matches!(self.answers.press, Press::Own(_));
        // What is over it, where that takes a click.
        let here = window.window_handle().window_id();
        let over: Vec<(Bounds<Pixels>, Hitbox)> = PLACES.with_borrow(|all| {
            let later = all.iter().filter(|(w, _)| *w == here);
            let later = later.filter_map(|(_, c)| c.upgrade());
            let later = later.skip_while(|c| !std::ptr::eq(&**c, self)).skip(1);
            let places = later.filter_map(|c| {
                let p = c.place.borrow();
                p.as_ref().map(|p| (p.shown(), p.hitbox.clone()))
            });
            places.collect()
        });
        let over: Vec<_> = over
            .into_iter()
            .filter(|(b, _)| !own || b.union(&shown) == *b)
            .collect();
        let within = |b: Bounds<Pixels>, x: f32, y: f32| {
            b.origin + point(b.size.width * x, b.size.height * y)
        };
        const PARTS: [f32; 5] = [0.5, 0.1, 0.9, 0.3, 0.7];
        let parts = PARTS.map(|y| PARTS.map(|x| within(shown, x, y)));
        std::iter::once(within(place.at, 0.5, 0.5))
            .chain(parts.into_iter().flatten())
            .find(|at| {
                place.hitbox.is_hovered_at(*at, window)
                    && !over.iter().any(|(_, h)| h.is_hovered_at(*at, window))
            })
    }
}

fn click(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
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

/// Notes a control's place as it is drawn, and presses it if it was waited
/// for.
fn note(control: &Rc<Control>, at: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    #[cfg(test)]
    NOTED.set(NOTED.get() + 1);
    let around = AROUND.with_borrow(Clone::clone);
    let hitbox = window.insert_hitbox(at, HitboxBehavior::Normal);
    let id = window.with_global_id("a11y.place".into(), |id, _| id.clone());
    let here = Due(window.window_handle().window_id(), id.clone());
    control.place.replace(Some(Place {
        id,
        at,
        hitbox,
        around,
    }));
    PLACES.with_borrow_mut(|p| p.push((here.0, Rc::downgrade(control))));
    let due = NEXT.with_borrow_mut(|n| n.take_if(|n| *n == here).is_some());
    if due {
        let control = control.clone();
        window.defer(cx, move |window, cx| control.act(window, cx));
    }
}

/// `el`, the control `id`, answering a screen reader's requests when one
/// reads the window.
pub(super) fn reachable(el: Stateful<Div>, answers: Answers) -> Stateful<Div> {
    if !READ.get() {
        // The press it has all the same.
        #[cfg(test)]
        if let (true, Press::Own(press)) = (UNREAD.get(), answers.press) {
            return on_action(el, Action::Click, move |window, cx| press(window, cx));
        }
        return el;
    }
    let control = Rc::new(Control {
        answers,
        place: RefCell::default(),
    });
    let (noted, shown) = (control.clone(), control.clone());
    let el = el.child(
        canvas(
            move |at, window, cx| note(&noted, at, window, cx),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );
    let el = on_action(el, Action::ScrollIntoView, move |window, cx| {
        match &shown.answers.show {
            Some(show) => show(window, cx),
            None => {
                if shown.reveal() {
                    window.refresh();
                }
            }
        }
    });
    if matches!(control.answers.press, Press::Not) {
        return el;
    }
    on_action(el, Action::Click, move |window, cx| {
        control.press(window, cx)
    })
}

/// `el` doing `run` for a screen reader's `action`. One for each action:
/// GPUI runs every one it is given.
#[cfg_attr(
    not(test),
    expect(unused_mut, reason = "a test reads the element's id")
)]
#[expect(clippy::disallowed_methods, reason = "the one place that calls it")]
pub fn on_action<E: StatefulInteractiveElement>(
    mut el: E,
    action: Action,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> E {
    #[cfg(test)]
    let run =
        crate::app::reading::ax_sent::keep(el.interactivity().element_id.as_ref(), action, run);
    el.on_a11y_action(action, move |_, window, cx| run(window, cx))
}

/// The controls of `window` that show and that a press has nowhere to
/// click, for the controls inside them.
#[cfg(all(test, debug_assertions))]
pub(crate) fn stuck(window: &Window) -> Vec<String> {
    let here = window.window_handle().window_id();
    let all: Vec<Rc<Control>> = PLACES.with_borrow(|p| {
        let own = p.iter().filter(|(w, _)| *w == here);
        own.filter_map(|(_, c)| c.upgrade()).collect()
    });
    let mut out = Vec::new();
    for (n, c) in all.iter().enumerate() {
        let place = c.place.borrow();
        let Some(p) = place.as_ref() else { continue };
        let (center, within) = (p.at.center(), &p.id[..p.id.len() - 1]);
        let covered = all[n + 1..].iter().any(|o| {
            let o = o.place.borrow();
            o.as_ref()
                .is_some_and(|o| !o.id.starts_with(within) && o.shown().contains(&center))
        });
        let shows = p.shown().contains(&center) && p.hitbox.is_hovered_at(center, window);
        if shows && !covered && c.free(window).is_none() {
            out.push(format!("{}", p.id));
        }
    }
    out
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
