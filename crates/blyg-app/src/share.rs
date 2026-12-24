//! --- share --- Post › Share… and a reading row's Share… (HIG plan
//! 04:T4, `activity-views` › Best practices): the system's share sheet
//! with the post's public address and title, so a published post goes to
//! Messages, Mail or Notes in two clicks.
//!
//! [`items_for`] decides what is shared: only a public web address. A
//! draft, a scratch note, a private or withdrawn post has none, so Share…
//! is dimmed there (the main window offers the action only when this says
//! there is something to share).
//!
//! macOS shows `NSSharingServicePicker` beside the pointer ([`show`]).
//! Windows' share UI (`IDataTransferManagerInterop`, 04:T4w) isn't built:
//! Share… copies the link there instead and says so.

use blyg_core::{Item, Status};
use gpui_kit::*;

/// What is in front: your post, or a post you're reading.
#[derive(Debug, Clone, Copy)]
pub enum Selection<'a> {
    Own(&'a Item),
    Reading {
        page: Option<&'a str>,
        title: &'a str,
    },
}

/// What the share sheet gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareItems {
    pub url: String,
    pub title: String,
}

/// The public address and title to share, or `None` when there is none:
/// not published (a draft, scratch, private or withdrawn post), or no web
/// address.
pub fn items_for(sel: Selection) -> Option<ShareItems> {
    let (url, title) = match sel {
        Selection::Own(item) => {
            if item.status != Status::Public {
                return None;
            }
            (item.permalink.as_deref()?, item.title())
        }
        Selection::Reading { page, title } => (page?, title.to_string()),
    };
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://"))
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(ShareItems {
        url: url.to_string(),
        title,
    })
}

/// Show the share sheet for `items` at `at` in `window`. `false` when this
/// platform has none (the caller copies the link instead).
pub fn show(items: &ShareItems, window: &Window, at: Point<Pixels>) -> bool {
    mac::show(items, window, at)
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "Cocoa FFI: NSSharingServicePicker on the window's view"
)]
mod mac {
    use std::cell::RefCell;

    use gpui_kit::{Pixels, Point, Window};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use super::ShareItems;

    thread_local! {
        /// The picker on screen: AppKit doesn't keep it, so the last one is
        /// held here until the next replaces it.
        static PICKER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    /// NSMinYEdge: the sheet opens below the point.
    const MIN_Y_EDGE: usize = 1;

    pub fn show(items: &ShareItems, window: &Window, at: Point<Pixels>) -> bool {
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return false;
        };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        let Some(url) = NSURL::URLWithString(&NSString::from_str(&items.url)) else {
            return false;
        };
        let title = NSString::from_str(&items.title);
        // SAFETY: on the main thread (GPUI's foreground); `view` is this
        // window's live NSView; every object is checked for nil, and the
        // picker is kept alive while it shows.
        unsafe {
            let list: *mut AnyObject = msg_send![class!(NSMutableArray), array];
            if list.is_null() {
                return false;
            }
            if !items.title.is_empty() {
                let _: () = msg_send![list, addObject: &*title];
            }
            let _: () = msg_send![list, addObject: &*url];
            let picker: *mut AnyObject = msg_send![class!(NSSharingServicePicker), alloc];
            let picker: *mut AnyObject = msg_send![picker, initWithItems: list];
            let Some(picker) = Retained::from_raw(picker) else {
                return false;
            };
            let flipped: bool = msg_send![view, isFlipped];
            let bounds: NSRect = msg_send![view, bounds];
            let x = f64::from(f32::from(at.x));
            let y = f64::from(f32::from(at.y));
            let y = if flipped { y } else { bounds.size.height - y };
            let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(1., 1.));
            let _: () = msg_send![
                &*picker,
                showRelativeToRect: rect,
                ofView: view,
                preferredEdge: MIN_Y_EDGE
            ];
            PICKER.with(|p| *p.borrow_mut() = Some(picker));
        }
        true
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    //! Windows' share UI is 04:T4w.
    use gpui_kit::{Pixels, Point, Window};

    pub fn show(_items: &super::ShareItems, _window: &Window, _at: Point<Pixels>) -> bool {
        false
    }
}
