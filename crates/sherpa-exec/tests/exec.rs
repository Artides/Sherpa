//! The runner's promises: no shell, output in the order it came, a timeout that stops what the program started, a cancel, a
//! program that cannot start worded by the engine, and recorded answers. One test, so that the process's variables are not
//! shared between threads.

use sherpa_exec::{ExecCall, exec, exec_stoppable, reset, scripted_answer, set_root};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn call(program: &str, args: &[&str], cwd: &str, timeout_ms: u64) -> ExecCall {
    ExecCall {
        program: program.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: cwd.into(),
        timeout_ms,
        env: None,
    }
}

#[test]
fn the_runner() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_str().unwrap();

    // No shell: `$HOME` stays a word; the variables given are added.
    let mut c = call("/bin/echo", &["$HOME", "a b"], cwd, 10_000);
    c.env = Some([("X".to_string(), "y".to_string())].into());
    let out = exec(&c);
    assert_eq!(
        (out.code, out.output.as_str(), out.timed_out),
        (Some(0), "$HOME a b\n", false)
    );
    let out = exec(&ExecCall {
        env: Some([("SHERPA_X".to_string(), "given".to_string())].into()),
        ..call(
            "/bin/sh",
            &["-c", "echo $SHERPA_X; echo err >&2; exit 3"],
            cwd,
            10_000,
        )
    });
    assert_eq!((out.code, out.output.as_str()), (Some(3), "given\nerr\n"));

    // A program that cannot start.
    let out = exec(&call("no-such-program-sherpa", &[], cwd, 10_000));
    assert_eq!(
        (out.code, out.output.as_str()),
        (None, "no-such-program-sherpa could not start (not found)")
    );

    // A timeout kills the program's whole group: the grandchild does not write after it.
    let marker = dir.path().join("late");
    let script = format!("(sleep 1; touch {}) & sleep 30", marker.display());
    let started = Instant::now();
    let out = exec(&call("/bin/sh", &["-c", &script], cwd, 300));
    assert!(out.timed_out && out.code.is_none() && started.elapsed() < Duration::from_secs(10));
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!marker.exists(), "the group was stopped");

    // A cancel stops it, with the engine's text.
    let cancel = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            cancel.store(true, Ordering::SeqCst);
        });
        let got = exec_stoppable(&call("/bin/sleep", &["30"], cwd, 60_000), &cancel);
        assert_eq!(got.unwrap_err().0, "cancelled while /bin/sleep ran");
    });
    assert_eq!(
        exec_stoppable(&call("/bin/sleep", &["30"], cwd, 60_000), &cancel)
            .unwrap_err()
            .0,
        "cancelled before /bin/sleep ran"
    );

    // Recorded answers: in order, the last one again, files written under the root, none for an unknown call.
    reset();
    set_root(cwd);
    let tools = dir.path().join("tools.yaml");
    std::fs::write(
        &tools,
        "answers:\n  - program: xcodebuild\n    args: [build]\n    exit: 0\n    output: \"first in {root}\"\n    files:\n      out/log.txt: \"built\"\n  - program: xcodebuild\n    args: [build]\n    exit: 65\n  - program: gradle\n    argsMatch: \"^assemble\"\n    cwd: android\n    exit: 0\n",
    )
    .unwrap();
    let build = call("xcodebuild", &["build"], cwd, 1000);
    let first = scripted_answer(&tools, &build).unwrap();
    assert_eq!(
        (first.code, first.output),
        (Some(0), format!("first in {cwd}"))
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("out/log.txt")).unwrap(),
        "built"
    );
    assert_eq!(scripted_answer(&tools, &build).unwrap().code, Some(65));
    assert_eq!(scripted_answer(&tools, &build).unwrap().code, Some(65));
    assert_eq!(
        scripted_answer(
            &tools,
            &call(
                "gradle",
                &["assembleDebug"],
                &format!("{cwd}/android"),
                1000
            )
        )
        .unwrap()
        .code,
        Some(0)
    );
    let none = scripted_answer(&tools, &call("gradle", &["assembleDebug"], cwd, 1000)).unwrap();
    assert_eq!(
        (none.code, none.output.as_str()),
        (
            Some(127),
            "SHERPA_TOOLS has no answer for gradle assembleDebug in ."
        )
    );
    reset();
}
