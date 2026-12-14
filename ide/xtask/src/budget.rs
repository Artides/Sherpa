//! `cargo xtask budget [runs]` (plan 8.1, measured in I9): launches the packaged app on copies of the sample and checks
//! the lightweight budget. A miss is a stop: the task fails.
//!
//! - binary at most 40 MB;
//! - start to an interactive window at most 1 s without the engine (its command set to a program that does not exist);
//! - start to the tree showing the engine's state of the sample at most 3 s (the drift marks follow, reported beside it);
//! - idle memory of the IDE at most 200 MB with the sample open, and idle CPU near zero (at most 1 %), measured after the
//!   window settles. The engine (a Node process) is measured and reported beside it, not counted in the IDE's budget.
//!
//! The times are the IDE's own: it logs `timing window drawn` at its first frame and `timing tree drawn` at the first
//! frame whose tree shows the engine's state (`ide_core::diag`). The OS's file cache cannot be emptied without
//! administrator rights, so "cold" here is the first launch after the build; later runs are warm.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use sherpa_testkit::Sample;

const BINARY_MB: f64 = 40.0;
const WINDOW_MS: u128 = 1000;
const TREE_MS: u128 = 3000;
const IDLE_MB: f64 = 200.0;
const IDLE_CPU: f64 = 1.0;
const SETTLE: Duration = Duration::from_secs(10);
const SAMPLE_FOR: Duration = Duration::from_secs(20);

struct Run {
    no_engine_window: u128,
    window: u128,
    tree: u128,
    drift: u128,
    reopen_tree: u128,
    ide_mb: f64,
    ide_cpu: f64,
    engine_mb: f64,
    engine_cpu: f64,
    found_by: String,
    orphans: usize,
}

pub fn budget(ide: &Path, runs: usize) -> Result<(), String> {
    let app = crate::package::out_dir(ide).join(crate::package::APP);
    let binary = app.join("Contents/MacOS/sherpa-ide");
    if !binary.is_file() {
        return Err(format!("{} is missing: run cargo xtask package first", binary.display()));
    }
    let binary_mb = binary.metadata().map_err(|e| e.to_string())?.len() as f64 / 1_048_576.0;
    let mut results = Vec::new();
    for i in 0..runs.max(1) {
        let run = one(&binary)?;
        println!(
            "run {}: window without engine {} ms; window {} ms, tree {} ms, drift marks {} ms, tree on reopening {} ms; idle IDE {:.0} MB {:.2} % CPU; engine {:.0} MB {:.2} % CPU ({}); left running after quit: {}",
            i + 1,
            run.no_engine_window,
            run.window,
            run.tree,
            run.drift,
            run.reopen_tree,
            run.ide_mb,
            run.ide_cpu,
            run.engine_mb,
            run.engine_cpu,
            run.found_by,
            run.orphans
        );
        results.push(run);
    }
    let max_u = |f: fn(&Run) -> u128| results.iter().map(f).max().unwrap_or(0);
    let max_f = |f: fn(&Run) -> f64| results.iter().map(f).fold(0.0, f64::max);
    let checks = [
        ("binary", format!("{binary_mb:.1} MB"), format!("{BINARY_MB} MB"), binary_mb <= BINARY_MB),
        (
            "window without the engine (worst run)",
            format!("{} ms", max_u(|r| r.no_engine_window)),
            format!("{WINDOW_MS} ms"),
            max_u(|r| r.no_engine_window) <= WINDOW_MS,
        ),
        (
            "tree with the sample, first open (worst run)",
            format!("{} ms", max_u(|r| r.tree)),
            format!("{TREE_MS} ms"),
            max_u(|r| r.tree) <= TREE_MS,
        ),
        (
            "tree with the sample, reopened (worst run)",
            format!("{} ms", max_u(|r| r.reopen_tree)),
            format!("{TREE_MS} ms"),
            max_u(|r| r.reopen_tree) <= TREE_MS,
        ),
        (
            "idle memory of the IDE (worst run)",
            format!("{:.0} MB", max_f(|r| r.ide_mb)),
            format!("{IDLE_MB} MB"),
            max_f(|r| r.ide_mb) <= IDLE_MB,
        ),
        (
            "idle CPU of the IDE (worst run)",
            format!("{:.2} %", max_f(|r| r.ide_cpu)),
            format!("{IDLE_CPU} %"),
            max_f(|r| r.ide_cpu) <= IDLE_CPU,
        ),
        (
            "processes left after quit",
            format!("{}", results.iter().map(|r| r.orphans).sum::<usize>()),
            "0".into(),
            results.iter().all(|r| r.orphans == 0),
        ),
    ];
    println!("\n| Budget | Measured | Limit | |\n| --- | --- | --- | --- |");
    for (what, got, limit, ok) in &checks {
        println!("| {what} | {got} | {limit} | {} |", if *ok { "ok" } else { "MISSED" });
    }
    let report = json!({
        "binaryMb": binary_mb,
        "runs": results.iter().map(|r| json!({
            "noEngineWindowMs": r.no_engine_window as u64, "windowMs": r.window as u64, "treeMs": r.tree as u64, "driftMs": r.drift as u64, "reopenTreeMs": r.reopen_tree as u64,
            "ideMb": r.ide_mb, "ideCpu": r.ide_cpu, "engineMb": r.engine_mb, "engineCpu": r.engine_cpu,
            "engineFoundBy": r.found_by, "orphans": r.orphans,
        })).collect::<Vec<_>>(),
    });
    let file = crate::package::out_dir(ide).join("budget.json");
    std::fs::write(&file, serde_json::to_string_pretty(&report).unwrap_or_default()).map_err(|e| e.to_string())?;
    println!("\n{}", file.display());
    if checks.iter().all(|c| c.3) { Ok(()) } else { Err("a budget of plan 8.1 was missed: stop".into()) }
}

fn one(binary: &Path) -> Result<Run, String> {
    // Without the engine: a command that does not exist, so the window is all there is.
    let sample = Sample::copy().map_err(|e| e.to_string())?;
    let home = tempfile::tempdir().map_err(|e| e.to_string())?;
    std::fs::write(home.path().join("settings.json"), r#"{"engineCommand": ["/nonexistent/sherpa-engine"]}"#).map_err(|e| e.to_string())?;
    let mut child = launch(binary, &sample, home.path())?;
    let no_engine_window = wait_for(home.path(), "window drawn", &mut child);
    stop(&mut child);
    let no_engine_window = no_engine_window?;

    // With the engine: the tree, then the idle numbers.
    let sample = Sample::copy().map_err(|e| e.to_string())?;
    let home = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut child = launch(binary, &sample, home.path())?;
    let measured = (|| {
        let tree = wait_for(home.path(), "tree drawn", &mut child)?;
        let log = read_log(home.path());
        let window = ide_core::diag::timing_in(&log, "window drawn").unwrap_or(0);
        let drift = wait_for(home.path(), "drift read", &mut child).unwrap_or(0);
        let found_by = log
            .lines()
            .find_map(|l| l.split_once("found by ").map(|(_, rest)| rest.split(':').next().unwrap_or("").to_string()))
            .unwrap_or_else(|| "unknown".into());
        std::thread::sleep(SETTLE);
        let pid = child.id();
        let engine = descendants(pid);
        let (ide_t0, engine_t0) = (cpu_seconds(&[pid]), cpu_seconds(&engine));
        std::thread::sleep(SAMPLE_FOR);
        let (ide_t1, engine_t1) = (cpu_seconds(&[pid]), cpu_seconds(&engine));
        let secs = SAMPLE_FOR.as_secs_f64();
        Ok::<_, String>(Run {
            no_engine_window,
            window,
            tree,
            drift,
            reopen_tree: 0,
            ide_mb: rss_mb(&[pid]),
            ide_cpu: (ide_t1 - ide_t0) / secs * 100.0,
            engine_mb: rss_mb(&engine),
            engine_cpu: (engine_t1 - engine_t0) / secs * 100.0,
            found_by,
            orphans: 0,
        })
    })();
    let engine = descendants(child.id());
    stop(&mut child);
    std::thread::sleep(Duration::from_secs(2));
    let orphans: Vec<u32> = engine.into_iter().filter(|p| alive(*p)).collect();
    for p in &orphans {
        // Started by this run: stopped by it, and counted as a miss.
        let _ = Command::new("kill").arg(p.to_string()).status();
    }
    let measured = measured.map(|r| Run { orphans: orphans.len(), ..r })?;

    // The same project opened again, as people mostly do: the engine has seen it, the system's file cache is warm.
    let home = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut child = launch(binary, &sample, home.path())?;
    let reopen_tree = wait_for(home.path(), "tree drawn", &mut child);
    stop(&mut child);
    Ok(Run { reopen_tree: reopen_tree?, ..measured })
}

fn launch(binary: &Path, sample: &Sample, home: &Path) -> Result<Child, String> {
    let mut command = Command::new(binary);
    command
        .arg(sample.root())
        .env("SHERPA_IDE_HOME", home)
        .env_remove("TERM")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in sample.env() {
        command.env(k, v);
    }
    command.spawn().map_err(|e| format!("{}: {e}", binary.display()))
}

fn read_log(home: &Path) -> String {
    std::fs::read_dir(home.join("logs"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

fn wait_for(home: &Path, what: &str, child: &mut Child) -> Result<u128, String> {
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        if let Some(ms) = ide_core::diag::timing_in(&read_log(home), what) {
            return Ok(ms);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("the IDE exited ({status}) before {what}:\n{}", read_log(home)));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("no `{what}` within 30 s:\n{}", read_log(home)))
}

/// Quits the IDE as the system does at log-out (SIGTERM), then waits for it.
fn stop(child: &mut Child) {
    let _ = Command::new("kill").arg(child.id().to_string()).status();
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn descendants(pid: u32) -> Vec<u32> {
    let out = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let children: Vec<u32> = out.split_whitespace().filter_map(|p| p.parse().ok()).collect();
    let mut all = children.clone();
    for c in children {
        all.extend(descendants(c));
    }
    all
}

fn alive(pid: u32) -> bool {
    Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn ps(pids: &[u32], field: &str) -> Vec<String> {
    if pids.is_empty() {
        return Vec::new();
    }
    let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    Command::new("ps")
        .args(["-o", &format!("{field}="), "-p", &list])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn rss_mb(pids: &[u32]) -> f64 {
    ps(pids, "rss").iter().filter_map(|k| k.parse::<f64>().ok()).sum::<f64>() / 1024.0
}

/// CPU time used so far, in seconds, of the processes together (`ps -o time`: `[[hh:]mm:]ss.cc`).
fn cpu_seconds(pids: &[u32]) -> f64 {
    ps(pids, "time").iter().map(|t| parse_time(t)).sum()
}

fn parse_time(text: &str) -> f64 {
    text.split(':').fold(0.0, |acc, part| acc * 60.0 + part.trim().parse::<f64>().unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn cpu_times_parse() {
        assert_eq!(super::parse_time("0:01.50"), 1.5);
        assert_eq!(super::parse_time("1:02:03.00"), 3723.0);
    }
}
