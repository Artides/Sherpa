//! D4, a use case's steps as an activity, and D5, a scenario's run as a sequence.

use serde_json::Value as Json;
use sherpa_ir::IrFile;
use sherpa_ir::model::feature::{Step, UseCase};
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;
use sherpa_sem::program::Program;
use sherpa_sem::record::MessageKind;
use sherpa_sem::views::sequence_of;
use sherpa_sem::walks::Walks;

use crate::build::{Builder, element_id, member, source};
use crate::class::word;
use crate::model::{
    CompartmentKind, Diagram, DiagramKind, EdgeEnd, EdgeKind, Label, Member, NodeKind, Stereotype,
};
use crate::path::escape;

/// The flow-final node of an error, made once.
fn error_end(b: &mut Builder, group: &str, error: &str) -> String {
    let id = b.synthetic(&format!("error/{error}"));
    if !b.has(&id) {
        b.node(id.clone(), NodeKind::FlowFinal, error)
            .stereotypes(&[Stereotype::Error])
            .group(group);
    }
    id
}

/// A note holding conditions, when there are any.
fn conditions(b: &mut Builder, role: &str, members: Vec<Member>, group: &str) {
    if members.is_empty() {
        return;
    }
    let id = b.synthetic(role);
    b.node(id, NodeKind::Note, role)
        .compartment(CompartmentKind::Constraints, members)
        .group(group);
}

/// The node of one step and the errors it can end with, by the edge's cause.
fn step_node(
    b: &mut Builder,
    entry: &Entry,
    sp: &str,
    step: &Step,
    own: &str,
    port_group: &dyn Fn(&str) -> String,
) -> (String, Vec<(String, String)>) {
    let meta = step.meta();
    let (kind, stereotypes, group, errors): (
        NodeKind,
        Vec<Stereotype>,
        String,
        Vec<(String, String)>,
    ) = match step {
        Step::Check(c) => (
            NodeKind::Decision,
            Vec::new(),
            own.to_owned(),
            vec![("else".to_owned(), c.otherwise.clone())],
        ),
        Step::Let(_) | Step::Return(_) => {
            (NodeKind::Action, Vec::new(), own.to_owned(), Vec::new())
        }
        Step::Call(c) => {
            let alias = c
                .operation
                .split_once('.')
                .map_or(c.operation.as_str(), |(a, _)| a);
            let errors = c
                .errors
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            (
                NodeKind::Action,
                vec![Stereotype::Call],
                port_group(alias),
                errors,
            )
        }
        Step::Apply(a) => (
            NodeKind::Action,
            vec![Stereotype::Send],
            own.to_owned(),
            vec![("else".to_owned(), a.otherwise.clone())],
        ),
    };
    let text = match step {
        Step::Check(c) => c.expr.clone().or_else(|| {
            c.value
                .clone()
                .map(|v| format!("{v} is {}", c.ty.clone().unwrap_or_default()))
        }),
        Step::Let(l) => Some(format!("{} := {}", l.name, l.value)),
        Step::Call(c) => Some(c.operation.clone()),
        Step::Apply(a) => Some(format!("{} {} to {}", a.machine, a.event, a.to)),
        Step::Return(r) => r.value.clone(),
    };
    let id = element_id(entry, sp);
    let body: Vec<Member> = text.map_or_else(Vec::new, |t| {
        let mut m = member(entry, sp, sp, step.tag(), None);
        m.id = format!("{id}/{}", step.tag());
        m.source = None;
        m.text = Some(t);
        vec![m]
    });
    b.element(entry, sp, kind, &meta.id, &meta.title)
        .stereotypes(&stereotypes)
        .group(&group)
        .compartment(CompartmentKind::Notes, body);
    (id, errors)
}

/// D4: the activity of one use case.
fn use_case(entry: &Entry, index: usize, u: &UseCase, title: &str) -> Diagram {
    let mut b = Builder::of(
        entry,
        DiagramKind::Activity,
        Some(&u.meta.id),
        format!("{title}: {}", u.meta.title),
    );
    let base = join("/useCases", index);
    let own = b.synthetic(&format!("partition/{}", u.meta.id));
    b.group(&own, &u.meta.id, Vec::new(), None);
    let mut port_groups = Vec::new();
    for s in &u.steps {
        if let Step::Call(c) = s {
            let alias = c
                .operation
                .split_once('.')
                .map_or(c.operation.as_str(), |(a, _)| a)
                .to_owned();
            if !port_groups.contains(&alias) {
                port_groups.push(alias);
            }
        }
    }
    for alias in &port_groups {
        let g = b.synthetic(&format!("partition/{alias}"));
        b.group(&g, alias, Vec::new(), None);
    }
    let diagram = b.id().to_owned();
    let port_group = move |alias: &str| format!("{diagram}~partition/{alias}");
    let cond =
        |list: &str, items: &[sherpa_ir::model::common::Condition], node: &str| -> Vec<Member> {
            items
                .iter()
                .enumerate()
                .map(|(j, c)| {
                    let p = join(&join(&base, list), j);
                    let mut m = member(entry, &base, &p, &c.meta.id, None);
                    m.id = format!("{node}/{}", escape(&c.meta.id));
                    m.text = Some(c.expr.clone());
                    m
                })
                .collect()
        };
    let pre_id = b.synthetic("preconditions");
    let post_id = b.synthetic("postconditions");
    conditions(
        &mut b,
        "preconditions",
        cond("preconditions", &u.preconditions, &pre_id),
        &own,
    );
    conditions(
        &mut b,
        "postconditions",
        cond("postconditions", &u.postconditions, &post_id),
        &own,
    );
    let initial = b.synthetic("initial");
    b.node(initial.clone(), NodeKind::Initial, "initial")
        .group(&own);
    let mut previous = initial;
    for (j, step) in u.steps.iter().enumerate() {
        let sp = join(&join(&join(&base, "steps"), j), step.tag());
        let (id, errors) = step_node(&mut b, entry, &sp, step, &own, &port_group);
        b.link(EdgeKind::ControlFlow, &previous, &id, "next");
        for (cause, error) in errors {
            let end = error_end(&mut b, &own, &error);
            let kind = if matches!(step, Step::Call(_)) {
                EdgeKind::ExceptionFlow
            } else {
                EdgeKind::ControlFlow
            };
            b.link(kind, &id, &end, &cause)
                .label(Label::text(format!("[{cause}]")));
        }
        previous = id;
    }
    let last_is_return = matches!(u.steps.last(), Some(Step::Return(_)));
    let fin = b.synthetic("final");
    b.node(fin.clone(), NodeKind::ActivityFinal, "final")
        .group(&own);
    let cause = if last_is_return { "return" } else { "end" };
    b.link(EdgeKind::ControlFlow, &previous, &fin, cause);
    b.finish()
}

/// D4: the activity of every use case of a feature.
#[must_use]
pub fn activities(entry: &Entry) -> Vec<Diagram> {
    let IrFile::Feature(f) = &entry.ir else {
        return Vec::new();
    };
    f.body
        .use_cases
        .iter()
        .enumerate()
        .map(|(i, u)| use_case(entry, i, u, &f.header.title))
        .collect()
}

/// A message's label in words.
fn message_text(kind: MessageKind, label: &serde_json::Map<String, Json>) -> String {
    let parts: Vec<String> = label
        .iter()
        .map(|(k, v)| match v {
            Json::String(s) => format!("{k}: {s}"),
            other => format!("{k}: {other}"),
        })
        .collect();
    let kind = word(&kind);
    if parts.is_empty() {
        kind
    } else {
        format!("{kind} {}", parts.join(", "))
    }
}

/// `<ir>#<pointer>` as `<ir>#<ID path>`, when it points into `entry`.
fn stable(entry: &Entry, element: &str) -> String {
    let ir = &entry.ir.header().id;
    match element.split_once('#') {
        Some((i, p)) if i == ir => format!("{ir}#{}", crate::path::id_path(&entry.data, p)),
        _ => element.to_owned(),
    }
}

/// D5: the sequence of a written scenario or, given the feature's walks, of a walk, run in memory
/// (FS-UML-11); `None` when the feature has no such run.
#[must_use]
pub fn sequence(prog: &Program<'_>, run: &str, walks: Option<&Walks>) -> Option<Diagram> {
    let entry = prog.entry();
    let body = prog.feature()?;
    let run_title = body
        .scenarios
        .iter()
        .find(|s| s.meta.id == run)
        .map(|s| s.meta.title.clone())
        .or_else(|| {
            walks?
                .walks
                .iter()
                .find(|w| w.id == run)
                .map(|w| w.title.clone())
        })?;
    let s = sequence_of(prog, run, walks)?;
    let title = format!("{}: {run_title}", entry.ir.header().title);
    let mut b = Builder::of(entry, DiagramKind::Sequence, Some(run), title);
    for line in &s.lifelines {
        let id = b.synthetic(line);
        b.node(id, NodeKind::Lifeline, line);
    }
    let ir = format!("{}#", entry.ir.header().id);
    let mut last = None;
    for m in &s.messages {
        let from = b.synthetic(&m.from);
        let to = b.synthetic(&m.to);
        let src = m.element.strip_prefix(&ir).map(|p| source(entry, p));
        let mut label = Label::text(message_text(m.kind, &m.label));
        if m.kind == MessageKind::Send {
            label.event = m
                .label
                .get("event")
                .and_then(Json::as_str)
                .map(str::to_owned);
        }
        let id = format!("{from}->{to}:{}:{}", EdgeKind::Message.word(), m.n);
        let mut e = b.edge(
            id.clone(),
            EdgeKind::Message,
            EdgeEnd::at(from),
            EdgeEnd::at(to),
        );
        e.label(label)
            .tag("kind", word(&m.kind))
            .tag("step", m.step.to_string())
            .order(u32::try_from(m.n).unwrap_or(u32::MAX));
        if let Some(src) = src {
            e.source(src);
        }
        last = Some(id);
    }
    if let Some(f) = &s.failure {
        let target = last.unwrap_or_else(|| b.synthetic("person"));
        let params = [
            ("step".to_owned(), f.step.to_string()),
            ("element".to_owned(), stable(entry, &f.element)),
        ]
        .into_iter()
        .collect();
        b.diagnostic(&target, &f.kind, params);
    }
    Some(b.finish())
}
