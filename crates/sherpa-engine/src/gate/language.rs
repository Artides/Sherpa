//! The packet language rule `packet/language` (FS-GATE-49): everything a person reads before a
//! packet's References block is in words. It refuses YAML keys and values, flow lists, CEL
//! operators and macros, dotted paths and the subject's identifiers, after the quoted texts of the
//! strings catalogue are masked. It is the hook the brief's proposals use
//! ([`sherpa_brief::proposal::PacketLanguage`]).

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_brief::Brief;
use sherpa_brief::proposal::PacketLanguage;

/// A text a person reads that is not in words.
pub const PACKET_LANGUAGE: RuleId = RuleId::new("packet/language");

/// What a fragment is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A YAML key and value at the start of a line or inside braces.
    Yaml,
    /// A flow list.
    FlowList,
    /// A CEL operator or macro.
    Cel,
    /// A dotted path.
    DottedPath,
    /// An identifier of the subject or of a file it requires.
    Identifier,
}

impl Kind {
    /// The kind's name, as the diagnostic gives it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Yaml => "yaml",
            Self::FlowList => "flow-list",
            Self::Cel => "cel",
            Self::DottedPath => "dotted-path",
            Self::Identifier => "identifier",
        }
    }
}

fn regex(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

static PATTERNS: LazyLock<Vec<(Kind, Option<Regex>)>> = LazyLock::new(|| {
    vec![
        (
            Kind::Yaml,
            regex(r"(?m)^[ \t]*(?:-[ \t]+)?[a-z_][A-Za-z0-9_-]*:[ \t]+\S"),
        ),
        (
            Kind::Yaml,
            regex(r"\{[^{}\n]*\b[A-Za-z_][A-Za-z0-9_-]*:[ \t]*[^\s}]"),
        ),
        (Kind::FlowList, regex(r"\[[^\[\]\n]*,[^\[\]\n]*\]")),
        (Kind::Cel, regex(r"==|!=|&&|\|\||<=|>=|![A-Za-z(]")),
        (Kind::Cel, regex(r"\bsize\(|\.(?:all|exists|filter|map)\(")),
        (
            Kind::DottedPath,
            regex(r"\b[A-Za-z_][A-Za-z0-9_]+(?:\.[A-Za-z_][A-Za-z0-9_]+)+\b"),
        ),
    ]
});

static TOKEN: LazyLock<Option<Regex>> =
    LazyLock::new(|| regex(r"[A-Za-z0-9_](?:[A-Za-z0-9_.-]*[A-Za-z0-9_])?"));

/// Whether `text` is shaped like an identifier: an inner capital, a digit, `_` or `-`.
#[must_use]
pub fn identifier_shaped(text: &str) -> bool {
    text.chars().skip(1).any(char::is_uppercase)
        || text
            .chars()
            .any(|c| c.is_ascii_digit() || c == '_' || c == '-')
}

/// The rule, with the identifiers of a subject and the catalogue's texts.
#[derive(Clone, Debug, Default)]
pub struct LanguageRule {
    identifiers: BTreeSet<String>,
    catalogue: Vec<String>,
}

impl LanguageRule {
    /// The rule with no identifier and no catalogue text.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same rule refusing these identifiers too, those shaped like identifiers.
    #[must_use]
    pub fn with_identifiers<I: IntoIterator<Item = String>>(mut self, ids: I) -> Self {
        self.identifiers
            .extend(ids.into_iter().filter(|i| identifier_shaped(i)));
        self
    }

    /// The same rule masking these texts of the strings catalogue first.
    #[must_use]
    pub fn with_catalogue<I: IntoIterator<Item = String>>(mut self, texts: I) -> Self {
        self.catalogue
            .extend(texts.into_iter().filter(|t| !t.is_empty()));
        self
    }

    /// The rule for texts about `brief`: its entry IDs (withdrawn ones included), its link IDs and
    /// the proposals its entries name.
    #[must_use]
    pub fn for_brief(brief: &Brief) -> Self {
        let mut ids: Vec<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
        ids.extend(brief.withdrawn.iter().map(|w| w.id.to_string()));
        ids.extend(brief.chain.iter().map(|c| c.link.to_string()));
        ids.extend(
            brief
                .architecture
                .iter()
                .filter_map(|a| a.proposal.map(|p| p.id.to_string())),
        );
        Self::new().with_identifiers(ids)
    }

    /// The diagnostics of `text`: of its body, the part before its References block. Each names
    /// the fragment's kind and its position (line and column, from 1, in Unicode scalar values).
    #[must_use]
    pub fn check_text(&self, text: &str) -> Vec<Diagnostic> {
        let body = body(text);
        let masked = self.mask(body);
        let mut found: Vec<(usize, Kind)> = Vec::new();
        for (kind, re) in PATTERNS.iter() {
            if let Some(re) = re {
                found.extend(re.find_iter(&masked).map(|m| (m.start(), *kind)));
            }
        }
        if let Some(token) = TOKEN.as_ref() {
            found.extend(
                token
                    .find_iter(&masked)
                    .filter(|m| self.identifiers.contains(m.as_str()))
                    .map(|m| (m.start(), Kind::Identifier)),
            );
        }
        found.sort_by_key(|(at, kind)| (*at, kind.name()));
        found.dedup();
        found
            .into_iter()
            .map(|(at, kind)| {
                let (line, column) = position(&masked, at);
                Diagnostic::error(PACKET_LANGUAGE)
                    .with("kind", kind.name())
                    .with("line", line.to_string())
                    .with("column", column.to_string())
            })
            .collect()
    }

    /// `text` with every catalogue text replaced by spaces of the same length, so positions stay.
    fn mask(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for quote in &self.catalogue {
            let blank = " ".repeat(quote.len());
            out = out.replace(quote.as_str(), &blank);
        }
        out
    }
}

impl PacketLanguage for LanguageRule {
    fn check(&self, text: &str) -> Vec<Diagnostic> {
        self.check_text(text)
    }
}

/// The part of `text` before its References block: a line that reads `References`, alone or as a
/// heading, with or without a colon.
#[must_use]
pub fn body(text: &str) -> &str {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line
            .trim()
            .trim_start_matches('#')
            .trim()
            .trim_end_matches(':');
        if bare == "References" {
            return &text[..at];
        }
        at += line.len();
    }
    text
}

fn position(text: &str, byte: usize) -> (usize, usize) {
    let before = &text[..byte];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count() + 1)
}
