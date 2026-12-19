//! Reading Game.log: matching rules and incremental following.

pub mod rules;
pub mod tailer;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Time written at the start of a log line (`<2026-12-19T00:22:35.673Z> ...`, UTC).
pub fn line_time(line: &str) -> Option<SystemTime> {
    let stamp = line.strip_prefix('<')?.get(..24)?;
    let b = stamp.as_bytes();
    if b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'.'
        || b[23] != b'Z'
    {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u64> {
        let s = &stamp[r];
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, min, sec, ms) = (num(11..13)?, num(14..16)?, num(17..19)?, num(20..23)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day)?;
    let secs = days * 86_400 + hour * 3_600 + min * 60 + sec;
    Some(UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_millis(ms))
}

/// Days since 1970-01-01 of a Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: u64, month: u64, day: u64) -> Option<u64> {
    let y = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = y / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe).checked_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_line_timestamp() {
        let t = line_time("<2026-12-19T00:22:35.673Z> [Notice] <Something> x").unwrap();
        let since = t.duration_since(UNIX_EPOCH).unwrap();
        // 2026-12-19T00:22:35.673Z
        assert_eq!(since.as_millis(), 1_797_639_755_673);
        assert_eq!(line_time("<1970-01-01T00:00:00.000Z>"), Some(UNIX_EPOCH));
        assert_eq!(
            line_time("<2024-02-29T12:00:00.000Z> leap"),
            Some(UNIX_EPOCH + Duration::from_secs(1_709_208_000))
        );
        // Lines without a timestamp, or a broken one.
        assert_eq!(line_time("   \"Medical Bed\" [4]"), None);
        assert_eq!(line_time("<2026-13-19T00:22:35.673Z>"), None);
        assert_eq!(line_time("<2026-12-19 00:22:35.673Z>"), None);
        assert_eq!(line_time("<2026-12-1"), None);
        assert_eq!(line_time("<2026-12-19T00:22:35.6é3Z>"), None);
    }
}
