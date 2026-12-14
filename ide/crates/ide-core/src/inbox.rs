//! The questions and approvals inbox (plan 7.4): one list across the flows' `waiting` and `inbox.list`, grouped by who
//! answers. A card says what the act will call; nothing on a card is ever sent without the person's click, and a default is
//! marked, never chosen.

use std::collections::BTreeMap;
use std::path::Path;

use crate::flow::Approve;
use crate::model::{Approver, Approvers, FlowQuestion, Inbox};
use crate::project::Project;

/// What answering a question calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionAct {
    /// `flow.answer`: the person's words, or an option they picked.
    Answer,
    /// `flow.resolve`: three fixed answers.
    Resolve,
    /// `question.close {brief, question, answer?, convention?}`.
    Close { brief: String },
    /// A question of the inbox that no flow of this IDE waits on: shown, answered where it is asked.
    Elsewhere,
}

/// The three answers of a divergence, in the order shown; the second is the engine's default (7.4).
pub const RESOLVE_ANSWERS: [(&str, &str); 3] =
    [("code", "The code is right"), ("intent", "The intent is right"), ("platform", "Only on this platform")];
pub const RESOLVE_DEFAULT: &str = "intent";

#[derive(Debug, Clone, PartialEq)]
pub struct QuestionCard {
    /// The flow that waits on it, when one does.
    pub flow: Option<String>,
    pub id: String,
    /// Who asks: interviewer, reader, divergence, brief, reviser.
    pub by: String,
    pub text: String,
    pub options: Vec<String>,
    /// Marked on the card; sent only when the person picks it.
    pub default: Option<String>,
    /// IR element paths the question is about.
    pub about: Vec<String>,
    pub due: Option<String>,
    pub delegated: bool,
    pub act: QuestionAct,
}

impl QuestionCard {
    /// Whether this card offers the convention field (brief questions only).
    pub fn offers_convention(&self) -> bool {
        matches!(self.act, QuestionAct::Close { .. })
    }

    /// The key drafts are kept under.
    pub fn key(&self) -> String {
        format!("{}/{}", self.flow.as_deref().unwrap_or("inbox"), self.id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCard {
    pub flow: String,
    pub what: Approve,
    pub hash: String,
    /// The role the engine names (`waiting.who`).
    pub role: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Card {
    Question(QuestionCard),
    Packet(PacketCard),
}

/// The cards of one person or role.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub who: String,
    pub cards: Vec<Card>,
}

fn who_word(who: &str) -> String {
    match who {
        "person" => "You".into(),
        "owner" => "Owner".into(),
        other => other.to_string(),
    }
}

/// The inbox: what the flows wait on, then the inbox entries no flow covers. Groups in a stable order (You first).
pub fn groups(project: &Project, inbox: &Inbox) -> Vec<Group> {
    let mut by_who: BTreeMap<String, Vec<Card>> = BTreeMap::new();
    let mut covered = Vec::new();
    for (id, status) in &project.flows {
        let Some(w) = &status.waiting else { continue };
        let who = who_word(&w.who);
        match w.act.as_deref() {
            Some("flow.approve") => {
                if let (Some(what), Some(hash)) = (w.approve.as_deref().and_then(Approve::parse), &w.packet) {
                    by_who.entry(who).or_default().push(Card::Packet(PacketCard {
                        flow: id.clone(),
                        what,
                        hash: hash.clone(),
                        role: w.who.clone(),
                    }));
                }
            }
            Some(act @ ("flow.answer" | "flow.resolve" | "question.close")) => {
                for q in &w.questions {
                    let card = question_card(Some(id), q, act, w.subject.as_deref(), inbox);
                    covered.push(q.id.clone());
                    by_who.entry(who.clone()).or_default().push(Card::Question(card));
                }
            }
            _ => {}
        }
    }
    for q in inbox.questions.iter().filter(|q| q.status == "open" && !covered.contains(&q.id)) {
        let entry = inbox.entries.iter().find(|e| e.question == q.id);
        let who = entry.map(|e| e.person.clone()).or_else(|| q.owner.clone()).unwrap_or_else(|| "Unassigned".into());
        let act = if q.subject_kind() == "brief" { QuestionAct::Close { brief: q.subject_id() } } else { QuestionAct::Elsewhere };
        by_who.entry(who).or_default().push(Card::Question(QuestionCard {
            flow: None,
            id: q.id.clone(),
            by: q.subject_kind(),
            text: q.question.clone(),
            options: Vec::new(),
            default: if q.no_default { None } else { q.default.clone() },
            about: Vec::new(),
            due: entry.and_then(|e| e.due.clone()).or_else(|| q.due.clone()),
            delegated: entry.is_some_and(|e| e.delegated),
            act,
        }));
    }
    let mut out: Vec<Group> = by_who.into_iter().map(|(who, cards)| Group { who, cards }).collect();
    out.sort_by_key(|g| (g.who != "You", g.who != "Owner", g.who.clone()));
    out
}

fn question_card(flow: Option<&String>, q: &FlowQuestion, act: &str, subject: Option<&str>, inbox: &Inbox) -> QuestionCard {
    let listed = inbox.questions.iter().find(|x| x.id == q.id);
    let entry = inbox.entries.iter().find(|e| e.question == q.id);
    let act = match act {
        "flow.resolve" => QuestionAct::Resolve,
        "question.close" => QuestionAct::Close { brief: subject.unwrap_or_default().to_string() },
        _ => QuestionAct::Answer,
    };
    let default = match (&act, &q.default) {
        (_, Some(d)) => Some(d.clone()),
        (QuestionAct::Resolve, None) => Some(RESOLVE_DEFAULT.into()),
        (_, None) => listed.filter(|l| !l.no_default).and_then(|l| l.default.clone()),
    };
    QuestionCard {
        flow: flow.cloned(),
        id: q.id.clone(),
        by: q.by.clone(),
        text: q.question.clone(),
        options: q.options.clone(),
        default,
        about: q.about.clone(),
        due: entry.and_then(|e| e.due.clone()).or_else(|| listed.and_then(|l| l.due.clone())),
        delegated: entry.is_some_and(|e| e.delegated),
        act,
    }
}

/// What the person has typed into cards, kept across reloads by the card's key: a model read again never loses it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drafts {
    texts: BTreeMap<String, String>,
}

impl Drafts {
    pub fn get(&self, key: &str) -> &str {
        self.texts.get(key).map(String::as_str).unwrap_or_default()
    }

    pub fn set(&mut self, key: &str, text: String) {
        if text.is_empty() {
            self.texts.remove(key);
        } else {
            self.texts.insert(key.into(), text);
        }
    }

    /// Forgets the draft of an act that was sent and accepted.
    pub fn sent(&mut self, key: &str) {
        self.texts.remove(key);
    }

    /// Drafts whose question is no longer asked: kept, and shown to the person as not sent.
    pub fn orphans(&self, groups: &[Group]) -> Vec<(String, String)> {
        let live: Vec<String> = groups
            .iter()
            .flat_map(|g| &g.cards)
            .filter_map(|c| match c {
                Card::Question(q) => Some(q.key()),
                Card::Packet(_) => None,
            })
            .collect();
        self.texts.iter().filter(|(k, _)| !live.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect()
    }
}

/// Who the configured key signs as: the approver whose public key is the one beside the key's path (`<key>.pub`). The
/// private key is never read.
pub fn signer(approvers: &Approvers, key: &Path) -> Option<Approver> {
    let mut public = key.as_os_str().to_owned();
    public.push(".pub");
    let text = std::fs::read_to_string(public).ok()?;
    let mine = key_body(&text)?;
    approvers.approvers().into_iter().find(|a| key_body(&a.key).as_deref() == Some(mine.as_str()))
}

fn key_body(text: &str) -> Option<String> {
    let mut parts = text.split_whitespace();
    Some(format!("{} {}", parts.next()?, parts.next()?))
}

/// Whether an approver holds the role a packet waits on.
pub fn role_suffices(approver: &Approver, role: &str) -> bool {
    role == "person" || approver.roles.iter().any(|r| r == role)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FlowStatus;
    use serde_json::json;

    fn project(statuses: Vec<serde_json::Value>) -> Project {
        let mut p = Project::default();
        for s in statuses {
            let s: FlowStatus = serde_json::from_value(s).unwrap();
            p.flows.insert(s.id.clone(), s);
        }
        p
    }

    fn inbox() -> Inbox {
        serde_json::from_value(json!({
            "entries": [{"person": "simulated-owner", "question": "Q-1", "subject": "notes", "text": "Archived?", "due": "2026-12-17", "status": "open", "delegated": false}],
            "questions": [{"id": "Q-1", "subject": {"kind": "brief", "id": "notes"}, "question": "Archived?", "default": "No.", "owner": "the product owner", "status": "open"}]
        }))
        .unwrap()
    }

    #[test]
    fn one_list_across_flows_and_the_inbox_grouped_by_who() {
        let p = project(vec![
            json!({"id": "CH-1", "phase": "interview", "waiting": {"who": "person", "what": "answer", "act": "flow.answer", "questions": [{"id": "T-2", "by": "interviewer", "question": "What?", "options": ["a", "b"], "default": "b"}]}}),
            json!({"id": "CH-2", "phase": "g1", "waiting": {"who": "owner", "what": "approve", "act": "flow.approve", "approve": "brief", "packet": "sha256:p"}}),
            json!({"id": "CH-3", "phase": "g2", "waiting": {"who": "person", "what": "resolve", "act": "flow.resolve", "questions": [{"id": "Q3", "by": "divergence", "question": "Which?"}]}}),
        ]);
        let g = groups(&p, &inbox());
        assert_eq!(g.iter().map(|g| g.who.as_str()).collect::<Vec<_>>(), vec!["You", "Owner", "simulated-owner"]);
        let Card::Question(q) = &g[0].cards[0] else { panic!() };
        assert_eq!((q.default.as_deref(), q.act.clone()), (Some("b"), QuestionAct::Answer));
        let Card::Question(r) = &g[0].cards[1] else { panic!() };
        assert_eq!((r.default.as_deref(), r.act.clone()), (Some("intent"), QuestionAct::Resolve));
        assert!(matches!(&g[1].cards[0], Card::Packet(PacketCard { what: Approve::Brief, .. })));
        let Card::Question(b) = &g[2].cards[0] else { panic!() };
        assert_eq!(b.act, QuestionAct::Close { brief: "notes".into() });
        assert!(b.offers_convention());
        assert_eq!(b.default.as_deref(), Some("No."));
        assert_eq!(b.due.as_deref(), Some("2026-12-17"));
    }

    #[test]
    fn a_brief_question_a_flow_waits_on_is_listed_once() {
        let p = project(vec![
            json!({"id": "CH-1", "phase": "g1", "waiting": {"who": "person", "what": "answer", "act": "question.close", "subject": "notes", "questions": [{"id": "Q-1", "by": "brief", "question": "Archived?"}]}}),
        ]);
        let g = groups(&p, &inbox());
        assert_eq!(g.len(), 1);
        let Card::Question(q) = &g[0].cards[0] else { panic!() };
        assert_eq!(q.flow.as_deref(), Some("CH-1"));
        assert_eq!(q.default.as_deref(), Some("No."), "the default the inbox lists, marked");
    }

    #[test]
    fn drafts_survive_a_reload_and_say_when_their_question_went() {
        let mut d = Drafts::default();
        d.set("CH-1/T-2", "my words".into());
        let p = project(vec![
            json!({"id": "CH-1", "phase": "interview", "waiting": {"who": "person", "what": "answer", "act": "flow.answer", "questions": [{"id": "T-2", "by": "interviewer", "question": "What?"}]}}),
        ]);
        assert!(d.orphans(&groups(&p, &Inbox::default())).is_empty());
        let moved = project(vec![
            json!({"id": "CH-1", "phase": "interview", "waiting": {"who": "person", "what": "answer", "act": "flow.answer", "questions": [{"id": "T-4", "by": "interviewer", "question": "Next?"}]}}),
        ]);
        assert_eq!(d.orphans(&groups(&moved, &Inbox::default())), vec![("CH-1/T-2".to_string(), "my words".to_string())]);
        assert_eq!(d.get("CH-1/T-2"), "my words");
        d.sent("CH-1/T-2");
        assert_eq!(d.get("CH-1/T-2"), "");
    }

    #[test]
    fn the_signer_is_found_by_the_public_key_beside_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("key");
        std::fs::write(dir.path().join("key.pub"), "ssh-ed25519 AAAAB me@host\n").unwrap();
        let approvers: Approvers = serde_json::from_value(json!({"ok": true, "people": [
            {"id": "other", "key": "ssh-ed25519 ZZZZ other", "roles": ["owner"]},
            {"id": "me", "key": "ssh-ed25519 AAAAB sherpa", "roles": ["platform-expert:ios"]}
        ]}))
        .unwrap();
        let me = signer(&approvers, &key).expect("found");
        assert_eq!(me.id, "me");
        assert!(!role_suffices(&me, "owner"));
        assert!(role_suffices(&me, "platform-expert:ios"));
        assert!(signer(&approvers, &dir.path().join("none")).is_none());
    }
}
