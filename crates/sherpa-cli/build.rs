//! Embeds the engine's packs, the folders `packs/<target>/` of the repository, in the binary
//! (10-packs.md FS-PACK-02, Q-PACK-7): `pack install <target>` copies them into a project.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for p in entries {
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        if p.is_dir() {
            files(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let packs = manifest.join("../../packs").canonicalize()?;
    println!("cargo::rerun-if-changed={}", packs.display());
    let mut targets: Vec<PathBuf> = std::fs::read_dir(&packs)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    targets.retain(|p| p.is_dir());
    targets.sort();
    let mut code = String::from(
        "/// The engine's packs: `(target, path in the pack, bytes)`, in path order.\n\
         pub static ENGINE_PACKS: &[(&str, &str, &[u8])] = &[\n",
    );
    for t in &targets {
        let name = t
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("a pack folder's name is not UTF-8")?;
        let mut all = Vec::new();
        files(t, &mut all)?;
        for f in all {
            println!("cargo::rerun-if-changed={}", f.display());
            let rel = f
                .strip_prefix(t)?
                .to_str()
                .ok_or("a pack file's path is not UTF-8")?
                .replace('\\', "/");
            writeln!(
                code,
                "    ({name:?}, {rel:?}, include_bytes!({:?})),",
                f.display().to_string()
            )?;
        }
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("engine_packs.rs");
    std::fs::write(out, code)?;
    Ok(())
}
