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
            sherpa_ir::ir_replay(root, words.get(2).map(String::as_str)).map(|result| {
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
        Some("view") => ended(
            sherpa_ir::markdown::write_views(root).map(|(written, problems)| {
                let ok = problems.is_empty();
                let result = json!({"written": written, "problems": problems, "ok": ok});
                out(json_out, &result, || {
                    written
                        .iter()
                        .chain(&problems)
                        .for_each(|l| println!("{l}"));
                });
                u8::from(!ok)
            }),
        ),
        Some("views") => {
            let id = match word(words, 2, "the IR") {
                Ok(id) => id,
                Err(end) => return Some(end),
            };
            ended((|| {
                let ws = sherpa_ir::load(root)?;
                let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
                let views = sherpa_ir::views::view_vectors(&ws, &file)?;
                println!("{}", sherpa_js::stringify_pretty(&views));
                Ok(0)
            })())
        }
        Some("read") => {
            let view = flags.get("view").map_or("yaml", String::as_str);
            if view != "yaml" && view != "markdown" {
                return Some(End::Usage("--view is yaml or markdown".into()));
            }
            let id = match word(words, 2, "the IR") {
                Ok(id) => id,
                Err(end) => return Some(end),
            };
            ended(
                sherpa_engine::ide::ir_read(root, id, view == "markdown").map(|result| {
                    out(json_out, &result, || {
                        let text = result["text"].as_str().unwrap_or_default();
                        let version = result["fileVersion"].as_str().unwrap_or("null");
                        println!(
                            "{text}{}# {} {version}",
                            if text.ends_with('\n') { "" } else { "\n" },
                            result["path"].as_str().unwrap_or_default()
                        );
                    });
                    0
                }),
            )
        }
        _ => return None,
    })
}

/// `vectors write`, `walks write` and `file read`: the other commands of this slice.
pub fn others(words: &[String], flags: &HashMap<String, String>, root: &str) -> Option<End> {
    let json_out = flags.contains_key("json");
    let root = Path::new(root);
    let ended = |r: Result<u8, String>| match r {
        Ok(code) => End::Code(code),
        Err(message) => End::Error(message),
    };
    let first = words.first().map(String::as_str);
    let second = words.get(1).map(String::as_str);
    match (first, second) {
        (Some(kind @ ("vectors" | "walks")), Some("write")) => {
            let id = match word(words, 2, "the IR") {
                Ok(id) => id,
                Err(end) => return Some(end),
            };
            Some(ended((|| {
                let ws = sherpa_ir::load(root)?;
                let result = sherpa_ir::oracle::rewrite_oracle(&ws, id, kind)?;
                out(json_out, &result, || {
                    let changed = result["changed"].as_bool().unwrap_or(false);
                    let file = result["file"].as_str().unwrap_or_default();
                    println!("{file} {}", if changed { "written" } else { "unchanged" });
                    for r in result["records"].as_array().into_iter().flatten() {
                        println!("  changed: {}", r.as_str().unwrap_or_default());
                    }
                    if changed {
                        println!(
                            "the tests of {} change at the next \"sherpa generate\", and G3 opens again",
                            result["ir"].as_str().unwrap_or_default()
                        );
                    }
                });
                Ok(0)
            })()))
        }
        (Some("file"), Some("read")) => {
            let given = match word(words, 2, "the file") {
                Ok(f) => f,
                Err(end) => return Some(end),
            };
            Some(ended(
                sherpa_engine::ide::read_project_file(root, given).map(|result| {
                    out(json_out, &result, || {
                        use base64::Engine as _;
                        use std::io::Write as _;
                        let text = result["text"].as_str().unwrap_or_default();
                        let bytes = if result["encoding"] == "base64" {
                            base64::engine::general_purpose::STANDARD
                                .decode(text)
                                .unwrap_or_default()
                        } else {
                            text.as_bytes().to_vec()
                        };
                        let _ = std::io::stdout().write_all(&bytes);
                    });
                    0
                }),
            ))
        }
        _ => None,
    }
}
