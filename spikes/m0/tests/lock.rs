//! Spike: one writer per project with the standard library's advisory file lock (plan §1.3).

use std::fs::{File, OpenOptions, TryLockError};
use std::process::Command;

fn open(path: &std::path::Path) -> File {
    OpenOptions::new().create(true).truncate(false).write(true).open(path).unwrap()
}

#[test]
fn second_writer_is_refused_and_a_killed_holder_never_blocks() {
    let path = std::env::temp_dir().join(format!("m0-lock-{}", std::process::id()));
    let a = open(&path);
    a.try_lock().unwrap();
    let b = open(&path);
    assert!(matches!(b.try_lock(), Err(TryLockError::WouldBlock)));
    drop(a);
    b.try_lock().unwrap();
    drop(b);

    // A holder in another process, killed with SIGKILL: the kernel releases its lock.
    let mut child = Command::new("python3")
        .args(["-c", "import fcntl,sys,time; f=open(sys.argv[1],'a'); fcntl.flock(f, fcntl.LOCK_EX); print('held', flush=True); time.sleep(60)"])
        .arg(&path)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
    let c = open(&path);
    assert!(matches!(c.try_lock(), Err(TryLockError::WouldBlock)), "the other process holds it");
    child.kill().unwrap();
    child.wait().unwrap();
    c.try_lock().unwrap();
    println!("lock released by the kernel after SIGKILL");
    std::fs::remove_file(&path).unwrap();
}
