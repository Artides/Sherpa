//! The interview's settings in the project's configuration: `interview.readBack` and
//! `interview.window` (FS-BRIEF-16, FS-BRIEF-20) and the bounds of its model-only loops in `limits`
//! (FS-BRIEF-13, FS-BRIEF-16, FS-BRIEF-30; 11 FS-MODEL-32), with G2's bounds and threshold (07
//! FS-GATE-11, FS-GATE-12; 04 FS-SEM-34). No key limits questions, turns or
//! answers: such a key is unknown (FS-BRIEF-11).

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};

/// A key the configuration does not know.
pub const UNKNOWN_KEY: RuleId = RuleId::new("config/unknown-key");
/// A value of the wrong kind or out of range.
pub const INVALID: RuleId = RuleId::new("config/invalid");

/// Every key of `limits`: the bounds of model-only loops of every area (11 FS-MODEL-28…33) and the
/// runner's own. A limit of questions, turns, minutes, money or tokens is none of them.
pub const LIMIT_KEYS: [&str; 17] = [
    "providerRetries",
    "parallelCalls",
    "loopKeepTurns",
    "loopTurns",
    "questionRetries",
    "readBackRetries",
    "briefWriterAttempts",
    "writerAttempts",
    "findingRounds",
    "implementerAttempts",
    "escalationAttempts",
    "implementerTurns",
    "g2Reviews",
    "reviserQuestions",
    "mutationScore",
    "readerReads",
    "personUnits",
];

const INTERVIEW_KEYS: [&str; 2] = ["readBack", "window"];

/// The interview's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Read back after this many answers to questions; `None`, never (FS-BRIEF-16).
    pub read_back: Option<u32>,
    /// The low-novelty window `w` (FS-BRIEF-20).
    pub window: usize,
    /// Retries of a refused question before it becomes a question to a person (FS-BRIEF-13).
    pub question_retries: u32,
    /// Retries of a read-back whose points cite no turn of the person (FS-BRIEF-16).
    pub read_back_retries: u32,
    /// Attempts of a brief writer, a delta writer or the architect (FS-BRIEF-30, FS-BRIEF-34).
    pub brief_writer_attempts: u32,
    /// Attempts of the IR writer on one kind, and of the pre-flight and scenario writer (06
    /// FS-WRITE-05, FS-WRITE-16, FS-WRITE-29).
    pub writer_attempts: u32,
    /// Rounds of the reviser on one draft (06 FS-WRITE-27; 07 FS-GATE-11).
    pub finding_rounds: u32,
    /// G2's reviews of one draft version before its blocking findings are asked (07 FS-GATE-12).
    pub g2_reviews: u32,
    /// The reviser's questions on one draft before its blocking findings are asked (FS-GATE-12).
    pub reviser_questions: u32,
    /// The mutation score threshold `limits.mutationScore`, in thousandths (04 FS-SEM-34).
    pub mutation_score: u32,
    /// The diff reader's reads in one code flow (08 FS-FLOW-42).
    pub reader_reads: u32,
    /// The person units one IR file may have on one target (08 FS-FLOW-52).
    pub person_units: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            read_back: None,
            window: sherpa_brief::interview::DEFAULT_WINDOW,
            question_retries: 2,
            read_back_retries: 1,
            brief_writer_attempts: 3,
            writer_attempts: 3,
            finding_rounds: 3,
            g2_reviews: 3,
            reviser_questions: 8,
            mutation_score: 800,
            reader_reads: 3,
            person_units: 2,
        }
    }
}

impl Settings {
    /// The settings in the configuration's data, with the diagnostics of its `interview` and
    /// `limits` keys; a key in error keeps its default.
    #[must_use]
    pub fn load(config: &Value) -> (Self, Vec<Diagnostic>) {
        let mut out = Self::default();
        let mut found = Vec::new();
        let mut unknown = |pointer: String, key: &str| {
            found.push(
                Diagnostic::error(UNKNOWN_KEY)
                    .pointer(pointer)
                    .with("key", key),
            );
        };
        if let Some(map) = config.get("interview").and_then(Value::as_object) {
            for key in map.keys().filter(|k| !INTERVIEW_KEYS.contains(&k.as_str())) {
                unknown(format!("/interview/{key}"), key);
            }
        }
        if let Some(map) = config.get("limits").and_then(Value::as_object) {
            for key in map.keys().filter(|k| !LIMIT_KEYS.contains(&k.as_str())) {
                unknown(format!("/limits/{key}"), key);
            }
        }
        let number = |pointer: &str, min: u64, found: &mut Vec<Diagnostic>| -> Option<u32> {
            let value = config.pointer(pointer)?;
            if let Some(n) = value.as_u64().filter(|n| *n >= min) {
                u32::try_from(n).ok()
            } else {
                found.push(
                    Diagnostic::error(INVALID)
                        .pointer(pointer)
                        .with("min", min.to_string()),
                );
                None
            }
        };
        out.read_back = number("/interview/readBack", 2, &mut found);
        if let Some(w) = number("/interview/window", 1, &mut found) {
            out.window = usize::try_from(w).unwrap_or(out.window);
        }
        if let Some(n) = number("/limits/questionRetries", 0, &mut found) {
            out.question_retries = n;
        }
        if let Some(n) = number("/limits/readBackRetries", 0, &mut found) {
            out.read_back_retries = n;
        }
        if let Some(n) = number("/limits/briefWriterAttempts", 1, &mut found) {
            out.brief_writer_attempts = n;
        }
        if let Some(n) = number("/limits/writerAttempts", 1, &mut found) {
            out.writer_attempts = n;
        }
        if let Some(n) = number("/limits/findingRounds", 1, &mut found) {
            out.finding_rounds = n;
        }
        if let Some(n) = number("/limits/g2Reviews", 1, &mut found) {
            out.g2_reviews = n;
        }
        if let Some(n) = number("/limits/reviserQuestions", 1, &mut found) {
            out.reviser_questions = n;
        }
        if let Some(n) = number("/limits/readerReads", 1, &mut found) {
            out.reader_reads = n;
        }
        if let Some(n) = number("/limits/personUnits", 1, &mut found) {
            out.person_units = n;
        }
        if let Some(v) = config.pointer("/limits/mutationScore") {
            match v.as_f64().filter(|x| (0.0..=1.0).contains(x)) {
                // In range, so the product is in 0..=1000.
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share in 0..=1 times 1000 fits"
                )]
                Some(x) => out.mutation_score = (x * 1000.0).round() as u32,
                None => found.push(
                    Diagnostic::error(INVALID)
                        .pointer("/limits/mutationScore")
                        .with("min", "0"),
                ),
            }
        }
        (out, found)
    }
}
