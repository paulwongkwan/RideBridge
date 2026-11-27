//! Bluetooth Fitness Machine Service (FTMS, `0x1826`).
//!
//! Generic trainers expose Indoor Bike Data and a control point. We use the
//! standard control point procedures to approximate virtual gearing on
//! trainers that do not implement Zwift's proprietary ratio protocol.

use uuid::Uuid;

use super::trainer::RidingData;

pub const SERVICE: Uuid = Uuid::from_u128(0x0000_1826_0000_1000_8000_00805f9b34fb);
pub const CHAR_FEATURE: Uuid = Uuid::from_u128(0x0000_2acc_0000_1000_8000_00805f9b34fb);
pub const CHAR_INDOOR_BIKE: Uuid = Uuid::from_u128(0x0000_2ad2_0000_1000_8000_00805f9b34fb);
pub const CHAR_INCLINATION_RANGE: Uuid = Uuid::from_u128(0x0000_2ad5_0000_1000_8000_00805f9b34fb);
pub const CHAR_RESISTANCE_RANGE: Uuid = Uuid::from_u128(0x0000_2ad6_0000_1000_8000_00805f9b34fb);
pub const CHAR_CONTROL_POINT: Uuid = Uuid::from_u128(0x0000_2ad9_0000_1000_8000_00805f9b34fb);
pub const CHAR_STATUS: Uuid = Uuid::from_u128(0x0000_2ada_0000_1000_8000_00805f9b34fb);

pub const OP_REQUEST_CONTROL: u8 = 0x00;
pub const OP_RESET: u8 = 0x01;
pub const OP_SET_RESISTANCE: u8 = 0x04;
pub const OP_SET_POWER: u8 = 0x05;
pub const OP_SET_SIMULATION: u8 = 0x11;
pub const OP_RESPONSE: u8 = 0x80;

pub const RESULT_SUCCESS: u8 = 0x01;

pub fn request_control() -> Vec<u8> {
    vec![OP_REQUEST_CONTROL]
}

pub fn reset() -> Vec<u8> {
    vec![OP_RESET]
}

/// Target resistance level, raw unitless value (0.1 resolution).
pub fn set_resistance(raw: u16) -> Vec<u8> {
    vec![OP_SET_RESISTANCE, raw.min(255) as u8]
}

pub fn set_power(watts: u16) -> Vec<u8> {
    let mut out = vec![OP_SET_POWER];
    out.extend_from_slice(&(watts.min(i16::MAX as u16) as i16).to_le_bytes());
    out
}

/// Simulation parameters: 0.001 m/s wind, 0.01 % grade, 0.0001 Crr, 0.01 Cw.
pub fn set_simulation(grade_pct: f32, crr: f32, cw: f32) -> Vec<u8> {
    let grade = (grade_pct * 100.0)
        .round()
        .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    let crr_raw = (crr / 0.0001).round().clamp(0.0, 255.0) as u8;
    let cw_raw = (cw / 0.01).round().clamp(0.0, 255.0) as u8;
    let mut out = vec![OP_SET_SIMULATION];
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&grade.to_le_bytes());
    out.push(crr_raw);
    out.push(cw_raw);
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Features {
    pub machine: u32,
    pub target: u32,
}

impl Features {
    pub fn inclination(&self) -> bool {
        self.target & (1 << 1) != 0
    }

    pub fn resistance(&self) -> bool {
        self.target & (1 << 2) != 0
    }

    pub fn simulation(&self) -> bool {
        self.target & (1 << 15) != 0
    }
}

pub fn parse_features(buf: &[u8]) -> Option<Features> {
    if buf.len() < 8 {
        return None;
    }
    Some(Features {
        machine: u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]),
        target: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Range {
    pub min: i32,
    pub max: i32,
    pub increment: u16,
}

pub fn parse_range(buf: &[u8]) -> Option<Range> {
    if buf.len() < 6 {
        return None;
    }
    Some(Range {
        min: i32::from(i16::from_le_bytes([buf[0], buf[1]])),
        max: i32::from(i16::from_le_bytes([buf[2], buf[3]])),
        increment: u16::from_le_bytes([buf[4], buf[5]]),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub request: u8,
    pub result: u8,
}

impl Ack {
    pub fn success(&self) -> bool {
        self.result == RESULT_SUCCESS
    }

    pub fn text(&self) -> &'static str {
        match self.result {
            RESULT_SUCCESS => "success",
            0x02 => "operation not supported",
            0x03 => "invalid parameter",
            0x04 => "operation failed",
            0x05 => "control not permitted",
            _ => "unknown result",
        }
    }
}

/// Parse `0x80 <request> <result>` from the control point.
pub fn parse_ack(buf: &[u8]) -> Option<Ack> {
    if buf.len() < 3 || buf[0] != OP_RESPONSE {
        return None;
    }
    Some(Ack {
        request: buf[1],
        result: buf[2],
    })
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn u8(&mut self) -> Option<u8> {
        let value = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    fn u16(&mut self) -> Option<u16> {
        let bytes = [self.u8()?, self.u8()?];
        Some(u16::from_le_bytes(bytes))
    }

    fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        self.pos = self.pos.checked_add(count)?;
        (self.pos <= self.buf.len()).then_some(())
    }
}

/// Decode an Indoor Bike Data notification. Bit 0 ("More Data") is inverted:
/// when clear, instantaneous speed is present.
pub fn parse_indoor_bike_data(buf: &[u8]) -> Option<RidingData> {
    let mut cursor = Cursor::new(buf);
    let flags = cursor.u16()?;
    let mut data = RidingData::default();

    if flags & 0x0001 == 0 {
        let speed = cursor.u16()?;
        data.speed_mps = f32::from(speed) / 100.0 / 3.6;
    }
    if flags & 0x0002 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x0004 != 0 {
        let cadence = cursor.u16()?;
        data.cadence_rpm = u32::from(cadence) / 2;
    }
    if flags & 0x0008 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x0010 != 0 {
        cursor.skip(3)?;
    }
    if flags & 0x0020 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x0040 != 0 {
        let power = cursor.i16()?;
        data.power_w = power.max(0) as u32;
    }
    if flags & 0x0080 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x0100 != 0 {
        cursor.skip(5)?;
    }
    // Bits 9/10 are energy per hour and per minute; heart rate is bit 11.
    if flags & 0x0200 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x0400 != 0 {
        cursor.skip(1)?;
    }
    if flags & 0x0800 != 0 {
        data.heart_rate = u32::from(cursor.u8()?);
    }
    if flags & 0x1000 != 0 {
        cursor.skip(1)?;
    }
    if flags & 0x2000 != 0 {
        cursor.skip(2)?;
    }
    if flags & 0x4000 != 0 {
        cursor.skip(2)?;
    }

    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_point_encoders() {
        assert_eq!(request_control(), vec![0x00]);
        assert_eq!(set_resistance(150), vec![0x04, 150]);
        assert_eq!(set_power(250), vec![0x05, 0xfa, 0x00]);
        assert_eq!(
            set_simulation(5.0, 0.004, 0.51),
            vec![0x11, 0x00, 0x00, 0xf4, 0x01, 40, 51]
        );
        assert_eq!(reset(), vec![0x01]);
    }

    #[test]
    fn physical_param_layout_is_clamped() {
        assert_eq!(set_resistance(1000), vec![0x04, 255]);
    }

    #[test]
    fn indoor_bike_data_example() {
        // flags 0x0044: speed + cadence + power
        let packet = [0x44, 0x00, 0x10, 0x0e, 0xb4, 0x00, 0xfa, 0x00];
        let data = parse_indoor_bike_data(&packet).unwrap();
        assert!((data.speed_mps - 10.0).abs() < 1e-4);
        assert_eq!(data.cadence_rpm, 90);
        assert_eq!(data.power_w, 250);
        assert_eq!(data.heart_rate, 0);
    }

    #[test]
    fn heart_rate_uses_the_spec_bit() {
        // More Data + heart rate present, no speed.
        let packet = [0x01, 0x08, 128];
        let data = parse_indoor_bike_data(&packet).unwrap();
        assert_eq!(data.heart_rate, 128);
        assert_eq!(data.speed_mps, 0.0);

        // Energy per hour (bit 9) must not be mistaken for heart rate.
        let packet = [0x01, 0x02, 0x34, 0x12];
        let data = parse_indoor_bike_data(&packet).unwrap();
        assert_eq!(data.heart_rate, 0);
    }

    #[test]
    fn more_data_hides_speed() {
        let packet = [0x45, 0x00, 0xb4, 0x00, 0xfa, 0x00];
        let data = parse_indoor_bike_data(&packet).unwrap();
        assert_eq!(data.speed_mps, 0.0);
        assert_eq!(data.cadence_rpm, 90);
        assert_eq!(data.power_w, 250);
    }

    #[test]
    fn parses_features_and_ranges() {
        let features = parse_features(&[0x82, 0x44, 0x00, 0x00, 0x1e, 0xe1, 0x00, 0x00]).unwrap();
        assert_eq!(features.machine, 0x4482);
        assert_eq!(features.target, 0xe11e);
        assert!(features.resistance());
        assert!(features.inclination());
        assert!(features.simulation());

        let range = parse_range(&[0x00, 0x00, 0xc8, 0x00, 0x01, 0x00]).unwrap();
        assert_eq!(range.min, 0);
        assert_eq!(range.max, 200);
        assert_eq!(range.increment, 1);
    }

    #[test]
    fn parses_control_ack() {
        assert_eq!(
            parse_ack(&[0x80, 0x04, 0x01]),
            Some(Ack {
                request: 0x04,
                result: 0x01
            })
        );
        assert!(parse_ack(&[0x80, 0x04, 0x01]).unwrap().success());
        assert_eq!(
            parse_ack(&[0x80, 0x04, 0x05]).unwrap().text(),
            "control not permitted"
        );
        assert!(parse_ack(&[0x04, 0x01]).is_none());
    }

    #[test]
    fn truncated_packets_are_rejected() {
        assert!(parse_indoor_bike_data(&[0x44]).is_none());
        assert!(parse_indoor_bike_data(&[0x44, 0x00, 0x10]).is_none());
        assert!(parse_features(&[0x00]).is_none());
        assert!(parse_range(&[0x00]).is_none());
    }
}
