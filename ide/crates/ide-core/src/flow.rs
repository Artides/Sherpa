//! The flow panel's view-model (plan 7.3, rules 3.5, 3.6, 3.9, 3.11, 3.12; docs/sherpa.md 6.2). The engine orders the
//! steps: when nobody must act, the only machine action is `flow.next`; when someone must, the only primary action is
//! `waiting.act`. The IDE never knows the order of the steps itself.

use crate::model::{FlowCost, FlowCount, FlowQuestion, FlowStatus, Waiting};
use crate::theme::Token;
use crate::tree::Glyph;
use sherpa_protocol::Exit;

/// The engine's phases, in the order of the spine (`PHASES` of `src/core/flow/flow.ts`).
pub const PHASES: [&str; 12] = ["interview", "brief", "g1", "diff", "backport", "ir", "g2", "freeze", "generate", "g3", "g4", "done"];

/// Phases that happen inside the one signed Result: shown bracketed.
const INSIDE_RESULT: [&str; 3] = ["freeze", "generate", "g3"];

pub fn phase_label(phase: &str) -> &'static str {
    match phase {
        "interview" => "Interview",
        "brief" => "Brief",
        "g1" => "Brief review",
        "diff" => "Your edit",
        "backport" => "Back to the IR",
        "ir" => "IR",
        "g2" => "IR freeze",
        "freeze" => "Freeze",
        "generate" => "Generate",
        "g3" => "Code check",
        "g4" => "Integration check",
        "done" => "Done",
        _ => "Unknown phase",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseState {
    Past,
    Current,
    Future,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseMark {
    pub phase: &'static str,
    pub label: &'static str,
    pub state: PhaseState,
    /// Freeze, generate and G3 run inside the Result.
    pub inside_result: bool,
}

/// The spine of this flow: A shows interview, brief and G1 only when it starts from an interview; B's two phases only for
/// B.
pub fn spine(status: &FlowStatus) -> Vec<PhaseMark> {
    let b = status.is_b();
    let from_interview = status.entry.as_deref() == Some("interview");
    let current = PHASES.iter().position(|p| *p == status.phase);
    PHASES
        .iter()
        .enumerate()
        .filter(|(_, p)| match **p {
            "interview" | "brief" | "g1" => !b && from_interview,
            "diff" | "backport" => b,
            _ => true,
        })
        .map(|(i, p)| PhaseMark {
            phase: p,
            label: phase_label(p),
            state: match current {
                Some(c) if i < c => PhaseState::Past,
                Some(c) if i == c => PhaseState::Current,
                _ => PhaseState::Future,
            },
            inside_result: INSIDE_RESULT.contains(p),
        })
        .collect()
}

/// The machine step `flow.next` would run, in words.
pub fn step_label(step: &str) -> String {
    match step {
        "interview" => "Ask the next interview question".into(),
        "g1" => "Review the brief (G1)".into(),
        "write" => "Write the IR".into(),
        "scenarios" => "Write the scenarios".into(),
        "revise" => "Revise the draft".into(),
        "verify" => "Verify the draft".into(),
        "read" => "Read your edit".into(),
        "check" => "Check the code against the IR".into(),
        "result-packet" => "Prepare the Result".into(),
        "ready" => "Run the integration check and finish".into(),
        other => format!("Run {other}"),
    }
}

/// What a packet to approve is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approve {
    Brief,
    Behavior,
    Result,
}

impl Approve {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "brief" => Some(Approve::Brief),
            "behavior" => Some(Approve::Behavior),
            "result" => Some(Approve::Result),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Approve::Brief => "the brief",
            Approve::Behavior => "Behavior",
            Approve::Result => "the Result",
        }
    }
}

/// The one primary action of the panel.
#[derive(Debug, Clone, PartialEq)]
pub enum Primary {
    /// Nobody must act: run the next machine step.
    RunNext {
        next: Option<String>,
        label: String,
    },
    /// `flow.answer`, one question at a time.
    Answer {
        questions: Vec<FlowQuestion>,
    },
    /// `flow.intent`.
    Intent,
    /// `flow.approve`, over the packet whose hash is `packet`.
    Approve {
        what: Approve,
        packet: String,
    },
    /// `flow.resolve`: the code is right, the intent is right, only on this platform.
    Resolve {
        questions: Vec<FlowQuestion>,
    },
    /// `flow.decide`: freeze, close or park.
    Decide,
    /// `flow.rebase`, the only act when the flow is behind.
    Rebase {
        why: String,
    },
    /// `question.close` for each question of the brief.
    CloseQuestions {
        brief: String,
        questions: Vec<FlowQuestion>,
    },
    /// The person removes the cause; `try_again` when `flow.next` retries.
    Unblock {
        why: String,
        try_again: bool,
    },
    Done,
}

impl Primary {
    /// The method the primary action calls.
    pub fn method(&self) -> Option<&'static str> {
        Some(match self {
            Primary::RunNext { .. } | Primary::Unblock { try_again: true, .. } => "flow.next",
            Primary::Answer { .. } => "flow.answer",
            Primary::Intent => "flow.intent",
            Primary::Approve { .. } => "flow.approve",
            Primary::Resolve { .. } => "flow.resolve",
            Primary::Decide => "flow.decide",
            Primary::Rebase { .. } => "flow.rebase",
            Primary::CloseQuestions { .. } => "question.close",
            Primary::Unblock { try_again: false, .. } | Primary::Done => return None,
        })
    }

    /// Whether it is a person's act (it opens the drawer) rather than a machine step.
    pub fn is_person(&self) -> bool {
        !matches!(self, Primary::RunNext { .. } | Primary::Unblock { .. } | Primary::Done)
    }
}

fn who(w: &Waiting) -> String {
    match w.who.as_str() {
        "person" => "You".into(),
        "owner" => "The owner".into(),
        other => other.to_string(),
    }
}

/// `waiting` as one sentence (7.3).
pub fn sentence(w: &Waiting) -> String {
    let subject = w.subject.as_deref().map(|s| format!(" on {s}")).unwrap_or_default();
    match w.what.as_str() {
        "answer" if w.questions.len() == 1 => format!("{} must answer a question{subject}.", who(w)),
        "answer" => format!("{} must answer {} questions{subject}.", who(w), w.questions.len()),
        "intent" => format!("{} must say the intent{subject}.", who(w)),
        "approve" => format!(
            "{} must sign {}{subject}.",
            who(w),
            w.approve.as_deref().and_then(Approve::parse).map(Approve::word).unwrap_or("a packet")
        ),
        "resolve" => format!("{} must say which is right, the code or the intent{subject}.", who(w)),
        "decide" => format!("{} must decide the exception packet{subject}.", who(w)),
        "rebase" => format!("The flow is behind: {}", w.why.as_deref().unwrap_or("the base moved")),
        "unblock" => format!("Blocked: {}", w.why.as_deref().unwrap_or("the engine gave no reason")),
        other => format!("{} must act ({other}){subject}.", who(w)),
    }
}

/// The primary action for a status: the engine's `waiting.act`, or `flow.next` when nobody must act.
pub fn primary(status: &FlowStatus) -> Primary {
    if status.phase == "done" {
        return Primary::Done;
    }
    if let Some(why) = &status.behind {
        return Primary::Rebase { why: why.clone() };
    }
    let Some(w) = &status.waiting else {
        let label = status.next.as_deref().map(step_label).unwrap_or_else(|| "Run the next step".into());
        return Primary::RunNext { next: status.next.clone(), label };
    };
    match w.act.as_deref().unwrap_or_default() {
        "flow.answer" => Primary::Answer { questions: w.questions.clone() },
        "flow.intent" => Primary::Intent,
        "flow.approve" => match (w.approve.as_deref().and_then(Approve::parse), &w.packet) {
            (Some(what), Some(packet)) => Primary::Approve { what, packet: packet.clone() },
            _ => Primary::Unblock { why: "the engine asks for a signature but names no packet".into(), try_again: false },
        },
        "flow.resolve" => Primary::Resolve { questions: w.questions.clone() },
        "flow.decide" => Primary::Decide,
        "flow.rebase" => Primary::Rebase { why: w.why.clone().unwrap_or_else(|| "the base moved".into()) },
        "question.close" => Primary::CloseQuestions { brief: w.subject.clone().unwrap_or_default(), questions: w.questions.clone() },
        "flow.next" => Primary::Unblock { why: w.why.clone().unwrap_or_default(), try_again: true },
        _ => Primary::Unblock { why: w.why.clone().unwrap_or_else(|| sentence(w)), try_again: false },
    }
}

/// A call that failed, as the panel shows it (rule 3.9).
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub method: String,
    pub message: String,
    pub exit: Option<Exit>,
    /// `data.rule` or `data.stop`, for a refusal.
    pub rule: Option<String>,
    /// The step `flow.status` gave when it failed.
    pub step: Option<String>,
}

impl Failure {
    /// Exit 4 (paused, resumable; a cancel too): Run again.
    pub fn offers_run_again(&self) -> bool {
        self.exit == Some(Exit::Paused)
    }

    /// Exit 5: the same call is not offered again unchanged.
    pub fn refused(&self) -> bool {
        self.exit == Some(Exit::Refused)
    }

    pub fn headline(&self) -> String {
        match self.exit {
            Some(Exit::WaitsForPerson) => "A person must act first".into(),
            Some(Exit::Paused) => "Paused: it can run again".into(),
            Some(Exit::Refused) => "Refused".into(),
            Some(Exit::Usage) => "The call was not valid".into(),
            _ => "Failed".into(),
        }
    }

    pub fn tone(&self) -> Token {
        match self.exit {
            Some(Exit::WaitsForPerson) => Token::Human,
            Some(Exit::Paused) => Token::Blocked,
            _ => Token::Bad,
        }
    }

    pub fn glyph(&self) -> Glyph {
        match self.exit {
            Some(Exit::WaitsForPerson) => Glyph::Person,
            Some(Exit::Paused) => Glyph::Pause,
            _ => Glyph::Cross,
        }
    }
}

/// The failures of `flow.next` on one flow, newest last, to tell a stall (plan 5.3): the same step failed twice with no
/// `waiting`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    pub failures: Vec<Failure>,
}

impl History {
    pub fn push(&mut self, failure: Failure) {
        self.failures.push(failure);
        if self.failures.len() > 10 {
            self.failures.remove(0);
        }
    }

    /// A success clears the history.
    pub fn clear(&mut self) {
        self.failures.clear();
    }

    pub fn last(&self) -> Option<&Failure> {
        self.failures.last()
    }

    /// The engine's message when the last two failures of `flow.next` were the same step with the same message and the
    /// flow waits for nobody.
    pub fn stalled(&self, status: &FlowStatus) -> Option<String> {
        if status.waiting.is_some() || status.behind.is_some() {
            return None;
        }
        let n = self.failures.len();
        if n < 2 {
            return None;
        }
        let (a, b) = (&self.failures[n - 2], &self.failures[n - 1]);
        (a.method == "flow.next" && b.method == "flow.next" && a.step == b.step && a.message == b.message).then(|| b.message.clone())
    }
}

/// Everything the flow panel draws for one flow.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowView {
    pub id: String,
    pub title: String,
    pub spine: Vec<PhaseMark>,
    /// The current step in words.
    pub step: String,
    /// `waiting` as one sentence, or what the machine will do.
    pub sentence: String,
    pub primary: Primary,
    pub behind: Option<String>,
    pub failure: Option<Failure>,
    pub stalled: Option<String>,
    pub numbers: Option<Numbers>,
}

/// The three numbers (docs/sherpa.md 6.7).
#[derive(Debug, Clone, PartialEq)]
pub struct Numbers {
    pub dollars: f64,
    pub machine_minutes: f64,
    pub decisions: i64,
    pub interactions: i64,
    pub human_minutes: f64,
}

impl Numbers {
    pub fn of(cost: &FlowCost, count: Option<&FlowCount>) -> Self {
        let people = count.unwrap_or(&cost.people);
        Self {
            dollars: cost.cost_usd,
            machine_minutes: cost.machine_minutes,
            decisions: people.decisions,
            interactions: people.interactions,
            human_minutes: people.human_minutes,
        }
    }

    pub fn words(&self) -> [String; 3] {
        [
            format!("${:.2}", self.dollars),
            format!("{:.1} machine min", self.machine_minutes),
            format!("{} decisions · {} interactions · ≤{:.0} person min", self.decisions, self.interactions, self.human_minutes),
        ]
    }
}

pub fn view(status: &FlowStatus, history: Option<&History>, numbers: Option<Numbers>) -> FlowView {
    let mode = status.mode.clone().unwrap_or_default();
    let title = format!("{} · flow {} · {}", status.id, status.flow.clone().unwrap_or_default(), mode);
    let primary = primary(status);
    let sentence = match (&status.waiting, &primary) {
        (_, Primary::Done) => "The flow is done.".into(),
        (_, Primary::Rebase { why }) => format!("The flow is behind: {why}. Rebase takes the new base."),
        (Some(w), _) => sentence(w),
        (None, Primary::RunNext { label, .. }) => format!("Nobody must act. Next: {label}."),
        (None, _) => String::new(),
    };
    let step = status.step.as_deref().map(|s| match s {
        "answer" | "approve" | "intent" | "resolve" | "decide" | "rebase" | "unblock" => format!("Waiting: {s}"),
        other => step_label(other),
    });
    FlowView {
        id: status.id.clone(),
        title,
        spine: spine(status),
        step: step.unwrap_or_default(),
        sentence,
        behind: status.behind.clone(),
        failure: history.and_then(History::last).cloned(),
        stalled: history.and_then(|h| h.stalled(status)),
        primary,
        numbers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn status(v: serde_json::Value) -> FlowStatus {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn the_spine_of_a_and_b() {
        let a = status(json!({"id": "CH-1", "flow": "A", "entry": "interview", "phase": "g1"}));
        let names: Vec<&str> = spine(&a).iter().map(|p| p.phase).collect();
        assert_eq!(names, vec!["interview", "brief", "g1", "ir", "g2", "freeze", "generate", "g3", "g4", "done"]);
        assert_eq!(spine(&a)[2].state, PhaseState::Current);
        assert_eq!(spine(&a)[0].state, PhaseState::Past);
        assert!(spine(&a)[5].inside_result);
        let intent = status(json!({"id": "CH-2", "flow": "A", "entry": "intent", "phase": "ir"}));
        assert_eq!(spine(&intent)[0].phase, "ir");
        let b = status(json!({"id": "CH-3", "flow": "B", "entry": "diff", "phase": "backport"}));
        let names: Vec<&str> = spine(&b).iter().map(|p| p.phase).collect();
        assert_eq!(&names[..3], &["diff", "backport", "ir"]);
    }

    #[test]
    fn nobody_waits_so_the_only_act_is_flow_next() {
        let s = status(json!({"id": "CH-1", "phase": "ir", "next": "write", "waiting": null}));
        assert_eq!(primary(&s), Primary::RunNext { next: Some("write".into()), label: "Write the IR".into() });
        assert_eq!(primary(&s).method(), Some("flow.next"));
        assert!(!primary(&s).is_person());
    }

    #[test]
    fn someone_waits_so_the_only_act_is_waiting_act() {
        let s = status(
            json!({"id": "CH-1", "phase": "g1", "waiting": {"who": "owner", "what": "approve", "act": "flow.approve", "approve": "brief", "packet": "sha256:a"}}),
        );
        assert_eq!(primary(&s), Primary::Approve { what: Approve::Brief, packet: "sha256:a".into() });
        assert_eq!(view(&s, None, None).sentence, "The owner must sign the brief.");
        let q = status(
            json!({"id": "CH-1", "phase": "interview", "waiting": {"who": "person", "what": "answer", "act": "flow.answer", "subject": "notes",
            "questions": [{"id": "T-2", "by": "interviewer", "question": "What?", "options": ["a", "b"], "default": "a"}]}}),
        );
        let Primary::Answer { questions } = primary(&q) else { panic!() };
        assert_eq!(questions[0].default.as_deref(), Some("a"));
        assert_eq!(view(&q, None, None).sentence, "You must answer a question on notes.");
        let close = status(
            json!({"id": "CH-1", "phase": "g1", "waiting": {"who": "person", "what": "answer", "act": "question.close", "subject": "notes", "questions": [{"id": "Q-1"}]}}),
        );
        assert!(matches!(primary(&close), Primary::CloseQuestions { ref brief, .. } if brief == "notes"));
        let unblock = status(
            json!({"id": "CH-1", "phase": "g2", "waiting": {"who": "person", "what": "unblock", "act": "flow.next", "why": "a tool is missing"}}),
        );
        assert_eq!(primary(&unblock), Primary::Unblock { why: "a tool is missing".into(), try_again: true });
        let show = status(
            json!({"id": "CH-1", "phase": "g2", "waiting": {"who": "person", "what": "unblock", "act": "flow.show", "why": "Verify blocks"}}),
        );
        assert_eq!(primary(&show).method(), None);
    }

    #[test]
    fn behind_offers_only_rebase() {
        let s = status(
            json!({"id": "CH-1", "phase": "g2", "behind": "notes.domain moved to 0.2.0", "waiting": {"who": "person", "what": "rebase", "act": "flow.rebase"}}),
        );
        assert_eq!(primary(&s), Primary::Rebase { why: "notes.domain moved to 0.2.0".into() });
        let s = status(json!({"id": "CH-1", "phase": "g2", "behind": "x", "waiting": null, "next": "verify"}));
        assert_eq!(primary(&s).method(), Some("flow.rebase"));
    }

    #[test]
    fn a_stall_is_two_identical_failures_with_nobody_waiting() {
        let s = status(json!({"id": "CH-1", "phase": "ir", "step": "revise", "next": "revise", "waiting": null}));
        let failure = |m: &str| Failure {
            method: "flow.next".into(),
            message: m.into(),
            exit: Some(Exit::Failed),
            rule: None,
            step: Some("revise".into()),
        };
        let mut h = History::default();
        h.push(failure("no draft"));
        assert_eq!(h.stalled(&s), None);
        h.push(failure("no draft"));
        assert_eq!(h.stalled(&s).as_deref(), Some("no draft"));
        assert_eq!(view(&s, Some(&h), None).stalled.as_deref(), Some("no draft"));
        let mut other = History::default();
        other.push(failure("a"));
        other.push(failure("b"));
        assert_eq!(other.stalled(&s), None);
        h.clear();
        assert_eq!(h.stalled(&s), None);
    }

    #[test]
    fn exits_decide_what_is_offered() {
        let f = |exit| Failure { method: "flow.next".into(), message: String::new(), exit: Some(exit), rule: None, step: None };
        assert!(f(Exit::Paused).offers_run_again());
        assert!(!f(Exit::Refused).offers_run_again());
        assert!(f(Exit::Refused).refused());
        assert_eq!(f(Exit::WaitsForPerson).tone(), Token::Human);
    }

    #[test]
    fn the_three_numbers() {
        let cost: FlowCost = serde_json::from_value(json!({"change": "CH-1", "costUsd": 0.1075, "machineMinutes": 2.5, "people": {"decisions": 2, "interactions": 9, "humanMinutes": 14}})).unwrap();
        let n = Numbers::of(&cost, None);
        assert_eq!(n.words(), ["$0.11".to_string(), "2.5 machine min".into(), "2 decisions · 9 interactions · ≤14 person min".into()]);
    }
}
