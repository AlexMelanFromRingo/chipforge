use crate::{Error, Result, Transport};
use std::time::Duration;

/// A real serial-port transport backed by the `serialport` crate.
pub struct SerialTransport {
    port: Box<dyn serialport::SerialPort>,
}

impl SerialTransport {
    /// Open `port` at `baud` (8N1), 1 s read timeout.
    pub fn open(port: &str, baud: u32) -> Result<Self> {
        let port = serialport::new(port, baud)
            .timeout(Duration::from_millis(1000))
            .open()
            .map_err(|e| Error::Serial(format!("open {port}: {e}")))?;
        Ok(Self { port })
    }
}

impl Transport for SerialTransport {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        match self.port.read(buf) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(0),
            Err(e) => Err(Error::Io(e)),
        }
    }
    fn write_all(&mut self, data: &[u8]) -> Result<()> {
        self.port.write_all(data).map_err(Error::Io)
    }
    fn set_dtr(&mut self, level: bool) -> Result<()> {
        self.port
            .write_data_terminal_ready(level)
            .map_err(|e| Error::Serial(e.to_string()))
    }
    fn set_rts(&mut self, level: bool) -> Result<()> {
        self.port
            .write_request_to_send(level)
            .map_err(|e| Error::Serial(e.to_string()))
    }
    fn set_baud(&mut self, baud: u32) -> Result<()> {
        self.port
            .set_baud_rate(baud)
            .map_err(|e| Error::Serial(e.to_string()))
    }
    fn flush_input(&mut self) -> Result<()> {
        self.port
            .clear(serialport::ClearBuffer::Input)
            .map_err(|e| Error::Serial(e.to_string()))
    }
}
