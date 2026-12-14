//! Logs and crash reports in the IDE's own folder (plan I9), never in a project:
//!
//! - `logs/<time>-<pid>.log`, one per launch, the newest [`KEEP_LOGS`] kept: the launch, the engine's connection and its
//!   exits (with the tail of its error output), calls that failed, and the start-up timings the budget of plan 8.1 reads.
//! - `crashes/<time>-<pid>.txt` when the IDE panics: where, the message, the backtrace, and the log of that launch. The
//!   next launch says that it happened and where the report is.
//!
//! No line carries a key, a signature or a file's contents: paths, method names, messages and timings only.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Logs of earlier launches kept beside the current one.
pub const KEEP_LOGS: usize = 10;

/// What a start-up timing line starts with: `timing <what> <ms>`.
pub const TIMING: &str = "timing";

struct Log {
    file: Mutex<std::fs::File>,
    path: PathBuf,
}

static START: OnceLock<Instant> = OnceLock::new();
static LOG: OnceLock<Log> = OnceLock::new();

/// When the process started, as near as the IDE can tell: the first call to this module.
pub fn started() -> Instant {
    *START.get_or_init(Instant::now)
}

/// Opens this launch's log in `folder/logs`, prunes the old ones and installs the crash handler. Returns the log's path, or
/// `None` when the folder cannot be written (the IDE then runs without a log; nothing else changes).
pub fn init(folder: &Path, version: &str) -> Option<PathBuf> {
    started();
    let logs = folder.join("logs");
    std::fs::create_dir_all(&logs).ok()?;
    prune(&logs, KEEP_LOGS.saturating_sub(1));
    let name = format!("{}-{}", stamp(SystemTime::now()), std::process::id());
    let path = logs.join(format!("{name}.log"));
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok()?;
    let _ = LOG.set(Log { file: Mutex::new(file), path: path.clone() });
    log(format!("Sherpa IDE {version} on {} {}, pid {}", std::env::consts::OS, std::env::consts::ARCH, std::process::id()));
    install_crash_handler(folder.join("crashes"), version.to_string(), name);
    Some(path)
}

/// This launch's log, once [`init`] ran.
pub fn log_path() -> Option<PathBuf> {
    LOG.get().map(|l| l.path.clone())
}

/// Appends one line: milliseconds since start, then the message. Does nothing before [`init`].
pub fn log(message: impl AsRef<str>) {
    let Some(log) = LOG.get() else { return };
    let ms = started().elapsed().as_millis();
    let line = message.as_ref().replace('\n', " | ");
    if let Ok(mut file) = log.file.lock() {
        let _ = writeln!(file, "{ms:>7} {line}");
    }
}

/// Logs a start-up timing (`timing <what> <ms>`) and returns the milliseconds since start.
pub fn mark(what: &str) -> u128 {
    let ms = started().elapsed().as_millis();
    log(format!("{TIMING} {what} {ms}"));
    ms
}

/// The milliseconds of `what` in a log's text, as [`mark`] wrote them: what the budget check reads.
pub fn timing_in(text: &str, what: &str) -> Option<u128> {
    let prefix = format!("{TIMING} {what} ");
    text.lines().find_map(|l| l.trim_start().split_once(' ').and_then(|(_, rest)| rest.strip_prefix(&prefix))?.trim().parse().ok())
}

/// Crash reports written since the last time this was asked, oldest first. Remembers the moment it was asked in
/// `crashes/.seen`, so each report is announced once.
pub fn unseen_crashes(folder: &Path) -> Vec<PathBuf> {
    let crashes = folder.join("crashes");
    let marker = crashes.join(".seen");
    let seen = marker.metadata().and_then(|m| m.modified()).ok();
    let mut found: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&crashes)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(at, _)| seen.is_none_or(|seen| *at > seen))
        .collect();
    found.sort();
    if !found.is_empty() {
        let _ = std::fs::write(&marker, b"");
    }
    found.into_iter().map(|(_, p)| p).collect()
}

/// The text of a crash report.
pub fn crash_report(version: &str, thread: &str, location: &str, message: &str, backtrace: &str, log: Option<&Path>) -> String {
    let log = log.map(|p| p.display().to_string()).unwrap_or_else(|| "none".into());
    format!(
        "Sherpa IDE {version} stopped unexpectedly.\n\nTime: {}\nSystem: {} {}\nThread: {thread}\nWhere: {location}\nMessage: {message}\nLog of this launch: {log}\n\nBacktrace:\n{backtrace}\n",
        stamp(SystemTime::now()),
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

fn install_crash_handler(folder: PathBuf, version: String, name: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into());
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_else(|| "unknown".into());
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let report = crash_report(&version, &thread, &location, &message, &backtrace, log_path().as_deref());
        let path = folder.join(format!("{name}.txt"));
        if std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&path, report)).is_ok() {
            log(format!("crash: {message} at {location}; report {}", path.display()));
        }
        previous(info);
    }));
}

/// Keeps the newest `keep` logs of the folder.
fn prune(logs: &Path, keep: usize) {
    let mut found: Vec<PathBuf> = std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log"))
        .collect();
    // Names start with a UTC time, so their order is the order of the launches.
    found.sort();
    let extra = found.len().saturating_sub(keep);
    for old in found.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
}

/// A UTC time as `20261214T093000Z`: sortable, and a valid file name everywhere.
pub fn stamp(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Year, month, day of a count of days since 1970-01-01 (H. Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn stamps_are_utc_and_sortable() {
        assert_eq!(stamp(UNIX_EPOCH), "19700101T000000Z");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(1_765_704_600)), "20251214T093000Z");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "20000229T000000Z");
    }

    #[test]
    fn timings_are_read_back() {
        let text = "      3 Sherpa IDE 0.1.0\n    412 timing window drawn 412\n   1900 timing tree drawn 1900\n";
        assert_eq!(timing_in(text, "window drawn"), Some(412));
        assert_eq!(timing_in(text, "tree drawn"), Some(1900));
        assert_eq!(timing_in(text, "tree"), None);
    }

    #[test]
    fn old_logs_are_pruned_and_crashes_announced_once() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        for i in 0..12 {
            std::fs::write(logs.join(format!("2026121{}T0000{i:02}Z-1.log", i / 10)), "").unwrap();
        }
        prune(&logs, 9);
        let mut left: Vec<_> = std::fs::read_dir(&logs).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left.len(), 9);
        assert_eq!(left[0], "20261210T000003Z-1.log");

        let crashes = dir.path().join("crashes");
        std::fs::create_dir_all(&crashes).unwrap();
        assert!(unseen_crashes(dir.path()).is_empty());
        std::fs::write(crashes.join("20261214T000000Z-1.txt"), "report").unwrap();
        assert_eq!(unseen_crashes(dir.path()).len(), 1);
        assert!(unseen_crashes(dir.path()).is_empty(), "announced once");
    }
}
