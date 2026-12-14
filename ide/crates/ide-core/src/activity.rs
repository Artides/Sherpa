//! The activity view of the toolbar (plan 5.1.6): one segment per gate, named by what it does (section 4), with a glyph
//! and a word so colour never carries the state alone. In I2 it shows the project's last state; I3 binds it to the
//! selected flow.

use serde_json::Value;

use crate::project::Project;
use crate::theme::Token;
use crate::tree::Glyph;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// The gate's code, shown small beside the name.
    pub gate: &'static str,
    pub name: String,
    pub state: SegmentState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentState {
    NotRun,
    Running,
    Passed,
    Failed,
    NeedsPerson,
}

impl SegmentState {
    pub fn glyph(self) -> Glyph {
        match self {
            SegmentState::NotRun => Glyph::DashedRing,
            SegmentState::Running => Glyph::Spinner,
            SegmentState::Passed => Glyph::Check,
            SegmentState::Failed => Glyph::Cross,
            SegmentState::NeedsPerson => Glyph::Person,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            SegmentState::NotRun => "not run",
            SegmentState::Running => "running",
            SegmentState::Passed => "passed",
            SegmentState::Failed => "failed",
            SegmentState::NeedsPerson => "needs a person",
        }
    }

    pub fn tone(self) -> Token {
        match self {
            SegmentState::NotRun => Token::NotRun,
            SegmentState::Running => Token::Accent,
            SegmentState::Passed => Token::Ok,
            SegmentState::Failed => Token::Bad,
            SegmentState::NeedsPerson => Token::Human,
        }
    }

    fn of(status: &str) -> Self {
        match status {
            "pass" | "passed" | "approved" => SegmentState::Passed,
            "fail" | "failed" => SegmentState::Failed,
            "needs-human" => SegmentState::NeedsPerson,
            "running" => SegmentState::Running,
            _ => SegmentState::NotRun,
        }
    }

    /// The state of a G3 or G4 entry of `workspace.state` (`null` when it never ran).
    fn of_value(v: Option<&Value>) -> Self {
        match v {
            None | Some(Value::Null) => SegmentState::NotRun,
            Some(Value::String(s)) => Self::of(s),
            Some(other) => other.get("status").and_then(Value::as_str).map(Self::of).unwrap_or(SegmentState::NotRun),
        }
    }
}

/// The worst of several states: failed, then needs a person, running, not run; passed only when all passed.
fn worst(states: impl IntoIterator<Item = SegmentState>) -> SegmentState {
    let states: Vec<SegmentState> = states.into_iter().collect();
    if states.is_empty() {
        return SegmentState::NotRun;
    }
    for s in [SegmentState::Failed, SegmentState::NeedsPerson, SegmentState::Running, SegmentState::NotRun] {
        if states.contains(&s) {
            return s;
        }
    }
    SegmentState::Passed
}

fn last(project: &Project, gate: &str, artifact: &str) -> Option<SegmentState> {
    project.state.gates.iter().find(|g| g.gate == gate && g.artifact == artifact).map(|g| SegmentState::of(&g.status))
}

pub fn segments(project: &Project) -> Vec<Segment> {
    let state = &project.state;
    let g1 = worst(state.briefs.iter().map(|b| {
        last(project, "G1", &b.id).unwrap_or(if state.approvals.iter().any(|a| a.gate == "G1" && a.artifact == b.id) {
            SegmentState::Passed
        } else {
            SegmentState::NotRun
        })
    }));
    let g2 = worst(state.irs.iter().map(|ir| {
        if !ir.is_draft() && ir.g2.is_some() { SegmentState::Passed } else { last(project, "G2", &ir.id).unwrap_or(SegmentState::NotRun) }
    }));
    let mut out =
        vec![Segment { gate: "G1", name: "Brief review".into(), state: g1 }, Segment { gate: "G2", name: "IR freeze".into(), state: g2 }];
    for (target, t) in &state.targets {
        let title = match target.as_str() {
            "ios" => "iOS".to_string(),
            "android" => "Android".to_string(),
            other => other.to_string(),
        };
        out.push(Segment {
            gate: "G3",
            name: format!("Code check · {title}"),
            state: worst(t.g3.values().map(|v| SegmentState::of_value(Some(v)))),
        });
    }
    out.push(Segment {
        gate: "G4",
        name: "Integration check".into(),
        state: worst(state.g4.values().map(|v| SegmentState::of_value(Some(v)))),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WorkspaceState;
    use serde_json::json;

    #[test]
    fn the_sample_shape() {
        let state: WorkspaceState = serde_json::from_value(json!({
            "briefs": [{"id": "notes"}],
            "irs": [{"id": "a", "status": "frozen", "g2": "G2-a"}, {"id": "b", "status": "frozen", "g2": "G2-b"}],
            "approvals": [{"gate": "G1", "artifact": "notes"}],
            "targets": {"ios": {"g3": {"a": null}}, "android": {"g3": {"a": {"status": "pass"}}}},
            "g4": {"notes.app": null},
        }))
        .unwrap();
        let s = segments(&Project { state, ..Default::default() });
        let view: Vec<(&str, &str)> = s.iter().map(|s| (s.name.as_str(), s.state.word())).collect();
        assert_eq!(
            view,
            vec![
                ("Brief review", "passed"),
                ("IR freeze", "passed"),
                ("Code check · Android", "passed"),
                ("Code check · iOS", "not run"),
                ("Integration check", "not run")
            ]
        );
    }

    #[test]
    fn a_draft_and_a_failure() {
        let state: WorkspaceState = serde_json::from_value(json!({
            "irs": [{"id": "a", "status": "draft"}, {"id": "b", "status": "frozen", "g2": "x"}],
            "gates": [{"gate": "G2", "artifact": "a", "status": "fail"}],
        }))
        .unwrap();
        let s = segments(&Project { state, ..Default::default() });
        assert_eq!(s[1].state, SegmentState::Failed);
        assert_eq!(s[0].state, SegmentState::NotRun);
    }
}
