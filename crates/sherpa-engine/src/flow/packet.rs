//! The green-light packet (FS-FLOW-29, 07 FS-GATE-50): its object, whose hash the green light is
//! bound to, and its text, in words before its References. Two stagings of equal inputs give equal
//! bytes: nothing in it depends on the clock, on a drawn ID or on the machine.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, Hashed, RecordId};

use crate::gate::GateError;
use crate::gate::language::LanguageRule;
use crate::gate::packet::packets_dir;
use crate::gate::unread::Unread;

/// One IR file the green light freezes (FS-FLOW-29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Freezes {
    /// The IR file.
    pub ir: String,
    /// Its title, as a person reads it.
    pub title: String,
    /// The version frozen.
    pub version: String,
    /// The content hash frozen.
    pub hash: Hash,
    /// The level it was opened at, from the version it came from; none for a new file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

/// One thing clarified during the flow, in the order a person met it (FS-FLOW-29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clarified {
    /// Who asked: `irWriter`, `harmonise`, `reviser`, `judge`, `evaluator`, `failure`, ….
    pub source: String,
    /// The question, in words.
    pub question: String,
    /// The answer.
    pub answer: String,
    /// Where the answer comes from: a person's answer (with the person), a brief statement, a team
    /// rule, a convention, the decision log, a pack, a program's check.
    pub provenance: String,
    /// The IDs it is about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
}

/// What a person's file of a code flow becomes at the green light (FS-FLOW-47).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fate {
    /// The target.
    pub target: String,
    /// The path in the target's tree.
    pub path: String,
    /// `kept` (a person unit), `engine` (the engine's bytes), or `start` (the implementer starts
    /// from the person's bytes).
    pub fate: String,
}

/// The green-light packet's object (FS-FLOW-29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GreenLightPacket {
    /// The flow.
    pub flow: RecordId,
    /// The request, intent or edit, in the person's words.
    pub title: String,
    /// The attempt.
    pub attempt: u32,
    /// Each IR file it freezes, in freeze order.
    pub freezes: Vec<Freezes>,
    /// Each code hash per IR file and target (FS-GEN-15), `<ir>@<target>`.
    pub code: BTreeMap<String, Hash>,
    /// The targets generated.
    pub targets: Vec<String>,
    /// The confirmed brief's hash, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<Hash>,
    /// What was clarified, in the order a person met it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clarified: Vec<Clarified>,
    /// What no judge read, per IR file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unread: BTreeMap<String, Unread>,
    /// The fates of a person's files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fates: Vec<Fate>,
    /// G2's status per IR file.
    pub g2: BTreeMap<String, String>,
    /// G3's status per `<ir>@<target>` in the copy.
    pub g3: BTreeMap<String, String>,
    /// G4's result per composition: complete or not.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub g4: BTreeMap<String, bool>,
    /// The shadow policy's verdict per IR file (07 FS-GATE-39).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub policy: BTreeMap<String, String>,
    /// The evaluator's answered items, as clarified items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evaluator: Vec<Clarified>,
}

impl Hashed for GreenLightPacket {
    const PURPOSE: &'static str = "green-light-packet/1";
}

fn phrase(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("one {one}")
    } else {
        format!("{n} {many}")
    }
}

/// A provenance as a person reads it: the person's name without their address, which the
/// references keep.
fn in_words(provenance: &str) -> String {
    match (provenance.find('<'), provenance.rfind('>')) {
        (Some(a), Some(b)) if a < b => {
            format!("{}{}", provenance[..a].trim_end(), &provenance[b + 1..])
        }
        _ => provenance.to_owned(),
    }
}

fn source_words(source: &str) -> &'static str {
    match source {
        "irWriter" => "The writer of the specification asked",
        "harmonise" => "A check of the brief asked",
        "reviser" => "The reviser asked",
        "judge" => "A reviewer of the specification asked about one of its parts",
        "evaluator" => "The evaluator could not confirm something and asked",
        "policy" => "The policy check asked",
        "failure" => "A program failed and the flow asked",
        "personCode" => "The flow asked about code people own",
        _ => "The flow asked",
    }
}

impl GreenLightPacket {
    /// Its hash: what the green light is bound to.
    ///
    /// # Errors
    ///
    /// [`GateError`] when it has no canonical form.
    pub fn hash(&self) -> Result<Hash, GateError> {
        Ok(sherpa_base::hash_of(self)?)
    }

    /// Its text (FS-FLOW-29): what the change does; what was clarified; what the green light
    /// freezes and generates and what the programs checked; what the evaluator asked; what no
    /// judge read; the references.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::from("# The green light\n\nWhat the change does\n\n");
        let _ = writeln!(out, "{}\n", self.title.trim());
        out.push_str("What was clarified\n\n");
        if self.clarified.is_empty() {
            out.push_str("Nothing needed a person's answer during the flow.\n\n");
        }
        let rule = LanguageRule::new();
        for (n, c) in self.clarified.iter().enumerate() {
            let line = format!(
                "- {}: {} The answer was: {} ({})",
                source_words(&c.source),
                c.question.trim(),
                c.answer.trim(),
                in_words(&c.provenance)
            );
            // A question or answer that quotes the specification is kept word for word in the
            // references; the body says only who asked and who answered (07 FS-GATE-50).
            if rule.check_text(&line).is_empty() {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(
                    out,
                    "- {}; it quotes the specification, so its words are under clarified item {} in the references ({}).",
                    source_words(&c.source),
                    n + 1,
                    in_words(&c.provenance)
                );
            }
        }
        if !self.clarified.is_empty() {
            out.push('\n');
        }
        out.push_str("What the green light freezes and generates\n\n");
        for f in &self.freezes {
            let level = match f.level.as_deref() {
                Some("major") => " as a breaking change",
                Some(_) => " as a new version",
                None => " as a new file",
            };
            let _ = writeln!(out, "- {}, version {}{}", f.title, f.version, level);
        }
        let _ = writeln!(
            out,
            "\nThe code is generated for {} and checked there: {} of code, each built and tested.",
            phrase(self.targets.len(), "platform", "platforms"),
            phrase(self.code.len(), "part", "parts"),
        );
        let passed = self.g3.values().filter(|s| *s == "pass").count();
        let _ = writeln!(
            out,
            "The checks of the code passed on {} of {}.",
            passed,
            self.g3.len()
        );
        if !self.g4.is_empty() {
            let complete = self.g4.values().all(|c| *c);
            let _ = writeln!(
                out,
                "The app as a whole was checked on every platform{}.",
                if complete {
                    " and behaves alike"
                } else {
                    " and is not complete"
                }
            );
        }
        for f in &self.fates {
            let _ = writeln!(
                out,
                "- A file a person changed stays {}.",
                match f.fate.as_str() {
                    "kept" => "as the person wrote it",
                    "start" => "the start of the code the engine writes",
                    _ => "the engine's",
                }
            );
        }
        self.asked_and_unread(&mut out);
        self.references(&mut out);
        out
    }

    fn asked_and_unread(&self, out: &mut String) {
        out.push_str("\nWhat the evaluator asked\n\n");
        if self.evaluator.is_empty() {
            out.push_str("The evaluator asked nothing.\n");
        }
        let rule = LanguageRule::new();
        for c in &self.evaluator {
            let line = format!(
                "- {} The answer was: {}",
                c.question.trim(),
                c.answer.trim()
            );
            if rule.check_text(&line).is_empty() {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(
                    out,
                    "- The evaluator asked about something it could not confirm; the answer was: {}.",
                    if c.answer.trim().starts_with("yes") {
                        "yes"
                    } else {
                        "no"
                    }
                );
            }
        }
        out.push_str("\nWhat no reviewer read\n\n");
        let unread: Vec<&Unread> = self.unread.values().collect();
        if unread.is_empty() {
            out.push_str("Every part was read by a reviewer.\n");
        }
        let compositions = unread.iter().filter(|u| u.composition).count();
        if compositions > 0 {
            let _ = writeln!(
                out,
                "- No reviewer of features reads {}.",
                phrase(compositions, "app shell", "app shells")
            );
        }
        let originless: usize = unread.iter().map(|u| u.originless.len()).sum();
        if originless > 0 {
            let _ = writeln!(
                out,
                "- {} no statement of the brief asks for.",
                phrase(originless, "part has", "parts have")
            );
        }
    }

    fn references(&self, out: &mut String) {
        out.push_str("\nReferences\n\n");
        let _ = writeln!(out, "- flow {} attempt {}", self.flow, self.attempt);
        for f in &self.freezes {
            let _ = writeln!(out, "- {} {} {}", f.ir, f.version, f.hash);
        }
        for (k, h) in &self.code {
            let _ = writeln!(out, "- code {k} {h}");
        }
        let rule = LanguageRule::new();
        for (n, c) in self.clarified.iter().enumerate() {
            let line = format!("- {}: {} {}", c.source, c.question.trim(), c.answer.trim());
            if !rule.check_text(&line).is_empty() {
                let _ = writeln!(
                    out,
                    "- clarified item {}: {}; question: {}; answer: {}",
                    n + 1,
                    c.source,
                    c.question.trim(),
                    c.answer.trim()
                );
            }
        }
        for c in self.clarified.iter().chain(&self.evaluator) {
            if !c.about.is_empty() {
                let _ = writeln!(out, "- {} about {}", c.source, c.about.join(", "));
            }
        }
        for (ir, u) in &self.unread {
            if !u.originless.is_empty() {
                let _ = writeln!(out, "- unread in {ir}: {}", u.originless.join(", "));
            }
        }
    }

    /// Writes the object and the text to the flow's `packets/` folder; writing an already staged
    /// packet changes nothing. Returns its hash.
    ///
    /// # Errors
    ///
    /// `packet/language` when the text is not in words; a write error.
    pub fn stage(&self, root: &Path, rule: &LanguageRule) -> Result<Hash, GateError> {
        let text = self.text();
        let found = rule.check_text(&text);
        if !found.is_empty() {
            return Err(GateError::Language(found));
        }
        let hash = self.hash()?;
        let dir = packets_dir(&self.flow);
        let name = hash.short(64);
        let json = serde_json::to_string_pretty(self)? + "\n";
        for (ext, bytes) in [("json", json.as_bytes()), ("md", text.as_bytes())] {
            let path = root.join(format!("{dir}/{name}.{ext}"));
            if std::fs::read(&path).is_ok_and(|b| b == bytes) {
                continue;
            }
            sherpa_store::write_atomic(&path, bytes)?;
        }
        Ok(hash)
    }
}

/// The staged green-light packet `hash` of flow `flow`, when it reads.
#[must_use]
pub fn read(root: &Path, flow: &RecordId, hash: &Hash) -> Option<GreenLightPacket> {
    let path = root.join(format!("{}/{}.json", packets_dir(flow), hash.short(64)));
    let text = std::fs::read_to_string(path).ok()?;
    let packet: GreenLightPacket = serde_json::from_str(&text).ok()?;
    (packet.hash().ok().as_ref() == Some(hash)).then_some(packet)
}
