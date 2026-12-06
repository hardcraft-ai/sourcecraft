// SPDX-License-Identifier: Apache-2.0
//! Moments as text.

/// Now as UTC time, `2026-11-28T14:05:09Z`.
pub fn now_iso() -> String {
    iso(std::time::SystemTime::now())
}

/// A moment as UTC time, `2026-11-28T14:05:09Z`.
pub fn iso(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Civil date from the day count (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Days since 1970-01-01 of a date `2027-01-28` (anything after the day is let be); None when it is
/// no date.
pub fn days_of(date: &str) -> Option<i64> {
    let y: i64 = date.get(0..4)?.parse().ok()?;
    let m: i64 = date.get(5..7)?.parse().ok()?;
    let d: i64 = date.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Days from today to a date: negative when it has passed.
pub fn days_until(date: &str) -> Option<i64> {
    Some(days_of(date)? - days_of(&now_iso())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_counted_in_days() {
        assert_eq!(days_of("1970-01-01"), Some(0));
        assert_eq!(days_of("2027-01-28T06:00:00+00:00"), Some(20_846));
        assert_eq!(iso(std::time::UNIX_EPOCH + std::time::Duration::from_secs(20_846 * 86400)).get(..10), Some("2027-01-28"));
        assert_eq!(days_of("soon"), None);
    }
}
