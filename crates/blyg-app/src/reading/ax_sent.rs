//! What a test sends instead of an accessibility action, which a test
//! window can't be sent: the handlers the elements with that id have now.

#[cfg(debug_assertions)]
use std::collections::BTreeMap;
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

use gpui_kit::{App, ElementId, Window, accesskit::Action};

type Handler = dyn Fn(&mut Window, &mut App);
type Run = Rc<Handler>;
type Kept = HashMap<(String, Action), Vec<Weak<Handler>>>;

thread_local! {
    /// A window holds the handlers of the elements in its last frame, so
    /// those of others (measured and not drawn, or gone) are dropped.
    static KEPT: RefCell<Kept> = RefCell::default();
}

pub(crate) fn keep(
    id: Option<&ElementId>,
    action: Action,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> Run {
    let run: Run = Rc::new(run);
    if let Some(id) = id {
        let key = (format!("{id:?}"), action);
        KEPT.with_borrow_mut(|k| {
            let kept = k.entry(key).or_default();
            kept.retain(|r| r.strong_count() > 0);
            kept.push(Rc::downgrade(&run));
        });
    }
    run
}

#[cfg(debug_assertions)]
/// Every handler of `action` on an element named `id`, in the order they
/// were made.
pub(crate) fn each(id: &str, action: Action) -> Vec<Run> {
    KEPT.with_borrow(|k| {
        let kept = k.get(&(id.to_string(), action)).into_iter().flatten();
        kept.filter_map(Weak::upgrade).collect()
    })
}

#[cfg(debug_assertions)]
/// `id`: as the tree names the element. What GPUI does with `action` sent
/// to it: every one of its handlers. `None`: it takes no such action.
pub(crate) fn find(id: &str, action: Action) -> Option<Run> {
    let all = each(id, action);
    (!all.is_empty()).then(|| -> Run {
        Rc::new(move |window: &mut Window, cx: &mut App| all.iter().for_each(|run| run(window, cx)))
    })
}

#[cfg(debug_assertions)]
/// How many handlers each action of each element's id has.
pub(crate) fn tally() -> BTreeMap<(String, String), usize> {
    KEPT.with_borrow(|k| {
        let live = k.iter().map(|((id, action), kept)| {
            let n = kept.iter().filter(|r| r.strong_count() > 0).count();
            ((id.clone(), format!("{action:?}")), n)
        });
        live.filter(|(_, n)| *n > 0).collect()
    })
}
