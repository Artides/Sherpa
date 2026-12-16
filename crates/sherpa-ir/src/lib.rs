//! The IR as the TypeScript engine checks it: the workspace, the linker, layer 1 of G2 and the reference interpreter's
//! scenarios. A port of `ir/*.ts`, `workspace.ts` and `interpreter/run.ts` (S7-R2).

pub mod app;
pub mod checks;
pub mod graph;
pub mod interp;
pub mod js;
pub mod link;
pub mod link_write;
pub mod markdown;
pub mod mutate;
pub mod operations;
pub mod oracle;
pub mod provenance;
pub mod refs;
pub mod samples;
pub mod scopes;
pub mod version;
pub mod views;
pub mod walks;
pub mod workspace;

use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// The engine's own folder (schemas, packs, profiles), beside this crate.
pub fn engine_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A project loaded with the engine's schemas.
pub fn load(root: &Path) -> Result<Rc<workspace::Workspace>, String> {
    let engine = engine_root();
    let ajv = Rc::new(RefCell::new(sherpa_schema::Ajv::new(
        engine.join("schemas"),
    )?));
    workspace::Workspace::load(root, &engine, ajv)
}

/// `irCheck`: `{files, diagnostics, ok}`, or an error the engine throws through.
pub fn ir_check(root: &Path) -> Result<Json, String> {
    let ws = load(root)?;
    let diagnostics = checks::check_workspace(&ws)?;
    let ok = !js::has_errors(&diagnostics);
    Ok(json!({
        "files": ws.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
        "diagnostics": diagnostics.iter().map(|d| d.to_json()).collect::<Vec<_>>(),
        "ok": ok,
    }))
}

/// `irReplay`: the drafts, or one IR, replayed: `{ok, files}`.
pub fn ir_replay(root: &Path, id: Option<&str>) -> Result<Json, String> {
    let files = match id {
        Some(id) => {
            let ws = load(root)?;
            match ws.file(id) {
                Some(f) => vec![f.path.clone()],
                None => return Err(format!("there is no IR {id}")),
            }
        }
        None => operations::drafts(root),
    };
    let replayed = files
        .iter()
        .map(|f| operations::replay(root, f))
        .collect::<Result<Vec<_>, _>>()?;
    let ok = replayed.iter().all(|r| r["ok"] == json!(true));
    Ok(json!({"ok": ok, "files": replayed}))
}
