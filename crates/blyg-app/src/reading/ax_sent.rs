//! What a test sends instead of an accessibility action, which a test
//! window can't be sent: the handler the element with that id got last.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::{App, ElementId, Window, accesskit::Action};

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

thread_local! {
    static KEPT: RefCell<HashMap<(String, Action), Run>> = RefCell::default();
}

pub(crate) fn keep(
    id: Option<&ElementId>,
    action: Action,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> Run {
    let run: Run = Rc::new(run);
    if let Some(id) = id {
        let key = (format!("{id:?}"), action);
        KEPT.with_borrow_mut(|k| k.insert(key, run.clone()));
    }
    run
}

/// `id`: as the tree names the element. `None`: it takes no such action.
pub(crate) fn find(id: &str, action: Action) -> Option<Run> {
    KEPT.with_borrow(|k| k.get(&(id.to_string(), action)).cloned())
}
