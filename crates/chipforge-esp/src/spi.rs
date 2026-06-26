use crate::connection::Connection;
use crate::regs;
use chipforge_core::{Error, FlashSize, Mac, Result, Transport};

/// Drive the ESP8266 SPI peripheral to issue one flash command. Returns up to
/// 32 bits read back from MISO (in SPI_W0). Mirrors esptool's ESP8266 path;
/// only the no-address form is exercised in 1.0.
pub fn run_spiflash_command<T: Transport>(
    c: &mut Connection<T>,
    command: u8,
    read_bits: u32,
    data: &[u8],
    addr: u32,
    addr_len: u32,
    dummy_len: u32,
) -> Result<u32> {
    if read_bits > 32 {
        return Err(Error::Protocol("SPI read > 32 bits unsupported".into()));
    }
    if data.len() > 64 {
        return Err(Error::Protocol("SPI write > 64 bytes unsupported".into()));
    }
    let data_bits = (data.len() * 8) as u32;

    let old_usr = c.read_reg(regs::SPI_USR_REG)?;
    let old_usr2 = c.read_reg(regs::SPI_USR2_REG)?;

    // set_data_lengths (ESP8266 path): SPI_USR1 = miso_mask<<8 | mosi_mask<<17
    let mosi_mask = if data_bits == 0 { 0 } else { data_bits - 1 };
    let miso_mask = if read_bits == 0 { 0 } else { read_bits - 1 };
    let usr1 = (miso_mask << regs::SPI_MISO_BITLEN_S) | (mosi_mask << regs::SPI_MOSI_BITLEN_S);
    c.write_reg(regs::SPI_USR1_REG, usr1, 0xFFFF_FFFF, 0)?;

    let mut flags = regs::SPI_USR_COMMAND;
    if read_bits > 0 {
        flags |= regs::SPI_USR_MISO;
    }
    if data_bits > 0 {
        flags |= regs::SPI_USR_MOSI;
    }
    if addr_len > 0 {
        flags |= regs::SPI_USR_ADDR;
    }
    if dummy_len > 0 {
        flags |= regs::SPI_USR_DUMMY;
    }
    c.write_reg(regs::SPI_USR_REG, flags, 0xFFFF_FFFF, 0)?;
    c.write_reg(
        regs::SPI_USR2_REG,
        (7 << regs::SPI_USR2_COMMAND_LEN_SHIFT) | command as u32,
        0xFFFF_FFFF,
        0,
    )?;

    if addr_len > 0 {
        // ESP8266 SPI_ADDR_REG_MSB == true
        let addr = addr << (32 - addr_len);
        c.write_reg(regs::SPI_ADDR_REG, addr, 0xFFFF_FFFF, 0)?;
    }
    if data_bits == 0 {
        c.write_reg(regs::SPI_W0_REG, 0, 0xFFFF_FFFF, 0)?;
    } else {
        let mut padded = data.to_vec();
        while !padded.len().is_multiple_of(4) {
            padded.push(0);
        }
        let mut reg = regs::SPI_W0_REG;
        for chunk in padded.chunks(4) {
            let word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            c.write_reg(reg, word, 0xFFFF_FFFF, 0)?;
            reg += 4;
        }
    }

    // Trigger and poll for completion.
    c.write_reg(regs::SPI_CMD_REG, regs::SPI_CMD_USR, 0xFFFF_FFFF, 0)?;
    let mut done = false;
    for _ in 0..10 {
        if c.read_reg(regs::SPI_CMD_REG)? & regs::SPI_CMD_USR == 0 {
            done = true;
            break;
        }
    }
    if !done {
        return Err(Error::Protocol("SPI command did not complete".into()));
    }

    let status = c.read_reg(regs::SPI_W0_REG)?;
    c.write_reg(regs::SPI_USR_REG, old_usr, 0xFFFF_FFFF, 0)?;
    c.write_reg(regs::SPI_USR2_REG, old_usr2, 0xFFFF_FFFF, 0)?;
    Ok(status)
}

/// Read the SPI flash JEDEC id (RDID, 0x9F, 24 bits).
pub fn flash_id<T: Transport>(c: &mut Connection<T>) -> Result<u32> {
    run_spiflash_command(c, regs::FLASH_CMD_RDID, 24, &[], 0, 0, 0)
}

/// Decode flash capacity from a JEDEC id (`(id >> 16) as u8`).
pub fn flash_size_from_id(id: u32) -> Option<FlashSize> {
    FlashSize::from_jedec_capacity((id >> 16) as u8)
}

/// Read the base MAC from OTP (ESP8266 algorithm from esptool).
pub fn read_mac<T: Transport>(c: &mut Connection<T>) -> Result<Mac> {
    let mac0 = c.read_reg(regs::OTP_MAC0)?;
    let mac1 = c.read_reg(regs::OTP_MAC1)?;
    let mac3 = c.read_reg(regs::OTP_MAC3)?;
    let oui = if mac3 != 0 {
        [
            ((mac3 >> 16) & 0xFF) as u8,
            ((mac3 >> 8) & 0xFF) as u8,
            (mac3 & 0xFF) as u8,
        ]
    } else if (mac1 >> 16) & 0xFF == 0 {
        [0x18, 0xFE, 0x34]
    } else if (mac1 >> 16) & 0xFF == 1 {
        [0xAC, 0xD0, 0x74]
    } else {
        return Err(Error::Protocol("unknown MAC OUI".into()));
    };
    Ok(Mac([
        oui[0],
        oui[1],
        oui[2],
        ((mac1 >> 8) & 0xFF) as u8,
        (mac1 & 0xFF) as u8,
        ((mac0 >> 24) & 0xFF) as u8,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::sim::Esp8266Sim;

    #[test]
    fn flash_id_reads_w25q32_4mb() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        let id = flash_id(&mut c).unwrap();
        assert_eq!(id, 0x0016_40EF);
        assert_eq!(flash_size_from_id(id), Some(FlashSize::_4Mb));
    }

    #[test]
    fn read_mac_matches_seed() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        assert_eq!(read_mac(&mut c).unwrap().to_string(), "18:fe:34:ab:cd:ef");
    }
}
