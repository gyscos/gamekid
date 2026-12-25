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

/// Where the sensor is on its way to measuring.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// Just powered up, in an unknown state.
    Unknown,
    /// Reset during the previous sample: the sample period is more than it needs to come back.
    Reset,
    /// Set up, but without a measurement so far.
    Configured,
    Measuring,
}

/// The sensor and its recovery state between samples.
pub struct Stick<I> {
    sensor: Tlv493d<I>,
    state: State,
    /// The last fresh field, reported again while the sensor is stale or missing.
    field: Field,
    last_fresh: Instant,
}

impl<I: I2c> Stick<I> {
    pub fn new(sensor: Tlv493d<I>, now: Instant) -> Self {
        Self {
            sensor,
            state: State::Unknown,
            field: Field::default(),
            last_fresh: now,
        }
    }

    /// Reads the sensor once, or takes the next step to get it measuring: a reset when it was lost or
    /// stalled, and its set-up one sample later. Samples must be at least 200 us apart.
    pub fn sample(&mut self, now: Instant) -> Reading {
        if self.state == State::Unknown {
            return self.restart(Status::Stale);
        }
        if self.state == State::Reset {
            if self.sensor.configure().is_err() {
                return self.restart(Status::NoSensor);
            }
            self.state = State::Configured;
            self.last_fresh = now;
        }
        match self.sensor.read() {
            Err(_) => self.restart(Status::NoSensor),
            Ok(Sample::Fresh(field)) => {
                self.state = State::Measuring;
                self.field = field;
                self.last_fresh = now;
                self.reading(Status::Ok)
            }
            Ok(Sample::Repeated) if now - self.last_fresh > STALE_AFTER => {
                self.restart(Status::Stale)
            }
            Ok(Sample::Repeated) if self.state == State::Measuring => self.reading(Status::Ok),
            Ok(Sample::Repeated) => self.reading(Status::Stale),
        }
    }

    /// Resets the sensor, and reports why.
    fn restart(&mut self, status: Status) -> Reading {
        self.sensor.reset();
        self.state = State::Reset;
        self.reading(status)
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
    use crate::tlv493d::{ADDRESS, GENERAL_CALL, LOW_ADDRESS};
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

    fn reset() -> Transaction {
        Transaction::write(GENERAL_CALL, vec![0xFF])
    }

    /// Set-up of a sensor whose registers are all clear (frame counter 0): MOD1 is LOW plus the
    /// parity bit, which makes the bit count odd, and MOD2 the 12 ms period.
    fn configure() -> [Transaction; 2] {
        [
            Transaction::read(ADDRESS, vec![0; 10]),
            Transaction::write(ADDRESS, vec![0x00, 0x81, 0x00, 0x40]),
        ]
    }

    /// No answer at either address, whichever is tried first.
    fn configure_failing(first: u8, second: u8) -> [Transaction; 2] {
        [first, second]
            .map(|address| Transaction::read(address, vec![0; 10]).with_error(ErrorKind::Other))
    }

    fn registers(field: Field, frame: u8) -> Vec<u8> {
        let [x_high, x_low] = (field.x << 4).to_be_bytes();
        let [y_high, y_low] = (field.y << 4).to_be_bytes();
        let [z_high, z_low] = (field.z << 4).to_be_bytes();
        vec![
            x_high,
            y_high,
            z_high,
            frame << 2,
            x_low | (y_low >> 4),
            z_low >> 4,
            0,
        ]
    }

    fn read(field: Field, frame: u8) -> Transaction {
        Transaction::read(ADDRESS, registers(field, frame))
    }

    /// Set-up of a sensor whose data registers still hold a measurement.
    fn configure_holding(field: Field, frame: u8) -> [Transaction; 2] {
        let mut all = registers(field, frame);
        all.extend([0; 3]);
        let [_, write] = configure();
        [Transaction::read(ADDRESS, all), write]
    }

    /// A read while a measurement is still running (channel 1).
    fn read_busy() -> Transaction {
        Transaction::read(ADDRESS, vec![0, 0, 0, 0x01, 0, 0, 0])
    }

    fn read_failing() -> Transaction {
        Transaction::read(ADDRESS, vec![0; 7]).with_error(ErrorKind::Other)
    }

    /// Runs `count` samples, 10 ms apart, against exactly these transactions.
    fn readings(expectations: &[Transaction], count: u64) -> Vec<Reading> {
        let mut i2c = Mock::new(expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));
        let readings = (0..count)
            .map(|i| stick.sample(at_ms(i * SAMPLE_PERIOD_MS)))
            .collect();
        i2c.done();
        readings
    }

    fn ok(field: Field) -> Reading {
        Reading {
            field,
            status: Status::Ok,
        }
    }

    fn stale(field: Field) -> Reading {
        Reading {
            field,
            status: Status::Stale,
        }
    }

    fn no_sensor(field: Field) -> Reading {
        Reading {
            field,
            status: Status::NoSensor,
        }
    }

    const NOTHING: Field = Field { x: 0, y: 0, z: 0 };

    #[test]
    fn resets_and_sets_up_the_sensor_once_then_reports_each_frame() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.extend([read(FIELD, 1), read(MOVED, 2), read(FIELD, 3)]);
        assert_eq!(
            readings(&expectations, 4),
            [stale(NOTHING), ok(FIELD), ok(MOVED), ok(FIELD)]
        );
    }

    #[test]
    fn a_short_stall_keeps_the_last_field() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.extend([read(FIELD, 1), read(MOVED, 1), read(MOVED, 2)]);
        assert_eq!(
            readings(&expectations, 4)[1..],
            [ok(FIELD), ok(FIELD), ok(MOVED)]
        );
    }

    #[test]
    fn a_stalled_sensor_is_stale_then_reset_and_set_up_again() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.push(read(FIELD, 1));
        // The frame counter stops moving: 100 ms of repeats are still fine, 110 ms are stale.
        expectations.extend((0..11).map(|_| read(FIELD, 1)));
        expectations.push(reset());
        expectations.extend(configure());
        expectations.push(read(MOVED, 1));

        let readings = readings(&expectations, 14);
        assert!(readings[1..12].iter().all(|reading| *reading == ok(FIELD)));
        assert_eq!(readings[12..], [stale(FIELD), ok(MOVED)]);
    }

    #[test]
    fn a_sensor_that_stays_hung_stays_stale() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.push(read(FIELD, 1));
        expectations.extend((0..11).map(|_| read(FIELD, 1)));
        for _ in 0..2 {
            expectations.push(reset());
            expectations.extend(configure_holding(FIELD, 1));
            expectations.extend((0..12).map(|_| read(FIELD, 1)));
        }
        expectations.push(reset());
        let readings = readings(&expectations, 1 + 12 + 24);
        assert!(
            readings[12..]
                .iter()
                .all(|reading| *reading == stale(FIELD))
        );
    }

    #[test]
    fn a_missing_sensor_is_retried_until_it_answers() {
        let mut expectations = vec![reset()];
        expectations.extend(configure_failing(ADDRESS, LOW_ADDRESS));
        expectations.push(reset());
        expectations.extend(configure_failing(LOW_ADDRESS, ADDRESS));
        expectations.push(reset());
        expectations.extend(configure());
        expectations.push(read(FIELD, 1));
        assert_eq!(
            readings(&expectations, 4),
            [
                stale(NOTHING),
                no_sensor(NOTHING),
                no_sensor(NOTHING),
                ok(FIELD)
            ]
        );
    }

    #[test]
    fn a_failed_read_reports_no_sensor_then_sets_it_up_again() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.extend([read(FIELD, 1), read_failing(), reset()]);
        expectations.extend(configure());
        expectations.push(read(MOVED, 1));
        assert_eq!(
            readings(&expectations, 4)[1..],
            [ok(FIELD), no_sensor(FIELD), ok(MOVED)]
        );
    }

    #[test]
    fn the_stale_timer_starts_at_set_up_not_at_boot() {
        let mut expectations = vec![reset()];
        expectations.extend(configure());
        expectations.extend([read_busy(), read(FIELD, 1)]);
        let mut i2c = Mock::new(&expectations);
        let mut stick = Stick::new(Tlv493d::new(i2c.clone()), at_ms(0));
        stick.sample(at_ms(0));
        // Set up long after boot, and the first measurement isn't ready yet: no second reset.
        assert_eq!(stick.sample(at_ms(5000)), stale(NOTHING));
        assert_eq!(stick.sample(at_ms(5010)), ok(FIELD));
        i2c.done();
    }
}
