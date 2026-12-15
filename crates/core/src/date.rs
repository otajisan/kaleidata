//! Calendar arithmetic for dates stored as days since 1970-01-01 and
//! date-times stored as milliseconds since 1970-01-01T00:00:00 (proleptic
//! Gregorian calendar; algorithms by Howard Hinnant).

const MILLIS_PER_DAY: i64 = 86_400_000;

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
pub(crate) fn days_from_civil(year: i32, month: u32, day: u32) -> i32 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    // month and day are validated (1..=12, 1..=31), so these fit in i32.
    let month = i32::try_from(month).unwrap_or(1);
    let day = i32::try_from(day).unwrap_or(1);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Year, month and day of a day count (inverse of [`days_from_civil`]).
/// Computed in `i64` so that no `i32` day count overflows.
pub(crate) fn civil_from_days(days: i32) -> (i64, u32, u32) {
    let z = i64::from(days) + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    // month is 1..=12 and day 1..=31 by construction.
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

/// ISO 8601 date, `YYYY-MM-DD`, or `None` outside the years 0000 to 9999
/// (the parser never produces those; this guards other callers).
pub(crate) fn format_date(days: i32) -> Option<String> {
    let (year, month, day) = civil_from_days(days);
    (0..=9_999)
        .contains(&year)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// ISO 8601 date-time without offset, `YYYY-MM-DDTHH:MM:SS` (with `.sss` when
/// the milliseconds are not zero), or `None` outside the years 0000 to 9999.
pub(crate) fn format_datetime(millis: i64) -> Option<String> {
    let days = i32::try_from(millis.div_euclid(MILLIS_PER_DAY)).ok()?;
    let rest = millis.rem_euclid(MILLIS_PER_DAY);
    let date = format_date(days)?;
    let (seconds, ms) = (rest / 1_000, rest % 1_000);
    let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    Some(if ms == 0 {
        format!("{date}T{hour:02}:{minute:02}:{second:02}")
    } else {
        format!("{date}T{hour:02}:{minute:02}:{second:02}.{ms:03}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_days() {
        for days in [-719_468, -1, 0, 1, 19_725, 19_782, 2_932_896] {
            let (y, m, d) = civil_from_days(days);
            let y = i32::try_from(y).expect("small year");
            assert_eq!(days_from_civil(y, m, d), days, "{days}");
        }
    }

    #[test]
    fn formats_dates_and_times() {
        assert_eq!(format_date(0).as_deref(), Some("1970-01-01"));
        assert_eq!(format_date(19_782).as_deref(), Some("2024-02-29"));
        assert_eq!(format_date(-1).as_deref(), Some("1969-12-31"));
        assert_eq!(format_datetime(0).as_deref(), Some("1970-01-01T00:00:00"));
        assert_eq!(
            format_datetime(1_500).as_deref(),
            Some("1970-01-01T00:00:01.500")
        );
        assert_eq!(
            format_datetime(-1_000).as_deref(),
            Some("1969-12-31T23:59:59")
        );
    }

    #[test]
    fn out_of_range_dates_do_not_overflow() {
        assert_eq!(format_date(i32::MAX), None);
        assert_eq!(format_date(i32::MIN), None);
        assert_eq!(format_date(-719_529), None, "year -1");
        assert_eq!(format_datetime(i64::MAX), None);
        assert_eq!(format_datetime(i64::MIN), None);
    }
}
