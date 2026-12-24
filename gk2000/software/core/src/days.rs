//! Play days: a play day starts at `day_start`, local time in the document's timezone, and lasts
//! until the next one (23 or 25 hours across a DST change).

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::Error;
use crate::protocol::DayStart;

/// Converts between epoch seconds and play days.
#[derive(Debug, Clone)]
pub struct PlayDays {
    start: Time,
    timezone: TimeZone,
}

impl PlayDays {
    /// `timezone`: IANA name (`America/New_York`).
    pub fn new(day_start: DayStart, timezone: &str) -> Result<Self, Error> {
        let timezone = TimeZone::get(timezone).map_err(|error| Error::UnknownTimezone {
            name: timezone.to_owned(),
            reason: error.to_string(),
        })?;
        let start = Time::new(
            i8::try_from(day_start.hour()).expect("hour < 24"),
            i8::try_from(day_start.minute()).expect("minute < 60"),
            0,
            0,
        )
        .expect("DayStart holds a valid time of day");
        Ok(Self { start, timezone })
    }

    pub fn timezone(&self) -> &TimeZone {
        &self.timezone
    }

    /// The play day that the moment `at` (epoch seconds) belongs to.
    pub fn day_of(&self, at: f64) -> Date {
        let date = timestamp(at).to_zoned_datetime(self.timezone.clone()).date();
        if at < self.start_of(date) { date.yesterday().expect("dates in range") } else { date }
    }

    /// When the play day `day` starts (epoch seconds). A `day_start` that falls in a DST gap starts
    /// the day just after the gap.
    pub fn start_of(&self, day: Date) -> f64 {
        let zoned = day
            .to_datetime(self.start)
            .to_zoned_datetime(self.timezone.clone())
            .expect("dates in range");
        seconds(zoned.timestamp())
    }

    /// When the play day after the one of `at` starts.
    pub fn next_start(&self, at: f64) -> f64 {
        self.start_of(self.day_of(at).tomorrow().expect("dates in range"))
    }
}

/// Epoch seconds to a timestamp (saturating far outside the supported range).
pub fn timestamp(at: f64) -> Timestamp {
    let duration = SignedDuration::try_from_secs_f64(at).unwrap_or(if at < 0.0 {
        SignedDuration::MIN
    } else {
        SignedDuration::MAX
    });
    Timestamp::from_duration(duration).unwrap_or(if at < 0.0 { Timestamp::MIN } else { Timestamp::MAX })
}

/// A timestamp to epoch seconds.
pub fn seconds(at: Timestamp) -> f64 {
    at.as_duration().as_secs_f64()
}
