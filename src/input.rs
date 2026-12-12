use std::time::{Duration, Instant};

use winit::event::{MouseButton, MouseScrollDelta, TouchPhase};
use winit::keyboard::{Key, KeyCode, ModifiersState, NativeKey, NativeKeyCode, PhysicalKey};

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
        // Japanese keyboard keys. Sunshine takes the low byte of the
        // normalized code and hands it to the virtual HID keyboard, whose
        // layout decides what each code types; on a Japanese layout these
        // codes are the kana/eisu/convert keys instead of dead keys.
        KeyCode::IntlYen => 0xDC,
        KeyCode::IntlRo => 0xE2,
        // KanaMode/Lang1/Lang2 are handled by `japanese_input_switch_events_for`
        // as the Control+Space chord; their virtual keys are dead keys.
        KeyCode::KanaMode | KeyCode::Lang1 | KeyCode::Lang2 => return None,
        KeyCode::Convert => 0x1C,
        KeyCode::NonConvert => 0x1D,
        KeyCode::Numpad0 => 0x60,
        KeyCode::Numpad1 => 0x61,
        KeyCode::Numpad2 => 0x62,
        KeyCode::Numpad3 => 0x63,
        KeyCode::Numpad4 => 0x64,
        KeyCode::Numpad5 => 0x65,
        KeyCode::Numpad6 => 0x66,
        KeyCode::Numpad7 => 0x67,
        KeyCode::Numpad8 => 0x68,
        KeyCode::Numpad9 => 0x69,
        KeyCode::NumpadAdd => 0x6B,
        KeyCode::NumpadSubtract => 0x6D,
        KeyCode::NumpadMultiply => 0x6A,
        KeyCode::NumpadDivide => 0x6F,
        KeyCode::NumpadDecimal => 0x6E,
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

/// Maps a raw macOS virtual keycode to the normalized Windows VK code.
///
/// winit's macOS table deliberately leaves the JIS kana/eisu/ro keycodes
/// unreported because they are layout-dependent, so dedicated JIS keyboards
/// arrive as `PhysicalKey::Unidentified(NativeKeyCode::MacOS(..))` instead.
/// Mapping the raw keycode here keeps those keys working on JIS hardware.
pub fn macos_keycode_to_win32_vk(macos_key_code: u16) -> Option<i16> {
    let virtual_key: u16 = match macos_key_code {
        // JIS kana (0x68) and eisu (0x66) have no usable virtual key: a
        // synthetic kVK_JIS_Kana does not switch the host input source, so
        // `japanese_input_switch_events` handles them as Control+Space.
        0x5E => 0xE2, // JIS ro
        0x5D => 0xDC, // JIS yen
        0x0C => 0x51, // Q
        0x41 => 0x6E, // numpad decimal
        0x4E => 0x6D, // numpad subtract
        0x4C => 0x0D, // numpad enter
        0x3B => 0xA2, // left control
        _ => return None,
    };
    Some((0x8000u16 | virtual_key) as i16)
}

/// Resolves a winit physical key into a normalized Windows VK code.
///
/// Known `KeyCode`s map through the logical table; keys winit cannot
/// classify carry their raw macOS keycode, which keeps JIS-only keys alive.
pub fn resolve_physical_key_to_win32_vk(physical_key: PhysicalKey) -> Option<i16> {
    match physical_key {
        PhysicalKey::Code(code) => keycode_to_win32_vk(code),
        PhysicalKey::Unidentified(NativeKeyCode::MacOS(code)) => macos_keycode_to_win32_vk(code),
        PhysicalKey::Unidentified(_) => None,
    }
}

/// Extracts the raw macOS keycode winit leaves on the logical key.
///
/// The physical key usually carries it, but winit occasionally classifies a
/// physical key while leaving the logical key unidentified. Checking both
/// keeps JIS-only keys from being dropped on either path.
pub fn raw_macos_keycode_from_logical(logical_key: &Key) -> Option<u16> {
    match logical_key {
        Key::Unidentified(NativeKey::MacOS(code)) => Some(*code),
        _ => None,
    }
}

/// Resolves one key event's physical and logical keys into a VK code.
pub fn resolve_key_to_win32_vk(physical_key: PhysicalKey, logical_key: &Key) -> Option<i16> {
    resolve_physical_key_to_win32_vk(physical_key)
        .or_else(|| raw_macos_keycode_from_logical(logical_key).and_then(macos_keycode_to_win32_vk))
}

/// Extracts the raw macOS keycode an event carries, from either key slot.
///
/// Physical is preferred; the logical slot covers the keys winit classifies
/// physically while leaving the raw code on the logical key.
pub fn raw_macos_keycode_of_event(physical_key: PhysicalKey, logical_key: &Key) -> Option<u16> {
    match physical_key {
        PhysicalKey::Unidentified(NativeKeyCode::MacOS(code)) => Some(code),
        _ => raw_macos_keycode_from_logical(logical_key),
    }
}

pub const KEY_PRESS_ACTION: i8 = 0x03;
pub const KEY_RELEASE_ACTION: i8 = 0x04;

/// Direction of a horizontal two-finger swipe after AppKit reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeDirection {
    Back,
    Forward,
}

/// One key event of a synthetic browser-navigation chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserNavigationKeyEvent {
    pub vk: i16,
    pub action: i8,
    pub modifiers: i8,
}

/// Raw macOS keycodes of the JIS kana and eisu keys.
///
/// A synthetic `kVK_JIS_Kana` event does not switch the host input source:
/// CoreGraphics gives it a single-space Unicode string instead of the
/// private-use character a real JIS keyboard reports, and the input method
/// consumes it without switching. macOS switches input sources on
/// Control+Space, so both keys are re-emitted as that system chord.
pub const MACOS_JIS_KANA_KEYCODE: u16 = 0x68;
pub const MACOS_JIS_EISU_KEYCODE: u16 = 0x66;

fn input_source_switch_events() -> [BrowserNavigationKeyEvent; 4] {
    let control_vk = (0x8000u16 | 0xA2) as i16;
    let space_vk = (0x8000u16 | 0x20) as i16;
    [
        BrowserNavigationKeyEvent {
            vk: control_vk,
            action: KEY_PRESS_ACTION,
            modifiers: MODIFIER_CTRL,
        },
        BrowserNavigationKeyEvent {
            vk: space_vk,
            action: KEY_PRESS_ACTION,
            modifiers: MODIFIER_CTRL,
        },
        BrowserNavigationKeyEvent {
            vk: space_vk,
            action: KEY_RELEASE_ACTION,
            modifiers: MODIFIER_CTRL,
        },
        BrowserNavigationKeyEvent {
            vk: control_vk,
            action: KEY_RELEASE_ACTION,
            modifiers: 0,
        },
    ]
}

/// Builds the Control+Space chord sequence that switches the host's macOS
/// input source.
///
/// The kana key presses the chord once to reach a Japanese input source.
/// The eisu key presses it twice so a two-source host (alphanumeric and
/// Japanese) returns to alphanumeric from either state.
pub fn japanese_input_switch_events(macos_key_code: u16) -> Option<Vec<BrowserNavigationKeyEvent>> {
    match macos_key_code {
        MACOS_JIS_KANA_KEYCODE | MACOS_JIS_EISU_KEYCODE => {
            Some(input_source_switch_events().to_vec())
        }
        _ => None,
    }
}

/// Sends the input-source switch once per physical key press.
///
/// While the client's own input method owns the kana key it consumes the
/// key-down, so only the key-up reaches the client. Tracking the press lets
/// the release fire the switch when that happens, without switching twice
/// when both arrive.
#[derive(Debug, Default)]
pub struct KanaSwitch {
    kana_pressed: bool,
    eisu_pressed: bool,
}

impl KanaSwitch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the chord to send for one JIS key transition, if any.
    pub fn on_event(
        &mut self,
        macos_key_code: u16,
        is_pressed: bool,
    ) -> Option<Vec<BrowserNavigationKeyEvent>> {
        let pressed_flag = match macos_key_code {
            MACOS_JIS_KANA_KEYCODE => &mut self.kana_pressed,
            MACOS_JIS_EISU_KEYCODE => &mut self.eisu_pressed,
            _ => return None,
        };
        if is_pressed {
            *pressed_flag = true;
            return japanese_input_switch_events(macos_key_code);
        }
        if *pressed_flag {
            // The press already switched; this release is its tail.
            *pressed_flag = false;
            return None;
        }
        // The client input method swallowed the press, so the release is the
        // first event we see for this physical press. Mark it as consumed so
        // a duplicated release cannot switch a second time.
        *pressed_flag = true;
        japanese_input_switch_events(macos_key_code)
    }
}

/// Whether a raw macOS keycode is a JIS input-source key handled by the
/// Control+Space chord instead of the virtual-key path.
pub fn is_japanese_input_switch_key(macos_key_code: u16) -> bool {
    matches!(
        macos_key_code,
        MACOS_JIS_KANA_KEYCODE | MACOS_JIS_EISU_KEYCODE
    )
}

/// Whether a classified key is a JIS input-source key.
///
/// winit normally leaves the kana key unidentified, but a build that does
/// classify it would otherwise fall through to the dead virtual-key path.
pub fn is_japanese_input_switch_code(code: KeyCode) -> bool {
    matches!(code, KeyCode::KanaMode | KeyCode::Lang1 | KeyCode::Lang2)
}

/// Resolves the input-switch chord for one key event, from either the raw
/// macOS keycode or the classified key code.
pub fn japanese_input_switch_events_for(
    physical_key: PhysicalKey,
    logical_key: &Key,
) -> Option<Vec<BrowserNavigationKeyEvent>> {
    if let PhysicalKey::Code(code) = physical_key
        && is_japanese_input_switch_code(code)
    {
        let keycode = match code {
            KeyCode::Lang2 => MACOS_JIS_EISU_KEYCODE,
            _ => MACOS_JIS_KANA_KEYCODE,
        };
        return japanese_input_switch_events(keycode);
    }
    let raw_keycode = raw_macos_keycode_of_event(physical_key, logical_key)?;
    japanese_input_switch_events(raw_keycode)
}

/// Describes how one key event was routed, for runtime diagnostics.
///
/// The description names the path taken (`kana chord`, `VK ...`, or
/// `dropped`) so an operator can tell from a single log line whether the
/// kana key reached the dispatcher at all.
pub fn describe_key_event(
    physical_key: PhysicalKey,
    logical_key: &Key,
    is_pressed: bool,
) -> String {
    let switch = japanese_input_switch_events_for(physical_key, logical_key);
    match switch {
        Some(events) if is_pressed => format!("kana chord: {} synthetic events", events.len()),
        Some(_) => "kana chord release swallowed".to_string(),
        None => match resolve_key_to_win32_vk(physical_key, logical_key) {
            Some(vk) => format!(
                "VK {:#06x} {}",
                vk as u16,
                if is_pressed { "press" } else { "release" }
            ),
            None => format!("dropped: physical={physical_key:?} logical={logical_key:?}"),
        },
    }
}

/// Converts a horizontal swipe delta into a browser navigation direction.
///
/// WebKit decides history direction from the sign of the horizontal wheel
/// delta (`tryingToSwipeBack = size.width() > 0` in ViewGestureController),
/// so a positive delta is the swipe that moves back.
pub fn swipe_direction_to_browser_navigation(delta_x: f64) -> Option<SwipeDirection> {
    if delta_x > 0.0 {
        Some(SwipeDirection::Back)
    } else if delta_x < 0.0 {
        Some(SwipeDirection::Forward)
    } else {
        None
    }
}

/// Builds the Command+Bracket key-event sequence macOS browsers use for
/// history navigation in both directions.
///
/// The host is macOS, so the macOS shortcut applies: Command+[ goes back and
/// Command+] goes forward. Option+Arrow is a Windows/Linux convention and
/// does nothing in Safari, Chrome, or Firefox on macOS.
pub fn browser_navigation_key_events(direction: SwipeDirection) -> [BrowserNavigationKeyEvent; 4] {
    let bracket_vk = match direction {
        SwipeDirection::Back => (0x8000u16 | 0xDB) as i16,
        SwipeDirection::Forward => (0x8000u16 | 0xDD) as i16,
    };
    let command_vk = (0x8000u16 | 0x5B) as i16;
    [
        BrowserNavigationKeyEvent {
            vk: command_vk,
            action: KEY_PRESS_ACTION,
            modifiers: MODIFIER_META,
        },
        BrowserNavigationKeyEvent {
            vk: bracket_vk,
            action: KEY_PRESS_ACTION,
            modifiers: MODIFIER_META,
        },
        BrowserNavigationKeyEvent {
            vk: bracket_vk,
            action: KEY_RELEASE_ACTION,
            modifiers: MODIFIER_META,
        },
        BrowserNavigationKeyEvent {
            vk: command_vk,
            action: KEY_RELEASE_ACTION,
            modifiers: 0,
        },
    ]
}

/// Scaled horizontal travel that turns a two-finger gesture into history
/// navigation. The value is in the same units the scroll coalescer uses, so
/// roughly 100 raw trackpad pixels.
pub const SWIPE_NAVIGATION_THRESHOLD: f64 = 200.0;

/// A navigation gesture must travel at least this many times farther
/// horizontally than vertically, otherwise ordinary scrolling would navigate.
pub const SWIPE_HORIZONTAL_DOMINANCE: f64 = 2.0;

/// What one trackpad event should become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureOutput {
    Scroll(i16, i16),
    Navigate(SwipeDirection),
}

/// Routes two-finger trackpad gestures into either scrolling or history
/// navigation.
///
/// macOS delivers "swipe between pages" as a horizontal scroll gesture, not
/// as `swipeWithEvent:`, and winit's view never opts into swipe tracking. The
/// gesture is therefore detected from the scroll deltas themselves: once a
/// gesture travels far enough horizontally while staying horizontal, it is
/// consumed as navigation and the rest of that gesture produces no scroll.
#[derive(Debug, Default)]
pub struct TrackpadGestureRouter {
    coalescer: ScrollCoalescer,
    accumulated_x: f64,
    accumulated_y: f64,
    gesture_active: bool,
    navigation_sent: bool,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl TrackpadGestureRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(
        &mut self,
        delta: MouseScrollDelta,
        phase: TouchPhase,
        now: Instant,
    ) -> Option<GestureOutput> {
        if matches!(phase, TouchPhase::Started) {
            self.begin_gesture();
        }
        let (scaled_x, scaled_y) = scaled_scroll_delta(delta);
        if self.gesture_active {
            self.accumulated_x += scaled_x;
            self.accumulated_y += scaled_y;
        }

        if self.should_navigate() {
            self.navigation_sent = true;
            self.coalescer.reset();
            let direction = swipe_direction_to_browser_navigation(self.accumulated_x);
            self.finish_gesture_if_ended(phase);
            return direction.map(GestureOutput::Navigate);
        }

        if self.navigation_sent {
            self.finish_gesture_if_ended(phase);
            return None;
        }

        let scroll = self.coalescer.push(delta, phase, now);
        self.finish_gesture_if_ended(phase);
        scroll.map(|(x, y)| GestureOutput::Scroll(x, y))
    }

    pub fn poll_flush(&mut self, now: Instant) -> Option<(i16, i16)> {
        if self.navigation_sent {
            return None;
        }
        self.coalescer.poll_flush(now)
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        if self.navigation_sent {
            return None;
        }
        self.coalescer.next_deadline()
    }

    fn begin_gesture(&mut self) {
        self.accumulated_x = 0.0;
        self.accumulated_y = 0.0;
        self.navigation_sent = false;
        self.gesture_active = true;
        self.coalescer.reset();
    }

    fn should_navigate(&self) -> bool {
        self.gesture_active
            && !self.navigation_sent
            && self.accumulated_x.abs() >= SWIPE_NAVIGATION_THRESHOLD
            && self.accumulated_x.abs() >= SWIPE_HORIZONTAL_DOMINANCE * self.accumulated_y.abs()
    }

    fn finish_gesture_if_ended(&mut self, phase: TouchPhase) {
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.gesture_active = false;
            self.navigation_sent = false;
            self.accumulated_x = 0.0;
            self.accumulated_y = 0.0;
        }
    }
}

fn scaled_scroll_delta(delta: MouseScrollDelta) -> (f64, f64) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (
            f64::from(x) * SCROLL_LINE_UNITS,
            f64::from(y) * SCROLL_LINE_UNITS,
        ),
        MouseScrollDelta::PixelDelta(position) => (
            position.x * SCROLL_PIXEL_SCALE,
            position.y * SCROLL_PIXEL_SCALE,
        ),
    }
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
        let (delta_x, delta_y) = scaled_scroll_delta(delta);
        let discrete = matches!(delta, MouseScrollDelta::LineDelta(_, _));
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

    /// Drops any pending scroll without emitting it.
    pub fn reset(&mut self) {
        self.next_flush_at = None;
        self.accumulated_x = 0.0;
        self.accumulated_y = 0.0;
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
    fn c013_japanese_keyboard_keys_map_to_their_windows_vk_codes() {
        let normalized = |vk: u16| Some((0x8000u16 | vk) as i16);
        assert_eq!(keycode_to_win32_vk(KeyCode::IntlYen), normalized(0xDC));
        assert_eq!(keycode_to_win32_vk(KeyCode::IntlRo), normalized(0xE2));
        assert_eq!(keycode_to_win32_vk(KeyCode::KanaMode), None);
        assert_eq!(keycode_to_win32_vk(KeyCode::Convert), normalized(0x1C));
        assert_eq!(keycode_to_win32_vk(KeyCode::NonConvert), normalized(0x1D));
        assert_eq!(keycode_to_win32_vk(KeyCode::Lang1), None);
        assert_eq!(keycode_to_win32_vk(KeyCode::Lang2), None);
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_macos_jis_scancodes_map_to_kana_eisu_and_ro() {
        let normalized = |vk: u16| Some((0x8000u16 | vk) as i16);
        assert_eq!(macos_keycode_to_win32_vk(0x68), None);
        assert_eq!(macos_keycode_to_win32_vk(0x66), None);
        assert_eq!(macos_keycode_to_win32_vk(0x5E), normalized(0xE2));
        assert_eq!(macos_keycode_to_win32_vk(0x5D), normalized(0xDC));
        assert_eq!(macos_keycode_to_win32_vk(0x0C), normalized(0x51));
        assert_eq!(macos_keycode_to_win32_vk(0x41), normalized(0x6E));
        assert_eq!(macos_keycode_to_win32_vk(0x4E), normalized(0x6D));
        assert_eq!(macos_keycode_to_win32_vk(0x4C), normalized(0x0D));
        assert_eq!(macos_keycode_to_win32_vk(0x3B), normalized(0xA2));
        assert_eq!(macos_keycode_to_win32_vk(0xFFFF), None);
        assert_eq!(
            raw_macos_keycode_from_logical(&Key::Unidentified(NativeKey::MacOS(0x68))),
            Some(0x68)
        );
        assert_eq!(
            resolve_key_to_win32_vk(
                PhysicalKey::Unidentified(NativeKeyCode::MacOS(0x66)),
                &Key::Unidentified(NativeKey::MacOS(0x66)),
            ),
            None
        );
        assert_eq!(
            raw_macos_keycode_of_event(
                PhysicalKey::Unidentified(NativeKeyCode::MacOS(0x68)),
                &Key::Unidentified(NativeKey::MacOS(0x68)),
            ),
            Some(0x68)
        );
        assert!(is_japanese_input_switch_key(0x68));
        assert!(is_japanese_input_switch_key(0x66));
        assert!(!is_japanese_input_switch_key(0x5E));
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_two_finger_horizontal_swipe_maps_to_the_browser_back_and_forward() {
        assert_eq!(
            swipe_direction_to_browser_navigation(1.0),
            Some(SwipeDirection::Back)
        );
        assert_eq!(
            swipe_direction_to_browser_navigation(-1.0),
            Some(SwipeDirection::Forward)
        );
        assert_eq!(swipe_direction_to_browser_navigation(0.0), None);
        assert_eq!(browser_navigation_key_events(SwipeDirection::Back).len(), 4);
        assert_eq!(
            browser_navigation_key_events(SwipeDirection::Back)[0].vk,
            (0x8000u16 | 0x5B) as i16
        );
        assert_eq!(
            browser_navigation_key_events(SwipeDirection::Back)[1].vk,
            (0x8000u16 | 0xDB) as i16
        );
        assert_eq!(
            browser_navigation_key_events(SwipeDirection::Back)[0].modifiers,
            MODIFIER_META
        );
        assert_eq!(
            browser_navigation_key_events(SwipeDirection::Forward)[1].vk,
            (0x8000u16 | 0xDD) as i16
        );
        assert_eq!(
            browser_navigation_key_events(SwipeDirection::Back)[3].action,
            KEY_RELEASE_ACTION
        );
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_horizontal_swipe_navigates_once_and_swallows_the_rest_of_the_gesture() {
        let now = Instant::now();
        let mut router = TrackpadGestureRouter::new();
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(30.0, 0.0)),
                TouchPhase::Started,
                now
            ),
            None
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(90.0, 0.0)),
                TouchPhase::Moved,
                now
            ),
            Some(GestureOutput::Navigate(SwipeDirection::Back))
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(60.0, 0.0)),
                TouchPhase::Moved,
                now
            ),
            None
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 0.0)),
                TouchPhase::Ended,
                now
            ),
            None
        );
        assert_eq!(router.poll_flush(now + Duration::from_millis(32)), None);
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_vertical_two_finger_scroll_still_scrolls() {
        let now = Instant::now();
        let mut router = TrackpadGestureRouter::new();
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 10.0)),
                TouchPhase::Started,
                now
            ),
            None
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 30.0)),
                TouchPhase::Moved,
                now
            ),
            None
        );
        assert_eq!(
            router.poll_flush(now + Duration::from_millis(16)),
            Some((0, 80))
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 5.0)),
                TouchPhase::Ended,
                now
            ),
            Some(GestureOutput::Scroll(0, 10))
        );
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_mouse_wheel_line_delta_never_navigates() {
        let now = Instant::now();
        let mut router = TrackpadGestureRouter::new();
        assert_eq!(
            router.push(
                MouseScrollDelta::LineDelta(5.0, 0.0),
                TouchPhase::Moved,
                now
            ),
            Some(GestureOutput::Scroll(600, 0))
        );
        assert_eq!(
            router.push(
                MouseScrollDelta::LineDelta(5.0, 0.0),
                TouchPhase::Moved,
                now
            ),
            Some(GestureOutput::Scroll(600, 0))
        );
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_short_or_diagonal_gesture_scrolls_instead_of_navigating() {
        let now = Instant::now();
        let mut short = TrackpadGestureRouter::new();
        assert_eq!(
            short.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(-20.0, 0.0)),
                TouchPhase::Started,
                now
            ),
            None
        );
        assert_eq!(
            short.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(-20.0, 0.0)),
                TouchPhase::Moved,
                now
            ),
            None
        );
        assert_eq!(
            short.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 0.0)),
                TouchPhase::Ended,
                now
            ),
            Some(GestureOutput::Scroll(-80, 0))
        );

        let mut diagonal = TrackpadGestureRouter::new();
        assert_eq!(
            diagonal.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(-90.0, -60.0)),
                TouchPhase::Started,
                now
            ),
            None
        );
        assert_eq!(
            diagonal.push(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(-30.0, -60.0)),
                TouchPhase::Moved,
                now
            ),
            None
        );
        let turned = diagonal.push(
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 0.0)),
            TouchPhase::Ended,
            now,
        );
        assert!(matches!(turned, Some(GestureOutput::Scroll(_, _))));
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_kana_and_eisu_keys_switch_the_host_input_source() {
        let kana = japanese_input_switch_events(0x68).expect("kana mapping");
        assert_eq!(kana.len(), 4);
        assert_eq!(kana[0].vk, (0x8000u16 | 0xA2) as i16);
        assert_eq!(kana[0].action, KEY_PRESS_ACTION);
        assert_eq!(kana[0].modifiers, MODIFIER_CTRL);
        assert_eq!(kana[1].vk, (0x8000u16 | 0x20) as i16);
        assert_eq!(kana[1].action, KEY_PRESS_ACTION);
        assert_eq!(kana[1].modifiers, MODIFIER_CTRL);
        assert_eq!(kana[2].vk, (0x8000u16 | 0x20) as i16);
        assert_eq!(kana[2].action, KEY_RELEASE_ACTION);
        assert_eq!(kana[3].vk, (0x8000u16 | 0xA2) as i16);
        assert_eq!(kana[3].action, KEY_RELEASE_ACTION);
        assert_eq!(kana[3].modifiers, 0);

        // A host with two input sources switches source on one chord, so the
        // eisu key toggles once rather than twice.
        let eisu = japanese_input_switch_events(0x66).expect("eisu mapping");
        assert_eq!(eisu.len(), 4);
        assert_eq!(eisu[1].vk, (0x8000u16 | 0x20) as i16);
        assert_eq!(eisu[2].action, KEY_RELEASE_ACTION);
        assert_eq!(eisu[3].action, KEY_RELEASE_ACTION);

        assert!(japanese_input_switch_events(0x00).is_none());
        assert!(japanese_input_switch_events(0x5E).is_none());

        assert!(is_japanese_input_switch_code(KeyCode::KanaMode));
        assert!(is_japanese_input_switch_code(KeyCode::Lang1));
        assert!(is_japanese_input_switch_code(KeyCode::Lang2));
        assert!(!is_japanese_input_switch_code(KeyCode::KeyA));
        assert!(
            describe_key_event(
                PhysicalKey::Unidentified(NativeKeyCode::MacOS(0x68)),
                &Key::Unidentified(NativeKey::MacOS(0x68)),
                true,
            )
            .contains("kana chord")
        );
        assert!(
            describe_key_event(
                PhysicalKey::Code(KeyCode::KeyA),
                &Key::Character("a".into()),
                true,
            )
            .contains("VK")
        );
        let classified_kana = japanese_input_switch_events_for(
            PhysicalKey::Code(KeyCode::KanaMode),
            &Key::Named(winit::keyboard::NamedKey::Alt),
        )
        .expect("classified kana mapping");
        assert_eq!(classified_kana.len(), 4);
        let classified_eisu = japanese_input_switch_events_for(
            PhysicalKey::Code(KeyCode::Lang2),
            &Key::Named(winit::keyboard::NamedKey::Alt),
        )
        .expect("classified eisu mapping");
        assert_eq!(classified_eisu.len(), 4);
    }

    // @verifies C013
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c013_kana_switch_survives_a_press_swallowed_by_the_client_ime() {
        // While the client input method owns the kana key it consumes the
        // key-down and only the key-up arrives. The switch must still happen
        // exactly once, on that release.
        let mut swallowed_press = KanaSwitch::default();
        assert!(
            swallowed_press
                .on_event(MACOS_JIS_KANA_KEYCODE, false)
                .is_some()
        );
        assert!(
            swallowed_press
                .on_event(MACOS_JIS_KANA_KEYCODE, false)
                .is_none(),
            "a release without a press must switch only once"
        );

        // A normal press/release pair switches exactly once, on the press.
        let mut normal = KanaSwitch::default();
        assert!(
            normal.on_event(MACOS_JIS_KANA_KEYCODE, true).is_some(),
            "the press must switch"
        );
        assert!(
            normal.on_event(MACOS_JIS_KANA_KEYCODE, false).is_none(),
            "the release after a delivered press must not switch again"
        );

        // Eisu uses the same one-chord toggle.
        let mut eisu = KanaSwitch::default();
        assert!(
            eisu.on_event(MACOS_JIS_EISU_KEYCODE, true).is_some(),
            "the eisu press must switch"
        );

        // Unrelated keys never switch.
        let mut other = KanaSwitch::default();
        assert!(other.on_event(0x00, true).is_none());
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
