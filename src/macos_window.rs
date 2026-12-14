/// Builds the attributes every stream window opens with.
///
/// The window is shown as a regular window. Fullscreen is neither requested
/// automatically nor forbidden: the user may still enter it manually with the
/// macOS green button or winit. What is removed is only the automatic
/// `toggleFullScreen` transition at launch.
pub fn stream_window_attributes(title: &str) -> winit::window::WindowAttributes {
    winit::window::Window::default_attributes().with_title(title.to_string())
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    // @verifies C010
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c010_stream_window_is_shown_as_a_window_without_auto_fullscreen() {
        let attributes = stream_window_attributes("Studio");
        assert_eq!(attributes.title, "Studio");
        assert!(
            attributes.fullscreen.is_none(),
            "the stream window must open as a window, not auto-enter fullscreen"
        );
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
