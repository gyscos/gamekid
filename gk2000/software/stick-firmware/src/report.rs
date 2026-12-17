//! HID reports exchanged with the host (`gamekid-pad` on the Beelink, through `/dev/hidraw*`).
//!
//! The device uses a vendor-defined usage page, so the kernel creates no joystick or event device
//! for it: games never see it, and only `gamekid-pad` reads it.

use crate::tlv493d::Field;

pub const INPUT_LEN: u8 = 8;
pub const OUTPUT_LEN: u8 = 8;

/// Report descriptor: one input report and one output report, no report IDs.
#[rustfmt::skip]
pub const DESCRIPTOR: &[u8] = &[
    0x06, 0x00, 0xFF,  // Usage Page (Vendor Defined 0xFF00)
    0x09, 0x01,        // Usage (0x01)
    0xA1, 0x01,        // Collection (Application)
    0x15, 0x00,        //   Logical Minimum (0)
    0x26, 0xFF, 0x00,  //   Logical Maximum (255)
    0x75, 0x08,        //   Report Size (8 bits)
    0x95, INPUT_LEN,   //   Report Count
    0x09, 0x02,        //   Usage (0x02)
    0x81, 0x02,        //   Input (Data, Variable, Absolute)
    0x95, OUTPUT_LEN,  //   Report Count
    0x09, 0x03,        //   Usage (0x03)
    0x91, 0x02,        //   Output (Data, Variable, Absolute)
    0xC0,              // End Collection
];

/// How much the reported field can be trusted.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The field is a recent measurement.
    Ok = 0,
    /// The sensor answers but stopped producing new measurements; the field is the last good one.
    Stale = 1,
    /// The sensor does not answer on I2C; the field is the last good one.
    NoSensor = 2,
}

/// Input report: little-endian x, y, z (i16, steps of 0.098 mT), status, sequence number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub field: Field,
    pub status: Status,
    /// Increments with every report, so the host can spot dropped ones.
    pub sequence: u8,
}

impl Input {
    #[must_use]
    pub fn to_bytes(self) -> [u8; INPUT_LEN as usize] {
        let [x0, x1] = self.field.x.to_le_bytes();
        let [y0, y1] = self.field.y.to_le_bytes();
        let [z0, z1] = self.field.z.to_le_bytes();
        [x0, x1, y0, y1, z0, z1, self.status as u8, self.sequence]
    }
}

/// Output report payload that reboots the board into its USB bootloader (BOOTSEL), so the host
/// can flash new firmware. On `/dev/hidraw*`, the host writes a 0 report number byte before it.
const REBOOT_TO_BOOTSEL: &[u8; OUTPUT_LEN as usize] = b"BOOTSEL\0";

/// A command sent by the host in an output report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    RebootToBootsel,
}

impl Command {
    /// Returns `None` for any other payload: a stray write must not reboot the stick.
    #[must_use]
    pub fn parse(output: &[u8]) -> Option<Self> {
        (output == REBOOT_TO_BOOTSEL).then_some(Self::RebootToBootsel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_little_endian_axes_then_status_and_sequence() {
        let input = Input {
            field: Field {
                x: -300,
                y: 1000,
                z: -1,
            },
            status: Status::Stale,
            sequence: 42,
        };
        assert_eq!(
            input.to_bytes(),
            [0xD4, 0xFE, 0xE8, 0x03, 0xFF, 0xFF, 1, 42]
        );
    }

    #[test]
    fn only_the_exact_payload_reboots() {
        assert_eq!(Command::parse(b"BOOTSEL\0"), Some(Command::RebootToBootsel));
        assert_eq!(Command::parse(b"BOOTSEL!"), None);
        assert_eq!(Command::parse(b"BOOTSEL"), None);
        assert_eq!(Command::parse(&[0; 8]), None);
        assert_eq!(Command::parse(b""), None);
    }

    #[test]
    fn descriptor_declares_the_report_sizes() {
        let report_counts: Vec<u8> = DESCRIPTOR
            .windows(2)
            .filter(|item| item[0] == 0x95)
            .map(|item| item[1])
            .collect();
        assert_eq!(report_counts, [INPUT_LEN, OUTPUT_LEN]);
        assert_eq!(DESCRIPTOR.last(), Some(&0xC0));
    }
}
