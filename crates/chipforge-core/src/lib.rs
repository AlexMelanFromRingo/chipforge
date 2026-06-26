//! chipforge-core: protocol-agnostic traits and domain types.
pub mod error;
pub use error::{Error, Result};

pub mod transport;
pub use transport::{LineEvent, MockTransport, Transport};

pub mod serial;
pub use serial::SerialTransport;

pub mod chip;
pub use chip::{ChipInfo, ChipKind, FlashSize, Mac};

pub mod converter;
pub use converter::{detect_converter, list_ports, Converter, PortInfo, ResetKind};

pub mod reset;
pub use reset::{ClassicReset, ResetStrategy, UnixTightReset};

pub mod backup;
pub mod programmer;
pub mod progress;
pub use backup::{write_sidecar, BackupMetadata};
pub use programmer::Programmer;
pub use progress::{NoopProgress, ProgressSink};
