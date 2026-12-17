//! Board-independent parts of the stick sensor firmware: the TLV493D driver, the sampling and
//! recovery logic, and the USB report format. They run on the PC in unit tests, against a mock I2C
//! bus and a simulated clock.

#![cfg_attr(not(test), no_std)]

pub mod report;
pub mod sampling;
pub mod tlv493d;
pub mod version;
