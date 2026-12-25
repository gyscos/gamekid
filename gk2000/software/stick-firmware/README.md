# GameKid stick sensor firmware

Firmware for the RP2350 board that reads the analog stick sensor: an Adafruit 4366 TLV493D 3D Hall
sensor held by P19 under the stick's lever, facing a 6 x 3 mm magnet on the shaft's screw head. The
board sends the raw magnetic field to the Beelink over USB, and `gamekid-pad` turns it into the
virtual pad's left stick. It runs on the RP2350's RISC-V (Hazard3) cores.

## Wiring

| TLV493D breakout | RP2350 board (Pico 2 pinout) |
|---|---|
| VIN | 3V3 OUT (pin 36): VIN also sets the I2C logic level, which must be 3.3 V |
| GND | GND (pin 38) |
| SDA | GP4 (pin 6) |
| SCL | GP5 (pin 7) |
| 3Vo | not connected (the breakout's own regulator output) |

The board's USB-C goes to a Beelink USB port, which also powers it.

## USB protocol

- VID:PID `1209:0001` (pid.codes test IDs, for private devices). `bcdDevice` is the crate version
  (0.1.3 is `0x0013`), so the host can tell which firmware runs.
- A vendor-defined HID device (usage page `0xFF00`): the kernel makes a `/dev/hidraw*` node but no
  joystick or event device, so games and Steam never see it.
- Input report, 8 bytes every 10 ms (the sensor measures every 12 ms, so some repeat a field):

  | Bytes | Content |
  |---|---|
  | 0-1, 2-3, 4-5 | Bx, By, Bz: little-endian i16, steps of 0.098 mT (12-bit sensor, -2048..=2047) |
  | 6 | status: 0 ok, 1 stale (no measurement since the sensor was reset, or it stopped measuring; reset and set up again until it measures), 2 no sensor on I2C |
  | 7 | sequence number, +1 per report |

  On stale or missing sensor, the field bytes repeat the last good measurement.
- Output report, 8 bytes: `BOOTSEL\0` reboots the board into its USB bootloader for flashing. On
  `/dev/hidraw*` write a 0 report number byte first (9 bytes in all); any other payload is ignored.

## Build

```sh
cargo build --release   # .cargo/config.toml selects riscv32imac-unknown-none-elf
```

Needs `rustup target add riscv32imac-unknown-none-elf`. On freyja, build with
`CARGO_TARGET_DIR=/mnt/cargo-target/stick-fw/target`.

## Tests

```sh
cargo test-host   # alias for: cargo test --target x86_64-unknown-linux-gnu
```

Everything that does not touch the RP2350 is in the library (`src/lib.rs`): the TLV493D driver,
sampling and recovery (`sampling.rs`), the report format and the version encoding. Its tests run on
the PC against a mock I2C bus (`embedded-hal-mock`), which checks every transaction byte for byte,
and a simulated clock. They cover the sensor set-up (factory bits, parity), decoding, frame
counting, the stale and missing-sensor recovery, the report layout and the reboot command.
`src/main.rs` only wires the library to the board's clocks, I2C, USB and watchdog; that part can
only be tested on the board.

## Flash

`picotool` (AUR, through AURCache) loads the ELF into a board in BOOTSEL mode:

- First time: hold the board's BOOTSEL button while plugging it in, then `cargo run --release` (the
  runner is `picotool load -u -v -x -t elf`).
- Afterwards, without touching the board: send the `BOOTSEL\0` output report, wait for the board to
  come back as the RP2350 bootloader (`2e8a:000f`), then `picotool load -u -v -x -t elf <elf>`.

A watchdog (200 ms) resets the board if the main loop stalls, e.g. on a hung I2C bus.

## On the console

`gamekid-pad` reads the reports through `rootfs/usr/local/lib/gamekid/gamekid_stick.py`: the field becomes
a position, and the centre is learned at each rest, because the stick doesn't come back to one place. After
the sensor or the magnet was mounted or moved, run `gamekid-stick-calibrate` on the console. The tests in
`tests/test_stick.py` replay fields recorded from the real stick.

## Not done yet

- `gamekid-stick-flash` on gk2000: compare `bcdDevice` with the shipped firmware and flash when they
  differ, while no game runs.
- A/B firmware slots with "try before you buy", so a bad image rolls back by itself.
