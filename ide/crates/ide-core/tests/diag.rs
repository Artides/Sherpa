//! A panic leaves a crash report in the IDE's folder, beside the launch's log, and the next launch announces it once
//! (plan I9). The panic runs in a child process: this test binary run again, as the IDE would crash.

use std::process::Command;

const CHILD: &str = "SHERPA_IDE_DIAG_CHILD";

#[test]
fn panic_child() {
    let Some(folder) = std::env::var_os(CHILD) else { return };
    ide_core::diag::init(std::path::Path::new(&folder), "9.9.9").expect("log");
    ide_core::diag::log("before the panic");
    panic!("the planted failure");
}

#[test]
fn a_panic_writes_a_crash_report_and_is_announced_once() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "panic_child", "--nocapture", "--test-threads=1"])
        .env(CHILD, dir.path())
        .output()
        .unwrap();
    assert!(!out.status.success(), "the child panicked");

    let logs: Vec<_> = std::fs::read_dir(dir.path().join("logs")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(logs.len(), 1);
    let log = std::fs::read_to_string(&logs[0]).unwrap();
    assert!(log.contains("Sherpa IDE 9.9.9"), "{log}");
    assert!(log.contains("before the panic"), "{log}");
    assert!(log.contains("crash: the planted failure"), "{log}");

    let crashes = ide_core::diag::unseen_crashes(dir.path());
    assert_eq!(crashes.len(), 1);
    let report = std::fs::read_to_string(&crashes[0]).unwrap();
    assert!(report.starts_with("Sherpa IDE 9.9.9 stopped unexpectedly."), "{report}");
    assert!(report.contains("Message: the planted failure"), "{report}");
    assert!(report.contains("diag.rs:"), "where: {report}");
    assert!(report.contains(&logs[0].display().to_string()), "names the log: {report}");
    assert!(ide_core::diag::unseen_crashes(dir.path()).is_empty(), "announced once");
}
