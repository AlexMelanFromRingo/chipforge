use crate::Result;

/// The default auto-reset strategy a converter uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetKind {
    Classic,
    UnixTight,
    UsbJtag,
}

/// A known USB-UART bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Converter {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    pub default_reset: ResetKind,
    pub max_baud: u32,
}

const KNOWN: &[Converter] = &[
    Converter {
        name: "WCH CH340/CH341",
        vid: 0x1A86,
        pid: 0x7523,
        default_reset: ResetKind::Classic,
        max_baud: 460_800,
    },
    Converter {
        name: "WCH CH9102/CH9102F",
        vid: 0x1A86,
        pid: 0x55D4,
        default_reset: ResetKind::Classic,
        max_baud: 921_600,
    },
    Converter {
        name: "Silicon Labs CP210x",
        vid: 0x10C4,
        pid: 0xEA60,
        default_reset: ResetKind::Classic,
        max_baud: 921_600,
    },
    Converter {
        name: "FTDI FT232R",
        vid: 0x0403,
        pid: 0x6001,
        default_reset: ResetKind::Classic,
        max_baud: 921_600,
    },
];

/// Look up a converter by USB VID/PID.
pub fn detect_converter(vid: u16, pid: u16) -> Option<Converter> {
    KNOWN.iter().copied().find(|c| c.vid == vid && c.pid == pid)
}

/// A serial port plus what we could learn about it.
#[derive(Debug, Clone)]
pub struct PortInfo {
    pub port_name: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub product: Option<String>,
    pub converter: Option<Converter>,
}

/// Enumerate USB serial ports, attaching converter detection.
pub fn list_ports() -> Result<Vec<PortInfo>> {
    use serialport::SerialPortType;
    let ports = serialport::available_ports().map_err(|e| crate::Error::Serial(e.to_string()))?;
    let mut out = Vec::new();
    for p in ports {
        let (vid, pid, product) = match &p.port_type {
            SerialPortType::UsbPort(u) => (Some(u.vid), Some(u.pid), u.product.clone()),
            _ => continue,
        };
        let converter = match (vid, pid) {
            (Some(v), Some(d)) => detect_converter(v, d),
            _ => None,
        };
        out.push(PortInfo {
            port_name: p.port_name,
            vid,
            pid,
            product,
            converter,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ch340() {
        let c = detect_converter(0x1A86, 0x7523).unwrap();
        assert_eq!(c.name, "WCH CH340/CH341");
        assert_eq!(c.default_reset, ResetKind::Classic);
    }

    #[test]
    fn unknown_vid_pid_is_none() {
        assert!(detect_converter(0x1234, 0x5678).is_none());
    }
}
