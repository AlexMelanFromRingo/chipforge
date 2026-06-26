//! chipforge-core: protocol-agnostic traits and domain types.
pub mod error;
pub use error::{Error, Result};

pub mod transport;
pub use transport::{LineEvent, MockTransport, Transport};

pub mod chip;
pub use chip::{ChipInfo, ChipKind, FlashSize, Mac};

pub mod converter;
pub use converter::{detect_converter, list_ports, Converter, PortInfo, ResetKind};

pub mod reset;
pub use reset::{ClassicReset, ResetStrategy, UnixTightReset};
