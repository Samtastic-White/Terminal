//! Mouse encoder tests: every row of the design §3.3 table.

use super::*;

fn reporting(mode: MouseMode, encoding: MouseEncoding) -> TerminalModes {
    let mut modes = TerminalModes::default();
    let mode_param = match mode {
        MouseMode::Off => 0,
        MouseMode::X10 => 9,
        MouseMode::Button => 1000,
        MouseMode::Drag => 1002,
        MouseMode::Motion => 1003,
    };
    if mode_param != 0 {
        assert!(modes.apply_private_mode(mode_param, true));
    }
    if encoding == MouseEncoding::Sgr {
        assert!(modes.apply_private_mode(1006, true));
    }
    modes
}

fn input(action: MouseAction, button: Option<MouseButton>, col: u16, row: u16) -> MouseInput {
    MouseInput {
        action,
        button,
        col,
        row,
        modifiers: MouseModifiers::default(),
    }
}

#[test]
fn x10_press_encodes_button_and_coordinates() {
    let modes = reporting(MouseMode::Button, MouseEncoding::X10);

    for (button, code) in [
        (MouseButton::Left, 0),
        (MouseButton::Middle, 1),
        (MouseButton::Right, 2),
    ] {
        let bytes = encode_mouse(input(MouseAction::Press, Some(button), 5, 7), modes)
            .expect("press reports");
        assert_eq!(bytes, vec![0x1b, b'[', b'M', 32 + code, 37, 39]);
    }
}

#[test]
fn sgr_press_encodes_decimal_fields() {
    let bytes = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::Left), 12, 34),
        reporting(MouseMode::Button, MouseEncoding::Sgr),
    )
    .expect("press reports");

    assert_eq!(bytes, b"\x1b[<0;12;34M".to_vec());
}

#[test]
fn release_uses_button_three_in_x10_and_lowercase_in_sgr() {
    let x10 = encode_mouse(
        input(MouseAction::Release, Some(MouseButton::Right), 5, 7),
        reporting(MouseMode::Button, MouseEncoding::X10),
    )
    .expect("release reports in Button mode");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 35, 37, 39]);

    let sgr = encode_mouse(
        input(MouseAction::Release, Some(MouseButton::Right), 5, 7),
        reporting(MouseMode::Button, MouseEncoding::Sgr),
    )
    .expect("release reports in Button mode");
    assert_eq!(sgr, b"\x1b[<2;5;7m".to_vec());
}

#[test]
fn drag_motion_keeps_the_held_button() {
    let x10 = encode_mouse(
        input(MouseAction::Motion, Some(MouseButton::Left), 5, 7),
        reporting(MouseMode::Drag, MouseEncoding::X10),
    )
    .expect("drag motion reports");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 64, 37, 39]);

    let sgr = encode_mouse(
        input(MouseAction::Motion, Some(MouseButton::Left), 5, 7),
        reporting(MouseMode::Drag, MouseEncoding::Sgr),
    )
    .expect("drag motion reports");
    assert_eq!(sgr, b"\x1b[<32;5;7M".to_vec());
}

#[test]
fn bare_motion_uses_button_three() {
    let x10 = encode_mouse(
        input(MouseAction::Motion, None, 5, 7),
        reporting(MouseMode::Motion, MouseEncoding::X10),
    )
    .expect("bare motion reports");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 67, 37, 39]);

    let sgr = encode_mouse(
        input(MouseAction::Motion, None, 5, 7),
        reporting(MouseMode::Motion, MouseEncoding::Sgr),
    )
    .expect("bare motion reports");
    assert_eq!(sgr, b"\x1b[<35;5;7M".to_vec());
}

#[test]
fn wheel_buttons_are_64_and_65() {
    let up = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::WheelUp), 1, 1),
        reporting(MouseMode::Button, MouseEncoding::X10),
    )
    .expect("wheel press reports");
    assert_eq!(up, vec![0x1b, b'[', b'M', 96, 33, 33]);

    let down = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::WheelDown), 1, 1),
        reporting(MouseMode::Button, MouseEncoding::Sgr),
    )
    .expect("wheel press reports");
    assert_eq!(down, b"\x1b[<65;1;1M".to_vec());
}

#[test]
fn modifiers_add_their_bits() {
    let mut event = input(MouseAction::Press, Some(MouseButton::Left), 3, 4);
    event.modifiers = MouseModifiers {
        shift: true,
        alt: false,
        ctrl: true,
    };

    let x10 = encode_mouse(event, reporting(MouseMode::Button, MouseEncoding::X10))
        .expect("press reports");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 52, 35, 36]);

    let sgr = encode_mouse(event, reporting(MouseMode::Button, MouseEncoding::Sgr))
        .expect("press reports");
    assert_eq!(sgr, b"\x1b[<20;3;4M".to_vec());
}

#[test]
fn coordinates_clamp_to_the_protocol_range() {
    let x10 = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::Left), 0, 400),
        reporting(MouseMode::Button, MouseEncoding::X10),
    )
    .expect("press reports");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 32, 33, 255]);

    let sgr = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::Left), 0, 400),
        reporting(MouseMode::Button, MouseEncoding::Sgr),
    )
    .expect("press reports");
    assert_eq!(sgr, b"\x1b[<0;1;400M".to_vec());
}

#[test]
fn x10_mode_reports_presses_only() {
    let modes = reporting(MouseMode::X10, MouseEncoding::X10);

    assert!(
        encode_mouse(
            input(MouseAction::Press, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_some()
    );
    assert!(
        encode_mouse(
            input(MouseAction::Release, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_none()
    );
    assert!(
        encode_mouse(
            input(MouseAction::Motion, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_none()
    );
}

#[test]
fn button_mode_drops_motion() {
    let modes = reporting(MouseMode::Button, MouseEncoding::Sgr);

    assert!(
        encode_mouse(
            input(MouseAction::Release, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_some()
    );
    assert!(
        encode_mouse(
            input(MouseAction::Motion, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_none()
    );
}

#[test]
fn drag_mode_requires_a_held_button() {
    let modes = reporting(MouseMode::Drag, MouseEncoding::Sgr);

    assert!(encode_mouse(input(MouseAction::Motion, None, 1, 1), modes).is_none());
    assert!(
        encode_mouse(
            input(MouseAction::Motion, Some(MouseButton::Left), 1, 1),
            modes
        )
        .is_some()
    );
}

#[test]
fn motion_mode_reports_bare_motion() {
    let modes = reporting(MouseMode::Motion, MouseEncoding::Sgr);

    assert!(encode_mouse(input(MouseAction::Motion, None, 1, 1), modes).is_some());
}

#[test]
fn off_mode_drops_everything() {
    let modes = reporting(MouseMode::Off, MouseEncoding::Sgr);

    for event in [
        input(MouseAction::Press, Some(MouseButton::Left), 1, 1),
        input(MouseAction::Release, Some(MouseButton::Left), 1, 1),
        input(MouseAction::Motion, Some(MouseButton::Left), 1, 1),
        input(MouseAction::Press, Some(MouseButton::WheelUp), 1, 1),
    ] {
        assert!(encode_mouse(event, modes).is_none());
    }
}

#[test]
fn wheel_release_and_motion_are_not_reportable() {
    let modes = reporting(MouseMode::Motion, MouseEncoding::Sgr);

    assert!(
        encode_mouse(
            input(MouseAction::Press, Some(MouseButton::WheelUp), 1, 1),
            modes
        )
        .is_some()
    );
    assert!(
        encode_mouse(
            input(MouseAction::Release, Some(MouseButton::WheelUp), 1, 1),
            modes
        )
        .is_none()
    );
    assert!(
        encode_mouse(
            input(MouseAction::Motion, Some(MouseButton::WheelUp), 1, 1),
            modes
        )
        .is_none()
    );
}

#[test]
fn press_and_release_need_a_button_identity() {
    let modes = reporting(MouseMode::Motion, MouseEncoding::Sgr);

    assert!(encode_mouse(input(MouseAction::Press, None, 1, 1), modes).is_none());
    assert!(encode_mouse(input(MouseAction::Release, None, 1, 1), modes).is_none());
}

#[test]
fn encoding_switches_without_touching_reporting() {
    let mut modes = reporting(MouseMode::Button, MouseEncoding::X10);

    assert!(modes.apply_private_mode(1006, true));
    assert_eq!(modes.mouse_mode(), MouseMode::Button);
    let sgr = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::Left), 2, 3),
        modes,
    )
    .expect("press reports");
    assert_eq!(sgr, b"\x1b[<0;2;3M".to_vec());

    assert!(modes.apply_private_mode(1006, false));
    let x10 = encode_mouse(
        input(MouseAction::Press, Some(MouseButton::Left), 2, 3),
        modes,
    )
    .expect("press reports");
    assert_eq!(x10, vec![0x1b, b'[', b'M', 32, 34, 35]);
}
