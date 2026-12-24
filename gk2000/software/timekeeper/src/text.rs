//! What the lock screen says. It speaks French, to the kids (tu).

use jiff::tz::TimeZone;

/// The narrow no-break space that French puts before "!", "?" and ":".
pub const NNBSP: &str = "\u{202f}";

/// French style: "45 s", "5 min", "1 h 05" (with no-break spaces).
#[expect(clippy::cast_sign_loss, reason = "clamped to >= 0")]
pub fn duration_text(seconds: f64) -> String {
    let whole_s = seconds.max(0.0).floor() as u64;
    let minutes = whole_s / 60;
    if minutes < 1 {
        return format!("{whole_s}{NNBSP}s");
    }
    if minutes < 60 {
        return format!("{minutes}{NNBSP}min");
    }
    format!("{}{NNBSP}h{NNBSP}{:02}", minutes / 60, minutes % 60)
}

/// "4:05": minutes and seconds left, rounded up.
#[expect(clippy::cast_sign_loss, reason = "clamped to >= 0")]
pub fn clock_text(seconds: f64) -> String {
    let whole = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// "Retour à 17 h 05": when a waiting player may play again, in the console's time zone.
pub fn back_at_text(at: f64, timezone: &TimeZone) -> String {
    let local = gamekid_core::days::timestamp(at).to_zoned_datetime(timezone.clone());
    format!(
        "Retour à {}{NNBSP}h{NNBSP}{:02}",
        local.hour(),
        local.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration_text(45.9), format!("45{NNBSP}s"));
        assert_eq!(duration_text(300.0), format!("5{NNBSP}min"));
        assert_eq!(duration_text(3900.0), format!("1{NNBSP}h{NNBSP}05"));
        assert_eq!(clock_text(59.2), "1:00");
        assert_eq!(clock_text(125.0), "2:05");
    }

    #[test]
    fn back_at_in_the_timezone() {
        let new_york = TimeZone::get("America/New_York").unwrap();
        // 2026-12-19 22:05 UTC = 17:05 EST.
        let at = 1_797_717_900.0;
        assert_eq!(
            back_at_text(at, &new_york),
            format!("Retour à 17{NNBSP}h{NNBSP}05")
        );
    }
}
