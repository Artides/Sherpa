//! Findings (FS-GATE-07…10, FS-GATE-13, FS-GATE-19): stable keys, evidence verified by program,
//! blocking or question, the merge of reports by key and the aggregation of samples.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, RecordId};
use sherpa_model::Role;

/// A finding's key: `<check>:<part>…`, built from IDs only, never a time, a sample number or a
/// model's text (FS-GATE-07).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FindingKey(String);

/// Text that is not a finding key.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
#[error("not a finding key: {0}")]
pub struct KeyError(pub String);

fn is_check(text: &str) -> bool {
    let Some((area, kind)) = text.split_once(['.', '/']) else {
        return false;
    };
    !area.is_empty()
        && !kind.is_empty()
        && area.chars().all(|c| c.is_ascii_alphanumeric())
        && kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

fn is_part(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && !text.contains([':', '\n', '\r', '#'])
}

impl FindingKey {
    /// The key of `check` about `parts`.
    ///
    /// # Errors
    ///
    /// [`KeyError`] when the check or a part breaks the grammar.
    pub fn new(check: &str, parts: &[&str]) -> Result<Self, KeyError> {
        let mut text = check.to_owned();
        for p in parts {
            text.push(':');
            text.push_str(p);
        }
        Self::parse(&text)
    }

    /// The key of a program check about `parts`, each part made to fit the grammar: `:`, `#` and
    /// line ends become `-`, an empty part `-`. `check` is a rule ID of the engine.
    #[must_use]
    pub(crate) fn program(check: &str, parts: &[&str]) -> Self {
        let mut text = check.to_owned();
        for p in parts {
            let part: String = p
                .trim()
                .chars()
                .map(|c| {
                    if matches!(c, ':' | '#' | '\n' | '\r') {
                        '-'
                    } else {
                        c
                    }
                })
                .collect();
            text.push(':');
            text.push_str(if part.is_empty() { "-" } else { &part });
        }
        Self(text)
    }

    /// Parses `text`.
    ///
    /// # Errors
    ///
    /// [`KeyError`] when it is not a key.
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        let mut parts = text.split(':');
        let ok = parts.next().is_some_and(is_check) && {
            let rest: Vec<&str> = parts.collect();
            !rest.is_empty() && rest.iter().all(|p| is_part(p))
        };
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(KeyError(text.to_owned()))
        }
    }

    /// The check ID, the key's first part.
    #[must_use]
    pub fn check(&self) -> &str {
        self.0.split(':').next().unwrap_or_default()
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FindingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for FindingKey {
    type Error = KeyError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<FindingKey> for String {
    fn from(value: FindingKey) -> Self {
        value.0
    }
}

/// Whether a finding blocks or waits for a person (FS-GATE-09). Nothing else exists: no finding
/// is advice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Its check may block and its evidence is verified, or it is a program diagnostic.
    Blocking,
    /// Everything else: asked of a person, in full.
    Question,
}

/// Where a finding stands (07, Deliberate differences).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Raised and not yet asked.
    Open,
    /// Asked, with no answer yet (or blocking, whatever the answer).
    Asked,
    /// Answered, and the answer holds while its element is unchanged (FS-GATE-14).
    Kept,
    /// Answered `change`: not clear until the change is made.
    ToChange,
    /// Raised before, and no longer raised after its element changed as asked.
    Resolved,
    /// No longer raised on the current subject hash.
    Gone,
}

/// A quote and the source it quotes (FS-GATE-08).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// The source quoted: an entry ID, a turn, a file.
    pub source: String,
    /// The quote as the judge gave it.
    pub text: String,
    /// Whether a program found it in its source.
    pub found: bool,
}

/// An element or entry a finding names, and whether it exists in the subject (FS-GATE-08).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    /// The element's ID or path.
    pub id: String,
    /// Whether it exists.
    pub exists: bool,
}

/// A finding's evidence (FS-GATE-08).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    /// The quotes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quotes: Vec<Quote>,
    /// The elements named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<Element>,
    /// A program's result, run again to verify it: the rule or the result it gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// The judge's reason, in its words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

impl Evidence {
    /// No evidence at all: every quote empty, no element that exists, no program result. Such a
    /// finding is dropped and counted (FS-GATE-08).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.program.is_none()
            && self.quotes.iter().all(|q| q.text.trim().is_empty())
            && !self.elements.iter().any(|e| e.exists)
    }

    /// Whether a program verified the evidence: a program result, or quotes that are all found in
    /// sources that exist.
    #[must_use]
    pub fn verified(&self) -> bool {
        self.program.is_some()
            || (!self.quotes.is_empty()
                && self.quotes.iter().all(|q| q.found)
                && self.elements.iter().all(|e| e.exists))
    }
}

/// The one quote check of the engine (FS-GATE-08): after every run of white space in both texts is
/// replaced by one space and both are trimmed, the quote is a non-empty substring of the source.
#[must_use]
pub fn quote_found(quote: &str, source: &str) -> bool {
    let quote = squeeze(quote);
    !quote.is_empty() && squeeze(source).contains(&quote)
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How many samples raised a finding, of how many (FS-GATE-19), written `k/n`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Raised {
    /// Samples that raised it.
    pub k: u32,
    /// Samples made.
    pub n: u32,
}

impl fmt::Display for Raised {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.k, self.n)
    }
}

impl Serialize for Raised {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Raised {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let parsed = text
            .split_once('/')
            .and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?)));
        parsed
            .map(|(k, n)| Self { k, n })
            .ok_or_else(|| serde::de::Error::custom(format!("not k/n: {text}")))
    }
}

/// The rule that decides whether a finding that may block does block (FS-GATE-19). It never drops
/// a finding: one raised in fewer samples is a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Aggregate {
    /// Raised in at least one sample.
    #[default]
    Any,
    /// Raised in more than half the samples.
    Majority,
    /// Raised in at least `k` samples.
    KOfN(u32),
}

impl Aggregate {
    /// The rule a role's settings name (`roles.<role>.aggregate` and `k`); `any` when they name
    /// none or one this engine does not know.
    #[must_use]
    pub fn from_settings(aggregate: Option<&str>, k: Option<u32>) -> Self {
        match (aggregate, k) {
            (Some("majority"), _) => Self::Majority,
            (Some("k-of-n"), Some(k)) => Self::KOfN(k),
            _ => Self::Any,
        }
    }

    /// Whether `k` samples of `n` are enough to block.
    #[must_use]
    pub const fn blocks(self, k: u32, n: u32) -> bool {
        match self {
            Self::Any => k >= 1,
            Self::Majority => 2 * k > n,
            Self::KOfN(m) => k >= m && k >= 1,
        }
    }
}

impl fmt::Display for Aggregate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Any => f.write_str("any"),
            Self::Majority => f.write_str("majority"),
            Self::KOfN(k) => write!(f, "{k}-of-n"),
        }
    }
}

impl Serialize for Aggregate {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Aggregate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        match text.as_str() {
            "any" => Ok(Self::Any),
            "majority" => Ok(Self::Majority),
            other => other
                .strip_suffix("-of-n")
                .and_then(|k| k.parse().ok())
                .map(Self::KOfN)
                .ok_or_else(|| serde::de::Error::custom(format!("not an aggregation: {text}"))),
        }
    }
}

/// One report of one call or one program: what a check says about one thing, before reports
/// with one key are merged.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// The key.
    pub key: FindingKey,
    /// The elements or entries it is about.
    pub elements: Vec<String>,
    /// Its evidence, verified.
    pub evidence: Evidence,
    /// Whether its check is one that may block (FS-GATE-09).
    pub may_block: bool,
}

impl Report {
    /// Whether it may block and its evidence is verified.
    #[must_use]
    pub fn blocking_eligible(&self) -> bool {
        self.may_block && self.evidence.verified()
    }
}

/// A finding: the reports of one key merged (FS-GATE-10), with what a person needs to answer it
/// (FS-GATE-13). The fields after `proposed` belong to the subject's findings record and are not
/// part of a verdict.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// The key.
    pub key: FindingKey,
    /// The judge role, for a judge's finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The elements or entries it names.
    pub elements: Vec<String>,
    /// The evidence of the kept report.
    pub evidence: Evidence,
    /// Whether a program verified that evidence.
    pub verified: bool,
    /// Blocking or a question.
    pub severity: Severity,
    /// Samples that raised it, of the samples made.
    pub raised: Raised,
    /// The number of other reports merged into it.
    pub merged: u32,
    /// What it is about: a file, or brief entries.
    pub about: Vec<String>,
    /// The options of its question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The proposed answer, one of the options; none when the check proposes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// The finding's record ID, drawn once (FS-REC-11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RecordId>,
    /// Where it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    /// The hash of the element or entries it was raised on (FS-GATE-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_hash: Option<Hash>,
}

impl Finding {
    /// A question still waiting for a person: a question whose state is neither answered nor gone.
    #[must_use]
    pub fn is_open_question(&self) -> bool {
        self.severity == Severity::Question
            && !matches!(
                self.state,
                Some(State::Kept | State::Resolved | State::Gone)
            )
    }

    /// The same finding as a verdict holds it: no record ID, state or element hash.
    #[must_use]
    pub fn as_verdict(&self) -> Self {
        Self {
            id: None,
            state: None,
            element_hash: None,
            ..self.clone()
        }
    }
}

/// What the merge dropped, counted by reason (FS-GATE-08).
pub type Drops = BTreeMap<String, u32>;

/// The reason of a finding with no evidence at all.
pub const EMPTY_EVIDENCE: &str = "empty-evidence";

/// Merges the reports of `samples` (one list per sample, in request order) into findings
/// (FS-GATE-10, FS-GATE-19): one finding per key, in the order keys first appear; a report that
/// may block with verified evidence wins over the others, otherwise the first is kept; `merged`
/// counts the others. The finding blocks when its check may block, its kept evidence is verified
/// and `rule` holds for the samples that raised it with verified evidence; otherwise it is a
/// question. A report with no evidence is dropped and counted. `about` and the question's options
/// are left for the check to fill (proposed `change` when it may block and is verified, else
/// `keep`, FS-GATE-13).
#[must_use]
pub fn aggregate(
    samples: &[Vec<Report>],
    rule: Aggregate,
    judge: Option<Role>,
) -> (Vec<Finding>, Drops) {
    let n = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let mut drops = Drops::new();
    let mut order: Vec<FindingKey> = Vec::new();
    let mut by_key: BTreeMap<FindingKey, Vec<(usize, &Report)>> = BTreeMap::new();
    for (s, reports) in samples.iter().enumerate() {
        for r in reports {
            if r.evidence.is_empty() {
                *drops.entry(EMPTY_EVIDENCE.to_owned()).or_default() += 1;
                continue;
            }
            if !by_key.contains_key(&r.key) {
                order.push(r.key.clone());
            }
            by_key.entry(r.key.clone()).or_default().push((s, r));
        }
    }
    let mut out = Vec::new();
    for key in order {
        let Some(reports) = by_key.get(&key) else {
            continue;
        };
        let distinct = |pred: &dyn Fn(&Report) -> bool| {
            let mut seen: Vec<usize> = reports
                .iter()
                .filter(|(_, r)| pred(r))
                .map(|(s, _)| *s)
                .collect();
            seen.dedup();
            u32::try_from(seen.len()).unwrap_or(u32::MAX)
        };
        let k = distinct(&|_| true);
        let k_verified = distinct(&Report::blocking_eligible);
        let Some((_, kept)) = reports
            .iter()
            .find(|(_, r)| r.blocking_eligible())
            .or_else(|| reports.first())
        else {
            continue;
        };
        let eligible = kept.blocking_eligible();
        let severity = if eligible && rule.blocks(k_verified, n) {
            Severity::Blocking
        } else {
            Severity::Question
        };
        out.push(Finding {
            key: key.clone(),
            role: judge,
            elements: kept.elements.clone(),
            evidence: kept.evidence.clone(),
            verified: kept.evidence.verified(),
            severity,
            raised: Raised { k, n },
            merged: u32::try_from(reports.len().saturating_sub(1)).unwrap_or(u32::MAX),
            about: Vec::new(),
            options: vec![KEEP.to_owned(), CHANGE.to_owned()],
            proposed: Some(if eligible { CHANGE } else { KEEP }.to_owned()),
            id: None,
            state: None,
            element_hash: None,
        });
    }
    (out, drops)
}

/// The answer that keeps the specification as it is (FS-GATE-14).
pub const KEEP: &str = "keep";
/// The answer that changes it.
pub const CHANGE: &str = "change";
