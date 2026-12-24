//! Infineon TLV493D-A1B6 3D Hall sensor (Adafruit 4366 breakout), run in master-controlled mode:
//! every read of the data registers starts the next measurement.
//!
//! Register layout from the TLV493D-A1B6 user manual; the set-up follows Adafruit's
//! `CircuitPython` driver (`adafruit_tlv493d`), which is known to work on this board.

use embedded_hal::i2c::I2c;

/// 7-bit I2C address when SDA is high at power-up, as the breakout's pull-up makes it.
pub const ADDRESS: u8 = 0x5E;

/// All readable registers: data (0-6) and factory settings (7-9).
const ALL_REGISTERS_LEN: usize = 10;
/// Data registers up to the low temperature bits (register 6). The sensor starts the next measurement
/// only when this last one is read too.
const DATA_LEN: usize = 7;

/// Write register 1 (MOD1): parity bit, completed so the 32 written bits have odd parity.
const MOD1_PARITY: u8 = 0x80;
/// MOD1 bits 4:3 are reserved and must be written back as read from register 7.
const MOD1_FACTORY_MASK: u8 = 0x18;
/// MOD1 FAST and LOW together select master-controlled mode.
const MOD1_FAST: u8 = 0x02;
const MOD1_LOW_POWER: u8 = 0x01;
/// MOD2 (write register 3) bits 4:0 are reserved and must be written back as read from register 9.
/// Its other bits stay 0: temperature measured, parity test off.
const MOD2_FACTORY_MASK: u8 = 0x1F;

/// One field sample in sensor steps of 0.098 mT: 12-bit signed, -2048..=2047 on each axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

/// What one read of the data registers found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    /// A measurement completed since the previous read.
    Fresh(Field),
    /// The same frame as the previous read, or a measurement still running.
    Repeated,
}

pub struct Tlv493d<I> {
    i2c: I,
    /// Frame counter (0-3) of the last fresh sample; `None` until the first one after `configure`.
    frame: Option<u8>,
}

impl<I: I2c> Tlv493d<I> {
    pub fn new(i2c: I) -> Self {
        Self { i2c, frame: None }
    }

    /// Puts the sensor in master-controlled mode. Needed after power-up and to recover a sensor
    /// whose frame counter stopped.
    ///
    /// # Errors
    ///
    /// The bus error when the sensor does not answer.
    pub fn configure(&mut self) -> Result<(), I::Error> {
        let mut registers = [0u8; ALL_REGISTERS_LEN];
        self.i2c.read(ADDRESS, &mut registers)?;
        let mut mode = [
            0x00,
            (registers[7] & MOD1_FACTORY_MASK) | MOD1_FAST | MOD1_LOW_POWER,
            registers[8],
            registers[9] & MOD2_FACTORY_MASK,
        ];
        if has_even_parity(&mode) {
            mode[1] |= MOD1_PARITY;
        }
        self.i2c.write(ADDRESS, &mode)?;
        self.frame = None;
        Ok(())
    }

    /// Reads the latest measurement, which also starts the next one.
    ///
    /// # Errors
    ///
    /// The bus error when the sensor does not answer.
    pub fn read(&mut self) -> Result<Sample, I::Error> {
        let mut data = [0u8; DATA_LEN];
        self.i2c.read(ADDRESS, &mut data)?;
        let frame = (data[3] >> 2) & 0b11;
        let channel = data[3] & 0b11;
        if channel != 0 || self.frame == Some(frame) {
            return Ok(Sample::Repeated);
        }
        self.frame = Some(frame);
        Ok(Sample::Fresh(Field {
            x: signed_12_bit(data[0], data[4] >> 4),
            y: signed_12_bit(data[1], data[4] & 0x0F),
            z: signed_12_bit(data[2], data[5] & 0x0F),
        }))
    }
}

fn has_even_parity(bytes: &[u8]) -> bool {
    bytes.iter().map(|byte| byte.count_ones()).sum::<u32>() % 2 == 0
}

/// Joins the 8 high bits and 4 low bits of a two's complement 12-bit value.
fn signed_12_bit(high: u8, low_nibble: u8) -> i16 {
    i16::from_be_bytes([high, low_nibble << 4]) >> 4
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal::i2c::ErrorKind;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction};

    /// Factory settings in registers 7-9: only some bits of 7 and 9 are meant to be written back.
    const FACTORY: [u8; 3] = [0x5A, 0x34, 0xA7];

    fn all_registers() -> Vec<u8> {
        let mut registers = vec![0u8; ALL_REGISTERS_LEN];
        registers[7..].copy_from_slice(&FACTORY);
        registers
    }

    /// Data registers 0-6 for a field and frame counter, with channel 0 (measurement complete).
    fn data(field: Field, frame: u8) -> Vec<u8> {
        data_with_channel(field, frame, 0)
    }

    fn data_with_channel(field: Field, frame: u8, channel: u8) -> Vec<u8> {
        let [x_high, x_low] = (field.x << 4).to_be_bytes();
        let [y_high, y_low] = (field.y << 4).to_be_bytes();
        let [z_high, z_low] = (field.z << 4).to_be_bytes();
        // Register 3 also holds the high temperature nibble; register 5 the power-down flag (bit 4).
        vec![
            x_high,
            y_high,
            z_high,
            0x40 | (frame << 2) | channel,
            x_low | (y_low >> 4),
            0x10 | (z_low >> 4),
            0x55,
        ]
    }

    fn configure_transactions() -> [Transaction; 2] {
        [
            Transaction::read(ADDRESS, all_registers()),
            Transaction::write(ADDRESS, vec![0x00, 0x9B, 0x34, 0x07]),
        ]
    }

    const FIELD: Field = Field {
        x: -300,
        y: 1000,
        z: -1,
    };

    #[test]
    fn configure_writes_master_controlled_mode_with_odd_parity() {
        let mut i2c = Mock::new(&configure_transactions());
        Tlv493d::new(i2c.clone()).configure().unwrap();
        i2c.done();
        // MOD1 0x9B: parity, factory bits 4:3 from register 7, FAST and LOW. MOD2 keeps register 9's
        // bits 4:0 only.
        assert!(!has_even_parity(&[0x00, 0x9B, 0x34, 0x07]));
    }

    #[test]
    fn configure_reports_a_missing_sensor() {
        let mut i2c =
            Mock::new(&[Transaction::read(ADDRESS, all_registers()).with_error(ErrorKind::Other)]);
        assert_eq!(Tlv493d::new(i2c.clone()).configure(), Err(ErrorKind::Other));
        i2c.done();
    }

    #[test]
    fn read_decodes_signed_12_bit_axes() {
        let mut expectations = configure_transactions().to_vec();
        expectations.push(Transaction::read(ADDRESS, data(FIELD, 1)));
        let mut i2c = Mock::new(&expectations);
        let mut sensor = Tlv493d::new(i2c.clone());
        sensor.configure().unwrap();
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        i2c.done();
    }

    #[test]
    fn read_reports_extremes() {
        let extremes = Field {
            x: 2047,
            y: -2048,
            z: 0,
        };
        let mut i2c = Mock::new(&[Transaction::read(ADDRESS, data(extremes, 0))]);
        assert_eq!(
            Tlv493d::new(i2c.clone()).read(),
            Ok(Sample::Fresh(extremes))
        );
        i2c.done();
    }

    #[test]
    fn read_ignores_a_repeated_frame_until_the_counter_moves() {
        let next = Field { x: 5, y: 6, z: 7 };
        let mut i2c = Mock::new(&[
            Transaction::read(ADDRESS, data(FIELD, 3)),
            Transaction::read(ADDRESS, data(next, 3)),
            Transaction::read(ADDRESS, data(next, 0)),
        ]);
        let mut sensor = Tlv493d::new(i2c.clone());
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        assert_eq!(sensor.read(), Ok(Sample::Repeated));
        assert_eq!(sensor.read(), Ok(Sample::Fresh(next)));
        i2c.done();
    }

    #[test]
    fn read_waits_for_a_complete_measurement() {
        let mut i2c = Mock::new(&[
            Transaction::read(ADDRESS, data_with_channel(FIELD, 1, 2)),
            Transaction::read(ADDRESS, data(FIELD, 1)),
        ]);
        let mut sensor = Tlv493d::new(i2c.clone());
        assert_eq!(sensor.read(), Ok(Sample::Repeated));
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        i2c.done();
    }

    #[test]
    fn configure_accepts_the_same_frame_again() {
        let mut expectations = vec![Transaction::read(ADDRESS, data(FIELD, 2))];
        expectations.extend(configure_transactions());
        expectations.push(Transaction::read(ADDRESS, data(FIELD, 2)));
        let mut i2c = Mock::new(&expectations);
        let mut sensor = Tlv493d::new(i2c.clone());
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        sensor.configure().unwrap();
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        i2c.done();
    }
}
