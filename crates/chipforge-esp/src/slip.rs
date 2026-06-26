const END: u8 = 0xC0;
const ESC: u8 = 0xDB;
const ESC_END: u8 = 0xDC;
const ESC_ESC: u8 = 0xDD;

/// SLIP-encode a payload: `C0 <escaped bytes> C0`.
pub fn slip_encode(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 2);
    out.push(END);
    for &b in payload {
        match b {
            END => out.extend_from_slice(&[ESC, ESC_END]),
            ESC => out.extend_from_slice(&[ESC, ESC_ESC]),
            other => out.push(other),
        }
    }
    out.push(END);
    out
}

/// Incremental SLIP decoder. Feed bytes; get a frame when one completes.
#[derive(Default)]
pub struct SlipDecoder {
    buf: Vec<u8>,
    pub in_frame: bool,
    pub escaping: bool,
}

impl SlipDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push one byte. Returns `Some(frame)` when an END closes a non-empty frame.
    pub fn push(&mut self, byte: u8) -> Option<Vec<u8>> {
        if !self.in_frame {
            if byte == END {
                self.in_frame = true;
                self.buf.clear();
                self.escaping = false;
            }
            return None;
        }
        match byte {
            END => {
                // Closing delimiter. Ignore empty frames (C0 C0).
                if self.buf.is_empty() {
                    // Treat as a (re)start; stay in-frame.
                    return None;
                }
                let frame = std::mem::take(&mut self.buf);
                self.in_frame = false;
                Some(frame)
            }
            ESC => {
                self.escaping = true;
                None
            }
            ESC_END if self.escaping => {
                self.escaping = false;
                self.buf.push(END);
                None
            }
            ESC_ESC if self.escaping => {
                self.escaping = false;
                self.buf.push(ESC);
                None
            }
            other => {
                self.escaping = false;
                self.buf.push(other);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_escapes_special_bytes() {
        assert_eq!(
            slip_encode(&[0x01, 0xC0, 0xDB, 0x02]),
            vec![0xC0, 0x01, 0xDB, 0xDC, 0xDB, 0xDD, 0x02, 0xC0]
        );
    }

    #[test]
    fn round_trip() {
        let payload = vec![0x00, 0x08, 0x24, 0x00, 0xC0, 0xDB, 0x55, 0x55];
        let encoded = slip_encode(&payload);
        let mut dec = SlipDecoder::new();
        let mut got = None;
        for b in encoded {
            if let Some(f) = dec.push(b) {
                got = Some(f);
            }
        }
        assert_eq!(got, Some(payload));
    }

    #[test]
    fn ignores_leading_garbage_and_empty_frames() {
        let mut dec = SlipDecoder::new();
        // garbage, then C0 C0 (empty), then a real frame
        for b in [0xAA, 0xBB, 0xC0, 0xC0] {
            assert_eq!(dec.push(b), None);
        }
        let mut out = None;
        for b in [0x42, 0xC0] {
            if let Some(f) = dec.push(b) {
                out = Some(f);
            }
        }
        assert_eq!(out, Some(vec![0x42]));
    }
}
