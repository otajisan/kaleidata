//! Parsing single cells into typed values. Every function takes a trimmed
//! cell and returns `None` if it does not fit.

/// Largest integer that a JSON / JavaScript number represents exactly (2^53).
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_992;

/// Cells that mean "no value", compared without regard to ASCII case.
const MISSING: [&str; 7] = ["", "na", "n/a", "null", "none", "nan", "-"];

/// True if the cell is a missing-value marker.
pub(super) fn is_missing(cell: &str) -> bool {
    MISSING
        .iter()
        .any(|marker| cell.eq_ignore_ascii_case(marker))
}

/// `true` / `false` in any ASCII case.
pub(super) fn parse_bool(cell: &str) -> Option<bool> {
    if cell.eq_ignore_ascii_case("true") {
        Some(true)
    } else if cell.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// Splits an optional leading sign.
fn split_sign(cell: &str) -> (bool, &str) {
    match cell.as_bytes().first() {
        Some(b'-') => (true, cell.get(1..).unwrap_or_default()),
        Some(b'+') => (false, cell.get(1..).unwrap_or_default()),
        _ => (false, cell),
    }
}

/// True if `part` is an integer part: digits with optional thousands
/// separators (`1,234`) and no leading zeros (`007` usually means a code, not a
/// number). Does not limit the value.
fn is_integer_part(part: &str) -> bool {
    let bytes = part.as_bytes();
    if bytes.is_empty() || (bytes.len() > 1 && bytes.first() == Some(&b'0')) {
        return false;
    }
    if part.contains(',') {
        let mut groups = part.split(',');
        let first = groups.next().unwrap_or_default();
        if first.is_empty() || first.len() > 3 || groups.any(|group| group.len() != 3) {
            return false;
        }
    }
    bytes.iter().all(|b| b.is_ascii_digit() || *b == b',')
}

/// Value of an integer part (see [`is_integer_part`]), or `None` past
/// `u64::MAX`. Does not allocate.
fn integer_value(part: &str) -> Option<u64> {
    if !is_integer_part(part) {
        return None;
    }
    part.bytes()
        .filter(u8::is_ascii_digit)
        .try_fold(0u64, |value, digit| {
            value.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
        })
}

/// Whole numbers within ±2^53, such as `42`, `-7` or `1,234`.
pub(super) fn parse_integer(cell: &str) -> Option<i64> {
    let (negative, rest) = split_sign(cell);
    let value = i64::try_from(integer_value(rest)?).ok()?;
    if value > MAX_SAFE_INTEGER {
        return None;
    }
    Some(if negative { -value } else { value })
}

/// Decimal numbers such as `1.5`, `-.5`, `1e3` or `1,234.5`. Integers beyond
/// ±2^53 are rejected so that long identifiers stay text (ADR-0004).
/// Allocates only for numbers with thousands separators.
pub(super) fn parse_float(cell: &str) -> Option<f64> {
    let (_, rest) = split_sign(cell);
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(at) => (rest.get(..at)?, Some(rest.get(at + 1..)?)),
        None => (rest, None),
    };
    let (integer, fraction) = match mantissa.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (mantissa, None),
    };
    let integer_ok = if integer.is_empty() {
        fraction.is_some_and(|f| !f.is_empty())
    } else {
        is_integer_part(integer)
    };
    if !integer_ok {
        return None;
    }
    if let Some(fraction) = fraction
        && !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    if let Some(exponent) = exponent {
        let (_, digits) = split_sign(exponent);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    if fraction.is_none() && exponent.is_none() && parse_integer(cell).is_none() {
        return None;
    }
    // The structure is validated, so the standard parser accepts the cell
    // once thousands separators are removed.
    let value: f64 = if cell.contains(',') {
        cell.replace(',', "").parse().ok()?
    } else {
        cell.parse().ok()?
    };
    value.is_finite().then_some(value)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
fn days_from_civil(year: i32, month: u32, day: u32) -> i32 {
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

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn number<T: std::str::FromStr>(text: &str, min_len: usize, max_len: usize) -> Option<T> {
    if text.len() < min_len || text.len() > max_len || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Dates written as `YYYY-MM-DD` or `YYYY/MM/DD` (month and day may have one
/// digit). Returns days since 1970-01-01.
pub(super) fn parse_date(cell: &str) -> Option<i32> {
    let separator = if cell.contains('-') { '-' } else { '/' };
    let mut parts = cell.split(separator);
    let year: i32 = number(parts.next()?, 4, 4)?;
    let month: u32 = number(parts.next()?, 1, 2)?;
    let day: u32 = number(parts.next()?, 1, 2)?;
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Dates with time: a date as in [`parse_date`], then `T` or a space, then
/// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.fff`, then optionally `Z` or an offset
/// (`+09:00`, `+0900`). Returns milliseconds since 1970-01-01T00:00:00; with an
/// offset the value is in UTC.
pub(super) fn parse_datetime(cell: &str) -> Option<i64> {
    let at = cell.find(['T', ' '])?;
    let days = parse_date(cell.get(..at)?)?;
    let mut time = cell.get(at + 1..)?;

    let mut offset_minutes = 0i64;
    if let Some(rest) = time.strip_suffix(['Z', 'z']) {
        time = rest;
    } else if let Some(sign_at) = time.rfind(['+', '-']) {
        let (clock, offset) = time.split_at(sign_at);
        let sign = if offset.starts_with('-') { -1 } else { 1 };
        // `+09`, `+0900` or `+09:00`.
        let offset = offset.get(1..)?;
        let hours: i64 = number(offset.get(..2)?, 2, 2)?;
        let rest = offset.get(2..)?;
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        let minutes: i64 = if rest.is_empty() && offset.len() == 2 {
            0
        } else {
            number(rest, 2, 2)?
        };
        if hours > 23 || minutes > 59 {
            return None;
        }
        offset_minutes = sign * (hours * 60 + minutes);
        time = clock;
    }

    let (clock, millis) = match time.split_once('.') {
        Some((clock, fraction)) => {
            let fraction: String = fraction.chars().chain("000".chars()).take(3).collect();
            let millis: i64 = number(&fraction, 3, 3)?;
            if !time.split_once('.')?.1.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (clock, millis)
        }
        None => (time, 0),
    };
    let mut fields = clock.split(':');
    let hour: i64 = number(fields.next()?, 1, 2)?;
    let minute: i64 = number(fields.next()?, 2, 2)?;
    let second: i64 = match fields.next() {
        Some(second) => number(second, 2, 2)?,
        None => 0,
    };
    if fields.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let seconds = i64::from(days) * 86_400 + hour * 3_600 + minute * 60 + second;
    Some((seconds - offset_minutes * 60) * 1_000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_markers() {
        for cell in ["", "NA", "n/a", "NULL", "None", "NaN", "-"] {
            assert!(is_missing(cell), "{cell}");
        }
        assert!(!is_missing("0"));
        assert!(!is_missing("--"));
    }

    #[test]
    fn integers() {
        assert_eq!(parse_integer("42"), Some(42));
        assert_eq!(parse_integer("-7"), Some(-7));
        assert_eq!(parse_integer("+3"), Some(3));
        assert_eq!(parse_integer("0"), Some(0));
        assert_eq!(parse_integer("1,234,567"), Some(1_234_567));
        assert_eq!(parse_integer("9007199254740992"), Some(MAX_SAFE_INTEGER));
        for no in [
            "9007199254740993",
            "007",
            "1,23",
            "12,3456",
            ",123",
            "1.0",
            "",
            "-",
            "１",
        ] {
            assert_eq!(parse_integer(no), None, "{no}");
        }
    }

    #[test]
    fn floats() {
        assert_eq!(parse_float("1.5"), Some(1.5));
        assert_eq!(parse_float("-.5"), Some(-0.5));
        assert_eq!(parse_float("1e3"), Some(1000.0));
        assert_eq!(parse_float("2.5E-1"), Some(0.25));
        assert_eq!(parse_float("1,234.5"), Some(1234.5));
        assert_eq!(parse_float("0.25"), Some(0.25));
        assert_eq!(parse_float("12"), Some(12.0));
        assert_eq!(parse_float("+1.5"), Some(1.5));
        assert_eq!(parse_float("-1,234.5"), Some(-1234.5));
        assert_eq!(parse_float("1,234e2"), Some(123_400.0));
        assert_eq!(parse_float("1e+5"), Some(100_000.0));
        assert_eq!(parse_float("5."), Some(5.0));
        assert_eq!(parse_float("+.5"), Some(0.5));
        assert_eq!(parse_float("100000000000000000000.5"), Some(1e20));
        for no in [
            "",
            ".",
            "1.2.3",
            "1e",
            "e3",
            "inf",
            "NaN",
            "12,5",
            "007.5",
            "9007199254740993",
            "1e999",
        ] {
            assert_eq!(parse_float(no), None, "{no}");
        }
    }

    #[test]
    fn booleans() {
        assert_eq!(parse_bool("TRUE"), Some(true));
        assert_eq!(parse_bool("false"), Some(false));
        assert_eq!(parse_bool("yes"), None);
        assert_eq!(parse_bool("1"), None);
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("1970-01-01"), Some(0));
        assert_eq!(parse_date("2024-01-03"), Some(19_725));
        assert_eq!(parse_date("2024/1/3"), Some(19_725));
        assert_eq!(parse_date("1969-12-31"), Some(-1));
        assert_eq!(parse_date("2024-02-29"), Some(19_782));
        for no in [
            "2023-02-29",
            "2024-13-01",
            "2024-00-10",
            "2024-01-32",
            "24-01-01",
            "2024-01",
            "2024-01/01",
            "2024-01-01-01",
            "",
        ] {
            assert_eq!(parse_date(no), None, "{no}");
        }
    }

    #[test]
    fn datetimes() {
        assert_eq!(parse_datetime("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_datetime("1970-01-01 00:01"), Some(60_000));
        assert_eq!(parse_datetime("1970-01-01T00:00:01.5"), Some(1_500));
        assert_eq!(parse_datetime("1970-01-01T09:00:00+09:00"), Some(0));
        assert_eq!(parse_datetime("1970-01-01T09:00:00+0900"), Some(0));
        assert_eq!(parse_datetime("1970-01-01T09:00+09"), Some(0));
        assert_eq!(parse_datetime("1969-12-31T15:00:00-09:00"), Some(0));
        for no in [
            "1970-01-01",
            "1970-01-01T24:00",
            "1970-01-01T10:60",
            "1970-01-01T10",
            "1970-01-01T1:2",
            "1970-01-01T10:00:00.x",
            "1970-01-01T10:00+25:00",
            "x 10:00",
        ] {
            assert_eq!(parse_datetime(no), None, "{no}");
        }
    }
}
