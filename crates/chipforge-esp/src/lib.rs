//! chipforge-esp: from-scratch Espressif serial bootloader protocol.
pub mod backend;
pub mod command;
pub mod connection;
pub mod flash;
pub mod frame;
pub mod regs;
pub mod slip;
pub mod spi;
pub mod stub;

#[cfg(any(test, feature = "sim"))]
pub mod sim;

pub use backend::NativeBackend;
pub use stub::upload_stub;
