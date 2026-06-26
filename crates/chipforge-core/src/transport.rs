use crate::Result;

/// A line-level event recorded by [`MockTransport`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEvent {
    Dtr(bool),
    Rts(bool),
    Baud(u32),
}

/// A byte channel to a device, with the serial control lines chipforge needs.
///
/// `level: true` means the line is asserted (driven low at the pin), matching
/// pyserial's `setDTR(True)` convention used throughout the reset sequences.
pub trait Transport {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;
    fn write_all(&mut self, data: &[u8]) -> Result<()>;
    fn set_dtr(&mut self, level: bool) -> Result<()>;
    fn set_rts(&mut self, level: bool) -> Result<()>;
    fn set_baud(&mut self, baud: u32) -> Result<()>;
    fn flush_input(&mut self) -> Result<()>;
}

/// In-memory transport for tests: pre-seed readable bytes, inspect writes/lines.
#[derive(Default)]
pub struct MockTransport {
    readable: std::collections::VecDeque<u8>,
    written: Vec<u8>,
    events: Vec<LineEvent>,
}

impl MockTransport {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push_readable(&mut self, bytes: &[u8]) {
        self.readable.extend(bytes.iter().copied());
    }
    pub fn written(&self) -> &[u8] {
        &self.written
    }
    pub fn line_events(&self) -> &[LineEvent] {
        &self.events
    }
}

impl Transport for MockTransport {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let mut n = 0;
        while n < buf.len() {
            match self.readable.pop_front() {
                Some(b) => {
                    buf[n] = b;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }
    fn write_all(&mut self, data: &[u8]) -> Result<()> {
        self.written.extend_from_slice(data);
        Ok(())
    }
    fn set_dtr(&mut self, level: bool) -> Result<()> {
        self.events.push(LineEvent::Dtr(level));
        Ok(())
    }
    fn set_rts(&mut self, level: bool) -> Result<()> {
        self.events.push(LineEvent::Rts(level));
        Ok(())
    }
    fn set_baud(&mut self, baud: u32) -> Result<()> {
        self.events.push(LineEvent::Baud(baud));
        Ok(())
    }
    fn flush_input(&mut self) -> Result<()> {
        self.readable.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_seeded_bytes_then_zero() {
        let mut t = MockTransport::new();
        t.push_readable(&[1, 2, 3]);
        let mut buf = [0u8; 4];
        assert_eq!(t.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf[..3], &[1, 2, 3]);
        assert_eq!(t.read(&mut buf).unwrap(), 0);
    }

    #[test]
    fn records_writes_and_line_events() {
        let mut t = MockTransport::new();
        t.write_all(&[0xC0, 0x00]).unwrap();
        t.set_dtr(true).unwrap();
        t.set_rts(false).unwrap();
        assert_eq!(t.written(), &[0xC0, 0x00]);
        assert_eq!(
            t.line_events(),
            &[LineEvent::Dtr(true), LineEvent::Rts(false)]
        );
    }

    #[test]
    fn flush_input_clears_readable() {
        let mut t = MockTransport::new();
        t.push_readable(&[9, 9]);
        t.flush_input().unwrap();
        let mut buf = [0u8; 2];
        assert_eq!(t.read(&mut buf).unwrap(), 0);
    }
}
