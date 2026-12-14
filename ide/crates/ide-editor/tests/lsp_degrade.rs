//! What the code view says when a file cannot be served (decision 0010): no server on the machine, a server that cannot
//! start or that stops, Kotlin, an engine on another machine. The server's program is given to `Intel`, as the window
//! does from `SHERPA_IDE_SOURCEKIT_LSP`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ide_editor::lsp::{Health, Intel, KOTLIN, REMOTE};
use sherpa_testkit::Sample;

const NOTE_LIST: &str = "generated/ios/Sources/NotesFeature/NoteListModel.swift";

/// A stand-in server: counts its starts in `starts`, then either exits at once or answers `initialize` and exits when a
/// file is opened.
fn stand_in(dir: &Path, name: &str, dies_at_start: bool) -> PathBuf {
    let path = dir.join(name);
    let starts = dir.join(format!("{name}.starts"));
    let body = if dies_at_start {
        format!("#!/bin/sh\necho start >> '{}'\nexit 3\n", starts.display())
    } else {
        format!(
            r#"#!/usr/bin/env python3
import json, sys
open({starts:?}, "a").write("start\n")
inp, out = sys.stdin.buffer, sys.stdout.buffer
def send(m):
    b = json.dumps(m).encode(); out.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); out.flush()
while True:
    n = 0
    while True:
        line = inp.readline()
        if not line: sys.exit(0)
        line = line.strip()
        if not line: break
        if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
    m = json.loads(inp.read(n))
    if m.get("method") == "initialize": send({{"jsonrpc": "2.0", "id": m["id"], "result": {{"capabilities": {{}}}}}})
    elif m.get("method") == "textDocument/didOpen": sys.exit(1)
"#,
            starts = starts.display().to_string()
        )
    };
    std::fs::write(&path, body).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn starts(program: &Path) -> usize {
    std::fs::read_to_string(format!("{}.starts", program.display())).map(|s| s.lines().count()).unwrap_or(0)
}

#[tokio::test(flavor = "multi_thread")]
async fn each_case_that_cannot_be_served_says_why_in_one_line() {
    let sample = Sample::copy().unwrap();
    let data = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(sample.root().join(NOTE_LIST)).unwrap();
    let new = |program: Option<&Path>| {
        Intel::new(&sample.root(), data.path(), false)
            .with_timeout(Duration::from_secs(5))
            .with_program(Some(program.map(|p| p.display().to_string()).unwrap_or_else(|| "none".into())))
    };

    // Files no server is for, Kotlin, and an engine on another machine: no server is even looked for.
    assert!(new(None).attach("ir/notes.feature.yaml", "a: 1").await.is_none());
    let kt = "generated/android/notes-domain/src/main/kotlin/generated/notes/domain/InvalidNote.kt";
    let k = new(None).attach(kt, "class A").await.unwrap();
    assert_eq!((k.health, k.server.is_none()), (Health::Off(KOTLIN.into()), true));
    let remote = Intel::new(&sample.root(), data.path(), true);
    assert_eq!(remote.attach(NOTE_LIST, &source).await.unwrap().health, Health::Off(REMOTE.into()));

    // No server on the machine.
    let a = new(None).attach(NOTE_LIST, &source).await.unwrap();
    assert!(matches!(&a.health, Health::Off(w) if w.contains("sourcekit-lsp is not on this machine")), "{:?}", a.health);

    // A server that cannot start: tried twice, then off for the window.
    let dead = stand_in(bin.path(), "dead", true);
    let intel = new(Some(&dead));
    let a = intel.attach(NOTE_LIST, &source).await.unwrap();
    assert!(matches!(&a.health, Health::Off(w) if w.contains("stopped 2 times")), "{:?}", a.health);
    assert_eq!(starts(&dead), 2);
    assert!(intel.attach(NOTE_LIST, &source).await.unwrap().server.is_none());
    assert_eq!(starts(&dead), 2, "not started a third time");

    // A server that starts, then stops when a file is opened: started again once, then off.
    let flaky = stand_in(bin.path(), "flaky", false);
    let intel = new(Some(&flaky));
    for round in 1..=2 {
        let a = intel.attach(NOTE_LIST, &source).await.unwrap();
        assert_eq!(a.health, Health::Ready, "round {round}");
        let server = a.server.clone().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while server.exited().is_none() {
            assert!(Instant::now() < deadline, "the stand-in did not stop");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(matches!(intel.health(&a), Health::Off(w) if w.contains("being started again")));
        // A request to a stopped server is an error in words, at once.
        assert!(server.hover(&a.path, lsp_types::Position::new(0, 0)).await.is_err());
        intel.stopped(&server).await;
    }
    let a = intel.attach(NOTE_LIST, &source).await.unwrap();
    assert!(matches!(&a.health, Health::Off(w) if w.contains("stopped 2 times")), "{:?}", a.health);
    assert_eq!(starts(&flaky), 2);
    assert_eq!(intel.running().await, 0);
}
