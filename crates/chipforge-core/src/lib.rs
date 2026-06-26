//! chipforge-core: protocol-agnostic traits and domain types.
pub mod error;
pub use error::{Error, Result};

pub mod transport;
pub use transport::{LineEvent, MockTransport, Transport};

pub mod chip;
pub use chip::{ChipInfo, ChipKind, FlashSize, Mac};
