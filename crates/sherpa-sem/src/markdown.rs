//! The Markdown view of an IR file (FS-SEM-45, FS-SEM-46).
//!
//! The view is rendered from the file's typed content written as JSON, walking every member in the
//! model's order, so every value of the file appears by construction: a member added to the model is
//! rendered without a change here. Elements of the body's lists get a section each; everything else
//! is a bullet, and lists of plain fields are tables. IDs, types and expressions are code spans;
//! titles, descriptions and rationales are prose.

use std::fmt::Write as _;

use serde_json::{Map, Value as Json};
use sherpa_ir::IrFile;

/// Members whose text is prose, shown as text rather than code.
const PROSE: [&str; 3] = ["title", "description", "rationale"];

/// The members a field-like element may have to be shown in a table row.
const FIELD_KEYS: [&str; 4] = ["id", "type", "title", "description"];

/// The Markdown view of `file`.
#[must_use]
pub fn markdown(file: &IrFile) -> String {
    let Ok(Json::Object(data)) = file.to_json() else {
        return String::new();
    };
    let header_keys: Vec<String> = match serde_json::to_value(file.header()) {
        Ok(Json::Object(h)) => h.keys().cloned().collect(),
        _ => Vec::new(),
    };
    let mut out = String::new();
    heading(&mut out, 1, &data);
    prose_members(&mut out, &data, "");
    for (key, value) in &data {
        if header_keys.contains(key) && !PROSE.contains(&key.as_str()) && key != "id" {
            entry(&mut out, key, value, 0);
        }
    }
    for (key, value) in &data {
        if header_keys.contains(key) {
            continue;
        }
        let _ = write!(out, "\n## {}\n\n", words(key));
        section(&mut out, key, value);
    }
    out
}

/// A body member's section.
fn section(out: &mut String, key: &str, value: &Json) {
    match value {
        Json::Array(items) if items.is_empty() => out.push_str("None.\n"),
        Json::Array(items) if field_like(items) => table(out, items),
        Json::Array(items) if items.iter().all(|i| i.get("id").is_some()) => {
            for item in items {
                if let Json::Object(obj) = item {
                    out.push('\n');
                    heading(out, 3, obj);
                    prose_members(out, obj, "");
                    members(out, obj, 0);
                }
            }
        }
        Json::Object(obj) => {
            heading(out, 3, obj);
            prose_members(out, obj, "");
            members(out, obj, 0);
        }
        other => entry(out, key, other, 0),
    }
}

/// A heading: the element's ID as code, then its title.
fn heading(out: &mut String, level: usize, obj: &Map<String, Json>) {
    let hashes = "#".repeat(level.min(6));
    let id = obj.get("id").map_or_else(String::new, |v| code(&scalar(v)));
    let title = obj.get("title").and_then(Json::as_str).map(one_line);
    match (id.is_empty(), title) {
        (false, Some(t)) => {
            let _ = writeln!(out, "{hashes} {id} — {t}");
        }
        (false, None) => {
            let _ = writeln!(out, "{hashes} {id}");
        }
        (true, Some(t)) => {
            let _ = writeln!(out, "{hashes} {t}");
        }
        (true, None) => {}
    }
}

/// The description and rationale of an element as paragraphs (its title is in its heading).
fn prose_members(out: &mut String, obj: &Map<String, Json>, indent: &str) {
    for key in ["description", "rationale"] {
        if let Some(Json::String(text)) = obj.get(key) {
            let label = if key == "rationale" {
                "Rationale: "
            } else {
                ""
            };
            let _ = write!(out, "\n{indent}{label}{}\n", continued(text, indent));
        }
    }
    if obj.contains_key("description") || obj.contains_key("rationale") {
        out.push('\n');
    }
}

/// Every member but the ID and the prose, as bullets.
fn members(out: &mut String, obj: &Map<String, Json>, indent: usize) {
    for (key, value) in obj {
        if key == "id" || PROSE.contains(&key.as_str()) {
            continue;
        }
        entry(out, key, value, indent);
    }
}

/// One member as a bullet, nested values below it.
fn entry(out: &mut String, key: &str, value: &Json, indent: usize) {
    let pad = "  ".repeat(indent);
    let inner = "  ".repeat(indent + 1);
    match value {
        Json::Array(items) if items.is_empty() => {
            let _ = writeln!(out, "{pad}- **{key}**: none");
        }
        Json::Object(obj) if obj.is_empty() => {
            let _ = writeln!(out, "{pad}- **{key}**: none");
        }
        Json::Array(items) if items.iter().all(|i| !i.is_object() && !i.is_array()) => {
            let list: Vec<String> = items.iter().map(|i| code(&scalar(i))).collect();
            let _ = writeln!(out, "{pad}- **{key}**: {}", list.join(", "));
        }
        Json::Array(items) if indent == 0 && field_like(items) => {
            let _ = writeln!(out, "{pad}- **{key}**:\n");
            table(out, items);
            out.push('\n');
        }
        Json::Array(items) => {
            let _ = writeln!(out, "{pad}- **{key}**:");
            for (n, item) in items.iter().enumerate() {
                item_entry(out, n, item, indent + 1);
            }
        }
        Json::Object(obj) => {
            let _ = writeln!(out, "{pad}- **{key}**:");
            for (k, v) in obj {
                if PROSE.contains(&k.as_str()) {
                    if let Json::String(text) = v {
                        let _ = writeln!(out, "{inner}- **{k}**: {}", continued(text, &inner));
                    }
                } else {
                    entry(out, k, v, indent + 1);
                }
            }
        }
        Json::String(text) if PROSE.contains(&key) => {
            let _ = writeln!(out, "{pad}- **{key}**: {}", continued(text, &inner));
        }
        other => {
            let _ = writeln!(
                out,
                "{pad}- **{key}**: {}",
                continued(&code(&scalar(other)), &inner)
            );
        }
    }
}

/// One item of a list member.
fn item_entry(out: &mut String, n: usize, item: &Json, indent: usize) {
    let pad = "  ".repeat(indent);
    let inner = "  ".repeat(indent + 1);
    let Json::Object(obj) = item else {
        let _ = writeln!(out, "{pad}- {}", continued(&code(&scalar(item)), &inner));
        return;
    };
    let id = obj.get("id").map(|v| code(&scalar(v)));
    let title = obj.get("title").and_then(Json::as_str);
    match (id, title) {
        (Some(id), Some(t)) => {
            let _ = writeln!(out, "{pad}- {id} — {}", continued(t, &inner));
        }
        (Some(id), None) => {
            let _ = writeln!(out, "{pad}- {id}");
        }
        (None, Some(t)) => {
            let _ = writeln!(out, "{pad}- {}", continued(t, &inner));
        }
        (None, None) => {
            let _ = writeln!(out, "{pad}- item {}", n + 1);
        }
    }
    for key in ["description", "rationale"] {
        if let Some(Json::String(text)) = obj.get(key) {
            let _ = writeln!(out, "{inner}- **{key}**: {}", continued(text, &inner));
        }
    }
    members(out, obj, indent + 1);
}

/// Whether every item is an element with only an ID, a type, a title and a description.
fn field_like(items: &[Json]) -> bool {
    !items.is_empty()
        && items.iter().all(|i| {
            i.as_object().is_some_and(|o| {
                o.contains_key("id")
                    && o.contains_key("type")
                    && o.keys().all(|k| FIELD_KEYS.contains(&k.as_str()))
                    && o.values().all(Json::is_string)
            })
        })
}

/// A table of field-like elements.
fn table(out: &mut String, items: &[Json]) {
    out.push_str("| ID | Type | Title | Description |\n|---|---|---|---|\n");
    for item in items {
        let cell = |k: &str| item.get(k).and_then(Json::as_str).unwrap_or("");
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            cell_text(&code(cell("id"))),
            cell_text(&code(cell("type"))),
            cell_text(cell("title")),
            cell_text(cell("description")),
        );
    }
}

/// A table cell: `|` and line breaks escaped so the row keeps its columns.
fn cell_text(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', "<br>")
}

/// A scalar's text: a string as it is, anything else as JSON.
fn scalar(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// A code span that holds `text` verbatim, whatever backticks it contains.
fn code(text: &str) -> String {
    if text.is_empty() {
        return "` `".to_owned();
    }
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// A text over several lines, its later lines indented under a bullet.
fn continued(text: &str, indent: &str) -> String {
    text.replace('\n', &format!("\n{indent}"))
}

/// A heading's text on one line.
fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

/// `useCases` as `Use cases`.
fn words(key: &str) -> String {
    let mut out = String::new();
    for (i, c) in key.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
