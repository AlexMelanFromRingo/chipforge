//! ESP8266 ROM register addresses and SPI peripheral bit-fields.
//! Values verified against esptool `targets/esp8266.py` and `loader.py`.

/// Chip-magic register; ESP8266 returns [`ESP8266_MAGIC`].
pub const CHIP_DETECT_MAGIC_REG_ADDR: u32 = 0x4000_1000;
pub const ESP8266_MAGIC: u32 = 0xFFF0_C101;

/// OTP MAC registers.
pub const OTP_MAC0: u32 = 0x3FF0_0050;
pub const OTP_MAC1: u32 = 0x3FF0_0054;
pub const OTP_MAC3: u32 = 0x3FF0_005C;

/// SPI peripheral (ESP8266).
pub const SPI_REG_BASE: u32 = 0x6000_0200;
pub const SPI_CMD_REG: u32 = SPI_REG_BASE;
pub const SPI_ADDR_REG: u32 = SPI_REG_BASE + 0x04;
pub const SPI_USR_REG: u32 = SPI_REG_BASE + 0x1C;
pub const SPI_USR1_REG: u32 = SPI_REG_BASE + 0x20;
pub const SPI_USR2_REG: u32 = SPI_REG_BASE + 0x24;
pub const SPI_W0_REG: u32 = SPI_REG_BASE + 0x40;

/// SPI_CMD_REG "user command" trigger bit.
pub const SPI_CMD_USR: u32 = 1 << 18;

/// SPI_USR_REG flag bits.
pub const SPI_USR_COMMAND: u32 = 1 << 31;
pub const SPI_USR_ADDR: u32 = 1 << 30;
pub const SPI_USR_DUMMY: u32 = 1 << 29;
pub const SPI_USR_MISO: u32 = 1 << 28;
pub const SPI_USR_MOSI: u32 = 1 << 27;

/// SPI_USR2_REG command-length shift (command is 8 bits => 7).
pub const SPI_USR2_COMMAND_LEN_SHIFT: u32 = 28;

/// ESP8266 bit-length shifts inside SPI_USR1_REG.
pub const SPI_MOSI_BITLEN_S: u32 = 17;
pub const SPI_MISO_BITLEN_S: u32 = 8;

/// SPI flash command opcodes used (read-only).
pub const FLASH_CMD_RDID: u8 = 0x9F;

/// RAM download block size used when uploading the stub.
pub const ESP_RAM_BLOCK: u32 = 0x1800;
/// Flash sector size; also the READ_FLASH packet size.
pub const FLASH_SECTOR_SIZE: u32 = 0x1000;
/// ESP8266 flash write block size (stub inherits the ROM value).
pub const FLASH_WRITE_SIZE: u32 = 0x400;
