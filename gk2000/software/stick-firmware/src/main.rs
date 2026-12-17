//! GameKid 2000 analog stick sensor.
//!
//! Reads the TLV493D under the stick's lever over I2C (SDA GP4, SCL GP5) and sends the raw field
//! to the Beelink as a vendor-defined USB HID report. Calibration happens on the host, in
//! `gamekid-pad`. An output report can reboot the board into BOOTSEL for flashing.
//!
//! Built for the RP2350's RISC-V (Hazard3) cores.

#![no_std]
#![no_main]

use gamekid_stick::report::{self, Command, Input};
use gamekid_stick::sampling::Stick;
use gamekid_stick::tlv493d::Tlv493d;
use gamekid_stick::version;
use hal::fugit::{ExtU32, MicrosDurationU64, RateExtU32};
use hal::gpio::{FunctionI2C, Pin};
use hal::reboot::{RebootArch, RebootKind};
use panic_halt as _;
use rp235x_hal as hal;
use usb_device::{class_prelude::*, prelude::*};
use usbd_hid::hid_class::HIDClass;

/// Tells the boot ROM about the image; on a RISC-V build it marks the image as RISC-V.
#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: hal::block::ImageDef = hal::block::ImageDef::secure_exe();

/// Crystal on Pico 2 style boards.
const XTAL_FREQ_HZ: u32 = 12_000_000;

/// pid.codes test VID/PID, for private devices that are never distributed.
const USB_VID_PID: UsbVidPid = UsbVidPid(0x1209, 0x0001);
/// The crate version, so the host can tell whether the board needs flashing.
const DEVICE_RELEASE: u16 = version::to_bcd(env!("CARGO_PKG_VERSION"));

/// How often the host polls the HID endpoints, and how often the sensor is read.
const POLL_PERIOD_MS: u8 = 10;
/// The watchdog resets the board if the main loop stalls this long (a hung I2C bus).
const WATCHDOG_PERIOD_MS: u32 = 200;
const I2C_FREQ_KHZ: u32 = 400;

#[hal::entry]
fn main() -> ! {
    let mut pac = hal::pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    let clocks = hal::clocks::init_clocks_and_plls(
        XTAL_FREQ_HZ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .unwrap();
    let timer = hal::Timer::new_timer0(pac.TIMER0, &mut pac.RESETS, &clocks);
    let sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let sda: Pin<_, FunctionI2C, _> = pins.gpio4.reconfigure();
    let scl: Pin<_, FunctionI2C, _> = pins.gpio5.reconfigure();
    let i2c = hal::I2C::i2c0(
        pac.I2C0,
        sda,
        scl,
        I2C_FREQ_KHZ.kHz(),
        &mut pac.RESETS,
        &clocks.system_clock,
    );

    let usb_bus = UsbBusAllocator::new(hal::usb::UsbBus::new(
        pac.USB,
        pac.USB_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    ));
    let mut hid = HIDClass::new(&usb_bus, report::DESCRIPTOR, POLL_PERIOD_MS);
    let mut usb_dev = UsbDeviceBuilder::new(&usb_bus, USB_VID_PID)
        .strings(&[StringDescriptors::default()
            .manufacturer("GameKid")
            .product("GameKid stick sensor")])
        .unwrap()
        .device_release(DEVICE_RELEASE)
        .max_packet_size_0(64)
        .unwrap()
        .build();

    watchdog.start(WATCHDOG_PERIOD_MS.millis());
    let sample_period = MicrosDurationU64::millis(POLL_PERIOD_MS.into());
    let mut stick = Stick::new(Tlv493d::new(i2c), timer.get_counter());
    let mut next_sample = timer.get_counter();
    let mut sequence = 0u8;
    loop {
        watchdog.feed();
        if usb_dev.poll(&mut [&mut hid]) {
            let mut output = [0u8; 64];
            if let Ok(len) = hid.pull_raw_output(&mut output)
                && Command::parse(&output[..len]) == Some(Command::RebootToBootsel)
            {
                reboot_to_bootsel();
            }
        }

        let now = timer.get_counter();
        if now < next_sample {
            continue;
        }
        next_sample = now + sample_period;
        let reading = stick.sample(now);
        let input = Input {
            field: reading.field,
            status: reading.status,
            sequence,
        };
        // WouldBlock: the host has not collected the previous report yet; this one is dropped.
        if hid.push_raw_input(&input.to_bytes()).is_ok() {
            sequence = sequence.wrapping_add(1);
        }
    }
}

fn reboot_to_bootsel() -> ! {
    hal::reboot::reboot(
        RebootKind::BootSel {
            picoboot_disabled: false,
            msd_disabled: false,
        },
        RebootArch::Normal,
    )
}

/// Program metadata for `picotool info`.
#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [hal::binary_info::EntryAddr; 4] = [
    hal::binary_info::rp_cargo_bin_name!(),
    hal::binary_info::rp_cargo_version!(),
    hal::binary_info::rp_program_description!(c"GameKid stick sensor: TLV493D over USB HID"),
    hal::binary_info::rp_program_build_attribute!(),
];
