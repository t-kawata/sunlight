use std::time::{Duration, Instant};

use winit::event::{MouseButton, MouseScrollDelta, TouchPhase};
use winit::keyboard::{KeyCode, ModifiersState};

pub const MODIFIER_SHIFT: i8 = 0x01;
pub const MODIFIER_CTRL: i8 = 0x02;
pub const MODIFIER_ALT: i8 = 0x04;
pub const MODIFIER_META: i8 = 0x08;
pub const MODIFIER_EXTENDED: i8 = 0x10;

pub const SCROLL_FLUSH_INTERVAL: Duration = Duration::from_millis(16);
pub const SCROLL_LINE_UNITS: f64 = 120.0;
pub const SCROLL_PIXEL_SCALE: f64 = 2.0;

/// Maps winit ModifiersState to the Moonlight modifier bitmask.
pub fn modifiers_to_limelight(modifiers: ModifiersState) -> i8 {
    let mut mask = 0i8;
    if modifiers.shift_key() {
        mask |= MODIFIER_SHIFT;
    }
    if modifiers.control_key() {
        mask |= MODIFIER_CTRL;
    }
    if modifiers.alt_key() {
        mask |= MODIFIER_ALT;
    }
    if modifiers.super_key() {
        mask |= MODIFIER_META;
    }
    mask
}

/// Extended keys need MODIFIER_EXTENDED so the host can distinguish them from
/// their non-extended twins, for example Numpad Enter and Enter.
pub fn is_extended_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::NumpadEnter
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Insert
            | KeyCode::Delete
            | KeyCode::ShiftRight
            | KeyCode::ControlRight
            | KeyCode::AltRight
            | KeyCode::SuperRight
    )
}

pub fn mouse_button_to_limelight(button: MouseButton) -> Option<i32> {
    match button {
        MouseButton::Left => Some(0x01),
        MouseButton::Middle => Some(0x02),
        MouseButton::Right => Some(0x03),
        _ => None,
    }
}

pub fn normalize_cursor_position(
    physical_x: f64,
    physical_y: f64,
    window_width: u32,
    window_height: u32,
    stream_width: u32,
    stream_height: u32,
) -> (i16, i16) {
    if window_width == 0 || window_height == 0 || stream_width == 0 || stream_height == 0 {
        return (0, 0);
    }
    let x = ((physical_x / f64::from(window_width)) * f64::from(stream_width))
        .round()
        .clamp(0.0, f64::from(stream_width.saturating_sub(1))) as i16;
    let y = ((physical_y / f64::from(window_height)) * f64::from(stream_height))
        .round()
        .clamp(0.0, f64::from(stream_height.saturating_sub(1))) as i16;
    (x, y)
}

pub fn keycode_to_win32_vk(code: KeyCode) -> Option<i16> {
    let virtual_key: u16 = match code {
        KeyCode::KeyA => 0x41,
        KeyCode::KeyB => 0x42,
        KeyCode::KeyC => 0x43,
        KeyCode::KeyD => 0x44,
        KeyCode::KeyE => 0x45,
        KeyCode::KeyF => 0x46,
        KeyCode::KeyG => 0x47,
        KeyCode::KeyH => 0x48,
        KeyCode::KeyI => 0x49,
        KeyCode::KeyJ => 0x4A,
        KeyCode::KeyK => 0x4B,
        KeyCode::KeyL => 0x4C,
        KeyCode::KeyM => 0x4D,
        KeyCode::KeyN => 0x4E,
        KeyCode::KeyO => 0x4F,
        KeyCode::KeyP => 0x50,
        KeyCode::KeyQ => 0x51,
        KeyCode::KeyR => 0x52,
        KeyCode::KeyS => 0x53,
        KeyCode::KeyT => 0x54,
        KeyCode::KeyU => 0x55,
        KeyCode::KeyV => 0x56,
        KeyCode::KeyW => 0x57,
        KeyCode::KeyX => 0x58,
        KeyCode::KeyY => 0x59,
        KeyCode::KeyZ => 0x5A,
        KeyCode::Digit0 => 0x30,
        KeyCode::Digit1 => 0x31,
        KeyCode::Digit2 => 0x32,
        KeyCode::Digit3 => 0x33,
        KeyCode::Digit4 => 0x34,
        KeyCode::Digit5 => 0x35,
        KeyCode::Digit6 => 0x36,
        KeyCode::Digit7 => 0x37,
        KeyCode::Digit8 => 0x38,
        KeyCode::Digit9 => 0x39,
        KeyCode::Backspace => 0x08,
        KeyCode::Tab => 0x09,
        KeyCode::Enter | KeyCode::NumpadEnter => 0x0D,
        KeyCode::Escape => 0x1B,
        KeyCode::Space => 0x20,
        KeyCode::PageUp => 0x21,
        KeyCode::PageDown => 0x22,
        KeyCode::End => 0x23,
        KeyCode::Home => 0x24,
        KeyCode::ArrowLeft => 0x25,
        KeyCode::ArrowUp => 0x26,
        KeyCode::ArrowRight => 0x27,
        KeyCode::ArrowDown => 0x28,
        KeyCode::Insert => 0x2D,
        KeyCode::Delete => 0x2E,
        KeyCode::ShiftLeft => 0xA0,
        KeyCode::ShiftRight => 0xA1,
        KeyCode::ControlLeft => 0xA2,
        KeyCode::ControlRight => 0xA3,
        KeyCode::AltLeft => 0xA4,
        KeyCode::AltRight => 0xA5,
        KeyCode::SuperLeft => 0x5B,
        KeyCode::SuperRight => 0x5C,
        KeyCode::CapsLock => 0x14,
        KeyCode::F1 => 0x70,
        KeyCode::F2 => 0x71,
        KeyCode::F3 => 0x72,
        KeyCode::F4 => 0x73,
        KeyCode::F5 => 0x74,
        KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76,
        KeyCode::F8 => 0x77,
        KeyCode::F9 => 0x78,
        KeyCode::F10 => 0x79,
        KeyCode::F11 => 0x7A,
        KeyCode::F12 => 0x7B,
        KeyCode::Semicolon => 0xBA,
        KeyCode::Equal => 0xBB,
        KeyCode::Comma => 0xBC,
        KeyCode::Minus => 0xBD,
        KeyCode::Period => 0xBE,
        KeyCode::Slash => 0xBF,
        KeyCode::Backquote => 0xC0,
        KeyCode::BracketLeft => 0xDB,
        KeyCode::Backslash => 0xDC,
        KeyCode::BracketRight => 0xDD,
        KeyCode::Quote => 0xDE,
        _ => return None,
    };
    // Sunshine masks the legacy 0x8000 normalized prefix back to the low byte.
    Some((0x8000u16 | virtual_key) as i16)
}

#[derive(Debug, Default)]
pub struct ScrollCoalescer {
    accumulated_x: f64,
    accumulated_y: f64,
    next_flush_at: Option<Instant>,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl ScrollCoalescer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(
        &mut self,
        delta: MouseScrollDelta,
        phase: TouchPhase,
        now: Instant,
    ) -> Option<(i16, i16)> {
        let (delta_x, delta_y, discrete) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (
                f64::from(x) * SCROLL_LINE_UNITS,
                f64::from(y) * SCROLL_LINE_UNITS,
                true,
            ),
            MouseScrollDelta::PixelDelta(position) => (
                position.x * SCROLL_PIXEL_SCALE,
                position.y * SCROLL_PIXEL_SCALE,
                false,
            ),
        };
        self.accumulated_x += delta_x;
        self.accumulated_y += delta_y;

        if discrete || matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            return self.flush_now();
        }
        if self.next_flush_at.is_none() {
            self.next_flush_at = Some(now + SCROLL_FLUSH_INTERVAL);
        }
        None
    }

    pub fn poll_flush(&mut self, now: Instant) -> Option<(i16, i16)> {
        if self.next_flush_at.is_some_and(|deadline| now >= deadline) {
            return self.flush_now();
        }
        None
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_flush_at
    }

    pub fn flush_now(&mut self) -> Option<(i16, i16)> {
        self.next_flush_at = None;
        let x = self
            .accumulated_x
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        let y = self
            .accumulated_y
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        self.accumulated_x = 0.0;
        self.accumulated_y = 0.0;
        if x == 0 && y == 0 { None } else { Some((x, y)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalPosition;

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_vk_modifier_and_scroll_contract() {
        assert_eq!(
            keycode_to_win32_vk(KeyCode::KeyA),
            Some((0x8000u16 | 0x41) as i16)
        );
        assert_eq!(
            keycode_to_win32_vk(KeyCode::NumpadEnter),
            Some((0x8000u16 | 0x0D) as i16)
        );
        assert_eq!(
            keycode_to_win32_vk(KeyCode::Semicolon),
            Some((0x8000u16 | 0xBA) as i16)
        );
        let modifiers = ModifiersState::SHIFT
            | ModifiersState::CONTROL
            | ModifiersState::ALT
            | ModifiersState::SUPER;
        assert_eq!(
            modifiers_to_limelight(modifiers),
            MODIFIER_SHIFT | MODIFIER_CTRL | MODIFIER_ALT | MODIFIER_META
        );
        assert!(is_extended_key(KeyCode::ShiftRight));
        assert!(is_extended_key(KeyCode::NumpadEnter));
        assert!(!is_extended_key(KeyCode::KeyA));
        assert_eq!(
            normalize_cursor_position(1920.0, 1080.0, 3840, 2160, 1920, 1080),
            (960, 540)
        );
        let mut scroll = ScrollCoalescer::new();
        let now = Instant::now();
        assert_eq!(
            scroll.push(
                MouseScrollDelta::LineDelta(0.0, 1.0),
                TouchPhase::Moved,
                now
            ),
            Some((0, 120))
        );
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_scroll_never_drops_a_trailing_event() {
        let mut scroll = ScrollCoalescer::new();
        let now = Instant::now();
        assert_eq!(
            scroll.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 10.0)),
                TouchPhase::Moved,
                now
            ),
            None
        );
        assert_eq!(
            scroll.poll_flush(now + Duration::from_millis(16)),
            Some((0, 20))
        );
        assert_eq!(
            scroll.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(3.0, -5.0)),
                TouchPhase::Ended,
                now
            ),
            Some((6, -10))
        );
    }
}
