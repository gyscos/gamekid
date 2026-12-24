//! The wall clock, never earlier than the latest time it has shown (the clock floor, persisted), so
//! that a dead RTC battery can't reopen a play day.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Wall-clock time (epoch seconds), injected so that tests set it.
pub trait Clock: Send + Sync {
    fn now(&self) -> f64;
}

/// The system clock with a floor. Shared between the threads that need the time (X-Device-Time,
/// segments, the rules).
#[derive(Debug)]
pub struct WallClock {
    /// f64 bits of the floor (epoch seconds). Positive floats order like their bits.
    floor_bits: AtomicU64,
}

impl WallClock {
    /// `floor`: the latest time seen before, from the database.
    pub fn new(floor: Option<f64>) -> Self {
        Self {
            floor_bits: AtomicU64::new(floor.unwrap_or(0.0).max(0.0).to_bits()),
        }
    }

    /// `now` with the system clock at `system`.
    pub fn now_from(&self, system: f64) -> f64 {
        let previous = self
            .floor_bits
            .fetch_max(system.max(0.0).to_bits(), Ordering::Relaxed);
        system.max(f64::from_bits(previous))
    }

    /// The latest time shown.
    #[cfg(test)]
    pub fn floor(&self) -> f64 {
        f64::from_bits(self.floor_bits.load(Ordering::Relaxed))
    }
}

impl Clock for WallClock {
    /// Now, at least the floor; raises the floor.
    fn now(&self) -> f64 {
        let system = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |since| since.as_secs_f64());
        self.now_from(system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_goes_back() {
        let clock = WallClock::new(Some(1000.0));
        assert_eq!(clock.now_from(10.0), 1000.0); // an RTC that lost its time
        assert_eq!(clock.now_from(1500.0), 1500.0);
        assert_eq!(clock.now_from(1200.0), 1500.0); // a step back
        assert_eq!(clock.floor(), 1500.0);
        assert_eq!(WallClock::new(None).now_from(5.0), 5.0);
    }
}
