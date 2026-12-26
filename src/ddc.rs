use std::ops::BitXor;

use anyhow::{Context, Result, bail, ensure};
use i2cdev::{core::I2CDevice, linux::LinuxI2CDevice};
use std::{fs, path::PathBuf, thread::sleep, time::Duration};

pub fn decode(reply: [u8; 11]) -> Result<(u16, u16)> {
    ensure!(
        reply.iter().copied().fold(0x50, u8::bitxor) == 0,
        "invalid DDC checksum"
    );
    ensure!(
        reply[..6] == [0x6e, 0x88, 2, 0, 0x10, 0],
        "unsupported brightness or invalid DDC reply"
    );
    let max = u16::from_be_bytes([reply[6], reply[7]]);
    let value = u16::from_be_bytes([reply[8], reply[9]]);
    ensure!(max > 0 && value <= max, "invalid brightness range");
    Ok((value, max))
}

pub fn list() -> Result<()> {
    let mut buses = vec![];
    for entry in fs::read_dir("/sys/class/i2c-dev").context("load the i2c-dev kernel module")? {
        let path = entry?.path();
        let name = fs::read_to_string(path.join("name"))?;
        if let Some(number) = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("i2c-"))
            .and_then(|s| s.parse::<u32>().ok())
        {
            buses.push((number, name));
        }
    }
    buses.sort();
    for (number, name) in buses {
        println!("{number:>3}  {}", name.trim())
    }
    Ok(())
}

pub struct Display {
    device: LinuxI2CDevice,
    bus: PathBuf,
    connector: PathBuf,
    identity: [u8; 128],
}

// Reading the EDID base block also works when NVIDIA exposes no DRM ddc symlink.
fn edid(bus: &PathBuf) -> Result<[u8; 128]> {
    let mut dev = LinuxI2CDevice::new(bus, 0x50)?;
    dev.write(&[0])?;
    let mut block = [0; 128];
    dev.read(&mut block)?;
    ensure!(
        block.starts_with(&[0, 255, 255, 255, 255, 255, 255, 0])
            && block.iter().copied().fold(0, u8::wrapping_add) == 0,
        "invalid EDID"
    );
    Ok(block)
}
impl Display {
    pub fn open(number: u32) -> Result<Self> {
        let bus = PathBuf::from(format!("/dev/i2c-{number}"));
        let adapter = fs::read_to_string(format!("/sys/class/i2c-dev/i2c-{number}/name"))
            .with_context(|| format!("missing {}", bus.display()))?;
        ensure!(
            !adapter.to_ascii_lowercase().contains("smbus"),
            "refusing SMBus adapter"
        );
        let identity =
            edid(&bus).with_context(|| format!("cannot read EDID from {}", bus.display()))?;
        let connector = fs::read_dir("/sys/class/drm")?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| fs::read(path.join("edid")).is_ok_and(|data| data.starts_with(&identity)))
            .context("EDID does not match a connected DRM display")?;
        println!("{} matches {}", bus.display(), connector.display());
        let device = LinuxI2CDevice::new(&bus, 0x37)?;
        Ok(Self {
            device,
            bus,
            connector,
            identity,
        })
    }

    fn send(&mut self, body: &[u8]) -> Result<()> {
        let mut packet = vec![0x51, 0x80 | body.len() as u8];
        packet.extend_from_slice(body);
        packet.push(packet.iter().copied().fold(0x6e, u8::bitxor));
        self.device.write(&packet)?;
        sleep(Duration::from_millis(80));
        Ok(())
    }

    fn query(&mut self) -> Result<(u16, u16)> {
        self.send(&[1, 0x10])?;
        let mut reply = [0; 11];
        self.device.read(&mut reply)?;
        decode(reply)
    }
    pub fn brightness(&mut self) -> Result<(u16, u16)> {
        for attempt in 1..=3 {
            let result = self.query();
            sleep(Duration::from_millis(50));
            if result.is_ok() || attempt == 3 {
                return result.context("cannot read DDC/CI brightness (VCP 0x10)");
            }
        }
        bail!("no DDC reply")
    }
}

impl crate::dim::Brightness for Display {
    fn read(&mut self) -> Result<u16> {
        Ok(self.brightness()?.0)
    }
    fn set(&mut self, value: u16) -> Result<()> {
        ensure!(
            fs::read(self.connector.join("edid"))?.starts_with(&self.identity)
                && edid(&self.bus)? == self.identity,
            "display changed or disconnected, refusing to write"
        );
        let [hi, lo] = value.to_be_bytes();
        self.send(&[3, 0x10, hi, lo])?;
        sleep(Duration::from_millis(100));
        let (actual, _) = self.brightness()?;
        ensure!(
            actual == value,
            "requested {value}, monitor reported {actual}"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_lg_brightness_and_rejects_corrupted_replies() {
        let mut reply = [0x6e, 0x88, 2, 0, 0x10, 0, 0, 100, 0, 100, 0xa4];
        assert_eq!(super::decode(reply).unwrap(), (100, 100));
        reply[9] = 99;
        assert!(super::decode(reply).is_err());
    }
}
