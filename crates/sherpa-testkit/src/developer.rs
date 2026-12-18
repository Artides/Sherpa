//! The scripted developer (16-reference-app.md FS-APP-16…24, FS-APP-28): its answers are a
//! function of the script, the link before the question and the question's labels (`topic`,
//! `options`, `about`) only; never of the question's wording or of anything else a model wrote.
//! The script is data, one of the sample's three inputs (`examples/lend-inputs/script.yaml`).

use std::collections::BTreeMap;

use serde::Deserialize;
use sherpa_brief::model::{By, Link, TurnBody};
use sherpa_brief::{EntryId, Phase, Topic};

/// The answer to a further question once a topic's fact and deep items are released (FS-APP-17).
pub const NOTHING_MORE: &str = "Nothing more about that.";
/// The answer on an unknown topic or a topic the script does not name (FS-APP-18).
pub const DONT_KNOW: &str = "I don't know.";
/// The answer to a read-back (FS-APP-21).
pub const CONFIRM: &str = "Yes, that's right.";

/// Lend's script, as committed.
pub const LEND: &str = include_str!("../../../examples/lend-inputs/script.yaml");

/// What the script says about one topic.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicScript {
    /// The fact, given to the first question on the topic.
    #[serde(default)]
    pub fact: Option<String>,
    /// The deep items, released one per further question.
    #[serde(default)]
    pub deep: Vec<String>,
    /// The developer does not know.
    #[serde(default)]
    pub unknown: bool,
    /// On an unknown topic, the pattern of the option to pick when exactly one matches (FS-APP-20).
    #[serde(default)]
    pub choose: Option<String>,
}

impl TopicScript {
    fn items(&self) -> usize {
        usize::from(self.fact.is_some()) + self.deep.len()
    }
}

/// An amendment the scenario plants (FS-APP-28).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Planted {
    /// Where: `architectural-ready`.
    pub after: String,
    /// The correction.
    pub text: String,
    /// The entries it is about.
    pub about: Vec<EntryId>,
}

/// What a functional ready names next, and what the developer does at a banner it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Then {
    /// Interview the architecture.
    Interview,
    /// Let the architect propose.
    Propose,
    /// The feature changes no architecture.
    Unchanged,
}

/// What the developer does at a banner when the script has nothing left (FS-APP-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OnBanner {
    /// `flow.review` for the phase.
    #[default]
    Review,
    /// `flow.propose` (E02's architecture, FS-APP-15).
    Propose,
}

/// A scenario's plan.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    /// The `then` of the functional ready (FS-APP-23).
    pub then: Then,
    /// The act taken at an architecture banner with nothing left to say.
    #[serde(default)]
    pub architecture_banner: OnBanner,
    /// The planted amendments.
    #[serde(default)]
    pub amendments: Vec<Planted>,
}

/// A late answer a G0 variant plants (FS-APP-33): given to the first question after the
/// developer's `after`-th turn, whatever its topic, in place of what the script would release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Late {
    /// The developer turns before the question it answers.
    pub after: usize,
    /// The answer.
    pub text: String,
}

/// An amendment a G0 variant plants (FS-APP-28, FS-APP-33).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amendment {
    /// The correction.
    pub text: String,
    /// The entries it is about.
    pub about: Vec<EntryId>,
}

/// A script variant of the G0 cases (FS-APP-33): the script as committed, with a late answer,
/// more deep items per functional topic, or a planted amendment.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    /// The late answer.
    #[serde(default)]
    pub late: Option<Late>,
    /// Deep items added after each functional topic's own, in order.
    #[serde(default)]
    pub deep: BTreeMap<Topic, Vec<String>>,
    /// The amendment the developer makes after architectural ready.
    #[serde(default)]
    pub amend: Option<Amendment>,
}

/// What one answer of the developer released (FS-APP-17, FS-APP-18, FS-APP-20, FS-APP-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Released {
    /// The topic's fact.
    Fact,
    /// The next deep item.
    Deep,
    /// "Nothing more about that.": everything of the topic was released before.
    Nothing,
    /// "I don't know.": an unknown topic, or one the script does not name.
    Unknown,
    /// An option picked by number on an unknown topic (FS-APP-20).
    Chosen,
    /// "Yes, that's right." to a read-back.
    Confirmed,
    /// A variant's late answer (FS-APP-33).
    Late,
}

/// A script: per phase, per topic, what the developer knows; and the scenarios' plans.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// The functional topics.
    pub functional: BTreeMap<Topic, TopicScript>,
    /// The architecture topics.
    pub architecture: BTreeMap<Topic, TopicScript>,
    /// The scenarios, by name.
    #[serde(default)]
    pub scenarios: BTreeMap<String, Plan>,
    /// The keyed answers of the IR phase (FS-APP-25, FS-APP-32): an ask, a harmonise finding or a
    /// judge question gets the answer keyed to its `about` set.
    #[serde(default)]
    pub keyed: Vec<Keyed>,
    /// The variants of the G0 cases, by name (FS-APP-33).
    #[serde(default)]
    pub variants: BTreeMap<String, Variant>,
    /// The late answer of the variant in force.
    #[serde(skip)]
    late: Option<Late>,
    /// The amendment of the variant in force.
    #[serde(skip)]
    amend: Option<Amendment>,
}

/// One keyed answer (FS-APP-32).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyed {
    /// The `about` set it answers, in any order.
    pub about: Vec<String>,
    /// Who asks: `irWriter`, `harmonise`, `reviser` or `judge`.
    pub by: String,
    /// The answer.
    pub answer: String,
}

/// Why the developer cannot answer: the question should never have reached a person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unscripted {
    /// The script does not read.
    #[error("the script does not read: {0}")]
    Script(String),
    /// The turn is not an interviewer question or read-back of the link.
    #[error("turn {0} is not a question of the interviewer")]
    NotAQuestion(u32),
    /// The question's topic is off the phase's list (FS-APP-19): the program check was bypassed.
    #[error("turn {0} has a topic off the phase's list")]
    OffList(u32),
}

impl Script {
    /// The script in YAML `text`.
    ///
    /// # Errors
    ///
    /// [`Unscripted::Script`] when it does not read.
    pub fn parse(text: &str, file: &str) -> Result<Self, Unscripted> {
        let source = sherpa_text::read(text, file);
        if let Some(d) = source.diagnostics.first() {
            return Err(Unscripted::Script(d.rule.to_string()));
        }
        let value = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
        serde_json::from_value(value).map_err(|e| Unscripted::Script(e.to_string()))
    }

    /// Lend's script.
    ///
    /// # Errors
    ///
    /// [`Unscripted::Script`] when it does not read.
    pub fn lend() -> Result<Self, Unscripted> {
        Self::parse(LEND, "examples/lend-inputs/script.yaml")
    }

    fn phase(&self, phase: Phase) -> &BTreeMap<Topic, TopicScript> {
        match phase {
            Phase::Functional => &self.functional,
            Phase::Architecture => &self.architecture,
        }
    }

    /// The script with variant `name` in force (FS-APP-33).
    ///
    /// # Errors
    ///
    /// [`Unscripted::Script`] when the script has no such variant.
    pub fn variant(&self, name: &str) -> Result<Self, Unscripted> {
        let v = self
            .variants
            .get(name)
            .ok_or_else(|| Unscripted::Script(format!("no variant {name}")))?;
        let mut out = self.clone();
        for (topic, items) in &v.deep {
            out.functional
                .entry(*topic)
                .or_default()
                .deep
                .extend(items.iter().cloned());
        }
        out.late.clone_from(&v.late);
        out.amend.clone_from(&v.amend);
        Ok(out)
    }

    /// The amendment of the variant in force.
    #[must_use]
    pub const fn amendment(&self) -> Option<&Amendment> {
        self.amend.as_ref()
    }

    /// The question of `link` the variant's late answer is given to: the first interviewer question
    /// after the developer's `after`-th turn.
    #[must_use]
    pub fn late_turn(&self, link: &Link) -> Option<u32> {
        let late = self.late.as_ref()?;
        let mut answers = 0;
        for t in &link.turns {
            if t.by == By::Developer && matches!(t.body, TurnBody::Answer(_)) {
                answers += 1;
            } else if t.by == By::Interviewer
                && matches!(t.body, TurnBody::Question(_))
                && answers >= late.after
            {
                return Some(t.n);
            }
        }
        None
    }

    /// The questions of the interviewer on `topic` in `link` before turn `n` (FS-APP-17: per phase
    /// link and per topic; a read-back is not a question; the question a late answer went to
    /// released nothing of its topic).
    fn asked(&self, link: &Link, topic: Topic, n: u32) -> usize {
        let late = self.late_turn(link);
        link.turns
            .iter()
            .filter(|t| t.n < n && t.by == By::Interviewer && Some(t.n) != late)
            .filter(|t| matches!(&t.body, TurnBody::Question(q) if q.topic == Some(topic)))
            .count()
    }

    /// The developer's answer to the interviewer's turn `n` of `link`.
    ///
    /// # Errors
    ///
    /// [`Unscripted`] when the turn is no interviewer question, or its topic is off the list.
    pub fn answer(&self, link: &Link, n: u32) -> Result<String, Unscripted> {
        self.released(link, n).map(|(text, _)| text)
    }

    /// The developer's answer to the interviewer's turn `n` of `link`, with what it released.
    ///
    /// # Errors
    ///
    /// [`Unscripted`] when the turn is no interviewer question, or its topic is off the list.
    pub fn released(&self, link: &Link, n: u32) -> Result<(String, Released), Unscripted> {
        if link.kind == sherpa_brief::model::LinkKind::Clarify {
            return self
                .keyed_answer(link, n)
                .map(|text| (text, Released::Fact));
        }
        let turn = link
            .turns
            .iter()
            .find(|t| t.n == n && t.by == By::Interviewer)
            .ok_or(Unscripted::NotAQuestion(n))?;
        let question = match &turn.body {
            TurnBody::Readback(_) => return Ok((CONFIRM.to_owned(), Released::Confirmed)),
            TurnBody::Question(q) => q,
            _ => return Err(Unscripted::NotAQuestion(n)),
        };
        let phase = link.kind.phase().ok_or(Unscripted::NotAQuestion(n))?;
        let topic = question
            .topic
            .filter(|t| t.phase() == phase)
            .ok_or(Unscripted::OffList(n))?;
        if let Some(late) = &self.late
            && self.late_turn(link) == Some(n)
        {
            return Ok((late.text.clone(), Released::Late));
        }
        let Some(script) = self.phase(phase).get(&topic) else {
            return Ok((DONT_KNOW.to_owned(), Released::Unknown));
        };
        if script.unknown {
            let picked = Self::choose(script, &question.options);
            let released = if picked == DONT_KNOW {
                Released::Unknown
            } else {
                Released::Chosen
            };
            return Ok((picked, released));
        }
        let k = self.asked(link, topic, n);
        let item = if k == 0 {
            script.fact.clone().map(|f| (f, Released::Fact))
        } else {
            script.deep.get(k - 1).cloned().map(|d| (d, Released::Deep))
        };
        Ok(item.unwrap_or_else(|| (NOTHING_MORE.to_owned(), Released::Nothing)))
    }

    /// The answer to question `n` of a clarify link (FS-APP-25): the one keyed to its `about` set
    /// and its asker, or "I don't know.".
    ///
    /// # Errors
    ///
    /// [`Unscripted::NotAQuestion`] when the turn is no question.
    pub fn keyed_answer(&self, link: &Link, n: u32) -> Result<String, Unscripted> {
        let turn = link.turn(n).ok_or(Unscripted::NotAQuestion(n))?;
        let TurnBody::Question(q) = &turn.body else {
            return Err(Unscripted::NotAQuestion(n));
        };
        let by = serde_json::to_value(turn.by)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut about = q.about.clone();
        about.sort();
        Ok(self
            .keyed
            .iter()
            .find(|k| {
                let mut a = k.about.clone();
                a.sort();
                a == about && k.by == by
            })
            .map_or_else(|| DONT_KNOW.to_owned(), |k| k.answer.clone()))
    }

    /// The option picked by number on an unknown topic with a `choose` pattern (FS-APP-20).
    fn choose(script: &TopicScript, options: &[String]) -> String {
        let pattern = script.choose.as_deref().and_then(|c| {
            regex::RegexBuilder::new(&regex::escape(c))
                .case_insensitive(true)
                .build()
                .ok()
        });
        let Some(re) = pattern else {
            return DONT_KNOW.to_owned();
        };
        let matching: Vec<usize> = options
            .iter()
            .enumerate()
            .filter(|(_, o)| re.is_match(o))
            .map(|(i, _)| i + 1)
            .collect();
        match matching.as_slice() {
            [one] => one.to_string(),
            _ => DONT_KNOW.to_owned(),
        }
    }

    /// Whether any fact or deep item of the link's phase is unreleased before turn `n`
    /// (FS-APP-22).
    #[must_use]
    pub fn unreleased(&self, link: &Link, n: u32) -> bool {
        let Some(phase) = link.kind.phase() else {
            return false;
        };
        self.phase(phase)
            .iter()
            .any(|(topic, s)| !s.unknown && self.asked(link, *topic, n) < s.items())
    }

    /// The deep items of `phase`.
    #[must_use]
    pub fn deep_items(&self, phase: Phase) -> usize {
        self.phase(phase)
            .values()
            .filter(|s| !s.unknown)
            .map(|s| s.deep.len())
            .sum()
    }

    /// The plan of scenario `name`.
    #[must_use]
    pub fn plan(&self, name: &str) -> Option<&Plan> {
        self.scenarios.get(name)
    }
}
