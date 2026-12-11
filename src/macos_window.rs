pub trait FullscreenAdapter {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn set_fullscreen_primary(&self);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn toggle_fullscreen(&self);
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
}
