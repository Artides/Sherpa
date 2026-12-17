//! The token rung (FS-FLOW-41): the whole diff is a change of values a design-token asset lowers
//! to. The rung holds when every touched file is code a program makes from an IR file binding a
//! design-token asset, and some values of that asset, changed as the diff changes numbers,
//! render the person's bytes exactly: the engine proves it by rendering in a copy, never by
//! writing the person's asset (FS-REC-03). The flow then waits for the person to change the
//! asset as named (`before → after`), and goes on as an asset flow (FS-FLOW-21) in the same
//! record.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Hash, RecordId};
use sherpa_ir::model::header::AssetFormat;
use sherpa_ir::project::Snapshot;

use super::{CodeState, RungTried};
use crate::flow::FlowRecord;
use crate::flow::spec::{verify_status, wait};
use crate::interview::status::{Act, Next, Phase, Status};
use crate::interview::{Env, InterviewError, Settings};

/// The asset values the token rung named (FS-FLOW-41).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenChange {
    /// The asset, by its path.
    pub asset: String,
    /// Each value to change.
    pub values: Vec<TokenValue>,
}

/// One value of the asset to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenValue {
    /// Its place in the asset, as a JSON pointer.
    pub key: String,
    /// Its value now.
    pub before: Value,
    /// The value the person's bytes imply.
    pub after: Value,
}

fn refuse(env: &Env<'_>, id: &RecordId, reason: &str) -> Result<(), InterviewError> {
    record_rung(env, id, false, reason.to_owned(), None)
}

fn record_rung(
    env: &Env<'_>,
    id: &RecordId,
    held: bool,
    reason: String,
    change: Option<TokenChange>,
) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    if let Some(c) = record.code.as_mut() {
        c.rungs.retain(|r| r.rung != "token");
        c.rungs.push(RungTried {
            rung: "token".to_owned(),
            held,
            reason,
        });
        c.token = change;
    }
    crate::flow::write(env.root, &record)?;
    Ok(())
}

/// The numbers a unified diff removes and adds, pairwise in the order they appear.
fn number_pairs(diff: &str) -> Vec<(f64, f64)> {
    let numbers = |line: &str| -> Vec<f64> {
        line.split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|t| t.parse::<f64>().ok())
            .collect()
    };
    let removed: Vec<f64> = diff
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .flat_map(|l| numbers(&l[1..]))
        .collect();
    let added: Vec<f64> = diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .flat_map(|l| numbers(&l[1..]))
        .collect();
    removed
        .into_iter()
        .zip(added)
        .filter(|(a, b)| (a - b).abs() > f64::EPSILON)
        .collect()
}

/// The JSON pointers of `value` whose number is `n`.
fn leaves(value: &Value, at: &str, n: f64, out: &mut Vec<String>) {
    match value {
        Value::Number(x) if x.as_f64().is_some_and(|v| (v - n).abs() < f64::EPSILON) => {
            out.push(at.to_owned());
        }
        Value::Object(m) => {
            for (k, v) in m {
                let k = k.replace('~', "~0").replace('/', "~1");
                leaves(v, &format!("{at}/{k}"), n, out);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                leaves(v, &format!("{at}/{i}"), n, out);
            }
        }
        _ => {}
    }
}

/// The step `token` (FS-FLOW-41): tries the rung and records it.
///
/// # Errors
///
/// [`InterviewError`] from the record or the copy.
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(c) = record.code.clone() else {
        return Ok(());
    };
    if c.units.values().any(|u| u.writer == "model") {
        return refuse(
            env,
            id,
            "Some code you changed is written by a model, not made by a program from a design-token asset.",
        );
    }
    let snapshot = Snapshot::read(env.root)?;
    let assets: Vec<String> = c
        .units
        .values()
        .filter_map(|u| u.ir.as_ref())
        .filter_map(|ir| snapshot.working.get(ir))
        .flat_map(|e| e.ir.header().assets.iter())
        .filter(|a| a.format == AssetFormat::Dtcg)
        .map(|a| a.path.clone())
        .collect();
    let Some(asset) = assets.first().cloned() else {
        return refuse(
            env,
            id,
            "The code you changed is not made from a design-token asset.",
        );
    };
    match prove(env, &record, &c, &asset)? {
        Some(change) => record_rung(
            env,
            id,
            true,
            "Every value you changed is a value of a design-token asset.".to_owned(),
            Some(change),
        ),
        None => refuse(
            env,
            id,
            "No change of the design-token asset's values renders your bytes exactly.",
        ),
    }
}

/// Proves, in a copy, that changing the asset's values as the diff changes numbers renders the
/// person's bytes exactly; returns the values when it does.
fn prove(
    env: &Env<'_>,
    record: &FlowRecord,
    c: &CodeState,
    asset: &str,
) -> Result<Option<TokenChange>, InterviewError> {
    let Some(code) = env.code else {
        return Ok(None);
    };
    let Some(pack) = code.packs.get(&c.target) else {
        return Ok(None);
    };
    let Ok(text) = std::fs::read_to_string(env.root.join(asset)) else {
        return Ok(None);
    };
    let Ok(mut tokens) = serde_json::from_str::<Value>(&text) else {
        return Ok(None);
    };
    let mut values = Vec::new();
    for (before, after) in number_pairs(&super::diff_text(env.root, record)) {
        let mut at = Vec::new();
        leaves(&tokens, "", before, &mut at);
        let Some(key) = at.first().cloned() else {
            return Ok(None);
        };
        let new = serde_json::Number::from_f64(after).map_or(Value::Null, |n| {
            if after.fract() == 0.0 && after.abs() < 9.0e15 {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a whole number below 2^53 converts exactly"
                )]
                Value::from(after as i64)
            } else {
                Value::Number(n)
            }
        });
        if let Some(slot) = tokens.pointer_mut(&key) {
            let old = std::mem::replace(slot, new.clone());
            values.push(TokenValue {
                key,
                before: old,
                after: new,
            });
        }
    }
    if values.is_empty() {
        return Ok(None);
    }
    let copy = env
        .root
        .join(crate::flow::stage::copy_dir(&record.id))
        .with_extension("token");
    crate::flow::stage::copy_tree(env.root, &copy)?;
    let proved = render_equal(env, &copy, c, asset, &tokens, pack, code);
    let _ = std::fs::remove_dir_all(&copy);
    Ok(proved?.then(|| TokenChange {
        asset: asset.to_owned(),
        values,
    }))
}

fn render_equal(
    env: &Env<'_>,
    copy: &Path,
    c: &CodeState,
    asset: &str,
    tokens: &Value,
    pack: &sherpa_pack::load::Pack,
    code: &crate::flow::Code<'_>,
) -> Result<bool, InterviewError> {
    let text = serde_json::to_string_pretty(tokens).unwrap_or_default();
    std::fs::write(copy.join(asset), text)?;
    let snapshot = Snapshot::read(copy)?;
    let plan = crate::generate::plan::plan(copy, &snapshot, &c.target, pack, code.plan);
    let tree = crate::generate::plan::target_root(env.root, &c.target);
    let mut equal = !c.files.is_empty();
    for path in c.files.keys() {
        let Some(p) = plan.units.iter().find(|p| &p.unit.path == path) else {
            equal = false;
            continue;
        };
        let header = crate::generate::plan::has_header(pack, &p.unit);
        let person = std::fs::read(tree.join(path)).unwrap_or_default();
        let rendered = p.bytes.clone().unwrap_or_default();
        if crate::generate::plan::body(&person, header)
            != crate::generate::plan::body(&rendered, header)
        {
            equal = false;
        }
    }
    Ok(equal)
}

/// Whether the asset holds every value the flow named; and which were changed otherwise.
fn holds(root: &Path, t: &TokenChange) -> (bool, Vec<String>) {
    let tokens = std::fs::read_to_string(root.join(&t.asset))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);
    let mut all = true;
    let mut other = Vec::new();
    for v in &t.values {
        let now = tokens.pointer(&v.key);
        if now != Some(&v.after) {
            all = false;
            if now != Some(&v.before) {
                other.push(v.key.clone());
            }
        }
    }
    (all, other)
}

/// The status of a code flow on the token route: the wait for the asset's values, then the asset
/// flow's steps.
///
/// # Errors
///
/// [`InterviewError`] when a record does not read.
pub fn status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
    mut st: Status,
) -> Result<Status, InterviewError> {
    let Some(t) = record.code.as_ref().and_then(|c| c.token.clone()) else {
        return Ok(st);
    };
    let (all, other) = holds(root, &t);
    if !all {
        let mut why = format!(
            "Change these values in {}, then run the next step:",
            t.asset
        );
        for v in &t.values {
            let _ = write!(why, " {} {} → {};", v.key, v.before, v.after);
        }
        if !other.is_empty() {
            let _ = write!(
                why,
                " Some were changed otherwise meanwhile ({}): set them as named.",
                other.join(", ")
            );
        }
        st.waiting = Some(wait(vec![Act::Unblock], why));
        return Ok(st);
    }
    let snapshot = Snapshot::read(root)?;
    let binding = crate::flow::spec::binding(&snapshot, &t.asset);
    let drafted = !record.irs.is_empty()
        && binding.iter().all(|f| {
            snapshot
                .working
                .get(f)
                .is_some_and(|e| e.ir.header().status == sherpa_ir::model::Status::Draft)
        });
    if !drafted {
        st.next = Some(Next::Asset);
        st.phase = Phase::Ir;
        return Ok(st);
    }
    verify_status(root, record, settings, &mut st)?;
    Ok(st)
}

/// The values named, by key, for a reader.
#[must_use]
pub fn named(t: &TokenChange) -> BTreeMap<String, (Value, Value)> {
    t.values
        .iter()
        .map(|v| (v.key.clone(), (v.before.clone(), v.after.clone())))
        .collect()
}

/// The hash of the asset as it is now.
#[must_use]
pub fn asset_hash(root: &Path, t: &TokenChange) -> Hash {
    Hash::of_bytes(&std::fs::read(root.join(&t.asset)).unwrap_or_default())
}
