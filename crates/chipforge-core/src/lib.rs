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
pub use converter::{Converter, PortInfo, ResetKind, detect_converter, list_ports};

pub mod reset;
pub use reset::{ClassicReset, ResetStrategy, UnixTightReset};

pub mod backup;
pub mod programmer;
pub mod progress;
pub use backup::{
    ensure_backup_gate, find_matching_backup, md5_hex, perform_backup, BackupInput, BackupMetadata,
    GateOutcome, write_sidecar,
};
pub use programmer::{Programmer, WriteOpts};
pub use progress::{NoopProgress, ProgressSink};
