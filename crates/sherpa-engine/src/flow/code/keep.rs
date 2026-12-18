//! What becomes of a person's files (FS-FLOW-47), the code people keep (FS-FLOW-50), the
//! escalations of person units (FS-FLOW-36, FS-FLOW-51) and the cap on them (FS-FLOW-52).
//!
//! A fate is computed from the route and the person's answers, never taken by default: a backport
//! gives `start` to a touched model unit whose key changes and `reverted` to the others, and
//! `kept` when a divergence was answered `platform`; a neutral route gives `kept` or `reverted`
//! as the person chose (the cross-platform answer, or the fate question with no proposed answer);
//! a token route gives `reverted`. A kept file then needs its rung (`unit` with a reason and an
//! owner, or `seed`), asked with no proposed answer. The staging puts the fates in its copy
//! before generation; the apply writes the copy, so the lock entry, the units record and the
//! canonical copy name the green light as the act that adopted the unit.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId};
use sherpa_ir::project::Snapshot;

use super::{Asking, Route, chosen, cross, route};
use crate::flow::{
    Entry, FlowRecord, IR_GAP, NOT_MODEL_UNIT, Question, RungAnswer, Source, Subject,
};
use crate::generate::lock::{self, Origin, Rung};
use crate::generate::person::{self, PersonUnit, Retired, UnitsRecord};
use crate::generate::plan::{has_header, header_line, target_root};
use crate::interview::{Env, InterviewError};

/// The answer that keeps a person's code (FS-FLOW-36, FS-FLOW-47).
pub const KEEP: &str = "keep";
/// The answer that takes the engine's proposal (FS-FLOW-36).
pub const ACCEPT: &str = "accept";
/// The answer that says the person changes their code (FS-FLOW-36).
pub const ADAPT: &str = "adapt";
/// The answer that sets the edit aside (FS-FLOW-47).
pub const SET_ASIDE: &str = "set aside";
/// The rung that keeps a unit as a whole (FS-FLOW-50).
pub const UNIT: &str = "unit";
/// The rung that keeps a unit until a regeneration passes on it.
pub const SEED: &str = "seed";
/// The reasons a unit may be kept for; `ir-gap` is a backport.
pub const REASONS: [&str; 4] = ["pack-gap", "model-capability", "platform-quirk", "neutral"];
/// The `cap` answers (FS-FLOW-52).
pub const YES: &str = "yes";
/// The `cap` answer that returns to the fate questions.
pub const NO: &str = "no";

/// The fate of one file (FS-FLOW-47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fate {
    /// The implementer writes the unit from the person's bytes.
    Start,
    /// The engine's bytes come back.
    Reverted,
    /// The edit stays as a person unit.
    Kept,
}

impl Fate {
    /// Its name, as the packet shows it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Reverted => "reverted",
            Self::Kept => "kept",
        }
    }
}

/// The index from which the flow's fate and rung answers count: past the last `cap` answered
/// `no` (FS-FLOW-52).
fn cutoff(record: &FlowRecord) -> usize {
    record
        .questions
        .iter()
        .rposition(|q| {
            q.by == Source::Cap && !q.options.is_empty() && chosen(q).as_deref() == Some(NO)
        })
        .map_or(0, |i| i + 1)
}

fn counted(record: &FlowRecord) -> impl Iterator<Item = &Question> {
    record.questions.iter().skip(cutoff(record))
}

/// The person's choice for the neutral route's files: kept or set aside, when made.
fn neutral_choice(record: &FlowRecord) -> Option<Fate> {
    if let Some((step, c)) = cross::answer(record) {
        match (step.as_str(), c.as_str()) {
            ("proposal", cross::REFUSE) | ("gap", cross::KEEP) => return Some(Fate::Kept),
            ("gap", cross::SET_ASIDE) => return Some(Fate::Reverted),
            _ => {}
        }
    }
    counted(record)
        .filter(|q| q.by == Source::PersonCode && q.step == "fate")
        .filter_map(chosen)
        .last()
        .map(|c| {
            if c == KEEP {
                Fate::Kept
            } else {
                Fate::Reverted
            }
        })
}

/// The fate of each file of a code flow as its answers stand: `None` for a file whose fate a
/// person has not chosen yet. A backport's `start` or `reverted` is settled at staging, from the
/// keys; here it is `start` for every model unit.
#[must_use]
pub fn fates(record: &FlowRecord) -> BTreeMap<String, Option<Fate>> {
    let Some(c) = &record.code else {
        return BTreeMap::new();
    };
    let r = route(record);
    let neutral = neutral_choice(record);
    let platform = super::check::platform_kept(record);
    c.units
        .iter()
        .map(|(path, u)| {
            let fate = if u.writer == "model" {
                match r {
                    Some(Route::Token) => Some(Fate::Reverted),
                    Some(Route::Backport) if platform => Some(Fate::Kept),
                    Some(Route::Backport) => Some(Fate::Start),
                    Some(Route::Neutral) => neutral,
                    None => None,
                }
            } else {
                Some(Fate::Reverted)
            };
            (path.clone(), fate)
        })
        .collect()
}

/// The rung answer for the kept file at `path`, when given.
#[must_use]
pub fn rung_of(record: &FlowRecord, path: &str) -> Option<RungAnswer> {
    counted(record)
        .filter(|q| {
            q.by == Source::PersonCode
                && q.step == "rung"
                && q.about.first().map(String::as_str) == Some(path)
        })
        .filter_map(|q| q.answer.as_ref().and_then(|a| a.rung.clone()))
        .last()
}

/// Whether every file's fate is chosen and every kept file has its rung (FS-FLOW-49).
#[must_use]
pub fn fates_settled(record: &FlowRecord) -> bool {
    fates(record).iter().all(|(path, f)| match f {
        None => false,
        Some(Fate::Kept) => rung_of(record, path).is_some(),
        Some(_) => true,
    })
}

/// The answered escalation questions of a flow: each file's subject and the option chosen.
#[must_use]
pub fn escalation_answers(record: &FlowRecord) -> Vec<(String, String)> {
    record
        .questions
        .iter()
        .filter(|q| q.by == Source::PersonCode && q.step == "escalation")
        .filter_map(|q| Some((q.subject.to_string(), chosen(q)?)))
        .collect()
}

/// The step `fates`: the fate question of a neutral route, then the rung question of each kept
/// file; with entry `unit`, the escalation question at once (FS-FLOW-51).
///
/// # Errors
///
/// [`InterviewError`] from the record.
pub fn ask(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(c) = record.code.clone() else {
        return Ok(());
    };
    let subject = super::feature(&record).unwrap_or_else(|| record.id.to_string());
    let from = cutoff(&record);
    let asked_since = |step: &str, about: &[String]| {
        record
            .questions
            .iter()
            .skip(from)
            .any(|q| q.by == Source::PersonCode && q.step == step && q.about == about)
    };
    if record.entry == Entry::Unit {
        let path = c.files.keys().next().cloned().unwrap_or_default();
        let about = vec![format!("{}:{path}", c.target), "contract".to_owned()];
        if !asked_since("escalation", &about) {
            crate::flow::stage::ask_person_code(
                env,
                id,
                &[crate::flow::stage::Escalated {
                    target: c.target.clone(),
                    path,
                    kind: "contract".to_owned(),
                }],
            )?;
        }
        return Ok(());
    }
    let fs = fates(&record);
    if fs.values().any(Option::is_none) {
        let about = vec![c.target.clone()];
        if !asked_since("fate", &about) {
            push(
                env,
                id,
                Asking {
                    by: Source::PersonCode,
                    subject: Subject::Ir(subject.clone()),
                    step: "fate",
                    question: format!("Keep this edit on {} only, or set it aside?", c.target),
                    options: vec![
                        (KEEP, "Your edit stays on this platform as code you keep."),
                        (
                            SET_ASIDE,
                            "Your edit is not kept: the engine's code comes back.",
                        ),
                    ],
                    proposed: None,
                    about,
                },
            )?;
        }
        return Ok(());
    }
    for (path, f) in fs {
        if f != Some(Fate::Kept) || rung_of(&record, &path).is_some() {
            continue;
        }
        let about = vec![path.clone()];
        if asked_since("rung", &about) {
            continue;
        }
        push(
            env,
            id,
            Asking {
                by: Source::PersonCode,
                subject: Subject::Ir(subject.clone()),
                step: "rung",
                question: format!(
                    "How do you keep {path} on {}: as a whole unit (say why: pack-gap, model-capability, platform-quirk or neutral, and who owns it), or as a seed that gives way once the engine's code passes?",
                    c.target
                ),
                options: vec![
                    (
                        UNIT,
                        "It stays as yours, with the reason and the owner you give.",
                    ),
                    (
                        SEED,
                        "It stays until a regeneration passes its checks on it.",
                    ),
                ],
                proposed: None,
                about,
            },
        )?;
    }
    Ok(())
}

/// Pushes a question past the cutoff (a `cap` answered `no` asks again).
fn push(env: &Env<'_>, id: &RecordId, q: Asking) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let attempt = record.attempt_number();
    record.questions.push(Question {
        id: RecordId::draw(sherpa_base::RecordKind::Question, env.ids),
        by: q.by,
        subject: q.subject,
        step: q.step.to_owned(),
        limit: String::new(),
        bound: 0,
        question: q.question,
        options: q
            .options
            .into_iter()
            .map(|(text, consequence)| crate::flow::Choice {
                text: text.to_owned(),
                consequence: Some(consequence.to_owned()),
            })
            .collect(),
        proposed: q.proposed.map(str::to_owned),
        about: q.about,
        attempt: Some(attempt),
        answer: None,
        asked: Some(env.clock.now()),
    });
    crate::flow::write(env.root, &record)?;
    Ok(())
}

/// Parses a rung answer (FS-FLOW-50): `seed`, or `unit <reason>` with `owner <name>` (the
/// author when no owner is named).
///
/// # Errors
///
/// `hand/ir-gap` (exit 5) for the reason `ir-gap`; `hand/not-model-unit` (exit 5) for a file that
/// is not a model unit; `flow/option` (exit 2) for an answer that names no rung or no reason.
pub fn parse_rung(
    record: &FlowRecord,
    q: &Question,
    words: &str,
    author: &str,
) -> Result<RungAnswer, InterviewError> {
    let path = q.about.first().cloned().unwrap_or_default();
    if record
        .code
        .as_ref()
        .and_then(|c| c.units.get(&path))
        .is_some_and(|u| u.writer != "model")
    {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_MODEL_UNIT).with("path", path),
        ));
    }
    let lower = words.trim();
    let (head, owner) = lower
        .split_once(" owner ")
        .map_or((lower, author.to_owned()), |(h, o)| {
            (h, o.trim().to_owned())
        });
    let mut parts = head.split_whitespace();
    let rung = parts.next().unwrap_or_default();
    let reason = parts.next().map(str::to_owned);
    let option = || {
        InterviewError::Usage(Box::new(
            Diagnostic::error(crate::flow::OPTION)
                .with("question", q.id.to_string())
                .with("options", "unit <reason> owner <name>, seed"),
        ))
    };
    match rung {
        SEED => Ok(RungAnswer {
            rung: Rung::Seed,
            reason: None,
            owner,
        }),
        UNIT => {
            let reason = reason.ok_or_else(option)?;
            if reason == "ir-gap" {
                return Err(InterviewError::refused(
                    Diagnostic::error(IR_GAP).with("path", path),
                ));
            }
            if !REASONS.contains(&reason.as_str()) {
                return Err(option());
            }
            Ok(RungAnswer {
                rung: Rung::Unit,
                reason: Some(reason),
                owner,
            })
        }
        _ => Err(option()),
    }
}

/// The fates the staging put in its copy, by path, as the packet shows them.
#[must_use]
pub fn fates_path(flow: &RecordId) -> String {
    format!("{}.fates.json", crate::flow::stage::copy_dir(flow))
}

/// The fates the last staging of `flow` computed.
#[must_use]
pub fn staged_fates(root: &Path, flow: &RecordId) -> BTreeMap<String, Fate> {
    std::fs::read(root.join(fates_path(flow)))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn units_record(root: &Path, target: &str) -> Result<UnitsRecord, InterviewError> {
    Ok(person::read(root, target)
        .map_err(InterviewError::Record)?
        .unwrap_or_else(|| UnitsRecord::new(target)))
}

fn write_units(copy: &Path, record: &UnitsRecord) -> Result<(), InterviewError> {
    let text = person::text(record)?;
    sherpa_store::write_atomic(
        &copy.join(person::record_path(&record.target)),
        text.as_bytes(),
    )?;
    Ok(())
}

/// What the staging of a code flow stops on before generation (FS-FLOW-52).
pub enum Prepared {
    /// The copy holds the fates.
    Ready,
    /// The cap question was asked.
    Asked,
}

/// Puts the fates of the person's files, and the answers on escalated person units, in the copy
/// at `copy` before generation (FS-FLOW-36, FS-FLOW-47, FS-FLOW-50, FS-FLOW-52).
///
/// # Errors
///
/// [`InterviewError`] from the copy or the record.
#[expect(
    clippy::too_many_lines,
    reason = "each fate and each escalation answer, then the cap"
)]
pub fn prepare_copy(
    env: &Env<'_>,
    record: &FlowRecord,
    copy: &Path,
    green_light: RecordId,
) -> Result<Prepared, InterviewError> {
    let Some(code) = env.code else {
        return Ok(Prepared::Ready);
    };
    escalations_in_copy(env, record, copy, green_light)?;
    let Some(c) = &record.code else {
        return Ok(Prepared::Ready);
    };
    if record.entry == Entry::Unit {
        return Ok(Prepared::Ready);
    }
    let Some(pack) = code.packs.get(&c.target) else {
        return Ok(Prepared::Ready);
    };
    let snapshot = Snapshot::read(copy)?;
    let plan = crate::generate::plan::plan(copy, &snapshot, &c.target, pack, code.plan);
    let Some(mut lock) = lock::read(copy, &c.target).map_err(InterviewError::Record)? else {
        return Ok(Prepared::Ready);
    };
    let tree = target_root(copy, &c.target);
    let mut units = units_record(copy, &c.target)?;
    let mut staged = BTreeMap::new();
    let mut kept_by_ir: BTreeMap<String, u32> = BTreeMap::new();
    for (path, fate) in fates(record) {
        let Some(entry) = lock.files.get_mut(&path) else {
            continue;
        };
        let planned = plan.units.iter().find(|p| p.unit.path == path);
        let header = planned.is_some_and(|p| has_header(pack, &p.unit));
        let bytes = std::fs::read(tree.join(&path)).unwrap_or_default();
        let content = Hash::of_bytes(crate::generate::plan::body(&bytes, header));
        let fate = match fate {
            Some(Fate::Start) if planned.is_some_and(|p| p.key == entry.key) => Fate::Reverted,
            Some(f) => f,
            None => Fate::Reverted,
        };
        match fate {
            Fate::Reverted => {
                // The engine's bytes come back: generation writes the unit again.
                let _ = std::fs::remove_file(tree.join(&path));
            }
            Fate::Start => {
                // The implementer writes the unit from the person's bytes (FS-GEN-34).
                entry.content = content;
            }
            Fate::Kept => {
                let Some(rung) = rung_of(record, &path) else {
                    continue;
                };
                entry.origin = Origin::Person;
                entry.rung = Some(rung.rung);
                entry.content = content;
                entry.validated_under = Hash::of_bytes(b"");
                entry.provenance = None;
                let ir = entry.ir.clone().unwrap_or_default();
                *kept_by_ir.entry(ir.clone()).or_default() += 1;
                units.units.insert(
                    path.clone(),
                    PersonUnit {
                        unit: entry.unit.clone(),
                        ir,
                        version: entry.version.clone().unwrap_or_default(),
                        rung: rung.rung,
                        reason: rung.reason.clone(),
                        owner: rung.owner.clone(),
                        hash: content,
                        act: green_light,
                        key: Hash::of_bytes(b""),
                        status: "current".to_owned(),
                        keeps: 0,
                        renewed: Vec::new(),
                    },
                );
                sherpa_store::write_atomic(
                    &copy.join(person::canonical_path(&c.target, &path)),
                    crate::generate::plan::body(&bytes, header),
                )?;
            }
        }
        staged.insert(path, fate);
    }
    // FS-FLOW-52: more person units for one file and target than the project allows.
    for ir in kept_by_ir.keys() {
        let n =
            u32::try_from(units.units.values().filter(|u| u.ir == *ir).count()).unwrap_or(u32::MAX);
        let allowed = units.caps.get(ir).map_or(env.settings.person_units, |cap| {
            cap.n.max(env.settings.person_units)
        });
        if n <= allowed {
            continue;
        }
        let about = vec![format!("{ir}@{}", c.target), n.to_string()];
        let answered = record
            .questions
            .iter()
            .skip(cutoff(record))
            .rfind(|q| q.by == Source::Cap && q.about == about)
            .and_then(chosen);
        if answered.as_deref() == Some(YES) {
            units.caps.insert(
                ir.clone(),
                person::Cap {
                    n,
                    act: green_light,
                },
            );
        } else {
            {
                if record
                    .open_questions()
                    .all(|q| !(q.by == Source::Cap && q.about == about))
                {
                    push(
                        env,
                        &record.id,
                        Asking {
                            by: Source::Cap,
                            subject: Subject::Ir(ir.clone()),
                            step: "cap",
                            question: format!(
                                "Keep {n} units of your own code for {ir} on {}?",
                                c.target
                            ),
                            options: vec![
                                (
                                    YES,
                                    "The higher number is recorded for this file and platform.",
                                ),
                                (NO, "You choose again what becomes of your files."),
                            ],
                            proposed: None,
                            about,
                        },
                    )?;
                }
                return Ok(Prepared::Asked);
            }
        }
    }
    let text = lock::bytes(&lock).map_err(|e| {
        InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_base::RuleId::new("staging/lock"))
                .with("reason", e.to_string()),
        ))
    })?;
    sherpa_store::write_atomic(&copy.join(lock::path(&c.target)), text.as_bytes())?;
    if !units.units.is_empty() || !units.caps.is_empty() || !units.retired.is_empty() {
        write_units(copy, &units)?;
    }
    let bytes = serde_json::to_vec(&staged).map_err(|e| {
        InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_base::RuleId::new("staging/fates"))
                .with("reason", e.to_string()),
        ))
    })?;
    std::fs::write(env.root.join(fates_path(&record.id)), bytes)?;
    Ok(Prepared::Ready)
}

/// The answers on escalated person units, put in the copy (FS-FLOW-36): `accept` puts the
/// proposal in place as the engine's and retires the unit; `adapt` takes the person's new bytes
/// to be checked again.
fn escalations_in_copy(
    env: &Env<'_>,
    record: &FlowRecord,
    copy: &Path,
    green_light: RecordId,
) -> Result<(), InterviewError> {
    let Some(code) = env.code else {
        return Ok(());
    };
    for (subject, answer) in escalation_answers(record) {
        let Some((target, path)) = subject.split_once(':') else {
            continue;
        };
        let Some(pack) = code.packs.get(target) else {
            continue;
        };
        let Some(mut lock) = lock::read(copy, target).map_err(InterviewError::Record)? else {
            continue;
        };
        let Some(entry) = lock.files.get_mut(path) else {
            continue;
        };
        if entry.origin != Origin::Person {
            continue;
        }
        let snapshot = Snapshot::read(copy)?;
        let plan = crate::generate::plan::plan(copy, &snapshot, target, pack, code.plan);
        let Some(p) = plan.units.iter().find(|p| p.unit.path == path) else {
            continue;
        };
        let header = has_header(pack, &p.unit);
        let tree = target_root(copy, target);
        let mut units = units_record(copy, target)?;
        match answer.as_str() {
            ACCEPT => {
                let kept = env
                    .root
                    .join(crate::flow::stage::proposal_kept(&record.id, target, path));
                let Ok(body) = std::fs::read(copy.join(person::proposal_path(target, path)))
                    .or_else(|_| std::fs::read(kept))
                else {
                    continue;
                };
                let mut bytes = Vec::new();
                if header && let Ok(line) = header_line(pack, &p.unit, &p.key) {
                    bytes.extend_from_slice(format!("{line}\n").as_bytes());
                }
                bytes.extend_from_slice(&body);
                std::fs::write(tree.join(path), &bytes)?;
                entry.origin = Origin::Engine;
                entry.rung = None;
                entry.content = Hash::of_bytes(&body);
                entry.key = p.key;
                entry.validated_under = p.key;
                entry.inputs = p.halves.map(|h| h.inputs);
                entry.process = p.halves.map(|h| h.process);
                entry.version = p.unit.ir.as_ref().map(|(_, v)| v.clone());
                if let Some(u) = units.units.remove(path) {
                    units.retired.push(Retired {
                        path: path.to_owned(),
                        unit: u.unit,
                        why: ACCEPT.to_owned(),
                        act: Some(green_light),
                    });
                }
                let _ = std::fs::remove_file(copy.join(person::canonical_path(target, path)));
                let _ = std::fs::remove_file(copy.join(person::proposal_path(target, path)));
            }
            ADAPT => {
                let bytes = std::fs::read(tree.join(path)).unwrap_or_default();
                let content = Hash::of_bytes(crate::generate::plan::body(&bytes, header));
                entry.content = content;
                entry.validated_under = Hash::of_bytes(b"");
                if let Some(u) = units.units.get_mut(path) {
                    u.hash = content;
                }
                sherpa_store::write_atomic(
                    &copy.join(person::canonical_path(target, path)),
                    crate::generate::plan::body(&bytes, header),
                )?;
                let _ = std::fs::remove_file(copy.join(person::proposal_path(target, path)));
            }
            _ => {
                if let Some(u) = units.units.get_mut(path) {
                    u.keeps += 1;
                }
            }
        }
        let text = lock::bytes(&lock).map_err(|e| {
            InterviewError::Record(Box::new(
                Diagnostic::error(sherpa_base::RuleId::new("staging/lock"))
                    .with("reason", e.to_string()),
            ))
        })?;
        sherpa_store::write_atomic(&copy.join(lock::path(target)), text.as_bytes())?;
        write_units(copy, &units)?;
    }
    Ok(())
}

/// After generation in the copy, a unit adopted under this staging takes the key its check
/// passed under, with no renewal (FS-GEN-36).
///
/// # Errors
///
/// [`InterviewError`] from the copy.
pub fn settle_copy(
    record: &FlowRecord,
    copy: &Path,
    green_light: RecordId,
) -> Result<(), InterviewError> {
    let Some(c) = &record.code else {
        return Ok(());
    };
    let Ok(Some(mut units)) = person::read(copy, &c.target) else {
        return Ok(());
    };
    let Some(lock) = lock::read(copy, &c.target).map_err(InterviewError::Record)? else {
        return Ok(());
    };
    let before = units.clone();
    for (path, u) in &mut units.units {
        if u.act != green_light {
            continue;
        }
        if let Some(e) = lock.files.get(path) {
            u.key = e.validated_under;
            u.version = e.version.clone().unwrap_or_default();
            u.renewed.clear();
        }
    }
    if units != before {
        write_units(copy, &units)?;
    }
    Ok(())
}

/// The fates the packet shows (FS-FLOW-47): each staged file with its fate.
#[must_use]
pub fn packet_fates(root: &Path, record: &FlowRecord) -> Vec<crate::flow::packet::Fate> {
    let Some(c) = &record.code else {
        return Vec::new();
    };
    let mut out: Vec<crate::flow::packet::Fate> = staged_fates(root, &record.id)
        .into_iter()
        .map(|(path, f)| crate::flow::packet::Fate {
            target: c.target.clone(),
            path,
            fate: f.name().to_owned(),
        })
        .collect();
    for (subject, answer) in escalation_answers(record) {
        if let Some((target, path)) = subject.split_once(':') {
            out.push(crate::flow::packet::Fate {
                target: target.to_owned(),
                path: path.to_owned(),
                fate: if answer == ACCEPT { "engine" } else { "kept" }.to_owned(),
            });
        }
    }
    out
}
