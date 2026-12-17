//! Pinned tools (FS-PACK-28): a program a pack pins by version, URL and SHA-256, fetched once into
//! the person's cache and refused unless its archive has the pinned hash.
//!
//! The engine holds no network code for this: the archive is fetched by `curl` and unpacked by
//! `tar`, both run through the [`ToolRunner`], so a tool recording answers them like any other
//! program and a test never reaches the network.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_tools::{Exit, Places, ToolCall, ToolError, ToolOutcome, ToolRunner};

use crate::Pack;

/// How long a download or an unpacking may take.
const LIMIT: Duration = Duration::from_mins(30);

/// The folder of the pinned tools of `target` in the person's cache.
#[must_use]
pub fn folder(cache: &Path, target: &str) -> PathBuf {
    cache.join("tools").join(target)
}

/// The value of the setting `setting` for a recipe: `set` when a value is set for it, which wins
/// over any pin; otherwise, for a setting with `provide: tool`, the path of the pinned program,
/// fetched when the cache does not hold it ([`ensure`]); otherwise nothing.
///
/// # Errors
///
/// As [`ensure`].
pub fn resolve(
    pack: &Pack,
    setting: &str,
    set: Option<&str>,
    cache: &Path,
    tools: &dyn ToolRunner,
    cancel: &Cancel,
) -> Result<Option<String>, Box<Diagnostic>> {
    if let Some(value) = set {
        return Ok(Some(value.to_owned()));
    }
    let provided = pack
        .manifest
        .settings
        .get(setting)
        .and_then(|s| s.provide.as_deref());
    match provided {
        Some(name) => {
            ensure(pack, name, cache, tools, cancel).map(|p| Some(p.to_string_lossy().into_owned()))
        }
        None => Ok(None),
    }
}

/// The path of the pinned tool `name`'s program in the person's `cache`. When the cache does not
/// hold it, the archive is downloaded into a temporary folder of the cache, refused unless its
/// SHA-256 is the pinned one (nothing is unpacked then), unpacked there, and moved into place in
/// one step, so a half-done fetch is never taken for a tool.
///
/// # Errors
///
/// `pack/unknown-tool` for a name the pack does not pin; `tool/unrecorded` when a recording does
/// not answer the fetch; `tool/fetch` when the download or the unpacking fails, or the archive
/// does not hold the program; `tool/hash` when the archive's SHA-256 is not the pinned one.
pub fn ensure(
    pack: &Pack,
    name: &str,
    cache: &Path,
    tools: &dyn ToolRunner,
    cancel: &Cancel,
) -> Result<PathBuf, Box<Diagnostic>> {
    let target = &pack.manifest.target;
    let tool = pack.manifest.tools.get(name).ok_or_else(|| {
        Box::new(Diagnostic::error(RuleId::new("pack/unknown-tool")).with("tool", name))
    })?;
    let home = folder(cache, target).join(name).join(&tool.version);
    let program = home.join(&tool.program);
    if program.is_file() {
        return Ok(program);
    }
    let fail = |rule: &'static str, reason: &str| {
        Box::new(
            Diagnostic::error(RuleId::new(rule))
                .with("tool", name)
                .with("version", &tool.version)
                .with("reason", reason),
        )
    };
    let url = pack
        .templates
        .render_inline(
            &format!("tools/{name}/url"),
            &tool.url,
            &serde_json::json!({"version": tool.version}),
        )
        .map_err(|e| Box::new(e.diagnostic(Some(&tool.url))))?;
    let partial = folder(cache, target)
        .join(".partial")
        .join(format!("{name}-{}", tool.version));
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial).map_err(|e| fail("tool/fetch", &e.to_string()))?;
    let fetched = fetch(&Fetch {
        name,
        url: &url,
        partial: &partial,
        cache,
        sha256: &tool.sha256,
        program: &tool.program,
        tools,
        cancel,
    });
    let unpacked = match fetched {
        Ok(p) => p,
        Err(d) => {
            let _ = std::fs::remove_dir_all(&partial);
            return Err(d);
        }
    };
    if let Some(parent) = home.parent() {
        std::fs::create_dir_all(parent).map_err(|e| fail("tool/fetch", &e.to_string()))?;
    }
    let moved = std::fs::rename(&unpacked, &home);
    let _ = std::fs::remove_dir_all(&partial);
    match moved {
        Ok(()) => Ok(program),
        // Another fetch put it in place first.
        Err(_) if program.is_file() => Ok(program),
        Err(e) => Err(fail("tool/fetch", &e.to_string())),
    }
}

/// One fetch of a tool's archive into a temporary folder of the cache.
struct Fetch<'a> {
    name: &'a str,
    url: &'a str,
    partial: &'a Path,
    cache: &'a Path,
    sha256: &'a str,
    program: &'a str,
    tools: &'a dyn ToolRunner,
    cancel: &'a Cancel,
}

/// Downloads, checks and unpacks the archive; gives the unpacked folder.
fn fetch(f: &Fetch<'_>) -> Result<PathBuf, Box<Diagnostic>> {
    let places = Places::default().with(Places::CACHE, f.cache);
    let fail = |rule: &'static str, reason: &str| {
        Box::new(
            Diagnostic::error(RuleId::new(rule))
                .with("tool", f.name)
                .with("reason", places.portable(reason)),
        )
    };
    let archive = f.partial.join("archive");
    let unpacked = f.partial.join("unpacked");
    let shown = |p: &Path| places.portable(&p.to_string_lossy());
    let download = ToolCall::new(
        "curl",
        [
            "--fail".to_owned(),
            "--silent".to_owned(),
            "--show-error".to_owned(),
            "--location".to_owned(),
            "--output".to_owned(),
            shown(&archive),
            f.url.to_owned(),
        ],
        LIMIT,
    );
    run(f, &places, &download)?;
    let bytes = std::fs::read(&archive).map_err(|e| fail("tool/fetch", &e.to_string()))?;
    let found = hex::encode(Sha256::digest(&bytes));
    if found != f.sha256 {
        return Err(Box::new(
            Diagnostic::error(RuleId::new("tool/hash"))
                .with("tool", f.name)
                .with("expected", f.sha256)
                .with("found", found),
        ));
    }
    std::fs::create_dir_all(&unpacked).map_err(|e| fail("tool/fetch", &e.to_string()))?;
    let unpack = ToolCall::new(
        "tar",
        [
            "-xf".to_owned(),
            shown(&archive),
            "-C".to_owned(),
            shown(&unpacked),
        ],
        LIMIT,
    );
    run(f, &places, &unpack)?;
    if !unpacked.join(f.program).is_file() {
        return Err(fail(
            "tool/fetch",
            &format!("the archive holds no {}", f.program),
        ));
    }
    Ok(unpacked)
}

/// Runs `call` and puts back the files a recording says it wrote, which must lie in the cache.
fn run(f: &Fetch<'_>, places: &Places, call: &ToolCall) -> Result<(), Box<Diagnostic>> {
    let fail = |rule: &'static str, reason: String| {
        Box::new(
            Diagnostic::error(RuleId::new(rule))
                .with("tool", f.name)
                .with("program", &call.program)
                .with("reason", reason),
        )
    };
    let outcome: ToolOutcome = match f.tools.run(call, f.cancel) {
        Ok(o) => o,
        Err(ToolError::Unrecorded(c)) => return Err(fail("tool/unrecorded", c)),
        Err(e) => return Err(fail("tool/fetch", places.portable(&e.to_string()))),
    };
    for (written, bytes) in &outcome.files {
        let path = PathBuf::from(places.expand(written));
        if !written.starts_with(Places::CACHE) || !path.starts_with(f.partial) {
            return Err(fail(
                "tool/fetch",
                format!("a write outside the fetch: {written}"),
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| fail("tool/fetch", e.to_string()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| fail("tool/fetch", e.to_string()))?;
    }
    match outcome.exit {
        Exit::Code(0) => Ok(()),
        _ => Err(fail(
            "tool/fetch",
            places.portable(outcome.stderr.lines().next().unwrap_or("it failed")),
        )),
    }
}
