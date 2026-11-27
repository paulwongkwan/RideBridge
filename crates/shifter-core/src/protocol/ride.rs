//! Zwift Ride / SF2 controller protocol.
//!
//! Both halves are supported; each sends `0x23` keypad-status notifications
//! with an inverted button bitmap. A cleared bit means the button is pressed.
//!
//! Bit values verified against live Zwift Ride (`0xFC82`) controller hardware
//! and cross-checked with Makinolo's `0x23` keypad-status wire captures.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::wire::*;

pub const SERVICE_LEGACY: Uuid = Uuid::from_u128(0x0000_0001_19ca_4651_86e5_fa29_dcdd_09d1);
pub const SERVICE_FC82: Uuid = Uuid::from_u128(0x0000_fc82_0000_1000_8000_00805f9b34fb);
pub const CHAR_ASYNC: Uuid = Uuid::from_u128(0x0000_0002_19ca_4651_86e5_fa29_dcdd_09d1);
pub const CHAR_SYNC_RX: Uuid = Uuid::from_u128(0x0000_0003_19ca_4651_86e5_fa29_dcdd_09d1);
pub const CHAR_SYNC_TX: Uuid = Uuid::from_u128(0x0000_0004_19ca_4651_86e5_fa29_dcdd_09d1);

pub const CMD_KEYPAD: u8 = 0x23;

/// Every button the controller can report.
///
/// Masks are the *pressed* bits; the wire bitmap is inverted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RideButton {
    Left,
    Up,
    Right,
    Down,
    A,
    B,
    Y,
    Z,
    ShiftUpL,
    ShiftDownL,
    PowerUpL,
    OnOffL,
    ShiftUpR,
    ShiftDownR,
    PowerUpR,
    OnOffR,
}

impl RideButton {
    pub const ALL: [RideButton; 16] = [
        RideButton::Left,
        RideButton::Up,
        RideButton::Right,
        RideButton::Down,
        RideButton::A,
        RideButton::B,
        RideButton::Y,
        RideButton::Z,
        RideButton::ShiftUpL,
        RideButton::ShiftDownL,
        RideButton::PowerUpL,
        RideButton::OnOffL,
        RideButton::ShiftUpR,
        RideButton::ShiftDownR,
        RideButton::PowerUpR,
        RideButton::OnOffR,
    ];

    pub const fn mask(self) -> u32 {
        match self {
            RideButton::Left => 0x00001,
            RideButton::Up => 0x00002,
            RideButton::Right => 0x00004,
            RideButton::Down => 0x00008,
            RideButton::A => 0x00010,
            RideButton::B => 0x00020,
            RideButton::Y => 0x00040,
            RideButton::Z => 0x00080,
            RideButton::ShiftUpL => 0x00100,
            RideButton::ShiftDownL => 0x00200,
            RideButton::PowerUpL => 0x00400,
            RideButton::OnOffL => 0x00800,
            RideButton::ShiftUpR => 0x01000,
            RideButton::ShiftDownR => 0x02000,
            RideButton::PowerUpR => 0x04000,
            RideButton::OnOffR => 0x08000,
        }
    }

    /// Decode a single button bit. A combined mask intentionally returns None;
    /// use [`RideInput::buttons`] for a combined pressed mask.
    pub fn from_bit(bit: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|button| button.mask() == bit)
    }

    /// Backwards-compatible name for [`RideButton::from_bit`].
    pub fn from_mask(mask: u32) -> Option<Self> {
        Self::from_bit(mask)
    }

    /// Index in [`RideButton::ALL`], usable for small fixed arrays.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|button| *button == self)
            .unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        match self {
            RideButton::Left => "D-pad left",
            RideButton::Up => "D-pad up",
            RideButton::Right => "D-pad right",
            RideButton::Down => "D-pad down",
            RideButton::A => "A",
            RideButton::B => "B",
            RideButton::Y => "Y",
            RideButton::Z => "Z",
            RideButton::ShiftUpL => "LS1",
            RideButton::ShiftDownL => "LS2",
            RideButton::PowerUpL => "LB",
            RideButton::OnOffL => "Power left",
            RideButton::ShiftUpR => "RS1",
            RideButton::ShiftDownR => "RS2",
            RideButton::PowerUpR => "RB",
            RideButton::OnOffR => "Power right",
        }
    }

    pub fn is_shift(self) -> bool {
        matches!(
            self,
            RideButton::ShiftUpL
                | RideButton::ShiftDownL
                | RideButton::ShiftUpR
                | RideButton::ShiftDownR
        )
    }

    pub fn is_left_shift(self) -> bool {
        matches!(self, RideButton::ShiftUpL | RideButton::ShiftDownL)
    }

    pub fn is_right_shift(self) -> bool {
        matches!(self, RideButton::ShiftUpR | RideButton::ShiftDownR)
    }
}

/// All documented button bits.
pub const BTN_KNOWN: u32 = 0xffff;
pub const SHIFT_UP_L: u32 = RideButton::ShiftUpL.mask();
pub const SHIFT_DOWN_L: u32 = RideButton::ShiftDownL.mask();
pub const SHIFT_UP_R: u32 = RideButton::ShiftUpR.mask();
pub const SHIFT_DOWN_R: u32 = RideButton::ShiftDownR.mask();

pub fn handshake() -> &'static [u8] {
    b"RideOn"
}

/// Build a `0x23 RideKeyPadStatus` notification for tests and diagnostics.
/// The wire bitmap is inverted, so a pressed bit becomes a cleared bit.
pub fn encode_keypad_status(pressed: u32) -> Vec<u8> {
    let mut out = vec![CMD_KEYPAD, 0x08];
    put_varint(&mut out, u64::from(!pressed));
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RideInput {
    /// Raw inverse-logic bitmap from field 1.
    pub raw_map: u32,
    /// Documented buttons currently pressed.
    pub pressed: u32,
    /// Analog lever values: 0 = left (ZL), 1 = right (ZR), -100..100.
    pub levers: [i32; 4],
}

impl RideInput {
    pub fn buttons(&self) -> Vec<RideButton> {
        RideButton::ALL
            .into_iter()
            .filter(|button| self.pressed & button.mask() != 0)
            .collect()
    }
}

/// Decode a `0x23 RideKeyPadStatus` notification.
pub fn parse(packet: &[u8]) -> Option<RideInput> {
    if packet.first() != Some(&CMD_KEYPAD) {
        return None;
    }

    let mut input = RideInput::default();
    let mut have_map = false;

    let mut reader = FieldReader::new(&packet[1..]);
    while let Some(field) = reader.next_field() {
        match (field.number, field.value) {
            (1, FieldValue::Varint(value)) => {
                input.raw_map = value as u32;
                have_map = true;
            }
            // Older layout: field 2 wraps repeated field-1 analog records.
            (2, FieldValue::Bytes(inner)) => parse_analog_group(inner, &mut input.levers),
            // Current layout: each analog record is a repeated field 3.
            (3, FieldValue::Bytes(record)) => {
                if let Some((location, value)) = parse_analog_record(record) {
                    set_lever(&mut input.levers, location, value);
                }
            }
            _ => {}
        }
    }

    if !have_map {
        return None;
    }
    input.pressed = !input.raw_map & BTN_KNOWN;
    Some(input)
}

fn parse_analog_group(buf: &[u8], levers: &mut [i32; 4]) {
    let mut reader = FieldReader::new(buf);
    let mut found = false;
    while let Some(field) = reader.next_field() {
        if let (_, FieldValue::Bytes(record)) = (field.number, field.value) {
            if let Some((location, value)) = parse_analog_record(record) {
                set_lever(levers, location, value);
                found = true;
            }
        }
    }
    if !found {
        // Some captures store the record directly under field 2.
        if let Some((location, value)) = parse_analog_record(buf) {
            set_lever(levers, location, value);
        }
    }
}

fn parse_analog_record(buf: &[u8]) -> Option<(u8, i32)> {
    let mut location = None;
    let mut value = 0i32;
    let mut reader = FieldReader::new(buf);
    while let Some(field) = reader.next_field() {
        if let FieldValue::Varint(v) = field.value {
            match field.number {
                1 => location = Some(v as u8),
                2 => value = unzigzag(v),
                _ => {}
            }
        }
    }
    location.map(|location| (location, value))
}

fn set_lever(levers: &mut [i32; 4], location: u8, value: i32) {
    if let Some(slot) = levers.get_mut(usize::from(location)) {
        *slot = value.clamp(-100, 100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a notification that reports exactly the given buttons as pressed.
    fn packet(pressed: u32) -> Vec<u8> {
        encode_keypad_status(pressed)
    }

    #[test]
    fn idle_packet() {
        let input = parse(&packet(0)).unwrap();
        assert_eq!(input.raw_map, 0xffff_ffff);
        assert_eq!(input.pressed, 0);
        assert_eq!(input.levers, [0; 4]);
    }

    #[test]
    fn makinolo_capture_is_left_dpad() {
        let input = parse(&[0x23, 0x08, 0xfe, 0xff, 0xff, 0xff, 0x0f]).unwrap();
        assert_eq!(input.pressed, RideButton::Left.mask());
        assert_eq!(input.buttons(), vec![RideButton::Left]);
    }

    #[test]
    fn every_documented_button_decodes() {
        for button in RideButton::ALL {
            let input = parse(&packet(button.mask())).unwrap();
            assert_eq!(input.pressed, button.mask(), "{} mask", button.label());
            assert_eq!(input.buttons(), vec![button]);
            assert_eq!(RideButton::from_mask(input.pressed), Some(button));
        }
    }

    #[test]
    fn z_and_power_buttons_are_not_shifts() {
        for button in [
            RideButton::Z,
            RideButton::PowerUpL,
            RideButton::PowerUpR,
            RideButton::OnOffL,
            RideButton::OnOffR,
            RideButton::A,
        ] {
            let input = parse(&packet(button.mask())).unwrap();
            assert!(!button.is_shift(), "{} should not shift", button.label());
            assert_eq!(input.pressed & BTN_KNOWN, button.mask());
        }
    }

    #[test]
    fn every_button_mask_matches_zwift() {
        let expected = [
            (RideButton::Left, 0x0001),
            (RideButton::Up, 0x0002),
            (RideButton::Right, 0x0004),
            (RideButton::Down, 0x0008),
            (RideButton::A, 0x0010),
            (RideButton::B, 0x0020),
            (RideButton::Y, 0x0040),
            (RideButton::Z, 0x0080),
            (RideButton::ShiftUpL, 0x0100),
            (RideButton::ShiftDownL, 0x0200),
            (RideButton::PowerUpL, 0x0400),
            (RideButton::OnOffL, 0x0800),
            (RideButton::ShiftUpR, 0x1000),
            (RideButton::ShiftDownR, 0x2000),
            (RideButton::PowerUpR, 0x4000),
            (RideButton::OnOffR, 0x8000),
        ];
        for (button, mask) in expected {
            assert_eq!(button.mask(), mask, "{} mask", button.label());
            assert_eq!(RideButton::from_bit(mask), Some(button));
            assert_eq!(RideButton::from_mask(mask), Some(button));
        }
        assert_eq!(RideButton::from_bit(0), None);
    }

    #[test]
    fn live_zwift_ride_captures_decode_correctly() {
        let captures = [
            ([0x23, 0x08, 0xff, 0xfe, 0xff, 0xff, 0x0f], RideButton::Z),
            (
                [0x23, 0x08, 0xff, 0xfd, 0xff, 0xff, 0x0f],
                RideButton::ShiftUpL,
            ),
            (
                [0x23, 0x08, 0xff, 0xfb, 0xff, 0xff, 0x0f],
                RideButton::ShiftDownL,
            ),
            (
                [0x23, 0x08, 0xff, 0xf7, 0xff, 0xff, 0x0f],
                RideButton::PowerUpL,
            ),
            (
                [0x23, 0x08, 0xff, 0xef, 0xff, 0xff, 0x0f],
                RideButton::OnOffL,
            ),
            (
                [0x23, 0x08, 0xff, 0xdf, 0xff, 0xff, 0x0f],
                RideButton::ShiftUpR,
            ),
            (
                [0x23, 0x08, 0xff, 0xbf, 0xff, 0xff, 0x0f],
                RideButton::ShiftDownR,
            ),
            (
                [0x23, 0x08, 0xff, 0xff, 0xfe, 0xff, 0x0f],
                RideButton::PowerUpR,
            ),
        ];
        for (bytes, expected) in captures {
            let input = parse(&bytes).unwrap();
            assert_eq!(input.pressed, expected.mask(), "{expected:?}");
            assert_eq!(input.buttons(), vec![expected]);
        }
    }

    #[test]
    fn packet_builder_round_trips_every_button() {
        for button in RideButton::ALL {
            assert_eq!(
                parse(&encode_keypad_status(button.mask()))
                    .unwrap()
                    .buttons(),
                vec![button]
            );
        }
    }

    #[test]
    fn shift_bits_match_zwift() {
        assert_eq!(RideButton::ShiftUpL.mask(), 0x0100);
        assert_eq!(RideButton::ShiftDownL.mask(), 0x0200);
        assert_eq!(RideButton::ShiftUpR.mask(), 0x1000);
        assert_eq!(RideButton::ShiftDownR.mask(), 0x2000);
        assert_eq!(BTN_KNOWN, 0xffff);
    }

    #[test]
    fn analog_repeated_field_three() {
        // location 1 (right lever), -40
        let input = parse(&[
            0x23, 0x08, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x1a, 0x04, 0x08, 0x01, 0x10, 0x4f,
        ])
        .unwrap();
        assert_eq!(input.levers[0], 0);
        assert_eq!(input.levers[1], -40);
    }

    #[test]
    fn analog_grouped_field_two() {
        let packet = [
            0x23, 0x08, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x12, 0x06, 0x0a, 0x04, 0x08, 0x00, 0x10,
            0x4f,
        ];
        let input = parse(&packet).unwrap();
        assert_eq!(input.levers[0], -40);
    }

    #[test]
    fn rejects_non_keypad_packets() {
        assert!(parse(&[0x19, 0x08, 0x00]).is_none());
        assert!(parse(&[]).is_none());
    }
}
