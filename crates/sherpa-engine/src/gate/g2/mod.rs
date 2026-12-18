//! G2, the gate on an IR draft (FS-GATE-29…36): (1) the program checks of the IR, its scenarios
//! and its mutants; (2) the verifier's fact, rule, coverage and trace checks; (3) the probe's two
//! readings per target; (4) the blind-scenario judge; (5) the intent judge; (6) the high-risk
//! reviewer. A composition is checked by layers 1, 5 and 6; a domain or port file by 1, 2 and 6.
//!
//! G2 reads committed records only (FS-GATE-04) and never changes the draft (FS-GATE-01). Its
//! findings are kept in `.sherpa/findings/G2-<ir>.yaml` with their answers and the counts of the
//! model-only loop around it (FS-GATE-11, FS-GATE-12); its judge calls in the verdict record of
//! the draft hash, replayed with no call (FS-GATE-20…22). A question is asked of the flow and
//! answered by `finding.decide` ([`crate::gate::decide`]); one about the brief only is handed back
//! for a clarify link (FS-GATE-15).

mod blind;
mod intent;
pub(crate) mod locate;
mod probe;
pub mod program;
mod risk;
mod verifier;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use sherpa_base::{Diagnostic, Hash, IdSource, RecordId, RuleId};
use sherpa_brief::Brief;
use sherpa_ir::Kind as IrKind;
use sherpa_ir::project::Snapshot;
use sherpa_model::{Block, Gate, Message, Runner, Speaker};

use super::GateError;
use super::finding::{CHANGE, Drops, Finding, KEEP, Severity, State};
use super::judge::{self, Check, CheckEntry, Parse};
use super::language::LanguageRule;
use super::records::{
    self, Entry, FindingsRecord, ProgramEvidence, Review, VerdictRecord, VerdictTag, mode_key,
};
use super::result::{self as gate_result, GateResult, LayerKind, LayerResult, Layers, Provenance};
use crate::interview::Settings;
use locate::Ctx;
pub use probe::{GUESS, counts as guess_counts};
pub(crate) use risk::AREAS as RISK_AREAS;

/// The layers of G2 on a feature, in order (FS-GATE-29).
pub const LAYERS: [(&str, LayerKind); 6] = [
    ("program", LayerKind::Program),
    ("verifier", LayerKind::Judge),
    ("probe", LayerKind::Judge),
    ("blind", LayerKind::Judge),
    ("intent", LayerKind::Judge),
    ("risk", LayerKind::Judge),
];

/// The draft G2 is asked to run on is not a working file of the project.
pub const NO_SUBJECT: RuleId = RuleId::new("gate/subject");
/// A finding a person asked to change, raised again on the element as it was (FS-GATE-14).
pub const ASKED_CHANGE: &str = "gate/asked-change";

/// The layers G2 runs on a file of `kind` (FS-GATE-29, Q-GATE-5): every layer on a feature;
/// program, intent and risk on a composition; program, verifier and risk on a domain or port file.
#[must_use]
pub fn layers_for(kind: IrKind) -> Vec<(&'static str, LayerKind)> {
    let names: &[&str] = match kind {
        IrKind::Feature => &["program", "verifier", "probe", "blind", "intent", "risk"],
        IrKind::Composition => &["program", "intent", "risk"],
        IrKind::Domain | IrKind::Port => &["program", "verifier", "risk"],
    };
    LAYERS
        .iter()
        .filter(|(n, _)| names.contains(n))
        .copied()
        .collect()
}

/// G2's bounds and threshold, from the project's `limits` (FS-GATE-11, FS-GATE-12, FS-SEM-34).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Reviser rounds on a blocking finding before it is asked.
    pub finding_rounds: u32,
    /// Reviews of one draft version before its blocking findings are asked.
    pub g2_reviews: u32,
    /// Reviser questions on one draft before its blocking findings are asked.
    pub reviser_questions: u32,
    /// The mutation score threshold, in thousandths.
    pub mutation_score: u32,
    /// The walk indexes the mutation search draws (FS-SEM-50).
    pub search: usize,
}

impl Limits {
    /// The limits of `settings`, with the default search size.
    #[must_use]
    pub const fn from_settings(settings: &Settings) -> Self {
        Self {
            finding_rounds: settings.finding_rounds,
            g2_reviews: settings.g2_reviews,
            reviser_questions: settings.reviser_questions,
            mutation_score: settings.mutation_score,
            search: sherpa_sem::propose::SEARCH_INDEXES,
        }
    }

    /// The threshold as a share.
    #[must_use]
    pub fn threshold(&self) -> f64 {
        f64::from(self.mutation_score) / 1000.0
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::from_settings(&Settings::default())
    }
}

/// What G2 needs to run.
pub struct G2<'a> {
    /// The project.
    pub root: &'a Path,
    /// The model calls.
    pub runner: &'a Runner,
    /// Where finding IDs are drawn.
    pub ids: &'a dyn IdSource,
    /// The bounds and threshold.
    pub limits: Limits,
    /// The project's targets, in order.
    pub targets: Vec<String>,
    /// Subject hashes whose verdict records are kept when a newer one is written (FS-GATE-22).
    pub keep: BTreeSet<Hash>,
    /// Whether the judge layers run: not for a rename, which changes no meaning and makes no
    /// model call (08 FS-FLOW-20).
    pub judges: bool,
}

/// The draft G2 runs on, and what it rests on.
pub struct Subject<'a> {
    /// The draft's IR ID.
    pub ir: &'a str,
    /// The brief at its current hash.
    pub brief: &'a Brief,
    /// Whether the brief's current hash is confirmed and clean in harmonise (FS-GATE-30).
    pub brief_confirmed: bool,
    /// The drafts of the same flow, by IR ID (FS-GATE-30, `gate/provider`).
    pub drafts: &'a BTreeSet<String>,
    /// The flow that asks its questions.
    pub flow: Option<RecordId>,
}

/// What a run of G2 gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The result, with each finding's ID and state.
    pub result: GateResult,
    /// What the judges' merges dropped, by reason.
    pub dropped: Drops,
    /// The questions whose `about` names only brief entries, still to be routed to a clarify link
    /// (FS-GATE-15).
    pub to_route: Vec<Finding>,
    /// The reviews counted for the draft's version (FS-GATE-12).
    pub reviews: u32,
}

/// The title of the element `id` of `data`, nested or not.
pub(crate) fn element_title(data: &serde_json::Value, id: &str) -> Option<String> {
    fn walk(v: &serde_json::Value, id: &str) -> Option<String> {
        match v {
            serde_json::Value::Object(m) => {
                if m.get("id").and_then(serde_json::Value::as_str) == Some(id)
                    && let Some(t) = m.get("title").and_then(serde_json::Value::as_str)
                {
                    return Some(t.to_owned());
                }
                m.values().find_map(|x| walk(x, id))
            }
            serde_json::Value::Array(a) => a.iter().find_map(|x| walk(x, id)),
            _ => None,
        }
    }
    walk(data, id)
}

/// One message holding `blocks`.
pub(crate) fn message(blocks: Vec<Block>) -> Vec<Message> {
    vec![Message {
        speaker: Speaker::User,
        blocks,
    }]
}

/// Runs `built` together and returns each check's entry (FS-GATE-21).
fn run_checks(
    runner: &Runner,
    built: &[(Check, Box<Parse<'_>>)],
    replay: &dyn Fn(&Hash) -> Option<CheckEntry>,
) -> Result<Vec<judge::Ran>, GateError> {
    let checks: Vec<(Check, &Parse<'_>)> =
        built.iter().map(|(c, p)| (c.clone(), p.as_ref())).collect();
    judge::run(runner, &checks, replay)
}

/// The reviser's questions the flow asked on `ir` (FS-GATE-12).
fn reviser_questions(root: &Path, ir: &str, flow: Option<RecordId>) -> u32 {
    let n = crate::write::questions::read(root, ir).map_or(0, |f| {
        f.questions
            .iter()
            .filter(|q| flow.is_none_or(|id| q.flow == id))
            .count()
    });
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The words of a finding's question (FS-GATE-13, FS-GATE-49, FS-GATE-50): what it is about in
/// words, then its References block with the identifiers.
fn question_text(
    f: &Finding,
    entry: Option<&Entry>,
    limits: &Limits,
    rule: &LanguageRule,
) -> String {
    let why = f.evidence.why.trim();
    // A judge's reason is in words when it passes the language rule; otherwise it goes to the
    // References block, where identifiers belong (FS-GATE-49).
    let in_words = !why.is_empty() && rule.check_text(why).is_empty();
    let because = if in_words {
        format!(" {why}")
    } else {
        String::new()
    };
    let words = match f.key.check() {
        program::ASSUMPTION => format!(
            "The specification assumes something about the world that nobody has confirmed:{because} Keep it as an assumption, or change the specification?"
        ),
        program::PROPOSALS => {
            "Some behaviour of this part of the app is tested by no scenario. The engine proposes scenarios that test it, the most useful first. Add them?".to_owned()
        }
        program::SURVIVOR => {
            "A change to the behaviour that no scenario notices could not be told apart by any proposed scenario. Describe a scenario that tells it apart, or declare that it changes nothing a person can see.".to_owned()
        }
        program::PROGRAM => {
            "A program check of the specification still fails after the reviser's rounds. Should the specification change?".to_owned()
        }
        _ => format!("A reviewer of the specification asked about one of its parts.{because}"),
    };
    let escalated =
        entry.is_some_and(|e| e.escalated) || f.evidence.program.as_deref() == Some(ASKED_CHANGE);
    let mut text = if escalated {
        format!(
            "The reviser could not settle this finding within the rounds it is allowed, so a person decides. {words}"
        )
    } else {
        words
    };
    text.push_str("\n\nReferences\n");
    let _ = writeln!(text, "- finding: {}", f.key);
    let _ = writeln!(text, "- about: {}", f.about.join(", "));
    if !f.elements.is_empty() {
        let _ = writeln!(text, "- elements: {}", f.elements.join(", "));
    }
    if !why.is_empty() && !in_words {
        let _ = writeln!(text, "- reason: {why}");
    }
    if let Some(role) = f.role {
        let _ = writeln!(text, "- judge: {}", role.as_str());
    }
    let _ = writeln!(
        text,
        "- evidence: {}",
        if f.verified { "verified" } else { "unverified" }
    );
    for q in &f.evidence.quotes {
        let _ = writeln!(text, "- quote of {}: {}", q.source, q.text);
    }
    if let Some(p) = &f.evidence.program {
        let _ = writeln!(text, "- program: {p}");
    }
    let _ = writeln!(text, "- raised: {}; merged: {}", f.raised, f.merged);
    if escalated {
        let _ = writeln!(
            text,
            "- bound: limits.findingRounds {}, limits.g2Reviews {}, limits.reviserQuestions {}",
            limits.finding_rounds, limits.g2_reviews, limits.reviser_questions
        );
        if let Some(r) = entry.and_then(|e| e.reviser.as_ref()) {
            let _ = write!(text, "- reviser: {}", r.answer);
            if let Some(q) = &r.quote {
                let _ = write!(text, ", quoting: {q}");
            }
            text.push('\n');
        }
    }
    let options = f.options.join(", ");
    let _ = writeln!(
        text,
        "- options: {options}; proposed: {}",
        f.proposed.as_deref().unwrap_or("none")
    );
    text
}

/// A title in words for a finding's entry (FS-REC-12).
fn title(f: &Finding) -> String {
    let what = match f.key.check() {
        program::PROGRAM => "A program check fails",
        program::ASSUMPTION => "An assumption nobody confirmed",
        program::PROPOSALS => "Proposed scenarios",
        program::SURVIVOR => "A change no scenario notices",
        "g2.unsupported" => "A fact its quote does not support",
        "g2.rule" => "A team rule or exclusion broken",
        "g2.uncovered" => "A brief entry not covered",
        "g2.untraced" => "An element its origin does not support",
        "g2.ambiguous" => "Two readings disagree",
        "g2.misread" => "A reading differs from the interpreter",
        "g2.guess" => "An implementer would have to guess",
        "g2.blind" => "A blind scenario expected otherwise",
        "g2.intent" => "The brief and the behaviour differ",
        "g2.risk" => "A high-risk review finding",
        _ => "A finding",
    };
    what.to_owned()
}

impl G2<'_> {
    /// Runs G2 on `subject` (FS-GATE-29): its layers in order under the stop rule, its findings
    /// reconciled with the record, its open questions asked of the flow, its records written.
    ///
    /// # Errors
    ///
    /// [`GateError`] when the project or a record does not read, a call stops, a question fails
    /// the language rule (nothing is written then) or a record cannot be written.
    pub fn run(&self, subject: &Subject<'_>) -> Result<Outcome, GateError> {
        self.run_as(subject, super::Records::All)
    }

    /// Runs G2 on `subject` outside any flow (a person's `gate.run`): the same layers, nothing
    /// asked, no findings record written, and a verdict record only when a judge check was called
    /// ([`super::Records::Called`]).
    ///
    /// # Errors
    ///
    /// As [`G2::run`].
    pub fn check(&self, subject: &Subject<'_>) -> Result<Outcome, GateError> {
        self.run_as(subject, super::Records::Called)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the layers in order, then the settling, asking and recording of their findings"
    )]
    fn run_as(
        &self,
        subject: &Subject<'_>,
        records_mode: super::Records,
    ) -> Result<Outcome, GateError> {
        // The project as it is, for the program layer; as G2 reviewed it, for the judges and
        // the result, outside a flow on a frozen file ([`as_reviewed`]).
        let held = Snapshot::read(self.root)?;
        let reviewed = (records_mode == super::Records::Called)
            .then(|| as_reviewed(&held, subject.ir))
            .flatten();
        let snapshot = reviewed.as_ref().unwrap_or(&held);
        let no_subject = || {
            GateError::Record(Box::new(
                Diagnostic::error(NO_SUBJECT).with("ir", subject.ir),
            ))
        };
        let entry = snapshot.working.get(subject.ir).ok_or_else(no_subject)?;
        let held_entry = held.working.get(subject.ir).ok_or_else(no_subject)?;
        let hash = sherpa_ir::hash::data_hash(&entry.data)?;
        let ctx = Ctx {
            snapshot,
            entry,
            ir: subject.ir,
            brief: subject.brief,
            hash,
            targets: &self.targets,
        };
        let held_ctx = Ctx {
            snapshot: &held,
            entry: held_entry,
            ir: subject.ir,
            brief: subject.brief,
            hash: sherpa_ir::hash::data_hash(&held_entry.data)?,
            targets: &self.targets,
        };
        let mut held_sink = Vec::new();
        let held_links = sherpa_ir::link::link(&held, &mut held_sink);
        let mut record = records::read_findings(self.root, Gate::G2, subject.ir)?
            .unwrap_or_else(|| FindingsRecord::new(Gate::G2, subject.ir, hash));
        let previous = records::verdicts(self.root, Gate::G2, subject.ir);
        let replay = |k: &Hash| records::find_check(&previous, k);
        let mut sink = Vec::new();
        let links = sherpa_ir::link::link(snapshot, &mut sink);
        let applicable = layers_for(entry.ir.kind());
        let has = |name: &str| self.judges && applicable.iter().any(|(n, _)| *n == name);
        let mut layers = Layers::new();
        let mut entries: Vec<CheckEntry> = Vec::new();
        let mut dropped = Drops::new();
        let mut evidence = ProgramEvidence::default();
        layers.run::<GateError>("program", LayerKind::Program, || {
            let l1 = program::run(self.root, &held_ctx, &held_links, subject, &self.limits);
            evidence = l1.evidence;
            Ok(gate_result::Ran {
                findings: l1.findings,
                provenance: Provenance::Deterministic,
            })
        })?;
        if has("verifier") {
            layers.run::<GateError>("verifier", LayerKind::Judge, || {
                let built = verifier::checks(&ctx, self.root, self.runner)?;
                let ran = run_checks(self.runner, &built, &replay)?;
                Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
            })?;
        }
        if has("probe") {
            layers.run::<GateError>("probe", LayerKind::Judge, || {
                let built = probe::checks(&ctx, &links, self.root, self.runner)?;
                let ran = run_checks(self.runner, &built.checks, &replay)?;
                Ok(probe::layer(&ran, &built, &mut entries))
            })?;
        }
        if has("blind") {
            layers.run::<GateError>("blind", LayerKind::Judge, || {
                let built = blind::checks(&ctx, &links, self.root, self.runner)?;
                let ran = run_checks(self.runner, &built, &replay)?;
                let (out, scenarios) = blind::layer(&ran, &mut entries, &mut dropped);
                evidence.blind = scenarios;
                Ok(out)
            })?;
        }
        if has("intent") {
            layers.run::<GateError>("intent", LayerKind::Judge, || {
                let built = intent::checks(&ctx, &links, self.root, self.runner)?;
                let ran = run_checks(self.runner, &built, &replay)?;
                Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
            })?;
        }
        if has("risk") {
            layers.run::<GateError>("risk", LayerKind::Judge, || {
                if !risk::applies(&ctx) {
                    return Ok(gate_result::Ran {
                        findings: Vec::new(),
                        provenance: Provenance::Deterministic,
                    });
                }
                let built = risk::checks(&ctx, self.runner)?;
                let ran = run_checks(self.runner, &built, &replay)?;
                Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
            })?;
        }

        // The review count (FS-GATE-12): one per draft hash whose judge layers ran.
        let version = entry.ir.header().version.to_string();
        let reviewed = layers
            .done()
            .iter()
            .any(|l| l.kind == LayerKind::Judge && l.status != super::Status::NotRun);
        let review = Review {
            version: version.clone(),
            hash,
        };
        if reviewed && !record.reviews.contains(&review) {
            record.reviews.push(review);
        }
        let reviews = record.reviews_of(&version);
        let bound = reviews >= self.limits.g2_reviews
            || reviser_questions(self.root, subject.ir, subject.flow)
                >= self.limits.reviser_questions;

        // Dress each finding and settle it against the answers and the loop's bounds.
        let mut escalate: BTreeSet<String> = BTreeSet::new();
        for f in layers
            .done_mut()
            .iter_mut()
            .flat_map(|l| l.findings.iter_mut())
        {
            dress(&ctx, f);
            let element_hash = element_hash(&ctx, f, &evidence);
            if settle(&record, f, element_hash, &self.limits, bound) {
                escalate.insert(f.key.to_string());
            }
        }
        {
            let mut all: Vec<&mut Finding> = layers
                .done_mut()
                .iter_mut()
                .flat_map(|l| l.findings.iter_mut())
                .collect();
            record.reconcile(
                hash,
                &mut all,
                &|f| element_hash(&ctx, f, &evidence),
                &title,
                self.ids,
            );
        }
        settle_routed(self.root, &mut record);
        for key in &escalate {
            if let Some(e) = record.get_mut(key) {
                e.escalated = true;
                if matches!(e.state, State::ToChange | State::Kept | State::Asked) {
                    // Asked again, with the reviser's side beside the judge's (FS-GATE-11).
                    e.state = State::Open;
                }
            }
        }

        // Ask every open question of the flow, after every text passed the language rule.
        let rule = language_rule(&ctx);
        let mut asked: Vec<(String, String)> = Vec::new();
        let mut to_route = Vec::new();
        let mut problems = Vec::new();
        for f in layers.done().iter().flat_map(|l| l.findings.iter()) {
            let Some(e) = record.get(f.key.as_str()) else {
                continue;
            };
            if f.severity != Severity::Question || !matches!(e.state, State::Open | State::Asked) {
                continue;
            }
            if e.state == State::Asked && e.question.is_some() {
                continue;
            }
            let text = question_text(f, Some(e), &self.limits, &rule);
            problems.extend(rule.check_text(&text));
            if brief_only(&ctx, f) && e.routed.is_none() {
                to_route.push(f.clone());
            }
            asked.push((f.key.to_string(), text));
        }
        if !problems.is_empty() {
            return Err(GateError::Language(problems));
        }
        for (key, text) in asked {
            if let Some(e) = record.get_mut(&key) {
                e.state = State::Asked;
                e.flow = subject.flow.or(e.flow);
                e.question = Some(text);
            }
        }
        set_states(&record, layers.done_mut());
        layers.restatus();
        let layer_results = layers.into_layers();
        let status = GateResult::status_of(&layer_results, &[]);
        let result = GateResult {
            gate: Gate::G2,
            mode: None,
            subject: subject.ir.to_owned(),
            subject_hash: hash,
            status,
            overdue: Vec::new(),
            layers: layer_results,
        };
        evidence.brief = Some(subject.brief.hash()?);
        if records_mode.findings() {
            records::write_findings(self.root, &record)?;
        }
        if records_mode.verdict(&result) {
            self.write_verdict(&result, entries, evidence)?;
        }
        Ok(Outcome {
            result,
            dropped,
            to_route,
            reviews,
        })
    }

    fn write_verdict(
        &self,
        result: &GateResult,
        entries: Vec<CheckEntry>,
        evidence: ProgramEvidence,
    ) -> Result<(), GateError> {
        let old =
            records::read_verdict(self.root, Gate::G2, &result.subject, &result.subject_hash)?;
        let mut stored = strip(result);
        if let Some(before) = old.as_ref().and_then(|o| o.results.get(&mode_key(None))) {
            // A replayed layer keeps the provenance its calls were made with, so a run on
            // unchanged inputs changes no byte (FS-GATE-05).
            for layer in &mut stored.layers {
                if layer.provenance == Some(Provenance::Replayed)
                    && let Some(b) = before.layer(&layer.name)
                {
                    layer.provenance = b.provenance;
                }
            }
        }
        let mut results = BTreeMap::new();
        results.insert(mode_key(None), stored);
        let record = VerdictRecord {
            record: VerdictTag::Verdict,
            gate: Gate::G2,
            subject: result.subject.clone(),
            subject_hash: result.subject_hash,
            results,
            harmonise: None,
            checks: entries,
            independence: None,
            program: Some(evidence),
            code: None,
        };
        records::write_verdict(self.root, &record, &self.keep)
    }
}

/// The language rule for G2's questions: the brief's identifiers and the draft's and its
/// providers' element IDs (FS-GATE-49).
fn language_rule(ctx: &Ctx<'_>) -> LanguageRule {
    let mut ids: Vec<String> = sherpa_ir::names::nameables(&ctx.entry.ir)
        .into_iter()
        .map(|n| n.id)
        .collect();
    for r in &ctx.entry.ir.header().requires {
        if let Some(e) = ctx.snapshot.working.get(&r.ir) {
            ids.extend(sherpa_ir::names::nameables(&e.ir).into_iter().map(|n| n.id));
        }
    }
    LanguageRule::for_brief(ctx.brief).with_identifiers(ids)
}

/// Whether a finding's `about` names brief entries only (FS-GATE-15).
fn brief_only(ctx: &Ctx<'_>, f: &Finding) -> bool {
    !f.about.is_empty() && f.about.iter().all(|a| ctx.entry_id(a).is_some())
}

/// Sets a finding's `about` (FS-GATE-13): the file its first located element belongs to, or the
/// brief entries it names when it names no element, or the draft.
fn dress(ctx: &Ctx<'_>, f: &mut Finding) {
    let file = f.elements.iter().find_map(|e| ctx.file_of(e));
    f.about = if let Some(file) = file {
        vec![file]
    } else {
        let entries: Vec<String> = f
            .elements
            .iter()
            .filter(|e| ctx.entry_id(e).is_some())
            .cloned()
            .collect();
        if entries.is_empty() {
            vec![ctx.ir.to_owned()]
        } else {
            entries
        }
    };
}

/// The element hash of a finding (FS-GATE-07).
fn element_hash(ctx: &Ctx<'_>, f: &Finding, evidence: &ProgramEvidence) -> Hash {
    match f.key.check() {
        program::PROGRAM | program::ASSUMPTION | program::PROPOSALS | program::SURVIVOR => {
            program::element_hash(ctx, f, evidence)
        }
        _ => ctx.element_hash(&f.elements),
    }
}

/// Settles a finding against what the record holds (FS-GATE-11, FS-GATE-12, FS-GATE-14): an
/// answer that holds keeps a question asked no more; a `change` the reviser had its turn on and
/// left raised blocks as `gate/asked-change`; a blocking finding whose rounds or whose draft's
/// reviews are spent becomes a question proposing `change`. Returns whether it was escalated.
fn settle(
    record: &FindingsRecord,
    f: &mut Finding,
    element_hash: Hash,
    limits: &Limits,
    bound: bool,
) -> bool {
    if f.key.check() == program::PROGRAM {
        // A program's error blocks until the reviser fixes it; its bound asks a person on the
        // flow (06 FS-WRITE-27).
        return false;
    }
    let entry = record.get(f.key.as_str());
    let holding = entry.and_then(|e| e.holding(element_hash));
    let rounds = entry.map_or(0, |e| e.rounds);
    match holding.and_then(|g| g.chose.as_deref()) {
        Some(CHANGE) if rounds >= 1 => {
            f.severity = Severity::Blocking;
            f.verified = true;
            f.evidence.program = Some(ASKED_CHANGE.to_owned());
        }
        Some(_) => {
            f.severity = Severity::Question;
            return false;
        }
        None => {}
    }
    let spent = rounds >= limits.finding_rounds || entry.is_some_and(|e| e.escalated);
    if f.severity == Severity::Blocking && (spent || bound) {
        f.severity = Severity::Question;
        f.options = vec![KEEP.into(), CHANGE.into()];
        f.proposed = Some(CHANGE.into());
        return true;
    }
    false
}

/// A question routed to a clarify link is answered there: once the link has no question left
/// unanswered, the finding is kept (FS-GATE-15).
fn settle_routed(root: &Path, record: &mut FindingsRecord) {
    for e in &mut record.findings {
        let Some(link) = &e.routed else {
            continue;
        };
        if !matches!(e.state, State::Asked | State::Open) {
            continue;
        }
        let path = sherpa_brief::write::link_path(link, sherpa_brief::model::LinkKind::Clarify);
        let answered = std::fs::read_to_string(root.join(&path))
            .ok()
            .and_then(|t| sherpa_brief::load::read_link(&t, &path).value)
            .is_some_and(|l| crate::write::clarify::unanswered(&l).is_empty());
        if answered {
            e.state = State::Kept;
        }
    }
}

fn strip(result: &GateResult) -> GateResult {
    let mut out = result.clone();
    for f in out.layers.iter_mut().flat_map(|l| l.findings.iter_mut()) {
        *f = f.as_verdict();
    }
    out
}

fn set_states(record: &FindingsRecord, layers: &mut [LayerResult]) {
    for f in layers.iter_mut().flat_map(|l| l.findings.iter_mut()) {
        if let Some(e) = record.get(f.key.as_str()) {
            f.id = Some(e.id);
            f.state = Some(e.state);
            f.element_hash = Some(e.element_hash);
        }
    }
}

/// The result of G2 recorded for draft `ir` at its current data hash, with each finding's ID and
/// state from the findings record, or `not-run` when there is none (FS-GATE-05). A read.
///
/// # Errors
///
/// [`GateError`] when the project or a record does not read.
pub fn results(root: &Path, ir: &str) -> Result<GateResult, GateError> {
    let snapshot = Snapshot::read(root)?;
    let Some(entry) = snapshot.working.get(ir) else {
        return Err(GateError::Record(Box::new(
            Diagnostic::error(NO_SUBJECT).with("ir", ir),
        )));
    };
    let hash = sherpa_ir::hash::data_hash(&entry.data)?;
    let layers = layers_for(entry.ir.kind());
    let Some(record) = records::read_verdict(root, Gate::G2, ir, &hash)? else {
        return Ok(GateResult::not_run(Gate::G2, ir, hash, &layers));
    };
    let Some(mut result) = record.results.get(&mode_key(None)).cloned() else {
        return Ok(GateResult::not_run(Gate::G2, ir, hash, &layers));
    };
    if let Some(findings) = records::read_findings(root, Gate::G2, ir)? {
        set_states(&findings, &mut result.layers);
        for layer in &mut result.layers {
            if layer.status != super::Status::NotRun {
                layer.status = LayerResult::status_of(&layer.findings);
            }
        }
        result.status = GateResult::status_of(&result.layers, &[]);
    }
    Ok(result)
}

/// The brief hash G2's last run on `ir` at `hash` rested on, from its verdict record.
#[must_use]
pub fn ran_on(root: &Path, ir: &str, hash: &Hash) -> Option<Hash> {
    records::read_verdict(root, Gate::G2, ir, hash)
        .ok()
        .flatten()
        .and_then(|r| r.program)
        .and_then(|p| p.brief)
}

/// The open questions of G2 on `irs`, grouped by the file they are about, in the order of
/// FS-GATE-17: questions about the brief first, then the judges' by layer order. A read.
///
/// # Errors
///
/// [`GateError::Record`] when a findings record does not read.
pub fn open_questions(root: &Path, irs: &[String]) -> Result<Vec<(String, Vec<Entry>)>, GateError> {
    let mut brief: Vec<Entry> = Vec::new();
    let mut by_file: BTreeMap<String, Vec<(usize, Entry)>> = BTreeMap::new();
    for ir in irs {
        let Some(record) = records::read_findings(root, Gate::G2, ir)? else {
            continue;
        };
        for e in record.findings {
            if e.finding.severity != Severity::Question || e.state != State::Asked {
                continue;
            }
            if e.routed.is_some() {
                brief.push(e);
                continue;
            }
            let layer = layer_of(e.finding.key.check());
            let file = e
                .finding
                .about
                .first()
                .cloned()
                .unwrap_or_else(|| ir.clone());
            by_file.entry(file).or_default().push((layer, e));
        }
    }
    let mut out = Vec::new();
    if !brief.is_empty() {
        out.push(("brief".to_owned(), brief));
    }
    for (file, mut list) in by_file {
        list.sort_by_key(|(l, _)| *l);
        out.push((file, list.into_iter().map(|(_, e)| e).collect()));
    }
    Ok(out)
}

/// The layer a check belongs to, by order (FS-GATE-17).
fn layer_of(check: &str) -> usize {
    match check {
        "g2.unsupported" | "g2.rule" | "g2.uncovered" | "g2.untraced" => 1,
        "g2.ambiguous" | "g2.misread" | "g2.guess" => 2,
        "g2.blind" => 3,
        "g2.intent" => 4,
        "g2.risk" => 5,
        _ => 0,
    }
}

/// The project as G2 reviewed frozen file `ir` (reading of 2026-12-18 (M10)): G2 runs on drafts,
/// and freezing changes only `status` and `frozen` (the content hash is equal, 04 FS-IR-71). A
/// check of a frozen file outside a flow therefore shows the judges the draft it froze from, and
/// every working file frozen on the same act as the drafts they were beside, so the checks keep
/// their verdict keys and replay (FS-GATE-21). `None` when `ir` is not frozen; a file that does not
/// load back as a draft is left as it is.
fn as_reviewed(held: &Snapshot, ir: &str) -> Option<Snapshot> {
    let act = held
        .working
        .get(ir)?
        .ir
        .header()
        .frozen
        .as_ref()?
        .act
        .clone();
    let mut snapshot = held.clone();
    for (id, entry) in &held.working {
        let header = entry.ir.header();
        if header.status != sherpa_ir::model::Status::Frozen
            || header.frozen.as_ref().is_none_or(|f| f.act != act)
        {
            continue;
        }
        if let Some(draft) = as_draft(entry) {
            snapshot.working.insert(id.clone(), draft);
        }
    }
    Some(snapshot)
}

/// Frozen working file `entry` as the draft it froze from.
fn as_draft(entry: &sherpa_ir::project::Entry) -> Option<sherpa_ir::project::Entry> {
    let mut data = entry.data.clone();
    if let serde_json::Value::Object(map) = &mut data {
        map.insert(
            "status".to_owned(),
            serde_json::Value::String("draft".to_owned()),
        );
        map.remove("frozen");
    }
    let text = sherpa_text::to_yaml(&data).ok()?;
    let loaded = sherpa_ir::load::load(&text, &entry.path);
    let file = loaded.file?;
    let data = file.to_json().ok()?;
    Some(sherpa_ir::project::Entry {
        path: entry.path.clone(),
        text,
        tree: loaded.tree,
        ir: file,
        data,
    })
}
