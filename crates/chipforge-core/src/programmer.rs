use crate::{ChipInfo, ProgressSink, Result};

/// Options for a flash write.
#[derive(Debug, Clone, Copy)]
pub struct WriteOpts {
    pub compress: bool,
    pub reboot: bool,
}

impl Default for WriteOpts {
    fn default() -> Self {
        Self {
            compress: true,
            reboot: false,
        }
    }
}

/// High-level device operations the UI calls. This is the backend seam.
/// 1.0 exposes the read-only subset; write/erase are added in a later increment.
pub trait Programmer {
    /// Reset into the bootloader, sync, and detect the chip.
    fn connect(&mut self) -> Result<()>;
    /// Identify the chip (kind, MAC, flash id/size, features).
    fn chip_info(&mut self) -> Result<ChipInfo>;
    /// Read `len` bytes of flash starting at `addr`.
    fn read_flash(&mut self, addr: u32, len: u32, sink: &mut dyn ProgressSink) -> Result<Vec<u8>>;
    /// MD5 of a flash region (device-computed). Read-only.
    fn flash_md5(&mut self, addr: u32, len: u32) -> Result<[u8; 16]>;
    /// Leave the bootloader and run the application.
    fn reset_run(&mut self) -> Result<()>;
    /// Write `data` to flash at `addr`; verifies and optionally reboots.
    fn write_flash(
        &mut self,
        addr: u32,
        data: &[u8],
        opts: &WriteOpts,
        sink: &mut dyn ProgressSink,
    ) -> Result<()>;
    /// Erase the entire flash.
    fn erase_flash(&mut self) -> Result<()>;
    /// Erase a 4 KB-aligned region.
    fn erase_region(&mut self, offset: u32, size: u32) -> Result<()>;
}
