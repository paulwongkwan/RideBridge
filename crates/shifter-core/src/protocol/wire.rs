//! Tiny protobuf wire-format helpers.
//!
//! The Zwift BLE protocols only use varints, zig-zag signed varints and
//! length-delimited submessages, so a full protobuf code generator would be
//! overkill here.

pub const WIRE_VARINT: u8 = 0;
pub const WIRE_LEN: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldValue<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
    pub number: u32,
    pub value: FieldValue<'a>,
}

pub fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let byte = buf[*pos];
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
    }
    None
}

/// Zig-zag encode a signed 32-bit value (protobuf `sint32`).
pub fn zigzag(value: i32) -> u64 {
    ((value << 1) ^ (value >> 31)) as u32 as u64
}

/// Zig-zag decode a protobuf `sint32`.
pub fn unzigzag(value: u64) -> i32 {
    let v = value as u32;
    ((v >> 1) as i32) ^ -((v & 1) as i32)
}

pub fn put_tag(out: &mut Vec<u8>, number: u32, wire: u8) {
    put_varint(out, (u64::from(number) << 3) | u64::from(wire));
}

pub fn put_varint_field(out: &mut Vec<u8>, number: u32, value: u64) {
    put_tag(out, number, WIRE_VARINT);
    put_varint(out, value);
}

pub fn put_sint_field(out: &mut Vec<u8>, number: u32, value: i32) {
    put_tag(out, number, WIRE_VARINT);
    put_varint(out, zigzag(value));
}

pub fn put_len_field(out: &mut Vec<u8>, number: u32, data: &[u8]) {
    put_tag(out, number, WIRE_LEN);
    put_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

pub struct FieldReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> FieldReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Read the next field, skipping fixed-width values and stopping on the
    /// unsupported `start group` / `end group` wire types.
    pub fn next_field(&mut self) -> Option<Field<'a>> {
        loop {
            if self.pos >= self.buf.len() {
                return None;
            }
            let key = read_varint(self.buf, &mut self.pos)?;
            let number = (key >> 3) as u32;
            let wire = (key & 0x07) as u8;
            match wire {
                WIRE_VARINT => {
                    let value = read_varint(self.buf, &mut self.pos)?;
                    return Some(Field {
                        number,
                        value: FieldValue::Varint(value),
                    });
                }
                WIRE_LEN => {
                    let len = read_varint(self.buf, &mut self.pos)? as usize;
                    let end = self.pos.checked_add(len)?;
                    if end > self.buf.len() {
                        return None;
                    }
                    let slice = &self.buf[self.pos..end];
                    self.pos = end;
                    return Some(Field {
                        number,
                        value: FieldValue::Bytes(slice),
                    });
                }
                1 => {
                    if self.pos + 8 > self.buf.len() {
                        return None;
                    }
                    self.pos += 8;
                }
                5 => {
                    if self.pos + 4 > self.buf.len() {
                        return None;
                    }
                    self.pos += 4;
                }
                _ => return None,
            }
        }
    }
}

/// Recursively look for a varint field with the given number. Used for the
/// trainer's device-info response, which nests its payload a few levels deep.
pub fn find_varint_field(buf: &[u8], number: u32, depth: u8) -> Option<u64> {
    if depth == 0 {
        return None;
    }
    let mut reader = FieldReader::new(buf);
    while let Some(field) = reader.next_field() {
        match field.value {
            FieldValue::Varint(value) if field.number == number => return Some(value),
            FieldValue::Bytes(inner) => {
                if let Some(value) = find_varint_field(inner, number, depth - 1) {
                    return Some(value);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_round_trip() {
        for value in [0u64, 1, 127, 128, 300, 520, 7500, 5100, 400, 27_993] {
            let mut buf = Vec::new();
            put_varint(&mut buf, value);
            let mut pos = 0;
            assert_eq!(read_varint(&buf, &mut pos), Some(value));
            assert_eq!(pos, buf.len());
        }
        let mut buf = Vec::new();
        put_varint(&mut buf, 7500);
        assert_eq!(buf, vec![0xcc, 0x3a]);
    }

    #[test]
    fn zigzag_round_trip() {
        for value in [
            0,
            1,
            -1,
            40,
            -40,
            100,
            -100,
            1000,
            -1000,
            i32::MAX,
            i32::MIN,
        ] {
            assert_eq!(unzigzag(zigzag(value)), value);
        }
        assert_eq!(zigzag(-40), 79);
        assert_eq!(zigzag(1000), 2000);
    }

    #[test]
    fn reads_length_delimited_fields() {
        let mut buf = Vec::new();
        put_varint_field(&mut buf, 1, 190);
        put_len_field(&mut buf, 2, &[0xde, 0xad]);
        let mut reader = FieldReader::new(&buf);
        let first = reader.next_field().unwrap();
        assert_eq!(first.number, 1);
        assert_eq!(first.value, FieldValue::Varint(190));
        let second = reader.next_field().unwrap();
        assert_eq!(second.number, 2);
        assert_eq!(second.value, FieldValue::Bytes(&[0xde, 0xad]));
        assert!(reader.next_field().is_none());
    }

    #[test]
    fn finds_nested_varint() {
        let mut inner = Vec::new();
        put_varint_field(&mut inner, 8, 7500);
        let mut outer = Vec::new();
        put_len_field(&mut outer, 2, &inner);
        assert_eq!(find_varint_field(&outer, 8, 3), Some(7500));
    }
}
