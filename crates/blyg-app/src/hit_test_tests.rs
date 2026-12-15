//! The hit-test workaround (`platform::forward_hit_tests`): which class gets
//! the method, and what the method answers. On fixture classes rather than
//! AppKit's, whose views belong to the main thread. That a running window
//! answers is `burrow-verify.sh ax`'s part (HIG plan 01, O2).

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "fixture Objective-C classes through objc2")]
mod mac {
    use std::cell::Cell;
    use std::ffi::CString;
    use std::ptr;

    use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::NSPoint;

    use crate::platform::{HitTests, forward_hit_tests};

    thread_local! {
        /// The point the fixture content view was last asked about.
        static ASKED: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    }

    /// As NSView's own answer: the view itself (told from its superview's).
    extern "C-unwind" fn answer_self(this: *mut AnyObject, _: Sel, _: NSPoint) -> *mut AnyObject {
        this
    }

    /// As AccessKit's, on the content view.
    extern "C-unwind" fn answer_content(
        this: *mut AnyObject,
        _: Sel,
        p: NSPoint,
    ) -> *mut AnyObject {
        ASKED.set(Some((p.x, p.y)));
        this
    }

    /// A view's own answer, unlike any other's.
    extern "C-unwind" fn answer_nil(_: *mut AnyObject, _: Sel, _: NSPoint) -> *mut AnyObject {
        ptr::null_mut()
    }

    extern "C-unwind" fn superview(this: *mut AnyObject, _: Sel) -> *mut AnyObject {
        // SAFETY: a live fixture view; `above` is declared on its base class
        // as this type.
        unsafe {
            let ivar = (*this).class().instance_variable(c"above");
            *ivar
                .expect("the fixture's ivar")
                .load::<*mut AnyObject>(&*this)
        }
    }

    type Answer = extern "C-unwind" fn(*mut AnyObject, Sel, NSPoint) -> *mut AnyObject;

    /// A class of its own for one test, answering with `own` if given.
    fn subclass(test: &str, name: &str, of: &AnyClass, own: Option<Answer>) -> &'static AnyClass {
        let name = CString::new(format!("BurrowHit_{test}_{name}")).expect("no NUL");
        let mut class = ClassBuilder::new(&name, of).expect("a class name used once");
        if let Some(own) = own {
            // SAFETY: the function has the selector's signature.
            unsafe { class.add_method(sel!(accessibilityHitTest:), own as Answer) };
        }
        class.register()
    }

    /// NSView's stand-in: it has a superview, and answers hit tests itself.
    fn base(test: &str) -> &'static AnyClass {
        let name = CString::new(format!("BurrowHit_{test}_Base")).expect("no NUL");
        let mut class = ClassBuilder::new(&name, class!(NSObject)).expect("a name used once");
        class.add_ivar::<*mut AnyObject>(c"above");
        // SAFETY: both functions have their selectors' signatures.
        unsafe {
            class.add_method(
                sel!(superview),
                superview as extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject,
            );
            class.add_method(sel!(accessibilityHitTest:), answer_self as Answer);
        }
        class.register()
    }

    /// An instance (leaked: a test's worth) under `above`.
    fn view(class: &AnyClass, above: *mut AnyObject) -> *mut AnyObject {
        // SAFETY: `new` on an NSObject subclass, and the base's own ivar.
        unsafe {
            let v: *mut AnyObject = msg_send![class, new];
            let ivar = class
                .instance_variable(c"above")
                .expect("the fixture's ivar");
            *ivar.load_ptr::<*mut AnyObject>(&*v) = above;
            v
        }
    }

    fn ask(view: *mut AnyObject) -> *mut AnyObject {
        // SAFETY: a live fixture view that answers the selector.
        unsafe { msg_send![view, accessibilityHitTest: NSPoint::new(12.0, 34.0)] }
    }

    /// The fault: a full-size view over the one that answers, which the
    /// question never reaches. Forwarding passes it up, point unchanged.
    #[test]
    fn a_covering_view_passes_the_question_up() {
        let base = base("up");
        let content = view(
            subclass("up", "Content", base, Some(answer_content)),
            ptr::null_mut(),
        );
        let class = subclass("up", "Cover", base, None);
        let cover = view(class, content);
        assert_eq!(ask(cover), cover, "the fault: it answers for itself");

        assert_eq!(forward_hit_tests(class, base), HitTests::Added);
        assert_eq!(ask(cover), content);
        assert_eq!(ASKED.get(), Some((12.0, 34.0)));
        // A window opened later is the same class, so it's covered already.
        assert_eq!(ask(view(class, content)), content);
        assert_eq!(forward_hit_tests(class, base), HitTests::AlreadyAnswered);
    }

    /// GPUI answering for itself one day, on the view's class or on one
    /// between it and NSView, wins: nothing is added.
    #[test]
    fn a_class_with_its_own_answer_keeps_it() {
        let base = base("own");
        let content = view(
            subclass("own", "Content", base, Some(answer_content)),
            ptr::null_mut(),
        );
        let own = subclass("own", "Own", base, Some(answer_nil));
        let under = subclass("own", "Under", own, None);
        for class in [own, under] {
            assert_eq!(forward_hit_tests(class, base), HitTests::AlreadyAnswered);
            assert!(ask(view(class, content)).is_null());
        }
    }

    /// With nobody above to ask (no superview, or one that only has NSView's
    /// own answer, as once AccessKit has let go of the content view) it
    /// answers as it did before: NSView's answer asks the deepest view, which
    /// would ask this one again.
    #[test]
    fn with_no_answer_above_it_answers_as_before() {
        let base = base("none");
        let class = subclass("none", "Cover", base, None);
        let plain = view(subclass("none", "Plain", base, None), ptr::null_mut());
        assert_eq!(forward_hit_tests(class, base), HitTests::Added);
        for above in [ptr::null_mut(), plain, view(class, ptr::null_mut())] {
            let cover = view(class, above);
            assert_eq!(ask(cover), cover);
        }
    }

    /// Never on NSView itself (every view in the app, the web views' too),
    /// nor on a class that isn't a view.
    #[test]
    fn only_a_view_class_of_its_own_is_changed() {
        let base = base("fit");
        assert_eq!(forward_hit_tests(base, base), HitTests::NotAView);
        assert_eq!(
            forward_hit_tests(class!(NSObject), base),
            HitTests::NotAView
        );
        let v = view(base, ptr::null_mut());
        assert_eq!(ask(v), v);
    }

    /// The method is added with NSView's own signature for it.
    #[test]
    fn nsview_has_the_method() {
        assert!(
            class!(NSView)
                .instance_method(sel!(accessibilityHitTest:))
                .is_some()
        );
    }
}
