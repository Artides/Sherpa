//! Flushing written bytes to the disk, so that a power loss keeps them.
//!
//! The feature `unflushed-tests` turns the flushes into no-ops. It exists for the test builds of
//! crates above this one, which write thousands of records per test: a flush is what survives a
//! power loss, which no test can observe, while a killed process (what the crash tests simulate)
//! loses nothing the kernel already holds. Release and CLI builds never enable it.

use std::fs::File;
use std::io;

/// Flushes `file`'s data and metadata.
///
/// # Errors
///
/// The file system's error when the flush fails.
pub fn all(file: &File) -> io::Result<()> {
    if cfg!(feature = "unflushed-tests") {
        return Ok(());
    }
    file.sync_all()
}

/// Flushes `file`'s data.
///
/// # Errors
///
/// The file system's error when the flush fails.
pub fn data(file: &File) -> io::Result<()> {
    if cfg!(feature = "unflushed-tests") {
        return Ok(());
    }
    file.sync_data()
}
