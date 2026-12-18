//! The implementer on the model layer (09-generation.md FS-GEN-27, FS-GEN-31, FS-GEN-33): first
//! writing is one structured call with no tools; a repair session is an agent loop whose tools
//! are the engine's [`Tools`], so every refusal of FS-GEN-31 stays the engine's.
//!
//! Tests reach it through scripted or recorded providers only (FS-MODEL-14).

use std::cell::RefCell;

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, RuleId};
use sherpa_model::{
    Ask, Block, Context, Label, Message, ModelConfig, Role, Runner, Speaker, Stop, StopKind,
    SystemPart, ToolDecl, ToolHost, ToolOutput,
};

use super::check::Checked;
use super::implement::{
    Answer, Brief, ImplementError, Implementer, Reply, Request, Tools, engine_provenance,
};
use super::lock::Provenance;

/// The prompt file of first writing.
pub const WRITE_PROMPT: &str = "implementer.md";
/// The prompt file of a repair session.
pub const REPAIR_PROMPT: &str = "implementer-repair.md";

/// The implementer role at one tier, answered by the model layer.
pub struct ModelImplementer<'a> {
    runner: &'a Runner,
    config: &'a ModelConfig,
    role: Role,
}

impl std::fmt::Debug for ModelImplementer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelImplementer")
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl<'a> ModelImplementer<'a> {
    /// The implementer (`role` is [`Role::Implementer`] or [`Role::EscalationImplementer`]).
    #[must_use]
    pub const fn new(runner: &'a Runner, config: &'a ModelConfig, role: Role) -> Self {
        Self {
            runner,
            config,
            role,
        }
    }
}

/// The versions of the implementer's prompt files, by name: the process half of a model unit's
/// key (FS-GEN-10).
#[must_use]
pub fn prompt_versions() -> std::collections::BTreeMap<String, String> {
    [WRITE_PROMPT, REPAIR_PROMPT]
        .iter()
        .filter_map(|n| {
            sherpa_model::prompts::ENGINE
                .file(n)
                .map(|(_, h)| ((*n).to_owned(), h.to_string()))
        })
        .collect()
}

fn system(name: &str) -> Vec<SystemPart> {
    let text = sherpa_model::prompts::ENGINE
        .file(name)
        .map_or("", |(f, _)| f.text);
    vec![
        SystemPart::new(text),
        SystemPart::new(sherpa_model::DATA_RULE),
    ]
}

/// A label part from any text: characters a label may not hold become `-`.
fn part(text: &str) -> String {
    let p: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') {
                c
            } else {
                '-'
            }
        })
        .collect();
    if p.is_empty() { "-".to_owned() } else { p }
}

fn label(text: &str) -> Result<Label, ImplementError> {
    Label::parse(text).map_err(|e| {
        ImplementError::Stopped(Box::new(
            Diagnostic::error(RuleId::new("model/label")).with("label", e.0),
        ))
    })
}

fn stopped(stop: Stop) -> ImplementError {
    if stop.kind == StopKind::Cancelled {
        ImplementError::Cancelled
    } else {
        ImplementError::Stopped(stop.diagnostic)
    }
}

fn hash8<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_vec(value)
        .map_or_else(|_| Hash::of_bytes(b""), |b| Hash::of_bytes(&b))
        .short(8)
}

fn write_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "body": {"type": "string"},
            "specGap": {
                "type": "object",
                "properties": {"element": {"type": "string"}, "words": {"type": "string"}},
                "required": ["element", "words"],
                "additionalProperties": false
            }
        },
        "additionalProperties": false
    })
}

fn text(t: impl Into<String>) -> Block {
    Block::Text { text: t.into() }
}

/// The user message of a first writing (FS-GEN-27): the slice, the stub, the guides, the
/// context files, the previous body and the code rules, nothing else.
fn write_blocks(request: &Request) -> Vec<Block> {
    let mut blocks = vec![
        text(format!(
            "The unit {} at {}. Its slice:\n{}",
            request.unit,
            request.path,
            serde_json::to_string_pretty(&request.slice).unwrap_or_default()
        )),
        text(format!("Its stub:\n{}", request.stub)),
    ];
    for (file, guide) in &request.guides {
        blocks.push(text(format!("The pack's guide {file}:\n{guide}")));
    }
    for (path, body) in &request.context {
        blocks.push(text(format!("The file {path}:\n{body}")));
    }
    if let Some(previous) = &request.previous {
        blocks.push(text(format!(
            "Its previous body; change only what the slice's change requires:\n{previous}"
        )));
    }
    if let Some(rules) = &request.rules {
        blocks.push(text(format!("The code rules:\n{rules}")));
    }
    blocks
}

impl ModelImplementer<'_> {
    fn provenance(&self, call: Hash) -> Provenance {
        match self.config.resolve(self.role, None) {
            Ok(r) => Provenance {
                model: r.model,
                provider: r.provider,
                effort: r.effort.as_str().to_owned(),
                call,
                repairs: 0,
            },
            Err(_) => Provenance {
                call,
                ..engine_provenance()
            },
        }
    }
}

impl Implementer for ModelImplementer<'_> {
    // spec: FS-GEN-27
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        let ask = Ask {
            label: label(&format!(
                "gen.write:{}:{}",
                part(&request.unit),
                hash8(request)
            ))?,
            role: self.role,
            system: system(WRITE_PROMPT),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: write_blocks(request),
            }],
            tools: Vec::new(),
            schema: Some(write_schema()),
        };
        let ctx = Context {
            phase: Some("generate".to_owned()),
            cold: request.cold,
            ..Context::default()
        };
        let answered = self.runner.call(&ask, &ctx).map_err(stopped)?;
        let output = answered.answer.output.unwrap_or(Value::Null);
        let answer = if let Some(body) = output.get("body").and_then(Value::as_str) {
            Answer::Body(body.to_owned())
        } else if let Some(gap) = output.get("specGap") {
            Answer::SpecGap {
                element: gap["element"].as_str().unwrap_or_default().to_owned(),
                words: gap["words"].as_str().unwrap_or_default().to_owned(),
            }
        } else {
            return Err(ImplementError::Stopped(Box::new(
                Diagnostic::error(RuleId::new("model/schema")).with("label", ask.label.as_str()),
            )));
        };
        Ok(Reply {
            answer,
            provenance: Provenance {
                model: answered.resolved.model,
                provider: answered.resolved.provider,
                effort: answered.resolved.effort.as_str().to_owned(),
                call: answered.key,
                repairs: 0,
            },
        })
    }

    // spec: FS-GEN-31
    fn repair(&self, brief: &Brief, tools: &mut dyn Tools) -> Result<Provenance, ImplementError> {
        let label = label(&format!(
            "gen.repair:{}:{}:{}",
            part(&brief.ir),
            hash8(&brief.failure),
            brief.attempt
        ))?;
        let ask = Ask {
            label: label.clone(),
            role: self.role,
            system: system(REPAIR_PROMPT),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: vec![text(format!(
                    "The feature {}. Attempt {}. The check failed:\n{}\nThe files you may change:\n{}",
                    brief.ir,
                    brief.attempt,
                    serde_json::to_string_pretty(&brief.failure).unwrap_or_default(),
                    brief.writable.join("\n")
                ))],
            }],
            tools: repair_tools(),
            schema: None,
        };
        let ctx = Context {
            phase: Some("generate".to_owned()),
            cold: brief.cold,
            ..Context::default()
        };
        let host = Session {
            tools: RefCell::new(tools),
        };
        self.runner
            .agent(&ask, &ctx, &host, self.runner_turns())
            .map_err(stopped)?;
        Ok(self.provenance(Hash::of_bytes(label.as_str().as_bytes())))
    }
}

impl ModelImplementer<'_> {
    /// The session's turns: the agent loop's own bound; generation's `limits.implementerTurns`
    /// is enforced by the engine's tools, which refuse past it.
    fn runner_turns(&self) -> u32 {
        self.config.limits.loop_turns
    }
}

fn repair_tools() -> Vec<ToolDecl> {
    let tool = |name: &str, description: &str, input: Value| ToolDecl {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: input,
    };
    let strings = |names: &[&str]| {
        let props: serde_json::Map<String, Value> = names
            .iter()
            .map(|n| ((*n).to_owned(), json!({"type": "string"})))
            .collect();
        json!({"type": "object", "properties": props, "required": names, "additionalProperties": false})
    };
    vec![
        tool(
            "read",
            "The text of a file of the generated tree.",
            strings(&["path"]),
        ),
        tool(
            "write",
            "Writes the whole body of a file you may change.",
            strings(&["path", "body"]),
        ),
        tool(
            "check",
            "Runs the check again: one attempt.",
            json!({"type": "object", "properties": {}, "additionalProperties": false}),
        ),
        tool(
            "specGap",
            "The specification does not say enough: ends the session.",
            strings(&["element", "words"]),
        ),
        tool(
            "testDefect",
            "A generated test contradicts the specification: ends the session.",
            strings(&["test", "words"]),
        ),
    ]
}

/// The engine's tools seen by the agent loop.
struct Session<'t> {
    tools: RefCell<&'t mut dyn Tools>,
}

fn arg<'v>(input: &'v Value, name: &str) -> &'v str {
    input.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn out(content: impl Into<String>, failed: bool, ends: Option<Value>) -> ToolOutput {
    ToolOutput {
        content: content.into(),
        failed,
        ends,
    }
}

impl ToolHost for Session<'_> {
    fn run(&self, name: &str, input: &Value) -> ToolOutput {
        let Ok(mut tools) = self.tools.try_borrow_mut() else {
            return out("busy", true, None);
        };
        match name {
            "read" => match tools.read(arg(input, "path")) {
                Ok(t) => out(t, false, None),
                Err(r) => out(format!("gen/repair/refused: {}", r.reason), true, None),
            },
            "write" => match tools.write(arg(input, "path"), arg(input, "body")) {
                Ok(()) => out("written", false, None),
                Err(r) => out(format!("gen/repair/refused: {}", r.reason), true, None),
            },
            "check" => match tools.check() {
                Ok(Checked::Passed) => out("passed", false, Some(json!({"passed": true}))),
                Ok(Checked::Failed(f)) => out(
                    serde_json::to_string_pretty(&f).unwrap_or_default(),
                    true,
                    None,
                ),
                Ok(Checked::Tool(_) | Checked::Cancelled) => {
                    out("stopped", true, Some(json!({"stopped": true})))
                }
                Err(r) => out(
                    format!("gen/repair/refused: {}", r.reason),
                    true,
                    Some(json!({"refused": true})),
                ),
            },
            "specGap" => {
                tools.spec_gap(arg(input, "element"), arg(input, "words"));
                out("reported", false, Some(json!({"specGap": true})))
            }
            "testDefect" => {
                tools.test_defect(arg(input, "test"), arg(input, "words"));
                out("reported", false, Some(json!({"testDefect": true})))
            }
            other => out(format!("gen/repair/refused: no tool {other}"), true, None),
        }
    }
}
