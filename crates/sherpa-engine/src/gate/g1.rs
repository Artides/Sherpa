//! G1, the gate on a brief (FS-GATE-24…28), in review mode at each phase review and in harmonise
//! mode after each clarify merge. G1 reads the committed brief and its links, never writes the
//! brief, and asks its questions as turns of a link (`by: g1`, `by: harmonise`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, Hashed, IdSource, SplitMix64, hash_of};
use sherpa_brief::check::{self, Context as BriefContext};
use sherpa_brief::diff::{self, Frozen, State as DiffState};
use sherpa_brief::load::{self, Loaded};
use sherpa_brief::model::{By, Criterion, EntryView, Operator, Question};
use sherpa_brief::{Brief, EntryId, Link, LinkId, Section, Turn, TurnBody};
use sherpa_model::{Block, Gate, Message, Role, Runner, Speaker, Stop, StopKind, same_model};

use super::GateError;
use super::finding::{
    Aggregate, CHANGE, Drops, Element, Evidence, Finding, FindingKey, KEEP, Quote, Report, State,
    aggregate, quote_found,
};
use super::judge::{self, Check, CheckEntry, Parse, Ran};
use super::language::LanguageRule;
use super::records::{self, Asked, Clean, FindingsRecord, VerdictRecord, VerdictTag, mode_key};
use super::result::{
    self as gate_result, GateResult, LayerKind, LayerResult, Layers, Mode, Provenance, Status,
};

/// The layers of review mode, in order (FS-GATE-24).
pub const REVIEW_LAYERS: [(&str, LayerKind); 3] = [
    ("brief", LayerKind::Program),
    ("contradictions", LayerKind::Judge),
    ("traces", LayerKind::Judge),
];

/// The layers of harmonise mode, in order (FS-GATE-26).
pub const HARMONISE_LAYERS: [(&str, LayerKind); 6] = [
    ("references", LayerKind::Program),
    ("criteria", LayerKind::Program),
    ("terms", LayerKind::Program),
    ("reach", LayerKind::Program),
    ("contradictions", LayerKind::Judge),
    ("cross-reference", LayerKind::Judge),
];

/// The fewest samples of the contradictions and cross-reference checks (FS-GATE-19).
pub const MIN_SAMPLES: u32 = 3;

const CONTRADICTION: &str = "g1.contradiction";
const UNTRACED: &str = "g1.untraced";
const CRITERIA: &str = "g1.criteria";
const TERM: &str = "g1.term";
const HARMONISE: &str = "g1.harmonise";
const OVERDUE: &str = "question/overdue";

/// What G1 needs to run.
pub struct G1<'a> {
    /// The project.
    pub root: &'a Path,
    /// The model calls.
    pub runner: &'a Runner,
    /// Where finding IDs are drawn.
    pub ids: &'a dyn IdSource,
    /// What the brief checks need from the project.
    pub context: &'a BriefContext,
    /// Subject hashes whose verdict records are kept when a newer one is written (FS-GATE-22).
    pub keep: BTreeSet<Hash>,
}

/// What a run of G1 gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The result, with each finding's ID and state.
    pub result: GateResult,
    /// The turns appended to the link, in order.
    pub asked: Vec<u32>,
    /// What the judges' merges dropped, by reason.
    pub dropped: Drops,
    /// Harmonise layer 4: the changed or added entries no draft element reaches, whose kinds the
    /// writer marks for rewrite (06).
    pub unreached: Vec<EntryId>,
    /// Harmonise: whether the pass was clean (FS-GATE-28).
    pub clean: bool,
}

/// What harmonise needs beyond the brief.
#[derive(Clone, Debug, Default)]
pub struct HarmoniseInputs<'a> {
    /// The brief at the last confirmed hash, for the diff (FS-GATE-27).
    pub from: Option<&'a Brief>,
    /// The entries a draft element reaches (FS-IR-85), when drafts exist; `None` skips layer 4.
    pub reached: Option<&'a BTreeSet<EntryId>>,
}

/// What the layers of a run gave.
struct LayersRun {
    first: &'static str,
    layers: Layers,
    entries: Vec<CheckEntry>,
    dropped: Drops,
    unreached: Vec<EntryId>,
}

#[derive(Serialize)]
struct ElementValue(Vec<Value>);

impl Hashed for ElementValue {
    const PURPOSE: &'static str = "brief-entries/1";
}

#[derive(Serialize)]
struct TraceSlice<'a> {
    entry: Value,
    turns: Vec<(u32, &'a str)>,
}

impl Hashed for TraceSlice<'_> {
    const PURPOSE: &'static str = "g1-trace-slice/1";
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HarmoniseSlice {
    brief: Hash,
    from: Option<Hash>,
}

impl Hashed for HarmoniseSlice {
    const PURPOSE: &'static str = "g1-harmonise-slice/1";
}

impl G1<'_> {
    /// Runs G1 in review mode on brief `brief`, asking its questions in the open phase link `link`
    /// (FS-GATE-24, FS-GATE-25).
    ///
    /// # Errors
    ///
    /// [`GateError`] when the brief does not read, a call stops, a question fails the language rule
    /// or a record cannot be written. On a language failure nothing is written.
    pub fn review(&self, brief: &str, link: &LinkId) -> Result<Outcome, GateError> {
        self.run(
            brief,
            Some(link),
            Mode::Review,
            &HarmoniseInputs::default(),
            super::Records::All,
        )
    }

    /// Runs G1's review layers on brief `brief` as the project holds it, outside any flow (a
    /// person's `gate.run`): nothing is asked, no findings record is written, and a verdict record
    /// only when a judge check was called ([`super::Records::Called`]).
    ///
    /// # Errors
    ///
    /// As [`G1::review`].
    pub fn check(&self, brief: &str) -> Result<Outcome, GateError> {
        self.run(
            brief,
            None,
            Mode::Review,
            &HarmoniseInputs::default(),
            super::Records::Called,
        )
    }

    /// Runs G1 in harmonise mode on brief `brief` after a merge of the clarify link `link`
    /// (FS-GATE-26…28). Both judges must resolve to another tier and model than the writer's
    /// unless a reason is configured (FS-MODEL-06); otherwise it stops before any call.
    ///
    /// # Errors
    ///
    /// As [`G1::review`], and `model/judge-same-model` (exit 5).
    pub fn harmonise(
        &self,
        brief: &str,
        link: &LinkId,
        inputs: &HarmoniseInputs<'_>,
    ) -> Result<Outcome, GateError> {
        independence(self.runner)?;
        self.run(
            brief,
            Some(link),
            Mode::Harmonise,
            inputs,
            super::Records::All,
        )
    }

    fn run(
        &self,
        brief_id: &str,
        link_id: Option<&LinkId>,
        mode: Mode,
        inputs: &HarmoniseInputs<'_>,
        records_mode: super::Records,
    ) -> Result<Outcome, GateError> {
        let loaded = load::load(self.root, brief_id, self.context);
        let Some(brief) = loaded.brief.clone() else {
            let d = loaded.diagnostics.first().cloned().unwrap_or_else(|| {
                Diagnostic::error(records::RECORD_UNREADABLE).with("brief", brief_id)
            });
            return Err(GateError::Record(Box::new(d)));
        };
        let hash = brief.hash()?;
        let mut record = records::read_findings(self.root, Gate::G1, brief_id)?
            .unwrap_or_else(|| FindingsRecord::new(Gate::G1, brief_id, hash));
        take_answers(&mut record, &loaded.links);

        let mut overdue = overdue(self.root, &brief, sherpa_brief::model::Gate::G1);
        let mut run = self.layers(&loaded, &brief, hash, mode, inputs)?;
        for f in run
            .layers
            .done_mut()
            .iter_mut()
            .flat_map(|l| l.findings.iter_mut())
            .chain(overdue.iter_mut())
        {
            dress(f, &brief);
        }
        {
            let mut all: Vec<&mut Finding> = overdue
                .iter_mut()
                .chain(
                    run.layers
                        .done_mut()
                        .iter_mut()
                        .flat_map(|l| l.findings.iter_mut()),
                )
                .collect();
            record.reconcile(
                hash,
                &mut all,
                &|f| element_hash(&brief, f, hash),
                &title,
                self.ids,
            );
        }
        // The program layer's findings go back to the brief's writer; every other is asked.
        let to_ask: Vec<Finding> = overdue
            .iter()
            .chain(
                run.layers
                    .done()
                    .iter()
                    .filter(|l| l.kind != LayerKind::Program || l.name != run.first)
                    .flat_map(|l| l.findings.iter()),
            )
            .filter(|f| f.state == Some(State::Open))
            .cloned()
            .collect();
        let asked = match link_id {
            Some(link_id) => self.ask(&mut record, &loaded, &brief, link_id, mode, &to_ask)?,
            None => Vec::new(),
        };
        set_states(&record, run.layers.done_mut(), &mut overdue);
        run.layers.restatus();
        let layer_results = run.layers.into_layers();
        let status = GateResult::status_of(&layer_results, &overdue);
        let result = GateResult {
            gate: Gate::G1,
            mode: Some(mode),
            subject: brief_id.to_owned(),
            subject_hash: hash,
            status,
            overdue,
            layers: layer_results,
        };
        let clean = result
            .layers
            .iter()
            .all(|l| l.findings.is_empty() && l.status == Status::Pass);
        if records_mode.findings() {
            records::write_findings(self.root, &record)?;
        }
        if records_mode.verdict(&result) {
            self.write_verdict(&result, run.entries, mode, clean)?;
        }
        Ok(Outcome {
            result,
            asked,
            dropped: run.dropped,
            unreached: run.unreached,
            clean: mode == Mode::Harmonise && clean,
        })
    }

    /// Runs the mode's layers in order under the stop rule (FS-GATE-02).
    fn layers(
        &self,
        loaded: &Loaded,
        brief: &Brief,
        hash: Hash,
        mode: Mode,
        inputs: &HarmoniseInputs<'_>,
    ) -> Result<LayersRun, GateError> {
        let previous = records::verdicts(self.root, Gate::G1, &brief.id);
        let replay = |key: &Hash| records::find_check(&previous, key);
        let mut run = LayersRun {
            first: if mode == Mode::Review {
                "brief"
            } else {
                "references"
            },
            layers: Layers::new(),
            entries: Vec::new(),
            dropped: Drops::new(),
            unreached: Vec::new(),
        };
        let deterministic = |findings: Vec<Finding>| {
            Ok::<_, GateError>(gate_result::Ran {
                findings,
                provenance: Provenance::Deterministic,
            })
        };
        run.layers.run(run.first, LayerKind::Program, || {
            deterministic(program_findings(loaded))
        })?;
        if mode == Mode::Harmonise {
            run.layers.run("criteria", LayerKind::Program, || {
                deterministic(criteria(brief))
            })?;
            run.layers.run("terms", LayerKind::Program, || {
                deterministic(terms(inputs.from, brief))
            })?;
            let unreached = &mut run.unreached;
            run.layers.run("reach", LayerKind::Program, || {
                if let Some(reached) = inputs.reached {
                    *unreached = changed_entries(inputs.from, brief)
                        .into_iter()
                        .filter(|id| !reached.contains(id))
                        .collect();
                }
                deterministic(Vec::new())
            })?;
        }
        let parse_contradictions = contradictions_parser(brief, mode == Mode::Review);
        let (entries, dropped) = (&mut run.entries, &mut run.dropped);
        run.layers
            .run::<GateError>("contradictions", LayerKind::Judge, || {
                let check = self.contradictions_check(brief, hash);
                let ran = judge::run(self.runner, &[(check, &parse_contradictions)], &replay)?;
                Ok(judge_layer(&ran, entries, dropped))
            })?;
        if mode == Mode::Review {
            let turns = check::chain_turns(brief, &loaded.links);
            run.layers
                .run::<GateError>("traces", LayerKind::Judge, || {
                    let built = self.trace_checks(brief, &turns)?;
                    let parsers: Vec<Box<Parse<'_>>> = built
                        .iter()
                        .map(|(_, id)| trace_parser(brief, *id, &turns))
                        .collect();
                    let checks: Vec<(Check, &Parse<'_>)> = built
                        .into_iter()
                        .zip(parsers.iter())
                        .map(|((c, _), p)| (c, p.as_ref()))
                        .collect();
                    let ran = judge::run(self.runner, &checks, &replay)?;
                    Ok(judge_layer(&ran, entries, dropped))
                })?;
        } else {
            let from_hash = inputs.from.map(Brief::hash).transpose()?;
            let parse = harmonise_parser(brief);
            run.layers
                .run::<GateError>("cross-reference", LayerKind::Judge, || {
                    let check = self.harmonise_check(brief, inputs.from, hash, from_hash)?;
                    let ran = judge::run(self.runner, &[(check, &parse)], &replay)?;
                    Ok(judge_layer(&ran, entries, dropped))
                })?;
        }
        Ok(run)
    }

    /// Asks `findings` as question turns of link `link_id`, after every text passed the language
    /// rule: on a failure nothing is written (FS-GATE-49).
    fn ask(
        &self,
        record: &mut FindingsRecord,
        loaded: &Loaded,
        brief: &Brief,
        link_id: &LinkId,
        mode: Mode,
        findings: &[Finding],
    ) -> Result<Vec<u32>, GateError> {
        let rule = LanguageRule::for_brief(brief);
        let mut questions = Vec::new();
        let mut problems = Vec::new();
        for f in findings {
            let q = question(f, brief);
            for text in std::iter::once(&q.text).chain(q.options.iter()) {
                problems.extend(rule.check_text(text));
            }
            questions.push((f.key.to_string(), q));
        }
        if !problems.is_empty() {
            return Err(GateError::Language(problems));
        }
        let mut asked = Vec::new();
        if questions.is_empty() {
            return Ok(asked);
        }
        let mut link = loaded
            .links
            .iter()
            .find(|l| l.id == *link_id)
            .cloned()
            .ok_or_else(|| {
                GateError::Record(Box::new(
                    Diagnostic::error(records::RECORD_UNREADABLE).with("link", link_id.to_string()),
                ))
            })?;
        let by = if mode == Mode::Review {
            By::G1
        } else {
            By::Harmonise
        };
        for (key, q) in questions {
            let n = link.last() + 1;
            sherpa_brief::write::append_turn(
                self.root,
                &mut link,
                Turn {
                    n,
                    by,
                    body: TurnBody::Question(q),
                },
            )?;
            record.mark_asked(
                &key,
                Asked {
                    link: link.id.clone(),
                    turn: n,
                },
            );
            asked.push(n);
        }
        Ok(asked)
    }

    fn write_verdict(
        &self,
        result: &GateResult,
        entries: Vec<CheckEntry>,
        mode: Mode,
        clean: bool,
    ) -> Result<(), GateError> {
        let old =
            records::read_verdict(self.root, Gate::G1, &result.subject, &result.subject_hash)?;
        let mut stored = strip(result);
        let mut results = BTreeMap::new();
        let mut checks: Vec<CheckEntry> = Vec::new();
        let mut harmonise = None;
        if let Some(old) = old {
            if let Some(before) = old.results.get(&mode_key(Some(mode))) {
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
            results = old.results;
            harmonise = old.harmonise;
            checks = old.checks;
        }
        for e in entries {
            match checks.iter_mut().find(|c| c.key == e.key) {
                Some(c) => *c = e,
                None => checks.push(e),
            }
        }
        if mode == Mode::Harmonise {
            harmonise = Some(if clean { Clean::Clean } else { Clean::NotClean });
        }
        results.insert(mode_key(Some(mode)), stored);
        let independence = if mode == Mode::Harmonise {
            self.runner.config().harmonise_reason.clone()
        } else {
            None
        };
        let record = VerdictRecord {
            record: VerdictTag::Verdict,
            gate: Gate::G1,
            subject: result.subject.clone(),
            subject_hash: result.subject_hash,
            results,
            harmonise,
            checks,
            independence,
            program: None,
            code: None,
        };
        records::write_verdict(self.root, &record, &self.keep)
    }

    fn contradictions_check(&self, brief: &Brief, hash: Hash) -> Check {
        let n = judge::samples_of(self.runner, Role::Verifier, MIN_SAMPLES);
        let mut blocks = vec![Block::Text {
            text: "The entries of the brief, one data element each, named by entry ID:".into(),
        }];
        blocks.extend(entry_blocks(
            brief,
            brief.entries().iter().map(EntryView::id),
        ));
        let message = Message {
            speaker: Speaker::User,
            blocks,
        };
        Check {
            id: "g1.contradictions".into(),
            part: brief.id.clone(),
            gate: Gate::G1,
            role: Role::Verifier,
            prompt: "g1-contradictions.md",
            label: format!("g1.contradictions:{}:{}", brief.id, hash.short(8)),
            slice: hash,
            messages: (0..n).map(|_| vec![message.clone()]).collect(),
            schema: contradictions_schema(),
            aggregate: judge::aggregate_of(self.runner, Role::Verifier),
        }
    }

    fn trace_checks(
        &self,
        brief: &Brief,
        turns: &BTreeMap<u32, &Turn>,
    ) -> Result<Vec<(Check, EntryId)>, GateError> {
        let n = judge::samples_of(self.runner, Role::Verifier, 1);
        let aggregate = judge::aggregate_of(self.runner, Role::Verifier);
        let mut out = Vec::new();
        for entry in brief.entries() {
            let id = entry.id();
            let cited: Vec<(u32, &str)> = entry
                .turns()
                .iter()
                .filter_map(|t| turns.get(t).map(|turn| (*t, turn.text())))
                .collect();
            let slice = hash_of(&TraceSlice {
                entry: entry.to_json(),
                turns: cited.clone(),
            })?;
            let mut blocks = vec![Block::Text {
                text: format!("The entry {id} of the brief:"),
            }];
            blocks.extend(entry_blocks(brief, [id]));
            blocks.push(Block::Text {
                text: "The turns it cites, one data element each:".into(),
            });
            for (t, text) in &cited {
                blocks.push(Block::data(format!("turn {t}"), *text));
            }
            let message = Message {
                speaker: Speaker::User,
                blocks,
            };
            out.push((
                Check {
                    id: "g1.trace".into(),
                    part: id.to_string(),
                    gate: Gate::G1,
                    role: Role::Verifier,
                    prompt: "g1-trace.md",
                    label: format!("g1.trace:{}:{id}:{}", brief.id, slice.short(8)),
                    slice,
                    messages: (0..n).map(|_| vec![message.clone()]).collect(),
                    schema: trace_schema(),
                    aggregate,
                },
                id,
            ));
        }
        Ok(out)
    }

    fn harmonise_check(
        &self,
        brief: &Brief,
        from: Option<&Brief>,
        hash: Hash,
        from_hash: Option<Hash>,
    ) -> Result<Check, GateError> {
        let n = judge::samples_of(self.runner, Role::HarmoniseJudge, MIN_SAMPLES);
        let changes = match from {
            Some(f) => diff::diff(f, brief, &Frozen::default()),
            None => Vec::new(),
        };
        let edited = changed_entries(from, brief);
        let lists: Vec<(EntryId, Vec<EntryId>)> = edited
            .iter()
            .map(|id| (*id, neighbours(brief, *id)))
            .collect();
        let diff_text = changes
            .iter()
            .filter(|d| d.state != DiffState::Unchanged)
            .map(|d| {
                let state = match d.state {
                    DiffState::Added => "added",
                    DiffState::Changed => "changed",
                    DiffState::Withdrawn => "withdrawn",
                    DiffState::Unchanged => "unchanged",
                };
                let mut line = format!("{} {state}", d.id);
                if let Some(old) = &d.old {
                    let _ = write!(line, "\n  before: {old}");
                }
                if let Some(new) = &d.new {
                    let _ = write!(line, "\n  after: {new}");
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut messages = Vec::new();
        for k in 1..=n {
            let mut blocks = vec![Block::Text {
                text: "The whole brief, one data element per entry, named by entry ID:".into(),
            }];
            blocks.extend(entry_blocks(
                brief,
                brief.entries().iter().map(EntryView::id),
            ));
            blocks.push(Block::Text {
                text: "The change since the brief was last confirmed:".into(),
            });
            blocks.push(Block::data("brief diff", diff_text.clone()));
            let mut listing = String::from("Each changed or added entry and its neighbours:");
            for (id, list) in &lists {
                let order = permuted(list, hash, k);
                let names: Vec<String> = order.iter().map(ToString::to_string).collect();
                let _ = write!(listing, "\n{id}: {}", names.join(", "));
            }
            blocks.push(Block::Text { text: listing });
            messages.push(vec![Message {
                speaker: Speaker::User,
                blocks,
            }]);
        }
        Ok(Check {
            id: "g1.harmonise".into(),
            part: brief.id.clone(),
            gate: Gate::G1,
            role: Role::HarmoniseJudge,
            prompt: "g1-harmonise.md",
            label: format!("g1.harmonise:{}:{}", brief.id, hash.short(8)),
            slice: hash_of(&HarmoniseSlice {
                brief: hash,
                from: from_hash,
            })?,
            messages,
            schema: harmonise_schema(),
            aggregate: judge::aggregate_of(self.runner, Role::HarmoniseJudge),
        })
    }
}

pub(crate) fn judge_layer(
    ran: &[Ran],
    entries: &mut Vec<CheckEntry>,
    dropped: &mut Drops,
) -> gate_result::Ran {
    let provenance = gate_result::judge_provenance(ran);
    let mut findings: Vec<Finding> = Vec::new();
    for r in ran {
        for (reason, n) in &r.entry.dropped {
            *dropped.entry(reason.clone()).or_default() += n;
        }
        for f in &r.entry.findings {
            match findings.iter_mut().find(|g| g.key == f.key) {
                Some(g) => g.merged += 1 + f.merged,
                None => findings.push(f.clone()),
            }
        }
        entries.push(r.entry.clone());
    }
    gate_result::Ran {
        findings,
        provenance,
    }
}

/// The result of G1 recorded for brief `brief` at its current hash in `mode`, with each finding's
/// ID and state from the findings record, or `not-run` when there is none (FS-GATE-05). A read.
///
/// # Errors
///
/// [`GateError::Record`] when the brief or a record does not read.
pub fn results(
    root: &Path,
    brief: &str,
    mode: Mode,
    context: &BriefContext,
) -> Result<GateResult, GateError> {
    let loaded = load::load(root, brief, context);
    let Some(b) = loaded.brief else {
        let d = loaded
            .diagnostics
            .first()
            .cloned()
            .unwrap_or_else(|| Diagnostic::error(records::RECORD_UNREADABLE));
        return Err(GateError::Record(Box::new(d)));
    };
    let hash = b.hash()?;
    let layers: &[(&str, LayerKind)] = match mode {
        Mode::Review => &REVIEW_LAYERS,
        Mode::Harmonise => &HARMONISE_LAYERS,
    };
    let Some(record) = records::read_verdict(root, Gate::G1, brief, &hash)? else {
        return Ok(GateResult::not_run(Gate::G1, brief, hash, layers));
    };
    let Some(mut result) = record.results.get(&mode_key(Some(mode))).cloned() else {
        return Ok(GateResult::not_run(Gate::G1, brief, hash, layers));
    };
    if let Some(findings) = records::read_findings(root, Gate::G1, brief)? {
        let mut overdue = std::mem::take(&mut result.overdue);
        set_states(&findings, &mut result.layers, &mut overdue);
        result.overdue = overdue;
        for layer in &mut result.layers {
            if layer.status != Status::NotRun {
                layer.status = LayerResult::status_of(&layer.findings);
            }
        }
        result.status = GateResult::status_of(&result.layers, &result.overdue);
    }
    Ok(result)
}

/// Checks that harmonise's judges resolve to another tier and model than the writer's, unless a
/// reason relaxes it (FS-MODEL-06). It reads the configuration only, before any call.
///
/// # Errors
///
/// `model/judge-same-model` (exit 5).
pub fn independence(runner: &Runner) -> Result<(), Stop> {
    let config = runner.config();
    if config.harmonise_reason.is_some() {
        return Ok(());
    }
    let writer = config.resolve(Role::IrWriter, None)?;
    for judge in [Role::Verifier, Role::HarmoniseJudge] {
        let j = config.resolve(judge, Some(Gate::G1))?;
        if j.tier == writer.tier || same_model(&j.model, &writer.model) {
            return Err(Stop::new(StopKind::JudgeSameModel)
                .with("role", judge.as_str())
                .with("model", j.model));
        }
    }
    Ok(())
}

fn strip(result: &GateResult) -> GateResult {
    let mut out = result.clone();
    for f in out
        .overdue
        .iter_mut()
        .chain(out.layers.iter_mut().flat_map(|l| l.findings.iter_mut()))
    {
        *f = f.as_verdict();
    }
    out
}

fn set_states(record: &FindingsRecord, layers: &mut [LayerResult], overdue: &mut [Finding]) {
    for f in overdue
        .iter_mut()
        .chain(layers.iter_mut().flat_map(|l| l.findings.iter_mut()))
    {
        if let Some(e) = record.get(f.key.as_str()) {
            f.id = Some(e.id);
            f.state = Some(e.state);
            f.element_hash = Some(e.element_hash);
        }
    }
}

/// Takes the answers given since the last run: in each link, an answer answers the earliest
/// question before it still unanswered.
fn take_answers(record: &mut FindingsRecord, links: &[Link]) {
    let mut answers: BTreeMap<(LinkId, u32), (u32, Option<String>)> = BTreeMap::new();
    for link in links {
        let mut waiting: std::collections::VecDeque<u32> = std::collections::VecDeque::new();
        for t in &link.turns {
            match &t.body {
                TurnBody::Question(_) => waiting.push_back(t.n),
                TurnBody::Answer(a) => {
                    if let Some(q) = waiting.pop_front() {
                        answers.insert((link.id.clone(), q), (t.n, a.chose.clone()));
                    }
                }
                _ => {}
            }
        }
    }
    let asked: Vec<(String, Asked)> = record
        .findings
        .iter()
        .filter(|e| e.state == State::Asked)
        .filter_map(|e| Some((e.finding.key.to_string(), e.asked.clone()?)))
        .collect();
    for (key, at) in asked {
        if let Some((turn, chose)) = answers.get(&(at.link, at.turn)) {
            record.answer(&key, *turn, chose.clone());
        }
    }
}

fn program_findings(loaded: &Loaded) -> Vec<Finding> {
    let reports: Vec<Report> = loaded
        .diagnostics
        .iter()
        .filter(|d| d.severity == sherpa_base::Severity::Error)
        .filter_map(|d| {
            let place = d
                .pointer
                .clone()
                .or_else(|| d.file.clone())
                .unwrap_or_else(|| "brief".into());
            let place = place.replace([':', '#'], "_");
            let key = FindingKey::new(d.rule.as_str(), &[&place]).ok()?;
            Some(Report {
                key,
                elements: Vec::new(),
                evidence: Evidence {
                    program: Some(d.rule.to_string()),
                    ..Evidence::default()
                },
                may_block: true,
            })
        })
        .collect();
    let (mut findings, _) = aggregate(&[reports], Aggregate::Any, None);
    for f in &mut findings {
        f.options.clear();
        f.proposed = None;
    }
    findings
}

/// The brief's open questions due at `gate` with no closing decision (FS-GATE-02): each a
/// question `question/overdue:<Q-n>` that never fails the gate.
pub(crate) fn overdue(root: &Path, brief: &Brief, gate: sherpa_brief::model::Gate) -> Vec<Finding> {
    let path = sherpa_brief::write::decisions_path(&brief.id);
    let log = std::fs::read_to_string(root.join(&path))
        .ok()
        .and_then(|t| load::read_decisions(&t, &path).value)
        .map(|l| crate::flow::seal::log_counted(root, l));
    let reports: Vec<Report> = brief
        .open_questions
        .iter()
        .filter(|q| q.closes_at == gate)
        .filter(|q| {
            log.as_ref()
                .is_none_or(|l| l.closing(&q.id.to_string()).is_none())
        })
        .filter_map(|q| {
            Some(Report {
                key: FindingKey::new(OVERDUE, &[&q.id.to_string()]).ok()?,
                elements: vec![q.id.to_string()],
                evidence: Evidence {
                    elements: vec![Element {
                        id: q.id.to_string(),
                        exists: true,
                    }],
                    program: Some(OVERDUE.into()),
                    ..Evidence::default()
                },
                may_block: false,
            })
        })
        .collect();
    aggregate(&[reports], Aggregate::Any, None).0
}

fn entry_blocks(brief: &Brief, ids: impl IntoIterator<Item = EntryId>) -> Vec<Block> {
    let path = sherpa_brief::write::brief_path(&brief.id);
    ids.into_iter()
        .filter_map(|id| brief.entry(id))
        .map(|e| Block::data(format!("{path}#{}", e.id()), e.text()))
        .collect()
}

fn element(brief: &Brief, id: &str) -> Element {
    Element {
        id: id.to_owned(),
        exists: id
            .parse::<EntryId>()
            .ok()
            .and_then(|e| brief.entry(e))
            .is_some(),
    }
}

fn text_of(brief: &Brief, id: &str) -> String {
    id.parse::<EntryId>()
        .ok()
        .and_then(|e| brief.entry(e))
        .map_or_else(String::new, |e| e.text().to_owned())
}

fn str_field<'v>(v: &'v Value, name: &str) -> &'v str {
    v.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn quote(brief: &Brief, id: &str, text: &str) -> Option<Quote> {
    if text.trim().is_empty() {
        return None;
    }
    Some(Quote {
        source: id.to_owned(),
        text: text.to_owned(),
        found: quote_found(text, &text_of(brief, id)),
    })
}

/// A pair of entry IDs in canonical order, with their quotes in the same order.
/// An entry ID with the quote given for it.
type Quoted<'v> = (EntryId, &'v str);

fn ordered<'v>(
    a: &'v str,
    b: &'v str,
    qa: &'v str,
    qb: &'v str,
) -> Option<(Quoted<'v>, Quoted<'v>)> {
    let ea: EntryId = a.parse().ok()?;
    let eb: EntryId = b.parse().ok()?;
    if ea == eb {
        return None;
    }
    Some(if ea < eb {
        ((ea, qa), (eb, qb))
    } else {
        ((eb, qb), (ea, qa))
    })
}

fn contradictions_parser(brief: &Brief, may_block: bool) -> impl Fn(&Value) -> Vec<Report> + '_ {
    move |answer: &Value| {
        let items = answer
            .get("contradictions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        items
            .iter()
            .filter_map(|item| {
                let ((a, qa), (b, qb)) = ordered(
                    str_field(item, "a"),
                    str_field(item, "b"),
                    str_field(item, "quoteA"),
                    str_field(item, "quoteB"),
                )?;
                let asked_already = brief
                    .open_questions
                    .iter()
                    .any(|q| q.about.contains(&a) && q.about.contains(&b));
                if asked_already {
                    return None;
                }
                let (a, b) = (a.to_string(), b.to_string());
                Some(Report {
                    key: FindingKey::new(CONTRADICTION, &[&format!("{a}~{b}")]).ok()?,
                    elements: vec![a.clone(), b.clone()],
                    evidence: Evidence {
                        quotes: [quote(brief, &a, qa), quote(brief, &b, qb)]
                            .into_iter()
                            .flatten()
                            .collect(),
                        elements: vec![element(brief, &a), element(brief, &b)],
                        program: None,
                        why: str_field(item, "why").to_owned(),
                    },
                    may_block,
                })
            })
            .collect()
    }
}

fn trace_parser<'b>(
    brief: &'b Brief,
    id: EntryId,
    turns: &BTreeMap<u32, &'b Turn>,
) -> Box<Parse<'b>> {
    let cited: Vec<(u32, String)> = brief.entry(id).map_or_else(Vec::new, |e| {
        e.turns()
            .iter()
            .filter_map(|t| turns.get(t).map(|turn| (*t, turn.text().to_owned())))
            .collect()
    });
    Box::new(move |answer: &Value| {
        if answer.get("supported").and_then(Value::as_bool) != Some(false) {
            return Vec::new();
        }
        let text = str_field(answer, "quote");
        let source = cited
            .iter()
            .map(|(n, _)| format!("turn {n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let quotes = if text.trim().is_empty() {
            Vec::new()
        } else {
            vec![Quote {
                source,
                text: text.to_owned(),
                found: cited.iter().any(|(_, t)| quote_found(text, t)),
            }]
        };
        let entry = id.to_string();
        let Ok(key) = FindingKey::new(UNTRACED, &[&entry]) else {
            return Vec::new();
        };
        vec![Report {
            key,
            elements: vec![entry.clone()],
            evidence: Evidence {
                quotes,
                elements: vec![element(brief, &entry)],
                program: None,
                why: str_field(answer, "why").to_owned(),
            },
            // A delivery or architecture choice is an A-n entry (FS-BRIEF-06).
            may_block: id.section == Section::Architecture,
        }]
    })
}

fn harmonise_parser(brief: &Brief) -> impl Fn(&Value) -> Vec<Report> + '_ {
    move |answer: &Value| {
        let items = answer
            .get("findings")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        items
            .iter()
            .filter_map(|item| {
                let kind = str_field(item, "kind");
                if !matches!(kind, "conflict" | "stale" | "underspecified") {
                    return None;
                }
                let entry: EntryId = str_field(item, "entry").parse().ok()?;
                let against: EntryId = str_field(item, "against").parse().ok()?;
                if entry == against {
                    return None;
                }
                let (e, a) = (entry.to_string(), against.to_string());
                Some(Report {
                    key: FindingKey::new(HARMONISE, &[&format!("{e}~{a}"), kind]).ok()?,
                    elements: vec![e.clone(), a.clone()],
                    evidence: Evidence {
                        quotes: [
                            quote(brief, &e, str_field(item, "quoteA")),
                            quote(brief, &a, str_field(item, "quoteB")),
                        ]
                        .into_iter()
                        .flatten()
                        .collect(),
                        elements: vec![element(brief, &e), element(brief, &a)],
                        program: None,
                        why: str_field(item, "why").to_owned(),
                    },
                    may_block: false,
                })
            })
            .collect()
    }
}

fn contradictions_schema() -> Value {
    json!({
        "type": "object",
        "required": ["contradictions"],
        "properties": {
            "contradictions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["a", "b", "quoteA", "quoteB", "why"],
                    "properties": {
                        "a": {"type": "string"},
                        "b": {"type": "string"},
                        "quoteA": {"type": "string"},
                        "quoteB": {"type": "string"},
                        "why": {"type": "string"}
                    }
                }
            }
        }
    })
}

fn trace_schema() -> Value {
    json!({
        "type": "object",
        "required": ["supported"],
        "properties": {
            "supported": {"type": "boolean"},
            "quote": {"type": "string"},
            "why": {"type": "string"}
        }
    })
}

fn harmonise_schema() -> Value {
    json!({
        "type": "object",
        "required": ["findings"],
        "properties": {
            "findings": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["entry", "against", "kind", "quoteA", "quoteB", "why"],
                    "properties": {
                        "entry": {"type": "string"},
                        "against": {"type": "string"},
                        "kind": {"enum": ["conflict", "stale", "underspecified"]},
                        "quoteA": {"type": "string"},
                        "quoteB": {"type": "string"},
                        "why": {"type": "string"}
                    }
                }
            }
        }
    })
}

/// The entries the diff from `from` to `brief` lists as changed or added.
#[must_use]
pub fn changed_entries(from: Option<&Brief>, brief: &Brief) -> Vec<EntryId> {
    let Some(from) = from else {
        return Vec::new();
    };
    diff::diff(from, brief, &Frozen::default())
        .into_iter()
        .filter(|d| matches!(d.state, DiffState::Added | DiffState::Changed))
        .filter_map(|d| d.id.parse::<EntryId>().ok())
        .collect()
}

/// Whether `text` uses `term` as a whole word, case ignored.
#[must_use]
pub fn uses_term(text: &str, term: &str) -> bool {
    let text = text.to_lowercase();
    let term = term.to_lowercase();
    if term.is_empty() {
        return false;
    }
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(&term).any(|(at, m)| {
        !word(text[..at].chars().next_back()) && !word(text[at + m.len()..].chars().next())
    })
}

fn terms_of<'b>(brief: &'b Brief, text: &str) -> BTreeSet<&'b str> {
    brief
        .domain
        .terms
        .iter()
        .map(|t| t.term.as_str())
        .filter(|t| uses_term(text, t))
        .collect()
}

/// The neighbours of entry `id`, listed by program in canonical order (FS-GATE-27): the entries of
/// its topic (for an architecture entry or open question, its topic; otherwise its section), the
/// entries that use a domain term it uses, and the entries it names in `about`.
#[must_use]
pub fn neighbours(brief: &Brief, id: EntryId) -> Vec<EntryId> {
    let Some(entry) = brief.entry(id) else {
        return Vec::new();
    };
    let topic = |e: &EntryView<'_>| match e {
        EntryView::Architecture(a) => Some(a.topic),
        EntryView::OpenQuestion(q) => q.topic,
        _ => None,
    };
    let mine = terms_of(brief, entry.text());
    let about: Vec<EntryId> = match entry {
        EntryView::OpenQuestion(q) => q.about.clone(),
        _ => Vec::new(),
    };
    let mut out: Vec<EntryId> = brief
        .entries()
        .iter()
        .filter(|e| e.id() != id)
        .filter(|e| {
            let same_topic = match (topic(&entry), topic(e)) {
                (Some(a), Some(b)) => a == b,
                (None, None) => e.id().section == id.section,
                _ => false,
            };
            same_topic || !terms_of(brief, e.text()).is_disjoint(&mine) || about.contains(&e.id())
        })
        .map(EntryView::id)
        .collect();
    out.sort();
    out
}

/// `list` in the order of sample `k`: a Fisher–Yates shuffle by the engine's generator seeded from
/// `<brief hash>:<k>` (FS-GATE-27, FS-REC-22). Equal inputs give equal orders.
#[must_use]
pub fn permuted(list: &[EntryId], brief: Hash, k: u32) -> Vec<EntryId> {
    let seed_hash = Hash::of_bytes(format!("{brief}:{k}").as_bytes());
    let mut seed = [0u8; 8];
    seed.copy_from_slice(&seed_hash.as_bytes()[..8]);
    let mut rng = SplitMix64::new(u64::from_be_bytes(seed));
    let mut out = list.to_vec();
    for i in (1..out.len()).rev() {
        let j = rng.pick(i + 1);
        out.swap(i, j);
    }
    out
}

/// The interval a criterion allows: (low, low inclusive, high, high inclusive).
fn interval(c: &Criterion) -> Option<(f64, bool, f64, bool)> {
    let v = c.value.as_f64()?;
    Some(match c.operator {
        Operator::Less => (f64::NEG_INFINITY, false, v, false),
        Operator::AtMost => (f64::NEG_INFINITY, false, v, true),
        Operator::Equal => (v, true, v, true),
        Operator::AtLeast => (v, true, f64::INFINITY, false),
        Operator::More => (v, false, f64::INFINITY, false),
    })
}

/// Whether two criteria on one metric and unit can both hold.
#[must_use]
pub fn compatible(a: &Criterion, b: &Criterion) -> bool {
    let (Some((al, ali, ah, ahi)), Some((bl, bli, bh, bhi))) = (interval(a), interval(b)) else {
        return true;
    };
    let (low, low_in) = if al > bl {
        (al, ali)
    } else if bl > al {
        (bl, bli)
    } else {
        (al, ali && bli)
    };
    let (high, high_in) = if ah < bh {
        (ah, ahi)
    } else if bh < ah {
        (bh, bhi)
    } else {
        (ah, ahi && bhi)
    };
    low < high || (low.total_cmp(&high).is_eq() && low_in && high_in)
}

fn criteria(brief: &Brief) -> Vec<Finding> {
    let measured: Vec<_> = brief
        .guardrails
        .iter()
        .chain(brief.non_functional.iter())
        .collect();
    let mut reports = Vec::new();
    for (i, a) in measured.iter().enumerate() {
        for b in &measured[i + 1..] {
            let same =
                a.criterion.metric == b.criterion.metric && a.criterion.unit == b.criterion.unit;
            if !same || compatible(&a.criterion, &b.criterion) {
                continue;
            }
            let (x, y) = if a.id < b.id {
                (a.id, b.id)
            } else {
                (b.id, a.id)
            };
            let (x, y) = (x.to_string(), y.to_string());
            let Ok(key) = FindingKey::new(CRITERIA, &[&format!("{x}~{y}")]) else {
                continue;
            };
            reports.push(Report {
                key,
                elements: vec![x.clone(), y.clone()],
                evidence: Evidence {
                    elements: vec![element(brief, &x), element(brief, &y)],
                    program: Some(CRITERIA.into()),
                    ..Evidence::default()
                },
                may_block: false,
            });
        }
    }
    aggregate(&[reports], Aggregate::Any, None).0
}

fn terms(from: Option<&Brief>, brief: &Brief) -> Vec<Finding> {
    let Some(from) = from else {
        return Vec::new();
    };
    let changes = diff::diff(from, brief, &Frozen::default());
    let changed_terms: Vec<&str> = changes
        .iter()
        .filter(|d| d.state == DiffState::Changed && d.id.parse::<EntryId>().is_err())
        .map(|d| d.id.as_str())
        .collect();
    let mut reports = Vec::new();
    for id in changed_entries(Some(from), brief) {
        let text = text_of(brief, &id.to_string());
        for term in &changed_terms {
            if !uses_term(&text, term) {
                continue;
            }
            let entry = id.to_string();
            let Ok(key) = FindingKey::new(TERM, &[&entry, term]) else {
                continue;
            };
            reports.push(Report {
                key,
                elements: vec![entry.clone()],
                evidence: Evidence {
                    elements: vec![element(brief, &entry)],
                    program: Some(TERM.into()),
                    ..Evidence::default()
                },
                may_block: false,
            });
        }
    }
    aggregate(&[reports], Aggregate::Any, None).0
}

/// Fills what a person needs to answer a finding (FS-GATE-13): `about`, the options and the
/// proposed answer its check defines.
fn dress(f: &mut Finding, brief: &Brief) {
    let check = f.key.check().to_owned();
    match check.as_str() {
        CONTRADICTION | HARMONISE | CRITERIA => {
            // Options: each entry as written, or the person's own words; nothing proposed
            // (FS-GATE-25, FS-GATE-28).
            f.about.clone_from(&f.elements);
            f.options = f.elements.iter().map(|e| text_of(brief, e)).collect();
            f.proposed = None;
        }
        UNTRACED | TERM => {
            f.about.clone_from(&f.elements);
            f.options = vec![KEEP.into(), CHANGE.into()];
        }
        OVERDUE => {
            f.about.clone_from(&f.elements);
            let q = f
                .elements
                .first()
                .and_then(|e| e.parse::<EntryId>().ok())
                .and_then(|id| brief.open_questions.iter().find(|q| q.id == id));
            match q {
                Some(q) if !q.high_risk => {
                    f.options = q.proposed.iter().cloned().collect();
                    f.proposed.clone_from(&q.proposed);
                }
                _ => {
                    f.options = Vec::new();
                    f.proposed = None;
                }
            }
        }
        _ => {}
    }
}

fn element_hash(brief: &Brief, f: &Finding, subject: Hash) -> Hash {
    let values: Vec<Value> = f
        .elements
        .iter()
        .filter_map(|e| e.parse::<EntryId>().ok())
        .filter_map(|id| brief.entry(id))
        .map(|e| e.to_json())
        .collect();
    if values.is_empty() {
        return subject;
    }
    hash_of(&ElementValue(values)).unwrap_or(subject)
}

fn title(f: &Finding) -> String {
    match f.key.check() {
        CONTRADICTION => "Two entries of the brief contradict each other".into(),
        UNTRACED => "An entry of the brief says more than the conversation".into(),
        CRITERIA => "Two limits on one measure cannot both hold".into(),
        TERM => "An entry uses a term whose meaning changed".into(),
        HARMONISE => "An entry no longer fits another after the latest change".into(),
        OVERDUE => "An open question of the brief is due at this gate".into(),
        _ => "The brief does not pass a check of the engine".into(),
    }
}

/// The question a person is asked about `f`, in words: identifiers go to `about` only
/// (FS-GATE-49).
fn question(f: &Finding, brief: &Brief) -> Question {
    let quoted = |id: &str| format!("\"{}\"", text_of(brief, id));
    let both = || {
        f.elements
            .iter()
            .map(|e| quoted(e))
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let why = if f.evidence.why.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\n\nA reviewer of the brief says: {}",
            f.evidence.why.trim()
        )
    };
    let unverified = if f.verified || f.evidence.program.is_some() {
        ""
    } else {
        "\n\nThe reviewer's quotes were not found as written, so this may be wrong."
    };
    let text = match f.key.check() {
        CONTRADICTION => format!(
            "These two parts of the brief cannot both hold:\n\n{}{why}{unverified}\n\nWhich one holds? Choose one, or say it in your own words.",
            both()
        ),
        UNTRACED => format!(
            "This part of the brief says something the conversation does not:\n\n{}{why}{unverified}\n\nDoes it stand as written?",
            both()
        ),
        CRITERIA => format!(
            "These two limits on the same measure cannot both be met:\n\n{}\n\nWhich one holds? Choose one, or say it in your own words.",
            both()
        ),
        TERM => format!(
            "The meaning of a word this part of the brief uses has changed:\n\n{}\n\nDoes it still say what you mean?",
            both()
        ),
        HARMONISE => {
            let kind = f.key.as_str().rsplit(':').next().unwrap_or_default();
            let said = match kind {
                "conflict" => "no longer fit together: both cannot hold",
                "stale" => {
                    "no longer fit together: one still says what the latest change made untrue"
                }
                _ => {
                    "no longer fit together: the latest change leaves open something the other needs settled"
                }
            };
            format!(
                "After the latest change, these two parts of the brief {said}.\n\n{}{why}{unverified}\n\nWhich one holds? Choose one, or say it in your own words.",
                both()
            )
        }
        OVERDUE => f
            .elements
            .first()
            .and_then(|e| e.parse::<EntryId>().ok())
            .and_then(|id| brief.open_questions.iter().find(|q| q.id == id))
            .map_or_else(String::new, |q| q.question.clone()),
        _ => "The brief does not pass a check of the engine.".into(),
    };
    Question {
        text,
        topic: None,
        about: f.about.clone(),
        affects: Vec::new(),
        options: f.options.clone(),
        proposed: f.proposed.clone(),
        settled: BTreeMap::new(),
        flag: None,
    }
}
