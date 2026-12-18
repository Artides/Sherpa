//! The generated protocol reference (FS-PROTO-41), written to `docs/rewrite/protocol.md` until M11
//! moves it (Q-PROTO-13). The repository's check regenerates it and compares.

use std::fmt::Write as _;

use crate::table::{METHODS, Method};
use crate::{PROTOCOL, catalogue, cli, event};

/// Where the reference is committed, relative to the repository's root.
pub const PATH: &str = "docs/rewrite/protocol.md";

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn method_section(out: &mut String, m: &Method) {
    let _ = writeln!(out, "### `{}`\n", m.name);
    let _ = writeln!(out, "{}\n", m.summary);
    let kind = match m.kind {
        crate::table::Kind::Read => "read",
        crate::table::Kind::Write => "write",
    };
    let _ = writeln!(
        out,
        "- **Kind:** {kind} (`{}`){}{}{}",
        m.flags(),
        if m.long { "; long" } else { "" },
        if m.act { "; an act" } else { "" },
        if m.base { "; takes `base`" } else { "" },
    );
    if !m.is_rpc() {
        let _ = writeln!(out, "- **Command:** `sherpa {}`", m.command().join(" "));
    }
    let _ = writeln!(out, "- **Result:** {}", m.result);
    let exits: Vec<String> = m.exits.iter().map(u8::to_string).collect();
    let _ = writeln!(out, "- **Exits:** 0, {}", exits.join(", "));
    let _ = writeln!(out, "- **Defined by:** {}\n", m.defined);
    let params = m.params();
    if !params.is_empty() {
        out.push_str("| Parameter | Type | Required | Operand | What |\n|---|---|---|---|---|\n");
        for p in &params {
            let _ = writeln!(
                out,
                "| `{}` | {} | {} | {} | {} |",
                p.name,
                cell(&p.ty.name()),
                if p.required { "yes" } else { "no" },
                if p.operand { "yes" } else { "no" },
                cell(p.doc),
            );
        }
        out.push('\n');
    }
}

/// The reference's text, generated from the table.
#[must_use]
pub fn generate() -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Protocol reference\n\n> Generated from the method table of `crates/sherpa-protocol` (FS-PROTO-41). Do not edit: `cargo xtask protocol` writes it and `cargo xtask ci` checks it.\n\nProtocol version {PROTOCOL}. {} methods.\n",
        METHODS.len()
    );
    out.push_str("## Methods\n\n| Method | Kind | Command |\n|---|---|---|\n");
    for m in METHODS {
        let command = if m.is_rpc() {
            "—".to_owned()
        } else {
            format!("`sherpa {}`", m.command().join(" "))
        };
        let _ = writeln!(out, "| `{}` | {} | {command} |", m.name, m.flags());
    }
    out.push('\n');
    for m in METHODS {
        method_section(&mut out, m);
    }
    out.push_str("## Events\n\n| Type | Members |\n|---|---|\n");
    for e in event::describe().as_array().into_iter().flatten() {
        let members: Vec<String> = e["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str())
            .map(|m| format!("`{m}`"))
            .collect();
        let _ = writeln!(
            out,
            "| `{}` | {} |",
            e["type"].as_str().unwrap_or_default(),
            members.join(", ")
        );
    }
    out.push_str("\n## Errors\n\nA result means exit 0. Every other exit is an error whose code is −32000 minus the exit, except the four JSON-RPC standard errors (exit 2): −32700 `rpc/parse`, −32600 `rpc/request`, −32601 `rpc/method`, −32602 `rpc/params`.\n\n| Rule | Exit | Text |\n|---|---|---|\n");
    for (rule, exit, text) in catalogue::RULES {
        let _ = writeln!(out, "| `{}` | {exit} | {} |", rule.as_str(), cell(text));
    }
    out.push_str("\n## Command line\n\n```text\n");
    out.push_str(&cli::every_help());
    out.push_str("```\n");
    out
}
