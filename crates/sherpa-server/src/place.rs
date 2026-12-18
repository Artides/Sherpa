//! Where the server listens and how a client finds it (FS-PROTO-13, FS-PROTO-14, FS-PROTO-17):
//! `.sherpa/run/server.sock` when its path fits, else `<runtime folder>/sherpa/<hash12>.sock`; the
//! description `.sherpa/run/server.json`; owner-only folders.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::{
    DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _,
};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ServerError;

/// The project's machine folder for the server (Q-PROTO-2).
pub const RUN_DIR: &str = ".sherpa/run";
/// The socket's name in it.
pub const SOCKET: &str = "server.sock";
/// The description's name in it.
pub const DESCRIPTION: &str = "server.json";

/// The longest socket path the operating system takes, without its terminating zero.
#[cfg(target_os = "macos")]
pub const SOCKET_PATH_MAX: usize = 103;
/// The longest socket path the operating system takes, without its terminating zero.
#[cfg(not(target_os = "macos"))]
pub const SOCKET_PATH_MAX: usize = 107;

/// What `server.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    /// The socket's absolute path; none for the standard-input transport.
    pub socket: Option<String>,
    /// The process.
    pub pid: u32,
    /// The epoch.
    pub epoch: String,
    /// The protocol version.
    pub protocol: String,
    /// The engine's version.
    pub engine: String,
    /// The commit the engine was built from.
    pub commit: String,
}

/// The user running this process.
#[must_use]
pub fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// Makes `dir` (mode 0700, the person's own), or checks that an existing one is: a folder with
/// wider permissions or another owner is `server/folder` (exit 5).
///
/// # Errors
///
/// [`ServerError::Folder`]; [`ServerError::Io`].
pub fn owned_dir(dir: &Path) -> Result<(), ServerError> {
    if !dir.exists() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| ServerError::Io(dir.display().to_string(), e))?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .map_err(|e| ServerError::Io(dir.display().to_string(), e))?;
    }
    let meta =
        fs::symlink_metadata(dir).map_err(|e| ServerError::Io(dir.display().to_string(), e))?;
    if !meta.is_dir() || meta.uid() != uid() || meta.mode() & 0o077 != 0 {
        return Err(ServerError::Folder(dir.display().to_string()));
    }
    Ok(())
}

/// The socket's path for the project at `root` (absolute).
#[must_use]
pub fn socket_path(root: &Path) -> PathBuf {
    let local = root.join(RUN_DIR).join(SOCKET);
    if local.as_os_str().len() <= SOCKET_PATH_MAX {
        return local;
    }
    let hash = sherpa_base::Hash::of_bytes(root.to_string_lossy().as_bytes()).to_string();
    let hex = hash.trim_start_matches("sha256:");
    let short = hex.get(..12).unwrap_or(hex);
    runtime_dir().join("sherpa").join(format!("{short}.sock"))
}

/// `$XDG_RUNTIME_DIR` when set, else the per-user temporary folder.
#[must_use]
pub fn runtime_dir() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => std::env::temp_dir(),
    }
}

/// The description of the server serving `root`, when its file reads.
#[must_use]
pub fn read_description(root: &Path) -> Option<Description> {
    let bytes = fs::read(root.join(RUN_DIR).join(DESCRIPTION)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Whether the server `description` names is alive: its socket accepts a connection.
#[must_use]
pub fn alive(description: &Description) -> bool {
    description
        .socket
        .as_deref()
        .is_some_and(|s| UnixStream::connect(s).is_ok())
}

/// Writes `server.json` (mode 0600).
///
/// # Errors
///
/// [`ServerError::Io`].
pub fn write_description(root: &Path, description: &Description) -> Result<(), ServerError> {
    let path = root.join(RUN_DIR).join(DESCRIPTION);
    let bytes = serde_json::to_vec_pretty(description)
        .map_err(|e| ServerError::Io(path.display().to_string(), e.into()))?;
    let _ = fs::remove_file(&path);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| ServerError::Io(path.display().to_string(), e))?;
    f.write_all(&bytes)
        .map_err(|e| ServerError::Io(path.display().to_string(), e))?;
    Ok(())
}

/// Removes the server's socket and description.
pub fn remove(root: &Path, socket: Option<&Path>) {
    if let Some(s) = socket {
        let _ = fs::remove_file(s);
    }
    let _ = fs::remove_file(root.join(RUN_DIR).join(DESCRIPTION));
}
