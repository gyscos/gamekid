//! The firmware version as USB `bcdDevice`, which the host reads to decide whether to flash.

/// Converts "major.minor.patch" to `bcdDevice` (0xJJMN): major below 100, minor and patch below 10.
///
/// # Panics
///
/// On any other version; called in a constant, that fails the build.
#[must_use]
pub const fn to_bcd(version: &str) -> u16 {
    let bytes = version.as_bytes();
    let mut parts = [0u16; 3];
    let mut part = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'.' if part < 2 => part += 1,
            digit @ b'0'..=b'9' => parts[part] = parts[part] * 10 + (digit - b'0') as u16,
            _ => panic!("version must be major.minor.patch"),
        }
        i += 1;
    }
    assert!(part == 2 && parts[0] < 100 && parts[1] < 10 && parts[2] < 10);
    ((parts[0] / 10) << 12) | ((parts[0] % 10) << 8) | (parts[1] << 4) | parts[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_become_nibbles() {
        assert_eq!(to_bcd("0.1.0"), 0x0010);
        assert_eq!(to_bcd("12.3.4"), 0x1234);
        assert_eq!(to_bcd("99.9.9"), 0x9999);
    }

    #[test]
    #[should_panic = "assertion failed"]
    fn two_digit_minor_is_refused() {
        let _ = to_bcd("1.10.0");
    }

    #[test]
    #[should_panic = "version must be major.minor.patch"]
    fn pre_release_suffix_is_refused() {
        let _ = to_bcd("1.0.0-rc1");
    }
}
