//! Sampling the sensor, and recovering it when it stops measuring or stops answering.

use embedded_hal::i2c::I2c;
use fugit::MicrosDurationU64;

use crate::report::Status;
use crate::tlv493d::{Field, Sample, Tlv493d};

/// Microseconds since boot; the RP2350 timer's own instant type.
pub type Instant = fugit::TimerInstantU64<1_000_000>;

/// Without a fresh measurement for this long, the sensor is reported stale and set up again.
pub const STALE_AFTER: MicrosDurationU64 = MicrosDurationU64::millis(100);

/// A field to report and how much it can be trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub field: Field,
    pub status: Status,
}

/// The sensor and its recovery state between samples.
pub struct Stick<I> {
    sensor: Tlv493d<I>,
    is_configured: bool,
    /// The last fresh field, reported again while the sensor is stale or missing.
    field: Field,
    last_fresh: Instant,
}

impl<I: I2c> Stick<I> {
    pub fn new(sensor: Tlv493d<I>, now: Instant) -> Self {
        Self {
            sensor,
            is_configured: false,
            field: Field::default(),
            last_fresh: now,
        }
    }

    /// Reads the sensor once, setting it up again first if it was lost or stalled.
    pub fn sample(&mut self, now: Instant) -> Reading {
        if !self.is_configured {
            if self.sensor.configure().is_err() {
                return self.reading(Status::NoSensor);
            }
            self.is_configured = true;
            self.last_fresh = now;
        }
        match self.sensor.read() {
            Err(_) => {
                self.is_configured = false;
                self.reading(Status::NoSensor)
            }
            Ok(Sample::Fresh(field)) => {
                self.field = field;
                self.last_fresh = now;
                self.reading(Status::Ok)
            }
            Ok(Sample::Repeated) if now - self.last_fresh > STALE_AFTER => {
                self.is_configured = false;
                self.reading(Status::Stale)
            }
            Ok(Sample::Repeated) => self.reading(Status::Ok),
        }
    }

    fn reading(&self, status: Status) -> Reading {
        Reading {
            field: self.field,
            status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tlv493d::ADDRESS;
    use embedded_hal::i2c::ErrorKind;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction};

    const SAMPLE_PERIOD_MS: u64 = 10;
    const FIELD: Field = Field {
        x: 120,
        y: -45,
        z: 900,
    };
    const MOVED: Field = Field {
        x: -800,
        y: 30,
        z: 850,
    };

    fn at_ms(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    /// Set-up of a sensor whose factory bits are all clear: MOD1 is FAST and LOW plus the parity
    /// bit, which makes the bit count odd.
    fn configure() -> [Transaction; 2] {
        [
            Transaction::read(ADDRESS, vec![0; 10]),
            Transaction::write(ADDRESS, vec![0x00, 0x83, 0x00, 0x00]),
        ]
    }

    fn configure_failing() -> Transaction {
        Transaction::read(ADDRESS, vec![0; 10]).with_error(ErrorKind::Other)
    }

    fn read(field: Field, frame: u8) -> Transaction {
        let [x_high, x_low] = (field.x << 4).to_be_bytes();
        let [y_high, y_low] = (field.y << 4).to_be_bytes();
        let [z_high, z_low] = (field.z << 4).to_be_bytes();
        Transaction::read(
            ADDRESS,
            vec![
                x_high,
                y_high,
                z_high,
                frame << 2,
                x_low | (y_low >> 4),
                z_low >> 4,
                0,
            ],
        )
    }

    /// A read while a measurement is still running (channel 1).
    fn read_busy() -> Transaction {
        Transaction::read(ADDRESS, vec![0, 0, 0, 0x01, 0, 0, 0])
    }

    fn read_failing() -> Transaction {
        Transaction::read(ADDRESS, vec![0; 7]).with_error(ErrorKind::Other)
    }

    /// Samples every 10 ms from `start_ms`, one sample per expected status.
    fn statuses(stick: &mut Stick<Mock>, start_ms: u64, count: u64) -> Vec<Reading> {
        (0..count)
            .map(|i| stick.sample(at_ms(start_ms + i * SAMPLE_PERIOD_MS)))
            .collect()
    }

    fn ok(field: Field) -> Reading {
        Reading {
            field,
            status: Status::Ok,
        }
    }

    #[test]
    fn sets_up_the_sensor_once_then_reports_each_frame() {
        let mut expectations = configure().to_vec();
        expectations.extend([read(FIELD, 0), read(MOVED, 1), read(FIELD, 2)]);
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));
        assert_eq!(
            statuses(&mut stick, 0, 3),
            [ok(FIELD), ok(MOVED), ok(FIELD)]
        );
        i2c.done();
    }

    #[test]
    fn a_short_stall_keeps_the_last_field() {
        let mut expectations = configure().to_vec();
        expectations.extend([read(FIELD, 0), read(MOVED, 0), read(MOVED, 1)]);
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));
        assert_eq!(
            statuses(&mut stick, 0, 3),
            [ok(FIELD), ok(FIELD), ok(MOVED)]
        );
        i2c.done();
    }

    #[test]
    fn a_stalled_sensor_is_stale_then_set_up_again() {
        let mut expectations = configure().to_vec();
        expectations.push(read(FIELD, 0));
        // The frame counter stops moving: 100 ms of repeats are still fine, 110 ms are stale.
        expectations.extend((0..11).map(|_| read(MOVED, 0)));
        expectations.extend(configure());
        expectations.push(read(MOVED, 0));
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));

        let readings = statuses(&mut stick, 0, 13);
        assert!(readings[..11].iter().all(|reading| *reading == ok(FIELD)));
        assert_eq!(
            readings[11],
            Reading {
                field: FIELD,
                status: Status::Stale
            }
        );
        assert_eq!(readings[12], ok(MOVED));
        i2c.done();
    }

    #[test]
    fn a_missing_sensor_is_retried_until_it_answers() {
        let mut expectations = vec![configure_failing(), configure_failing()];
        expectations.extend(configure());
        expectations.push(read(FIELD, 0));
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));

        let no_sensor = Reading {
            field: Field::default(),
            status: Status::NoSensor,
        };
        assert_eq!(
            statuses(&mut stick, 0, 3),
            [no_sensor, no_sensor, ok(FIELD)]
        );
        i2c.done();
    }

    #[test]
    fn a_failed_read_reports_no_sensor_then_sets_it_up_again() {
        let mut expectations = configure().to_vec();
        expectations.extend([read(FIELD, 0), read_failing()]);
        expectations.extend(configure());
        expectations.push(read(MOVED, 0));
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));

        let lost = Reading {
            field: FIELD,
            status: Status::NoSensor,
        };
        assert_eq!(statuses(&mut stick, 0, 3), [ok(FIELD), lost, ok(MOVED)]);
        i2c.done();
    }

    #[test]
    fn the_stale_timer_starts_at_set_up_not_at_boot() {
        let mut expectations = vec![configure_failing()];
        expectations.extend(configure());
        expectations.extend([read_busy(), read(FIELD, 0)]);
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));

        assert_eq!(stick.sample(at_ms(0)).status, Status::NoSensor);
        // Set up long after boot, and the first measurement is not ready yet: the time without a
        // sensor must not count as a stall.
        let not_ready = stick.sample(at_ms(5000));
        assert_eq!(not_ready.status, Status::Ok);
        assert_eq!(stick.sample(at_ms(5010)), ok(FIELD));
        i2c.done();
    }
}
