//! The engine's clock (S0-15, 0174): real time, unless a test run set it with `--now <ISO>` or `SHERPA_NOW`; it then stands
//! at that instant for the whole process (0195).

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static FIXED: Mutex<Option<i64>> = Mutex::new(None);

/// Milliseconds since the epoch, as `Date.now()`.
pub fn now_ms() -> i64 {
    if let Some(at) = *FIXED.lock().unwrap() {
        return at;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn shifted() -> bool {
    FIXED.lock().unwrap().is_some()
}

pub fn reset() {
    *FIXED.lock().unwrap() = None;
}

/// Sets the clock at `iso`. The date and time forms of ECMAScript's `Date.parse` are read; its legacy forms
/// (`Dec 15 2026`) are not (0200).
pub fn set(iso: &str) -> Result<(), String> {
    match parse_iso(iso) {
        Some(at) => {
            *FIXED.lock().unwrap() = Some(at);
            Ok(())
        }
        None => Err(format!(
            "--now takes an ISO date or time, such as 2026-12-15 or 2026-12-15T10:00:00Z, not \"{iso}\""
        )),
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn local_offset_ms(utc_ms: i64) -> i64 {
    // The machine's offset at that instant, as JavaScript applies it to a date-time with no zone: `date -r <seconds> +%z`.
    let out = std::process::Command::new("date")
        .args(["-r", &utc_ms.div_euclid(1000).to_string(), "+%z"])
        .output();
    let text = out
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let b = text.as_bytes();
    if b.len() != 5 {
        return 0;
    }
    let digits: i64 = text[1..].parse().unwrap_or(0);
    let minutes = digits / 100 * 60 + digits % 100;
    if b[0] == b'-' {
        -minutes * 60_000
    } else {
        minutes * 60_000
    }
}

/// ECMAScript's date-time string format (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`, with `THH:mm`, `:ss`, `.sss` and `Z` or `±HH:mm`;
/// `±YYYYYY` years). A date alone is UTC; a date-time with no zone is local time.
pub fn parse_iso(s: &str) -> Option<i64> {
    parse_iso_with(s, local_offset_ms)
}

/// `parse_iso` with the machine's offset given, for tests.
pub fn parse_iso_with(s: &str, local_offset_ms: impl Fn(i64) -> i64) -> Option<i64> {
    let b = s.as_bytes();
    let mut i = 0;
    let num = |i: &mut usize, n: usize| -> Option<i64> {
        let part = b.get(*i..*i + n)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        *i += n;
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    let year = if b.first() == Some(&b'+') || b.first() == Some(&b'-') {
        let neg = b[0] == b'-';
        i = 1;
        let y = num(&mut i, 6)?;
        if neg && y == 0 {
            return None;
        }
        if neg { -y } else { y }
    } else {
        num(&mut i, 4)?
    };
    let (mut month, mut day) = (1, 1);
    if b.get(i) == Some(&b'-') {
        i += 1;
        month = num(&mut i, 2)?;
        if b.get(i) == Some(&b'-') {
            i += 1;
            day = num(&mut i, 2)?;
        }
    }
    // V8 reads any day up to 31 and lets it run into the next month (`2026-02-30` is 2 March).
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut h, mut mi, mut sec, mut ms) = (0, 0, 0, 0);
    let mut zone: Option<i64> = None;
    let has_time = b.get(i) == Some(&b'T') || b.get(i) == Some(&b't');
    if has_time {
        i += 1;
        h = num(&mut i, 2)?;
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        mi = num(&mut i, 2)?;
        if b.get(i) == Some(&b':') {
            i += 1;
            sec = num(&mut i, 2)?;
            if b.get(i) == Some(&b'.') {
                i += 1;
                let start = i;
                while b.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let digits = &s[start..i];
                let first3: String = digits.chars().chain("000".chars()).take(3).collect();
                ms = first3.parse().ok()?;
            }
        }
        match b.get(i) {
            Some(b'Z') | Some(b'z') => {
                zone = Some(0);
                i += 1;
            }
            Some(&c) if c == b'+' || c == b'-' => {
                i += 1;
                let zh = num(&mut i, 2)?;
                if b.get(i) != Some(&b':') {
                    return None;
                }
                i += 1;
                let zm = num(&mut i, 2)?;
                if zh > 23 || zm > 59 {
                    return None;
                }
                let off = (zh * 60 + zm) * 60_000;
                zone = Some(if c == b'+' { off } else { -off });
            }
            _ => {}
        }
        if h > 24 || mi > 59 || sec > 59 || (h == 24 && (mi > 0 || sec > 0 || ms > 0)) {
            return None;
        }
    } else {
        zone = Some(0);
    }
    if i != b.len() {
        return None;
    }
    let local =
        days_from_civil(year, month, day) * 86_400_000 + ((h * 60 + mi) * 60 + sec) * 1000 + ms;
    let utc = match zone {
        Some(off) => local - off,
        None => local - local_offset_ms(local - local_offset_ms(local)),
    };
    if utc.abs() > 8_640_000_000_000_000 {
        return None;
    }
    Some(utc)
}

/// `Date.prototype.toISOString`.
pub fn to_iso(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let (h, mi, s, milli) = (
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000,
    );
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:06}", -y)
    } else {
        format!("+{y:06}")
    };
    format!("{year}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{milli:03}Z")
}

/// Why a shifted clock (or another test facility) is refused on this run, or nothing: only with `SHERPA_RECORDING`, and never
/// on the engine's own sample.
pub fn refusal(root: &str, engine_root: &str) -> Option<String> {
    if std::env::var("SHERPA_RECORDING")
        .map(|v| v.is_empty())
        .unwrap_or(true)
    {
        return Some("--now is a test facility: it is accepted only with SHERPA_RECORDING set (the models answered from a recording)".into());
    }
    let sample = std::path::Path::new(engine_root)
        .join("examples")
        .join("notes");
    let root = std::path::Path::new(root);
    if root.exists()
        && sample.exists()
        && std::fs::canonicalize(root).ok() == std::fs::canonicalize(&sample).ok()
    {
        return Some("--now is refused on the engine's own sample: run it on a copy".into());
    }
    None
}
