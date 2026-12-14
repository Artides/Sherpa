//! The language-server client of the code editor (decision 0010). No toolkit: the window adapts [`Server`]'s answers to
//! the editor's completion, hover, definition and diagnostics hooks.
//!
//! - [`frame`]: the base protocol (`Content-Length` frames of JSON-RPC).
//! - [`Server`]: one running server: requests with a timeout, replies to the server's own requests, pushed diagnostics,
//!   work-done progress, and its exit.
//! - [`swift`]: finding `sourcekit-lsp` and the iOS simulator SDK, the package of a file, the `initialize` options.
//! - [`Intel`]: one server per Swift package, started on first use, started again once after a stop; and the one line
//!   ([`Health`]) the code view shows when it cannot serve a file.
//! - [`text`]: byte offsets and LSP positions (UTF-16).

pub mod frame;
mod intel;
mod server;
pub mod swift;
pub mod text;

pub use intel::{Attached, Health, Intel, KOTLIN, LOOSE, MAX_STOPS, REMOTE};
pub use server::{Event, Launch, Server};

/// `file://` URI of an absolute path, percent-encoding what a URI may not hold.
pub fn uri_of(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The path of a `file://` URI, or `None` for any other scheme.
pub fn path_of(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(std::path::PathBuf::from(String::from_utf8(out).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_round_trip_with_spaces_and_accents() {
        let p = std::path::Path::new("/Users/a b/Projets/é/File.swift");
        let u = uri_of(p);
        assert_eq!(u, "file:///Users/a%20b/Projets/%C3%A9/File.swift");
        assert_eq!(path_of(&u).as_deref(), Some(p));
        assert_eq!(path_of("untitled:x"), None);
    }
}
