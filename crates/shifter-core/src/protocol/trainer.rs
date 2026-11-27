//! Zwift trainer protocol used by the KICKR CORE for native virtual shifting.
//!
//! Reverse engineered by Makinolo; wire format re-verified against the
//! `csanz91/kickr_esp32` reference implementation.
//!
//! Everything is a command byte followed by protobuf fields:
//! - `0x03` riding data (notification `…0002`)
//! - `0x04` HubCommand (write to `…0003`)
//! - `0x00` information request (write to `…0003`)
//! - `0x3C` information response (indicate `…0004`)

use uuid::Uuid;

use super::wire::*;

pub const SERVICE_UUID: Uuid = Uuid::from_u128(0x0000_0001_19ca_4651_86e5_fa29_dcdd_09d1);
pub const CHAR_DATA: Uuid = Uuid::from_u128(0x0000_0002_19ca_4651_86e5_fa29_dcdd_09d1);
pub const CHAR_WRITE: Uuid = Uuid::from_u128(0x0000_0003_19ca_4651_86e5_fa29_dcdd_09d1);
pub const CHAR_INDICATE: Uuid = Uuid::from_u128(0x0000_0004_19ca_4651_86e5_fa29_dcdd_09d1);

/// Frontal aero area coefficient (`CW * a * 10000`) Zwift uses.
pub const CW_A: u32 = 5_100;
/// Rolling resistance (`Crr * 100000`) Zwift uses.
pub const C_RR: u32 = 400;

pub const CMD_RIDING_DATA: u8 = 0x03;
pub const CMD_COMMAND: u8 = 0x04;
pub const CMD_INFO_REQUEST: u8 = 0x00;
pub const CMD_INFO_RESPONSE: u8 = 0x3C;

/// `RideOn` + protocol `01 02`, as used for trainer connections.
pub fn handshake() -> &'static [u8] {
    b"RideOn\x01\x02"
}

/// `HubCommand { PowerTarget = 3, Simulation = 4, Physical = 5 }`
///
/// `Physical { BikeWeightx100 = 4, RiderWeightx100 = 5, GearRatioX10000 = 2 }`
pub fn encode_physical(ratio_x10000: u32, bike_kg: f32, rider_kg: f32) -> Vec<u8> {
    let mut body = Vec::with_capacity(12);
    put_varint_field(&mut body, 2, u64::from(ratio_x10000));
    put_varint_field(&mut body, 4, (bike_kg.max(0.0) * 100.0).round() as u64);
    put_varint_field(&mut body, 5, (rider_kg.max(0.0) * 100.0).round() as u64);

    let mut out = Vec::with_capacity(body.len() + 3);
    out.push(CMD_COMMAND);
    put_len_field(&mut out, 5, &body);
    out
}

/// `Simulation { Wind = 1, InclineX100 = 2, CWa = 3, Crr = 4 }`.
///
/// Used with `incline_pct` 0 for normal riding and raised while the brake
/// lever is squeezed.
pub fn encode_simulation(incline_pct: f32) -> Vec<u8> {
    let mut body = Vec::with_capacity(14);
    put_sint_field(&mut body, 1, 0); // wind, Zwift always sends 0
    put_sint_field(&mut body, 2, (incline_pct * 100.0).round() as i32);
    put_varint_field(&mut body, 3, u64::from(CW_A));
    put_varint_field(&mut body, 4, u64::from(C_RR));

    let mut out = Vec::with_capacity(body.len() + 3);
    out.push(CMD_COMMAND);
    put_len_field(&mut out, 4, &body);
    out
}

/// Information request: command `0x00` with field 1 = parameter.
pub fn encode_info_request(parameter: u32) -> Vec<u8> {
    let mut out = vec![CMD_INFO_REQUEST];
    put_varint_field(&mut out, 1, u64::from(parameter));
    out
}

/// Parameter 520 asks the trainer for the current virtual gear ratio.
pub fn gear_info_request() -> Vec<u8> {
    encode_info_request(520)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RidingData {
    pub power_w: u32,
    pub cadence_rpm: u32,
    /// Zwift reports speed in m/s × 100 (8.29 at ~190 W matches ~30 km/h).
    pub speed_mps: f32,
    pub heart_rate: u32,
}

/// Parse a `0x03` riding-data notification.
pub fn parse_riding(packet: &[u8]) -> Option<RidingData> {
    if packet.first() != Some(&CMD_RIDING_DATA) {
        return None;
    }
    let mut data = RidingData::default();
    let mut seen = false;
    let mut reader = FieldReader::new(&packet[1..]);
    while let Some(field) = reader.next_field() {
        if let FieldValue::Varint(value) = field.value {
            match field.number {
                1 => {
                    data.power_w = value as u32;
                    seen = true;
                }
                2 => {
                    data.cadence_rpm = value as u32;
                    seen = true;
                }
                3 => {
                    data.speed_mps = value as f32 / 100.0;
                    seen = true;
                }
                4 => {
                    data.heart_rate = value as u32;
                    seen = true;
                }
                _ => {}
            }
        }
    }
    seen.then_some(data)
}

/// Parse a `0x3C` information response and pull out field 8 (gear ratio ×10000).
pub fn parse_gear_ratio(packet: &[u8]) -> Option<u32> {
    if packet.first() != Some(&CMD_INFO_RESPONSE) {
        return None;
    }
    let ratio = find_varint_field(&packet[1..], 8, 3)? as u32;
    // Reject obvious noise: anything outside a 0.01 .. 10.0 gear ratio.
    (10..=100_000).contains(&ratio).then_some(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_bytes() {
        assert_eq!(
            handshake(),
            &[0x52, 0x69, 0x64, 0x65, 0x4f, 0x6e, 0x01, 0x02]
        );
    }

    #[test]
    fn gear_info_request_matches_capture() {
        assert_eq!(gear_info_request(), vec![0x00, 0x08, 0x88, 0x04]);
        assert_eq!(encode_info_request(0), vec![0x00, 0x08, 0x00]);
    }

    #[test]
    fn physical_param_layout() {
        // ratio 0.75 (7500), 8 kg bike, 75 kg rider
        assert_eq!(
            encode_physical(7500, 8.0, 75.0),
            vec![
                0x04, 0x2a, 0x09, 0x10, 0xcc, 0x3a, 0x20, 0xa0, 0x06, 0x28, 0xcc, 0x3a
            ]
        );
    }

    #[test]
    fn simulation_param_layout() {
        assert_eq!(
            encode_simulation(0.0),
            vec![
                0x04, 0x22, 0x0a, 0x08, 0x00, 0x10, 0x00, 0x18, 0xec, 0x27, 0x20, 0x90, 0x03
            ]
        );
        // 10 % grade -> incline 1000 -> zig-zag 2000
        let brake = encode_simulation(10.0);
        assert_eq!(&brake[..4], &[0x04, 0x22, 0x0b, 0x08]);
        assert_eq!(&brake[5..8], &[0x10, 0xd0, 0x0f]);
    }

    #[test]
    fn parsing_riding_data_capture() {
        let packet = [
            0x03, 0x08, 0xbe, 0x01, 0x10, 0x50, 0x18, 0xbd, 0x06, 0x20, 0x00, 0x28, 0xe2, 0xba,
            0x01, 0x30, 0x8b, 0xeb, 0x01,
        ];
        let data = parse_riding(&packet).unwrap();
        assert_eq!(data.power_w, 190);
        assert_eq!(data.cadence_rpm, 80);
        assert!((data.speed_mps - 8.29).abs() < 0.001);
        assert_eq!(data.heart_rate, 0);
    }

    #[test]
    fn parsing_gear_ratio() {
        let flat = [0x3c, 0x40, 0xcc, 0x3a];
        assert_eq!(parse_gear_ratio(&flat), Some(7500));

        // Nested inside field 2, as the device-info response is.
        let nested = [0x3c, 0x12, 0x03, 0x40, 0xcc, 0x3a];
        assert_eq!(parse_gear_ratio(&nested), Some(7500));

        let nonsense = [0x3c, 0x40, 0x01];
        assert_eq!(parse_gear_ratio(&nonsense), None);
        assert_eq!(parse_gear_ratio(&[0x03]), None);
    }
}
