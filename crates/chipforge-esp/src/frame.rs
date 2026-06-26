use chipforge_core::{Error, Result};

/// A parsed response packet (ESP8266 ROM: 2-byte status trailer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub op: u8,
    pub value: u32,
    pub data: Vec<u8>,
    pub status: u8,
    pub error: u8,
}

/// Parse an unframed response packet (already SLIP-decoded).
pub fn parse_response(frame: &[u8]) -> Result<Response> {
    if frame.len() < 8 {
        return Err(Error::Protocol(format!(
            "response too short: {}",
            frame.len()
        )));
    }
    if frame[0] != 0x01 {
        return Err(Error::Protocol(format!(
            "bad direction byte: 0x{:02x}",
            frame[0]
        )));
    }
    let op = frame[1];
    let size = u16::from_le_bytes([frame[2], frame[3]]) as usize;
    let value = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
    let body = &frame[8..];
    if body.len() < size {
        return Err(Error::Protocol(format!(
            "declared size {size} exceeds body {}",
            body.len()
        )));
    }
    let body = &body[..size];
    let (data, status, error) = if size >= 2 {
        (body[..size - 2].to_vec(), body[size - 2], body[size - 1])
    } else {
        (Vec::new(), 0, 0)
    };
    Ok(Response {
        op,
        value,
        data,
        status,
        error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_read_reg_value() {
        // dir=01 op=0A size=2 value=0xFFF0C101, trailer status=0 error=0
        let frame = [0x01, 0x0A, 0x02, 0x00, 0x01, 0xC1, 0xF0, 0xFF, 0x00, 0x00];
        let r = parse_response(&frame).unwrap();
        assert_eq!(r.op, 0x0A);
        assert_eq!(r.value, 0xFFF0_C101);
        assert_eq!(r.status, 0);
        assert!(r.data.is_empty());
    }

    #[test]
    fn rejects_bad_direction() {
        let frame = [0x00, 0x0A, 0x02, 0x00, 0, 0, 0, 0, 0, 0];
        assert!(parse_response(&frame).is_err());
    }
}
