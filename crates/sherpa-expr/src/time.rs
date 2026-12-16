//! Instants and spans of time, in nanoseconds (FS-EXPR-10, FS-EXPR-11, FS-EXPR-21, FS-EXPR-25).
//!
//! Evaluation keeps nanoseconds, as cel-spec does; the wire keeps milliseconds and refuses anything
//! finer, never rounding it.

use jiff::civil::Date;
use jiff::civil::DateTime;
use jiff::tz::Offset;

const NANOS: i128 = 1_000_000_000;
const MILLI: i128 = 1_000_000;

/// The first instant cel-spec allows: 0001-01-01T00:00:00Z, in seconds.
const MIN_SECONDS: i128 = -62_135_596_800;
/// The last whole second cel-spec allows: 9999-12-31T23:59:59Z.
const MAX_SECONDS: i128 = 253_402_300_799;
/// The longest span cel-spec allows, in seconds.
const MAX_SPAN_SECONDS: i128 = 315_576_000_000;

/// Whether `nanos` since the epoch is a timestamp cel-spec allows.
#[must_use]
pub fn instant_in_range(nanos: i128) -> bool {
    (MIN_SECONDS * NANOS..(MAX_SECONDS + 1) * NANOS).contains(&nanos)
}

/// Whether `nanos` is a duration cel-spec allows.
#[must_use]
pub fn span_in_range(nanos: i128) -> bool {
    nanos.abs() < (MAX_SPAN_SECONDS + 1) * NANOS
}

/// Why a time value cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// A part below the millisecond (`expr/eval-precision`).
    Precision,
    /// Outside cel-spec's range (`expr/eval-range`).
    Range,
}

/// Days since 1970-01-01 of a proleptic Gregorian date (H. Hinnant's `days_from_civil`). Computed
/// directly: `jiff::Timestamp` stops short of 9999-12-31 to leave room for offsets.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day count since 1970-01-01 (H. Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn civil(nanos: i128, offset: Offset) -> Option<DateTime> {
    let local = nanos + i128::from(offset.seconds()) * NANOS;
    let seconds = i64::try_from(local.div_euclid(NANOS)).ok()?;
    let sub = i32::try_from(local.rem_euclid(NANOS)).ok()?;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    let date = Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()?;
    let time = jiff::civil::Time::new(
        i8::try_from(of_day / 3600).ok()?,
        i8::try_from(of_day % 3600 / 60).ok()?,
        i8::try_from(of_day % 60).ok()?,
        sub,
    )
    .ok()?;
    Some(date.to_datetime(time))
}

/// The wire form of an instant: `YYYY-MM-DDThh:mm:ssZ` or `…ss.fffZ` (FS-EXPR-10).
///
/// # Errors
///
/// [`WriteError`] for an instant finer than a millisecond or outside the range.
pub fn write_instant(nanos: i128) -> Result<String, WriteError> {
    if !instant_in_range(nanos) {
        return Err(WriteError::Range);
    }
    if nanos.rem_euclid(MILLI) != 0 {
        return Err(WriteError::Precision);
    }
    let z = civil(nanos, Offset::UTC).ok_or(WriteError::Range)?;
    let millis = nanos.rem_euclid(NANOS) / MILLI;
    let whole = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        z.year(),
        z.month(),
        z.day(),
        z.hour(),
        z.minute(),
        z.second()
    );
    Ok(if millis == 0 {
        format!("{whole}Z")
    } else {
        format!("{whole}.{millis:03}Z")
    })
}

/// The wire form of a duration: seconds with `s`, to the millisecond (FS-EXPR-11).
///
/// # Errors
///
/// [`WriteError`] for a span finer than a millisecond or outside the range.
pub fn write_span(nanos: i128) -> Result<String, WriteError> {
    if !span_in_range(nanos) {
        return Err(WriteError::Range);
    }
    if nanos % MILLI != 0 {
        return Err(WriteError::Precision);
    }
    let sign = if nanos < 0 { "-" } else { "" };
    let millis = nanos.abs() / MILLI;
    let (whole, frac) = (millis / 1000, millis % 1000);
    if frac == 0 {
        return Ok(format!("{sign}{whole}s"));
    }
    let digits = format!("{frac:03}");
    Ok(format!("{sign}{whole}.{}s", digits.trim_end_matches('0')))
}

fn digits(text: &str) -> Option<i128> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Reads the wire form of an instant; only the two forms of FS-EXPR-10.
#[must_use]
pub fn read_instant(text: &str) -> Option<i128> {
    let body = text.strip_suffix('Z')?;
    let (whole, millis) = match body.split_once('.') {
        Some((w, f)) if f.len() == 3 => (w, digits(f)?),
        Some(_) => return None,
        None => (body, 0),
    };
    let nanos = rfc3339_fields(whole, Offset::UTC)?;
    let nanos = nanos + millis * MILLI;
    instant_in_range(nanos).then_some(nanos)
}

/// Reads the wire form of a duration (FS-EXPR-11).
#[must_use]
pub fn read_span(text: &str) -> Option<i128> {
    let body = text.strip_suffix('s')?;
    let (negative, body) = body.strip_prefix('-').map_or((false, body), |b| (true, b));
    let (whole, frac) = body
        .split_once('.')
        .map_or((body, None), |(w, f)| (w, Some(f)));
    if whole.len() > 1 && whole.starts_with('0') {
        return None;
    }
    let mut millis = digits(whole)? * 1000;
    if let Some(f) = frac {
        if f.is_empty() || f.len() > 3 || f.ends_with('0') {
            return None;
        }
        millis += digits(f)? * 10_i128.pow(u32::try_from(3 - f.len()).ok()?);
    }
    if negative && millis == 0 {
        return None;
    }
    let nanos = if negative { -millis } else { millis } * MILLI;
    span_in_range(nanos).then_some(nanos)
}

/// `YYYY-MM-DDThh:mm:ss` at `offset`, in nanoseconds since the epoch.
fn rfc3339_fields(text: &str, offset: Offset) -> Option<i128> {
    let b = text.as_bytes();
    if b.len() != 19
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i16> {
        text.get(r)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))?
            .parse()
            .ok()
    };
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, minute, second) = (num(11..13)?, num(14..16)?, num(17..19)?);
    // Validates the date (month lengths, leap years) and the time of day.
    Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()?;
    jiff::civil::Time::new(
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        0,
    )
    .ok()?;
    let days = days_from_civil(i64::from(year), i64::from(month), i64::from(day));
    let seconds = i128::from(days) * 86_400
        + i128::from(hour) * 3600
        + i128::from(minute) * 60
        + i128::from(second)
        - i128::from(offset.seconds());
    Some(seconds * NANOS)
}

/// `timestamp(string)`: RFC 3339 with any offset, any fraction down to the nanosecond (FS-EXPR-21).
#[must_use]
pub fn parse_rfc3339(text: &str) -> Option<i128> {
    if text.len() < 20 {
        return None;
    }
    let (fields, rest) = text.split_at(19);
    let (frac, zone) = match rest.strip_prefix('.') {
        Some(r) => {
            let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            if end == 0 || end > 9 {
                return None;
            }
            let f = &r[..end];
            (
                digits(f)? * 10_i128.pow(u32::try_from(9 - f.len()).ok()?),
                &r[end..],
            )
        }
        None => (0, rest),
    };
    let offset = match zone {
        "Z" | "z" => Offset::UTC,
        z => fixed_offset(z)?,
    };
    let nanos = rfc3339_fields(fields, offset)? + frac;
    instant_in_range(nanos).then_some(nanos)
}

/// A fixed offset `+HH:MM` or `-HH:MM`.
#[must_use]
pub fn fixed_offset(zone: &str) -> Option<Offset> {
    let b = zone.as_bytes();
    if b.len() != 6 || b[3] != b':' {
        return None;
    }
    let sign = match b[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let hours: i32 = zone.get(1..3)?.parse().ok()?;
    let minutes: i32 = zone.get(4..6)?.parse().ok()?;
    if hours > 23
        || minutes > 59
        || !zone[1..3]
            .bytes()
            .chain(zone[4..6].bytes())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok()
}

/// `duration(string)`: cel-spec's units, e.g. `1h30m`, `90s`, `250ms`, `-1.5h` (FS-EXPR-21).
#[must_use]
pub fn parse_units(text: &str) -> Option<i128> {
    let (negative, mut rest) = match text.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if rest == "0" {
        return Some(0);
    }
    if rest.is_empty() {
        return None;
    }
    let mut total: i128 = 0;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let (number, tail) = rest.split_at(end);
        let unit_end = tail
            .find(|c: char| c.is_ascii_digit() || c == '.')
            .unwrap_or(tail.len());
        let (unit, tail) = tail.split_at(unit_end);
        let scale: i128 = match unit {
            "ns" => 1,
            "us" | "µs" => 1_000,
            "ms" => MILLI,
            "s" => NANOS,
            "m" => 60 * NANOS,
            "h" => 3600 * NANOS,
            _ => return None,
        };
        let (whole, frac) = number.split_once('.').map_or((number, ""), |(w, f)| (w, f));
        if whole.is_empty() && frac.is_empty() {
            return None;
        }
        let whole = if whole.is_empty() { 0 } else { digits(whole)? };
        let mut part = whole.checked_mul(scale)?;
        if !frac.is_empty() {
            let f = digits(frac)?;
            let power = 10_i128.checked_pow(u32::try_from(frac.len()).ok()?)?;
            part = part.checked_add(f.checked_mul(scale)? / power)?;
        }
        total = total.checked_add(part)?;
        rest = tail;
    }
    let nanos = if negative { -total } else { total };
    span_in_range(nanos).then_some(nanos)
}

/// A calendar field of an instant seen at a zone (FS-EXPR-25), with cel-spec's numbering: months,
/// days of the month and days of the year count from 0; `getDate` from 1; days of the week from Sunday
/// = 0.
#[must_use]
pub fn calendar(nanos: i128, zone: &str, getter: &str) -> Option<i64> {
    let offset = if zone == "UTC" {
        Offset::UTC
    } else {
        fixed_offset(zone)?
    };
    let z = civil(nanos, offset)?;
    Some(match getter {
        "getFullYear" => i64::from(z.year()),
        "getMonth" => i64::from(z.month()) - 1,
        "getDate" => i64::from(z.day()),
        "getDayOfMonth" => i64::from(z.day()) - 1,
        "getDayOfWeek" => i64::from(z.weekday().to_sunday_zero_offset()),
        "getDayOfYear" => i64::from(z.day_of_year()) - 1,
        "getHours" => i64::from(z.hour()),
        "getMinutes" => i64::from(z.minute()),
        "getSeconds" => i64::from(z.second()),
        "getMilliseconds" => i64::from(z.millisecond()),
        _ => return None,
    })
}

/// A getter of a duration, as cel-spec defines it: `getHours`, `getMinutes` and `getSeconds` give the
/// whole span in that unit, truncated; `getMilliseconds` gives the milliseconds of its last second.
#[must_use]
pub fn span_part(nanos: i128, getter: &str) -> Option<i64> {
    let value = match getter {
        "getHours" => nanos / (3600 * NANOS),
        "getMinutes" => nanos / (60 * NANOS),
        "getSeconds" => nanos / NANOS,
        "getMilliseconds" => nanos % NANOS / MILLI,
        _ => return None,
    };
    i64::try_from(value).ok()
}

/// Whole seconds since the epoch, rounded down: `int(timestamp)`.
#[must_use]
pub fn unix_seconds(nanos: i128) -> i64 {
    // The range of an instant keeps this within i64.
    i64::try_from(nanos.div_euclid(NANOS)).unwrap_or(i64::MAX)
}
