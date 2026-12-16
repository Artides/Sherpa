//! The `ir` commands ported in S7-R2 (the `ir` section of src/cli/main.ts): what they print, as text and as `--json`, and
//! how they end.

use crate::End;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

fn out(json_out: bool, value: &Value, text: impl FnOnce()) {
    if json_out {
        println!("{}", sherpa_js::stringify_pretty(value));
    } else {
        text();
    }
}

/// `line(d)`: a diagnostic as one line.
fn line(d: &Value) -> String {
    let at = |k: &str| {
        d.pointer(&format!("/range/start/{k}"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64
            + 1
    };
    format!(
        "{}:{}:{} {} {} {}",
        d["file"].as_str().unwrap_or_default(),
        at("line"),
        at("character"),
        d["severity"].as_str().unwrap_or_default(),
        d["ruleId"].as_str().unwrap_or_default(),
        d["message"].as_str().unwrap_or_default()
    )
}

fn word<'a>(words: &'a [String], index: usize, what: &str) -> Result<&'a str, End> {
    words
        .get(index)
        .map(String::as_str)
        .ok_or_else(|| End::Usage(format!("{what} is missing")))
}

/// `irReplay`: the drafts, or one IR, replayed.
fn ir_replay(root: &Path, id: Option<&str>) -> Result<Value, String> {
    let files = match id {
        Some(id) => {
            let ws = sherpa_ir::load(root)?;
            match ws.file(id) {
                Some(f) => vec![f.path.clone()],
                None => return Err(format!("there is no IR {id}")),
            }
        }
        None => sherpa_ir::operations::drafts(root),
    };
    let replayed = files
        .iter()
        .map(|f| sherpa_ir::operations::replay(root, f))
        .collect::<Result<Vec<_>, _>>()?;
    let ok = replayed.iter().all(|r| r["ok"] == json!(true));
    Ok(json!({"ok": ok, "files": replayed}))
}

/// The commands of this module, or None for any other command line.
pub fn command(words: &[String], flags: &HashMap<String, String>, root: &str) -> Option<End> {
    if words.first().map(String::as_str) != Some("ir") {
        return None;
    }
    let json_out = flags.contains_key("json");
    let root = Path::new(root);
    let ended = |r: Result<u8, String>| match r {
        Ok(code) => End::Code(code),
        Err(message) => End::Error(message),
    };
    Some(match words.get(1).map(String::as_str) {
        Some("check") => ended(sherpa_ir::ir_check(root).map(|result| {
            let diagnostics = result["diagnostics"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            out(json_out, &result, || {
                for d in &diagnostics {
                    println!("{}", line(d));
                }
                println!(
                    "{} file(s), {} finding(s)",
                    result["files"].as_array().map_or(0, Vec::len),
                    diagnostics.len()
                );
            });
            u8::from(result["ok"] != json!(true))
        })),
        Some("replay") => ended(
            ir_replay(root, words.get(2).map(String::as_str)).map(|result| {
                out(json_out, &result, || {
                    let files = result["files"].as_array().cloned().unwrap_or_default();
                    for f in &files {
                        let what = if f["ok"] == json!(true) {
                            format!("{} operation(s) give the same bytes", f["operations"])
                        } else {
                            f["problem"].as_str().unwrap_or_default().to_string()
                        };
                        println!("{}: {what}", f["file"].as_str().unwrap_or_default());
                    }
                    if files.is_empty() {
                        println!("no draft to replay");
                    }
                });
                u8::from(result["ok"] != json!(true))
            }),
        ),
        Some("graph") => ended((|| {
            let ws = sherpa_ir::load(root)?;
            let result = sherpa_ir::graph::ir_graph(&ws, words.get(2).map(String::as_str))?;
            out(json_out, &result, || {
                for g in result["graphs"].as_array().into_iter().flatten() {
                    let title = sherpa_ir::js::text(g.get("title"));
                    println!(
                        "%% {}: {title}\n{}\n",
                        g["id"].as_str().unwrap_or_default(),
                        g["mermaid"].as_str().unwrap_or_default()
                    );
                }
                for p in result["problems"].as_array().into_iter().flatten() {
                    println!("{}", p.as_str().unwrap_or_default());
                }
            });
            Ok(u8::from(result["ok"] != json!(true)))
        })()),
        Some("refs") => {
            let (id, element) = match (word(words, 2, "the IR"), word(words, 3, "the element")) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(end), _) | (_, Err(end)) => return Some(end),
            };
            ended((|| {
                let ws = sherpa_ir::load(root)?;
                let result = sherpa_ir::refs::refs_of(&ws, id, element)?;
                out(json_out, &result, || {
                    let d = &result["declaration"];
                    if d.is_null() {
                        println!("{element} is not a top-level element of {id}");
                    } else {
                        println!(
                            "{}:{} declaration",
                            d["file"].as_str().unwrap_or_default(),
                            d["line"]
                        );
                    }
                    for r in result["references"].as_array().into_iter().flatten() {
                        let path: Vec<String> = r["path"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|p| sherpa_ir::js::text(Some(p)))
                            .collect();
                        println!(
                            "{}:{} {}{} {}: {}",
                            r["file"].as_str().unwrap_or_default(),
                            r["line"],
                            r["kind"].as_str().unwrap_or_default(),
                            if r["frozen"] == json!(true) {
                                " (frozen)"
                            } else {
                                ""
                            },
                            path.join("/"),
                            r["text"].as_str().unwrap_or_default()
                        );
                    }
                });
                Ok(0)
            })())
        }
        Some("link") => ended(sherpa_ir::link_write::write_links(root).map(|changed| {
            let result = json!({"changed": changed});
            out(json_out, &result, || {
                println!(
                    "{}",
                    if changed.is_empty() {
                        "nothing to write".to_string()
                    } else {
                        changed.join("\n")
                    }
                );
            });
            0
        })),
        Some("vectors") => {
            let id = match word(words, 2, "the IR") {
                Ok(id) => id,
                Err(end) => return Some(end),
            };
            ended((|| {
                let ws = sherpa_ir::load(root)?;
                let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
                let vectors = sherpa_ir::version::build_vectors(&ws, &file)?;
                println!("{}", sherpa_js::stringify_pretty(&vectors));
                Ok(0)
            })())
        }
        _ => return None,
    })
}
