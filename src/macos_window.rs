pub trait FullscreenAdapter {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn set_fullscreen_primary(&self);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn toggle_fullscreen(&self);
}

/// Window input mode for a stream surface.
///
/// The stream never accepts local text input, so the window must not run the
/// macOS input method. While IME is enabled winit routes keyDown through
/// `interpretKeyEvents`; the JIS kana key is consumed there and never
/// becomes a `KeyboardInput`, so the host never receives it.
pub trait StreamInputMode {
    fn disable_ime(&self);
}

impl StreamInputMode for winit::window::Window {
    fn disable_ime(&self) {
        self.set_ime_allowed(false);
    }
}

/// Applies the input mode every stream window must use.
pub fn configure_stream_input(window: &impl StreamInputMode) {
    window.disable_ime();
}

/// Enters native fullscreen through the adapter. The adapter boundary makes the
/// AppKit call sequence testable without a WindowServer.
pub fn enter_fullscreen_with(adapter: &dyn FullscreenAdapter) {
    adapter.set_fullscreen_primary();
    adapter.toggle_fullscreen();
}

#[cfg(target_os = "macos")]
pub fn enter_native_macos_fullscreen(window: &winit::window::Window) -> bool {
    use objc2_app_kit::{NSView, NSWindowCollectionBehavior};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return false;
    };

    // SAFETY: winit owns the NSView for the lifetime of the Window, the handle is
    // borrowed from that window, and this function runs on the main thread.
    unsafe {
        let view = appkit.ns_view.as_ptr().cast::<NSView>();
        let Some(view) = view.as_ref() else {
            return false;
        };
        let Some(ns_window) = view.window() else {
            return false;
        };
        let mut behavior = ns_window.collectionBehavior();
        behavior |= NSWindowCollectionBehavior::FullScreenPrimary;
        ns_window.setCollectionBehavior(behavior);
        ns_window.toggleFullScreen(None);
    }
    true
}

#[cfg(not(target_os = "macos"))]
pub fn enter_native_macos_fullscreen(_window: &winit::window::Window) -> bool {
    false
}

/// Receives the horizontal delta of a two-finger swipe on macOS.
///
/// The callback runs on the main thread while the swipe event is being
/// dispatched, so it must never block.
pub trait SwipeHandler {
    fn on_horizontal_swipe(&self, delta_x: f64);
}

/// Installs the swipe interceptor on `window` and returns `true` on success.
///
/// winit's macOS view does not implement `swipeWithEvent:`, so the gesture
/// is dropped before any application code can see it. Replacing the
/// `NSWindow` implementation lets the interceptor observe every swipe that
/// reaches the window's responder chain and still forward it to the
/// previous implementation.
#[cfg(target_os = "macos")]
pub fn install_swipe_interceptor(
    window: &winit::window::Window,
    handler: &dyn SwipeHandler,
) -> bool {
    use std::sync::OnceLock;

    use objc2::ClassType;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2_app_kit::{NSEvent, NSResponder, NSView, NSWindow};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    static HANDLER: OnceLock<&'static (dyn SwipeHandler + Sync + Send)> = OnceLock::new();
    static ORIGINAL_IMP: OnceLock<Imp> = OnceLock::new();

    let handler_ref: &'static (dyn SwipeHandler + Sync + Send) =
        // SAFETY: the caller keeps the handler alive for the window lifetime;
        // the interceptor outlives the window, and Rust callers in this crate
        // pass a `'static` handler.
        unsafe { std::mem::transmute::<&dyn SwipeHandler, &'static (dyn SwipeHandler + Sync + Send)>(handler) };
    if HANDLER.set(handler_ref).is_err() {
        return false;
    }

    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::AppKit(_appkit) = handle.as_raw() else {
        return false;
    };
    let _ = NSWindow::class();

    let ns_window_class = match AnyClass::get(c"NSWindow") {
        Some(class) => class,
        None => return false,
    };
    let swipe_sel = Sel::register(c"swipeWithEvent:");
    let Some(method) = ns_window_class.instance_method(swipe_sel) else {
        return false;
    };

    // SAFETY: the replacement has the exact `swipeWithEvent:` signature
    // `(self, _cmd, event) -> ()`. It only reads the event delta and stores
    // the original IMP before forwarding, which is behavior-preserving.
    unsafe extern "C-unwind" fn swipe_with_event(
        this: *mut AnyObject,
        _cmd: Sel,
        event: *mut NSEvent,
    ) {
        if !event.is_null() {
            // SAFETY: AppKit passes a live NSEvent for the duration of the call.
            let delta_x = unsafe { (*event).deltaX() };
            if let Some(handler) = HANDLER.get() {
                handler.on_horizontal_swipe(delta_x);
            }
        }
        if let Some(original) = ORIGINAL_IMP.get() {
            // SAFETY: the original IMP is the `swipeWithEvent:` implementation
            // we replaced on NSWindow, so it has the same signature.
            unsafe {
                let original_fn: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSEvent) =
                    std::mem::transmute(*original);
                original_fn(this, _cmd, event);
            }
        }
        let _ = NSResponder::class;
    }

    // SAFETY: `method` is the `swipeWithEvent:` implementation on NSWindow,
    // and `swipe_with_event` matches its signature. The original IMP is
    // saved before replacement so events keep flowing to AppKit.
    // SAFETY: IMP is documented as a zero-argument function pointer whose
    // real signature is the method's; converting between function pointer
    // types of the same size via transmute is the standard objc2 pattern.
    let typed_fn: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSEvent) = swipe_with_event;
    let imp: Imp = unsafe { std::mem::transmute(typed_fn) };
    let original = unsafe { method.set_implementation(imp) };
    let _ = ORIGINAL_IMP.set(original);
    let _ = NSView::class;
    true
}

#[cfg(not(target_os = "macos"))]
pub fn install_swipe_interceptor(
    _window: &winit::window::Window,
    _handler: &dyn SwipeHandler,
) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    // @verifies C010
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c010_fullscreen_adapter_is_native_and_single_call() {
        #[derive(Default)]
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        struct FakeAdapter {
            calls: RefCell<Vec<&'static str>>,
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        impl FullscreenAdapter for FakeAdapter {
            // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
            fn set_fullscreen_primary(&self) {
                self.calls.borrow_mut().push("primary");
            }
            // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
            fn toggle_fullscreen(&self) {
                self.calls.borrow_mut().push("toggle");
            }
        }

        let adapter = FakeAdapter::default();
        enter_fullscreen_with(&adapter);
        assert_eq!(*adapter.calls.borrow(), vec!["primary", "toggle"]);
    }

    // @verifies C010
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c010_stream_window_disables_the_input_method() {
        #[derive(Default)]
        struct FakeWindow {
            ime_disabled: RefCell<bool>,
        }
        impl StreamInputMode for FakeWindow {
            fn disable_ime(&self) {
                *self.ime_disabled.borrow_mut() = true;
            }
        }

        let window = FakeWindow::default();
        configure_stream_input(&window);
        assert!(*window.ime_disabled.borrow());
    }
}
