//! Infineon TLV493D-A1B6 3D Hall sensor (Adafruit 4366 breakout), run in low-power mode: it
//! starts a measurement every 12 ms by itself. The two faster modes (fast, master-controlled) can hang the
//! sensor's ADC (user manual, section 5.5), and master-controlled mode did.
//!
//! Register layout from the TLV493D-A1B6 user manual.

use embedded_hal::i2c::I2c;

/// 7-bit I2C address when SDA is high at power-up, as the breakout's pull-up makes it.
pub const ADDRESS: u8 = 0x5E;
/// 7-bit I2C address when SDA is low while the sensor starts. After a reset over I2C this is a matter of
/// timing: the stop condition pulls SDA low within the 200 us in which the sensor looks at it.
pub const LOW_ADDRESS: u8 = 0x1F;

/// The I2C general call: the sensor resets when it is addressed, whatever its state.
pub const GENERAL_CALL: u8 = 0x00;
/// Keeps SDA high for as long as one byte can after the reset, towards `ADDRESS`.
const RESET_PAYLOAD: u8 = 0xFF;

/// All readable registers: data (0-6) and factory settings (7-9).
const ALL_REGISTERS_LEN: usize = 10;
/// Data registers up to the low temperature bits (register 6).
const DATA_LEN: usize = 7;
/// Holds the high temperature bits, the frame counter (bits 3:2) and the channel being measured (1:0).
const FRAME_REGISTER: usize = 3;

/// Write register 1 (MOD1): parity bit, completed so the 32 written bits have odd parity.
const MOD1_PARITY: u8 = 0x80;
/// MOD1 bits 4:3 are reserved and must be written back as read from register 7.
const MOD1_FACTORY_MASK: u8 = 0x18;
/// MOD1 LOW without FAST selects low-power mode.
const MOD1_LOW_POWER: u8 = 0x01;
/// MOD2 (write register 3) bits 4:0 are reserved and must be written back as read from register 9.
/// Bits 7 and 5 stay 0: temperature measured, parity test off.
const MOD2_FACTORY_MASK: u8 = 0x1F;
/// Low-power mode measures every 12 ms instead of every 100 ms.
const MOD2_SHORT_PERIOD: u8 = 0x40;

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
    /// Where the sensor answered last.
    address: u8,
    /// Frame counter (0-3) of the last fresh sample, or as `configure` found it: a measurement is only
    /// fresh once the counter moves. `None` before the first of either.
    frame: Option<u8>,
}

impl<I: I2c> Tlv493d<I> {
    pub fn new(i2c: I) -> Self {
        Self {
            i2c,
            address: ADDRESS,
            frame: None,
        }
    }

    /// Resets the sensor through the general call. This is the user manual's cure for a hung ADC (section
    /// 5.5: the frame counter stops), which `configure` alone doesn't clear.
    /// The sensor needs 200 us before `configure`.
    ///
    /// A missing sensor goes unreported: a resetting one may not acknowledge either. `configure` tells.
    pub fn reset(&mut self) {
        let _ = self.i2c.write(GENERAL_CALL, &[RESET_PAYLOAD]);
    }

    /// Finds the sensor at one of its two addresses and puts it in low-power mode. Needed after
    /// power-up and after `reset`.
    ///
    /// # Errors
    ///
    /// The bus error when the sensor does not answer.
    pub fn configure(&mut self) -> Result<(), I::Error> {
        let mut registers = [0u8; ALL_REGISTERS_LEN];
        if self.i2c.read(self.address, &mut registers).is_err() {
            self.address = if self.address == ADDRESS {
                LOW_ADDRESS
            } else {
                ADDRESS
            };
            self.i2c.read(self.address, &mut registers)?;
        }
        let mut mode = [
            0x00,
            (registers[7] & MOD1_FACTORY_MASK) | MOD1_LOW_POWER,
            registers[8],
            (registers[9] & MOD2_FACTORY_MASK) | MOD2_SHORT_PERIOD,
        ];
        if has_even_parity(&mode) {
            mode[1] |= MOD1_PARITY;
        }
        self.i2c.write(self.address, &mode)?;
        self.frame = Some(frame_counter(registers[FRAME_REGISTER]));
        Ok(())
    }

    /// Reads the latest measurement.
    ///
    /// # Errors
    ///
    /// The bus error when the sensor does not answer.
    pub fn read(&mut self) -> Result<Sample, I::Error> {
        let mut data = [0u8; DATA_LEN];
        self.i2c.read(self.address, &mut data)?;
        let frame = frame_counter(data[FRAME_REGISTER]);
        let channel = data[FRAME_REGISTER] & 0b11;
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

fn frame_counter(register: u8) -> u8 {
    (register >> 2) & 0b11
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
            Transaction::write(ADDRESS, vec![0x00, 0x99, 0x34, 0x47]),
        ]
    }

    const FIELD: Field = Field {
        x: -300,
        y: 1000,
        z: -1,
    };

    #[test]
    fn configure_writes_low_power_mode_with_odd_parity() {
        let mut i2c = Mock::new(&configure_transactions());
        Tlv493d::new(i2c.clone()).configure().unwrap();
        i2c.done();
        // MOD1 0x99: parity, factory bits 4:3 from register 7, and LOW. MOD2: the 12 ms period, and register 9's
        // bits 4:0 only.
        assert!(!has_even_parity(&[0x00, 0x99, 0x34, 0x47]));
    }

    #[test]
    fn configure_reports_a_missing_sensor() {
        let mut i2c = Mock::new(&[
            Transaction::read(ADDRESS, all_registers()).with_error(ErrorKind::Other),
            Transaction::read(LOW_ADDRESS, all_registers()).with_error(ErrorKind::Other),
        ]);
        assert_eq!(Tlv493d::new(i2c.clone()).configure(), Err(ErrorKind::Other));
        i2c.done();
    }

    #[test]
    fn configure_follows_the_sensor_to_its_other_address() {
        let mut i2c = Mock::new(&[
            Transaction::read(ADDRESS, all_registers()).with_error(ErrorKind::Other),
            Transaction::read(LOW_ADDRESS, all_registers()),
            Transaction::write(LOW_ADDRESS, vec![0x00, 0x99, 0x34, 0x47]),
            Transaction::read(LOW_ADDRESS, data(FIELD, 1)),
            Transaction::read(LOW_ADDRESS, all_registers()).with_error(ErrorKind::Other),
            Transaction::read(ADDRESS, all_registers()),
            Transaction::write(ADDRESS, vec![0x00, 0x99, 0x34, 0x47]),
        ]);
        let mut sensor = Tlv493d::new(i2c.clone());
        sensor.configure().unwrap();
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        sensor.configure().unwrap();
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
    fn a_hung_sensor_stays_repeated_after_configure() {
        let mut registers = data(FIELD, 2);
        registers.extend(FACTORY);
        let mut i2c = Mock::new(&[
            Transaction::read(ADDRESS, data(FIELD, 2)),
            Transaction::read(ADDRESS, registers),
            Transaction::write(ADDRESS, vec![0x00, 0x99, 0x34, 0x47]),
            Transaction::read(ADDRESS, data(FIELD, 2)),
        ]);
        let mut sensor = Tlv493d::new(i2c.clone());
        assert_eq!(sensor.read(), Ok(Sample::Fresh(FIELD)));
        sensor.configure().unwrap();
        assert_eq!(sensor.read(), Ok(Sample::Repeated));
        i2c.done();
    }

    #[test]
    fn reset_is_a_general_call_and_may_go_unacknowledged() {
        let mut i2c = Mock::new(&[
            Transaction::write(GENERAL_CALL, vec![0xFF]),
            Transaction::write(GENERAL_CALL, vec![0xFF]).with_error(ErrorKind::Other),
        ]);
        let mut sensor = Tlv493d::new(i2c.clone());
        sensor.reset();
        sensor.reset();
        i2c.done();
    }
}
