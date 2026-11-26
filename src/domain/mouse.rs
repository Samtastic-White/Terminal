//! Mouse vocabulary and protocol encoders for the foreground application.
//!
//! Reporting is negotiated through private modes (`?9`, `?1000`, `?1002`,
//! `?1003`) and the wire format through `?1006`. Encoding is pure: an event
//! that the negotiated mode does not report yields `None`, so callers drop it
//! without carrying protocol policy of their own.

// The presentation layer consumes this encoder once mouse routing lands; until
// then the unit tests are the only users in a non-test build.
#![cfg_attr(not(test), allow(dead_code))]

use crate::domain::keymap::TerminalModes;

const ESC: u8 = 0x1b;
/// X10 coordinates ride in single bytes offset by 32, so 223 is the last cell
/// the legacy protocol can express.
const X10_MAX_COORD: u16 = 223;
/// Button code reported when no button identity applies.
const NO_BUTTON: u8 = 3;
/// The motion bit the protocol adds to the button code.
const MOTION_BIT: u8 = 32;

/// Which events the application asked to receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseMode {
    #[default]
    Off,
    X10,
    Button,
    Drag,
    Motion,
}

/// Wire format negotiated independently of the reporting mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseEncoding {
    #[default]
    X10,
    Sgr,
}

/// What happened to the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Press,
    Release,
    Motion,
}

/// Physical button identity; wheel ticks are presses without a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
}

impl MouseButton {
    fn code(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Middle => 1,
            Self::Right => 2,
            Self::WheelUp => 64,
            Self::WheelDown => 65,
        }
    }

    fn is_wheel(self) -> bool {
        matches!(self, Self::WheelUp | Self::WheelDown)
    }
}

/// Modifier keys held during the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MouseModifiers {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl MouseModifiers {
    fn bits(self) -> u8 {
        u8::from(self.shift) * 4 + u8::from(self.alt) * 8 + u8::from(self.ctrl) * 16
    }
}

/// One pointer event in 1-based grid coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseInput {
    pub action: MouseAction,
    /// `None` only makes sense for bare motion.
    pub button: Option<MouseButton>,
    pub col: u16,
    pub row: u16,
    pub modifiers: MouseModifiers,
}

impl MouseMode {
    fn reports(self, action: MouseAction, button: Option<MouseButton>) -> bool {
        match self {
            Self::Off => false,
            Self::X10 => action == MouseAction::Press,
            Self::Button => matches!(action, MouseAction::Press | MouseAction::Release),
            Self::Drag => action != MouseAction::Motion || button.is_some(),
            Self::Motion => true,
        }
    }
}

/// Encodes one pointer event in the negotiated dialect.
///
/// Returns `None` when reporting is off, the mode does not cover the event
/// (X10 drops releases and motion, `Button` drops motion, `Drag` drops motion
/// without a held button), or the event has no valid wire form (wheel release
/// or wheel motion, press/release without a button identity).
pub fn encode_mouse(input: MouseInput, modes: TerminalModes) -> Option<Vec<u8>> {
    if !modes.mouse_mode().reports(input.action, input.button) {
        return None;
    }

    let button = input.button;
    match input.action {
        MouseAction::Press | MouseAction::Release => {
            let pressed = button?;
            if pressed.is_wheel() && input.action == MouseAction::Release {
                return None;
            }
        }
        MouseAction::Motion => {
            if matches!(button, Some(held) if held.is_wheel()) {
                return None;
            }
        }
    }

    let encoding = modes.mouse_encoding();
    let code = match input.action {
        MouseAction::Press => button?.code(),
        MouseAction::Motion => button.map(MouseButton::code).unwrap_or(NO_BUTTON),
        MouseAction::Release if encoding == MouseEncoding::Sgr => button?.code(),
        MouseAction::Release => NO_BUTTON,
    };
    let b = code + modifiers_bit(input.action) + input.modifiers.bits();

    match encoding {
        MouseEncoding::X10 => {
            let col = input.col.clamp(1, X10_MAX_COORD) as u8;
            let row = input.row.clamp(1, X10_MAX_COORD) as u8;
            Some(vec![ESC, b'[', b'M', 32 + b, 32 + col, 32 + row])
        }
        MouseEncoding::Sgr => {
            let final_byte = if input.action == MouseAction::Release {
                b'm'
            } else {
                b'M'
            };
            let mut bytes = Vec::with_capacity(16);
            bytes.extend_from_slice(b"\x1b[<");
            push_decimal(&mut bytes, u16::from(b));
            bytes.push(b';');
            push_decimal(&mut bytes, input.col.max(1));
            bytes.push(b';');
            push_decimal(&mut bytes, input.row.max(1));
            bytes.push(final_byte);
            Some(bytes)
        }
    }
}

fn modifiers_bit(action: MouseAction) -> u8 {
    if action == MouseAction::Motion {
        MOTION_BIT
    } else {
        0
    }
}

fn push_decimal(bytes: &mut Vec<u8>, value: u16) {
    if value >= 10 {
        push_decimal(bytes, value / 10);
    }
    bytes.push(b'0' + (value % 10) as u8);
}

#[cfg(test)]
mod tests;
