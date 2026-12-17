//! The IR writer's asks (FS-WRITE-04) and the program that filters and orders them (FS-WRITE-05).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Diagnostic, RuleId};
use sherpa_brief::model::{By, Question};
use sherpa_brief::{Brief, EntryId, Link, Turn, TurnBody};

/// An ask whose `about` names no entry of the brief (FS-WRITE-05).
pub const UNKNOWN_ABOUT: RuleId = RuleId::new("ask/unknown-about");

/// One option of an ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskOption {
    /// The option.
    pub text: String,
    /// What it leads to.
    pub consequence: String,
}

/// An ask of the IR writer (FS-WRITE-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    /// The brief entries it is about.
    pub about: Vec<String>,
    /// The kinds or element names the answer affects.
    #[serde(default)]
    pub affects: Vec<String>,
    /// The question.
    pub question: String,
    /// Zero or two to four options.
    #[serde(default)]
    pub options: Vec<AskOption>,
    /// Why it is asked.
    pub why: String,
}

impl Ask {
    /// The `about` set.
    #[must_use]
    pub fn about_set(&self) -> BTreeSet<String> {
        self.about.iter().cloned().collect()
    }

    /// The `affects` set.
    #[must_use]
    pub fn affects_set(&self) -> BTreeSet<String> {
        self.affects.iter().cloned().collect()
    }

    /// The question turn `n` of the clarify link, `by` the asker (FS-WRITE-06): its `about`, its
    /// options as their text followed by their consequence.
    #[must_use]
    pub fn to_turn(&self, n: u32, by: By) -> Turn {
        let options: Vec<String> = self
            .options
            .iter()
            .map(|o| format!("{}: {}", o.text, o.consequence))
            .collect();
        let mut text = self.question.clone();
        for (i, o) in options.iter().enumerate() {
            let _ = write!(text, "\n{}. {o}", i + 1);
        }
        Turn {
            n,
            by,
            body: TurnBody::Question(Question {
                text,
                topic: None,
                about: self.about.clone(),
                affects: self.affects.clone(),
                options,
                proposed: None,
                settled: std::collections::BTreeMap::new(),
                flag: None,
            }),
        }
    }
}

/// The JSON Schema of one ask: zero or two to four options (FS-WRITE-04).
#[must_use]
pub fn ask_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["about", "question", "why"],
        "properties": {
            "about": {"type": "array", "minItems": 1, "items": {"type": "string"}},
            "affects": {"type": "array", "items": {"type": "string"}},
            "question": {"type": "string", "minLength": 1},
            "options": {
                "type": "array",
                "maxItems": 4,
                "anyOf": [{"maxItems": 0}, {"minItems": 2}],
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["text", "consequence"],
                    "properties": {
                        "text": {"type": "string", "minLength": 1},
                        "consequence": {"type": "string", "minLength": 1}
                    }
                }
            },
            "why": {"type": "string", "minLength": 1}
        }
    })
}

/// The schema of the pre-flight answer: asks, and no file (FS-WRITE-03).
#[must_use]
pub fn preflight_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["ask"],
        "properties": {"ask": {"type": "array", "items": ask_schema()}}
    })
}

/// An ask dropped by the filter, with the ask it repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// The ask dropped.
    pub ask: Ask,
    /// The question it repeats: a turn of the flow's links, or an earlier ask of the pass.
    pub repeats: String,
}

/// What the filter kept and dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filtered {
    /// The asks kept, in order.
    pub kept: Vec<Ask>,
    /// The asks dropped.
    pub dropped: Vec<Dropped>,
}

/// The asks of the flow already answered, with where: every question of the flow's clarify links
/// that has an answer after it.
#[must_use]
pub fn answered_asks(links: &[&Link]) -> Vec<(BTreeSet<String>, BTreeSet<String>, String)> {
    let mut out = Vec::new();
    for link in links {
        let open = super::clarify::unanswered(link);
        for t in &link.turns {
            if let TurnBody::Question(q) = &t.body
                && !open.contains(&t.n)
            {
                out.push((
                    q.about.iter().cloned().collect(),
                    q.affects.iter().cloned().collect(),
                    format!("{}:{}", link.id, t.n),
                ));
            }
        }
    }
    out
}

/// The program filter (FS-WRITE-05). Refuses every ask when one names no entry of `brief`
/// (`ask/unknown-about`, one diagnostic per bad ask); drops an ask whose `about` and `affects` sets
/// equal those of an answered ask or of an earlier ask of the pass; orders the rest by the number
/// of elements and kinds they affect, most first, then by their first `about` ID.
///
/// # Errors
///
/// The `ask/unknown-about` diagnostics when an ask names no entry of the brief.
pub fn filter(
    asks: Vec<Ask>,
    brief: &Brief,
    answered: &[(BTreeSet<String>, BTreeSet<String>, String)],
) -> Result<Filtered, Vec<Diagnostic>> {
    let known: BTreeSet<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    let bad: Vec<Diagnostic> = asks
        .iter()
        .enumerate()
        .flat_map(|(i, a)| {
            a.about
                .iter()
                .filter(|id| !known.contains(*id))
                .map(move |id| {
                    Diagnostic::error(UNKNOWN_ABOUT)
                        .pointer(format!("/ask/{i}/about"))
                        .with("about", id.clone())
                })
        })
        .collect();
    if !bad.is_empty() {
        return Err(bad);
    }
    let mut out = Filtered::default();
    for (i, ask) in asks.into_iter().enumerate() {
        let key = (ask.about_set(), ask.affects_set());
        let repeats = answered
            .iter()
            .find(|(a, f, _)| (a, f) == (&key.0, &key.1))
            .map(|(_, _, at)| at.clone())
            .or_else(|| {
                out.kept
                    .iter()
                    .position(|k| (k.about_set(), k.affects_set()) == key)
                    .map(|j| format!("ask {j} of this pass (ask {i} repeats it)"))
            });
        match repeats {
            Some(repeats) => out.dropped.push(Dropped { ask, repeats }),
            None => out.kept.push(ask),
        }
    }
    out.kept.sort_by(|a, b| {
        b.affects
            .len()
            .cmp(&a.affects.len())
            .then_with(|| first_about(a).cmp(&first_about(b)))
    });
    Ok(out)
}

/// The first `about` ID, ordered as entry IDs are (section, then number).
fn first_about(ask: &Ask) -> (Option<EntryId>, String) {
    let first = ask.about.first().cloned().unwrap_or_default();
    (first.parse().ok(), first)
}

/// A timestamp-free description of an ask for the run log.
#[must_use]
pub fn describe(ask: &Ask) -> Value {
    json!({"about": ask.about, "affects": ask.affects, "question": ask.question})
}
