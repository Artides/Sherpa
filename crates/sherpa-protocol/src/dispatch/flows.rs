//! The flow methods: the reads of 08 and the acts that drive a flow.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sherpa_base::{Cancel, Hash, RecordId};
use sherpa_engine::flow::{self, acts, drive, inbox, life, survivors};
use sherpa_engine::gate::decide::Decision;
use sherpa_engine::interview::{self, Acted, Env, InterviewError, Status};

use super::{Host, from_error, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;
use crate::table::Method;

fn flow_id(params: &Params) -> Result<RecordId, Box<Outcome>> {
    params
        .flow_id("id")
        .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "id")))
}

/// Flow `id`'s record as it counts (13 FS-REL-19): in a project that signs, an act whose seal does
/// not verify is taken out, so the status waits for it again.
fn record(host: &dyn Host, id: &RecordId) -> Result<flow::FlowRecord, Box<Outcome>> {
    record_in(host, id, None)
}

/// Flow `id` as it counts: by `acts` within an act's call (what the call gave counts until it is
/// sealed), else by the project's signer.
fn record_in(
    host: &dyn Host,
    id: &RecordId,
    acts: Option<&dyn flow::seal::Acts>,
) -> Result<flow::FlowRecord, Box<Outcome>> {
    let record =
        flow::read(host.root(), id).map_err(|e| Box::new(from_error(&InterviewError::from(e))))?;
    if let Some(acts) = acts {
        return Ok(flow::seal::counted(host.root(), Some(acts), record));
    }
    Ok(super::release::read(host, |ctx| {
        let signer = sherpa_engine::release::acts::Signer { ctx };
        flow::seal::counted(host.root(), Some(&signer), record)
    }))
}

/// The signer of one act call (13 FS-REL-17, FS-REL-19): the project's signer, and what every flow
/// held before the call, so what the call gives counts within it until it is sealed.
struct CallActs<'a> {
    signer: sherpa_engine::release::acts::Signer<'a>,
    before: Vec<flow::seal::Entry>,
}

impl flow::seal::Acts for CallActs<'_> {
    fn signed(&self) -> bool {
        self.signer.signed()
    }
    fn give(
        &self,
        kind: sherpa_sign::ActKind,
        about: &str,
        hash: Hash,
        author: &str,
    ) -> Result<sherpa_sign::Act, InterviewError> {
        self.signer.give(kind, about, hash, author)
    }
    fn counts(&self, act: &sherpa_sign::Act) -> bool {
        self.signer.counts(act)
    }
    fn ready(&self) -> Result<(), InterviewError> {
        self.signer.ready()
    }
    fn given_now(&self, entry: &flow::seal::Entry) -> bool {
        !self.before.contains(entry)
    }
}

/// What every flow of the project holds now: its entries and approvals.
fn held_entries(root: &std::path::Path) -> Vec<flow::seal::Entry> {
    flow::all(root)
        .iter()
        .flat_map(|r| flow::seal::before(root, r))
        .collect()
}

/// The flow an act names: `id`, or the scope `flow`, or the one `flow.start` answered with.
fn acted_flow(params: &Params, out: &Outcome) -> Option<RecordId> {
    params
        .flow_id("id")
        .or_else(|| params.flow_id("flow"))
        .or_else(|| {
            out.result
                .as_ref()
                .and_then(|r| r.get("id"))
                .and_then(Value::as_str)
                .and_then(|t| t.parse().ok())
        })
}

/// The status of a flow as the wire gives it: the engine's status, with the flow's ID, kind,
/// entry, title and state.
pub(crate) fn status_value(record: &flow::FlowRecord, st: &Status) -> Result<Value, Box<Outcome>> {
    let mut v = to_value(st)?;
    if let Value::Object(o) = &mut v {
        o.insert("flow".to_owned(), json!(record.id.to_string()));
        o.insert("kind".to_owned(), to_value(&record.kind)?);
        o.insert("entry".to_owned(), to_value(&record.entry)?);
        o.insert("title".to_owned(), json!(record.title));
        o.insert("flowState".to_owned(), to_value(&record.state)?);
    }
    Ok(v)
}

fn status_of(host: &dyn Host, id: &RecordId) -> Result<(flow::FlowRecord, Status), Box<Outcome>> {
    status_in(host, id, None)
}

fn status_in(
    host: &dyn Host,
    id: &RecordId,
    acts: Option<&dyn flow::seal::Acts>,
) -> Result<(flow::FlowRecord, Status), Box<Outcome>> {
    let record = record_in(host, id, acts)?;
    let st = drive::status(host.root(), &record, host.settings())
        .map_err(|e| Box::new(from_error(&e)))?;
    Ok((record, st))
}

/// The outcome carrying a flow's status: exit 3 when a person must act (FS-FLOW-09,
/// FS-PROTO-10: a wait is an error that keeps the status).
fn with_status(host: &dyn Host, id: &RecordId) -> Outcome {
    with_status_in(host, id, None)
}

fn with_status_in(host: &dyn Host, id: &RecordId, acts: Option<&dyn flow::seal::Acts>) -> Outcome {
    match status_in(host, id, acts) {
        Ok((record, st)) => match status_value(&record, &st) {
            Ok(v) => {
                if interview::exit_of(&st) == 3 {
                    let act = st.waiting.as_ref().map(|w| to_value(&w.acts));
                    let mut out = Outcome::failed(3, "flow/waiting").producing(v);
                    if let Some(Ok(acts)) = act {
                        out = out.with("acts", acts);
                    }
                    out.with("flow", id.to_string())
                } else {
                    Outcome::ok(v)
                }
            }
            Err(o) => *o,
        },
        Err(o) => *o,
    }
}

/// `flow.status` (FS-FLOW-07): a read, exit 0 whether or not it waits.
pub fn status(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = flow_id(params)?;
        let (record, st) = status_of(host, &id)?;
        let mut v = status_value(&record, &st)?;
        // FS-PROTO-06: a read during an apply answers the state before it, with the pending
        // apply reported.
        if sherpa_store::apply::pending(host.root())
            && let Value::Object(o) = &mut v
        {
            o.insert("applyPending".to_owned(), Value::Bool(true));
        }
        Ok(Outcome::ok(v))
    };
    run().unwrap_or_else(|o| *o)
}

/// `flow.show` (FS-PROTO-36): the record as data and its packets by hash.
pub fn show(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = flow_id(params)?;
        let record = record(host, &id)?;
        let dir = host
            .root()
            .join(sherpa_engine::gate::CHANGES_DIR)
            .join(id.to_string())
            .join("packets");
        let mut packets: Vec<String> = std::fs::read_dir(&dir).map_or_default(|d| {
            d.filter_map(Result::ok)
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let stem = name.split('.').next().unwrap_or_default().to_owned();
                    Some(format!("sha256:{stem}")).filter(|h| h.parse::<Hash>().is_ok())
                })
                .collect()
        });
        packets.sort();
        packets.dedup();
        Ok(Outcome::ok(
            json!({"record": to_value(&record)?, "packets": packets}),
        ))
    };
    run().unwrap_or_else(|o| *o)
}

/// `flow.cost` (FS-FLOW-70): the people's counts.
pub fn cost(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = flow_id(params)?;
        let record = record(host, &id)?;
        Ok(Outcome::ok(to_value(&inbox::counts(&record))?))
    };
    run().unwrap_or_else(|o| *o)
}

/// `flow.packetText` (FS-GATE-48): the exact text of a green-light packet kept by hash.
pub fn packet_text(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = flow_id(params)?;
        let hash: Hash = params
            .text("packet")
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "packet")))?;
        let Some(packet) = flow::packet::read(host.root(), &id, &hash) else {
            return Ok(Outcome::failed(2, "packet/unknown").with("packet", hash.to_string()));
        };
        Ok(Outcome::ok(
            json!({"packet": hash.to_string(), "text": packet.text()}),
        ))
    };
    run().unwrap_or_else(|o| *o)
}

/// `flow.preview` (FS-FLOW-20): a rename's preview before it starts.
pub fn preview(host: &dyn Host, params: &Params) -> Outcome {
    let (Some(ir), Some(element), Some(to)) =
        (params.text("ir"), params.text("element"), params.text("to"))
    else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    match flow::spec::preview(host.root(), None, ir, element, to) {
        Ok(p) => match to_value(&p) {
            Ok(mut v) => {
                // 15 FS-UML-24: how the diagrams' node IDs move, for a client's positions.
                let nodes: Vec<Value> = super::uml::renamed_nodes(host.root(), ir, element, to)
                    .into_iter()
                    .map(|(before, after)| json!({"before": before, "after": after}))
                    .collect();
                if let Value::Object(o) = &mut v {
                    o.insert("nodes".to_owned(), Value::Array(nodes));
                }
                Outcome::ok(v)
            }
            Err(o) => *o,
        },
        Err(e) => from_error(&e),
    }
}

/// `inbox.list` (FS-FLOW-68).
pub fn inbox_list(host: &dyn Host) -> Outcome {
    match inbox::list(host.root(), host.settings(), host.now()) {
        Ok(groups) => to_value(&groups).map_or_else(|o| *o, |v| Outcome::ok(json!({"groups": v}))),
        Err(e) => from_error(&e),
    }
}

/// The acts and `flow.next`: each runs in the host's environment and answers with what it did and
/// the flow's status after it.
pub fn write(host: &dyn Host, method: &Method, params: &Params, cancel: &Cancel) -> Outcome {
    let author = host.author();
    let home = super::release::home_of(host);
    let vars = host.env_vars();
    let key = params.text("key");
    let mut run = |env: &Env<'_>| -> Outcome {
        // 13 FS-REL-17: acts are signed on this machine, by `ssh-keygen` itself, never a stand-in.
        let signing = sherpa_tools::ProcessRunner::new(host.root());
        let ctx = sherpa_engine::release::Release {
            root: host.root(),
            home: home.as_ref(),
            env: &vars,
            packs: env.code.map_or_else(
                || host.packs().unwrap_or(&super::release::NO_PACKS),
                |c| c.packs,
            ),
            tools: &signing,
            local: &signing,
            clock: env.clock,
            ids: env.ids,
            cancel,
            allow_env: host.allow_env(),
            key,
        };
        let signer = sherpa_engine::release::acts::Signer { ctx: &ctx };
        // What every flow held before the call, read only in a project that signs.
        let before = if flow::seal::Acts::signed(&signer) {
            held_entries(host.root())
        } else {
            Vec::new()
        };
        let acts = CallActs { signer, before };
        // A project that signs refuses an act it could not sign before anything is written.
        if method.act
            && let Err(e) = flow::seal::Acts::ready(&acts)
        {
            return from_error(&e);
        }
        let env = &Env {
            acts: Some(&acts),
            ..*env
        };
        let mut out = match act(env, host, method.name, params, &author) {
            Ok(out) => out,
            Err(e) => *e,
        };
        // FS-REL-17: what the act gave is sealed in its own call, then the status is read again.
        if method.act
            && matches!(out.exit, 0 | 3)
            && flow::seal::Acts::signed(&acts)
            && let Some(id) = acted_flow(params, &out)
        {
            let sealed = flow::lock::hold(env, format!("{} seal", method.name))
                .and_then(|_held| flow::seal::seal(env.root, &acts, &id, &acts.before, &author));
            if let Err(e) = sealed {
                return from_error(&e);
            }
            out = restatus(host, &id, out);
        }
        // 15 FS-UML-28 (Q-UML-7): the Markdown view of each IR file is written with its file. A
        // refused call (2) and a stopped or locked one (4) leave the project as it was.
        if !matches!(out.exit, 2 | 4)
            && let Ok(_held) = flow::lock::hold(env, format!("{} views", method.name))
        {
            if let Err(why) = super::uml::write_views(host.root()) {
                return Outcome::failed(1, "write/failed").with("why", why);
            }
            // 01 FS-REC-02: the engine keeps `.sherpa/.gitignore` and rewrites it when it differs.
            if let Err(e) = sherpa_engine::records::write_gitignore(host.root()) {
                return Outcome::failed(1, "write/failed").with("why", e.to_string());
            }
        }
        out
    };
    host.with_env(cancel, &mut run)
}

/// `out` with the status of flow `id` read again, keeping what the act added beside it.
fn restatus(host: &dyn Host, id: &RecordId, out: Outcome) -> Outcome {
    let Some(Value::Object(old)) = out.result.as_ref() else {
        return out;
    };
    if !old.contains_key("flow") {
        return out;
    }
    let keep: Vec<(String, Value)> = ["id", "repeated"]
        .iter()
        .filter_map(|k| old.get(*k).map(|v| ((*k).to_owned(), v.clone())))
        .collect();
    let mut fresh = with_status(host, id);
    if let Some(Value::Object(o)) = fresh.result.as_mut() {
        o.extend(keep);
    }
    fresh
}

fn engine<T>(r: Result<T, InterviewError>) -> Result<T, Box<Outcome>> {
    r.map_err(|e| Box::new(from_error(&e)))
}

fn hash_param(params: &Params, name: &str) -> Result<Hash, Box<Outcome>> {
    params
        .text(name)
        .and_then(|t| t.parse().ok())
        .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", name)))
}

fn text_param<'a>(params: &'a Params, name: &str) -> Result<&'a str, Box<Outcome>> {
    params
        .text(name)
        .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", name)))
}

fn acted(env: &Env<'_>, host: &dyn Host, id: &RecordId, did: Acted) -> Outcome {
    let out = with_status_in(host, id, env.acts);
    let repeated = did == Acted::Repeated;
    let mut out = out;
    if let Some(Value::Object(o)) = out.result.as_mut() {
        o.insert("repeated".to_owned(), json!(repeated));
    }
    out
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per act, each a direct call onto the engine"
)]
fn act(
    env: &Env<'_>,
    host: &dyn Host,
    name: &str,
    params: &Params,
    author: &str,
) -> Result<Outcome, Box<Outcome>> {
    match name {
        "flow.start" => {
            let kind = match params.text("kind") {
                Some("create") => Some(flow::Kind::Create),
                Some("spec") => Some(flow::Kind::Spec),
                Some("code") => Some(flow::Kind::Code),
                _ => None,
            };
            let request = flow::start::Request {
                kind,
                brief: params.text("brief").map(str::to_owned),
                request: params.text("request").map(str::to_owned),
                ir: params.text("ir").map(str::to_owned),
                intent: params.text("intent").map(str::to_owned),
                element: params.text("element").map(str::to_owned),
                to: params.text("to").map(str::to_owned),
                derived: params.list("derived"),
                asset: params.text("asset").map(str::to_owned),
                target: params.text("target").map(str::to_owned),
                diff: params.text("diff").map(str::to_owned),
                path: params.text("path").map(str::to_owned),
                branch: params.flag("branch"),
                worktree: params.text("worktree").map(str::to_owned),
                author: author.to_owned(),
            };
            let id = engine(flow::start::start(env, &request))?;
            // FS-FLOW-61: a flow started in a worktree answers with its status there.
            let mut out = match request.worktree.as_deref() {
                Some(folder) => with_status_in(
                    &super::scope::Scoped {
                        inner: host,
                        root: flow::worktree::folder_of(host.root(), folder),
                    },
                    &id,
                    env.acts,
                ),
                None => with_status_in(host, &id, env.acts),
            };
            if let Some(Value::Object(o)) = out.result.as_mut() {
                o.insert("id".to_owned(), json!(id.to_string()));
            }
            Ok(out)
        }
        "flow.next" => {
            let id = flow_id(params)?;
            engine(drive::next(env, &id))?;
            Ok(with_status_in(host, &id, env.acts))
        }
        "flow.answer" => {
            let id = flow_id(params)?;
            let text = text_param(params, "text")?;
            let question = params.text("question").map(str::to_owned);
            let (_, st) = status_in(host, &id, env.acts)?;
            let interview_question = question.is_none()
                && st
                    .waiting
                    .as_ref()
                    .is_some_and(|w| w.flow_question.is_none() && w.question.is_some());
            let did = if interview_question {
                engine(interview::answer(env, &id, text, author))?
            } else {
                engine(acts::answer(
                    env,
                    &id,
                    &acts::Answer {
                        question,
                        text: text.to_owned(),
                        author: author.to_owned(),
                    },
                ))?
            };
            Ok(acted(env, host, &id, did))
        }
        "flow.review" => {
            let id = flow_id(params)?;
            let (_, st) = status_in(host, &id, env.acts)?;
            let phase = st
                .interview
                .ok_or_else(|| Box::new(Outcome::failed(5, "flow/not-waiting")))?;
            let did = engine(interview::acts::review(env, &id, phase, author))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.propose" => {
            let id = flow_id(params)?;
            let did = engine(interview::acts::propose(env, &id, author))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.ready" => {
            let id = flow_id(params)?;
            let phase = match text_param(params, "phase")? {
                "functional" => sherpa_brief::Phase::Functional,
                _ => sherpa_brief::Phase::Architecture,
            };
            let then = match params.text("then") {
                Some("interview") => Some(sherpa_brief::model::Then::Interview),
                Some("propose") => Some(sherpa_brief::model::Then::Propose),
                Some("unchanged") => Some(sherpa_brief::model::Then::Unchanged),
                _ => None,
            };
            let did = engine(interview::acts::ready(
                env,
                &id,
                &interview::Ready {
                    phase,
                    packet: hash_param(params, "packet")?,
                    then,
                    author: author.to_owned(),
                },
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.accept" => {
            let id = flow_id(params)?;
            let named = params
                .list("named")
                .iter()
                .map(|n| {
                    n.parse().map_err(|_| {
                        Box::new(
                            Outcome::failed(2, interview::acts::UNKNOWN_PROPOSAL.as_str())
                                .with("proposal", n.clone()),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let change = changes(params)?;
            let did = engine(interview::acts::accept(
                env,
                &id,
                &interview::Accept {
                    packet: hash_param(params, "packet")?,
                    all: params.flag("all"),
                    named,
                    change,
                    author: author.to_owned(),
                },
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.amend" => {
            let id = flow_id(params)?;
            let about = params
                .list("about")
                .iter()
                .map(|a| {
                    a.parse().map_err(|_| {
                        Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "about"))
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let packet = match params.text("packet") {
                Some(_) => Some(hash_param(params, "packet")?),
                None => None,
            };
            let did = engine(interview::acts::amend(
                env,
                &id,
                &interview::Amend {
                    text: text_param(params, "text")?.to_owned(),
                    about,
                    packet,
                    author: author.to_owned(),
                },
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.intent" => {
            let id = flow_id(params)?;
            let did = engine(flow::spec::intent(
                env,
                &id,
                text_param(params, "text")?,
                params.flag("neutral"),
                author,
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.confirm" => {
            let id = flow_id(params)?;
            let did = engine(flow::spec::confirm(
                env,
                &id,
                &hash_param(params, "packet")?,
                author,
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.acceptScenarios" => {
            let id = flow_id(params)?;
            let accept = params.list("accept");
            let accept = if accept.iter().any(|a| a == "all") {
                survivors::Accept::All
            } else {
                survivors::Accept::These(accept)
            };
            let mut equivalent = BTreeMap::new();
            for e in params
                .json("equivalent")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let (Some(m), Some(r)) = (e["mutant"].as_str(), e["reason"].as_str()) {
                    equivalent.insert(m.to_owned(), r.to_owned());
                }
            }
            let did = engine(survivors::accept_scenarios(
                env,
                &id,
                &survivors::ScenariosAct {
                    ir: text_param(params, "ir")?.to_owned(),
                    packet: hash_param(params, "packet")?,
                    accept,
                    names: BTreeMap::new(),
                    equivalent,
                    change: params.text("change").map(str::to_owned),
                    author: author.to_owned(),
                },
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.greenLight" => {
            let id = flow_id(params)?;
            let did = engine(flow::green::give(
                env,
                &id,
                &hash_param(params, "packet")?,
                author,
            ))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.decide" => {
            let id = flow_id(params)?;
            let choice: life::Choice = text_param(params, "choice")?
                .parse()
                .map_err(|e: InterviewError| Box::new(from_error(&e)))?;
            let packet = match params.text("packet") {
                Some(_) => Some(hash_param(params, "packet")?),
                None => None,
            };
            let did = engine(life::decide(env, &id, choice, packet.as_ref(), author))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.resume" => {
            let id = flow_id(params)?;
            let did = engine(life::resume(env, &id, author))?;
            Ok(acted(env, host, &id, did))
        }
        "flow.rebase" => {
            let id = flow_id(params)?;
            let did = engine(life::rebase(env, &id, author))?;
            Ok(acted(env, host, &id, did))
        }
        "finding.decide" => {
            let id = params
                .flow_id("flow")
                .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "flow")))?;
            let decided = engine(sherpa_engine::write::verify::decide(
                env,
                &id,
                &Decision {
                    finding: text_param(params, "finding")?.to_owned(),
                    chose: text_param(params, "chose")?.to_owned(),
                    reason: params.text("reason").map(str::to_owned),
                    author: author.to_owned(),
                },
            ))?;
            let mut out = with_status_in(host, &id, env.acts);
            if let Some(Value::Object(o)) = out.result.as_mut() {
                o.insert("decision".to_owned(), json!(decided.id.to_string()));
                o.insert("key".to_owned(), json!(decided.key));
            }
            Ok(out)
        }
        "inbox.notify" => {
            let Some(home) = host.home() else {
                return Ok(Outcome::ok(json!({"notified": []})));
            };
            let home = sherpa_engine::release::home::Home::at(home);
            let process = sherpa_tools::ProcessRunner::new(host.root());
            let tools: &dyn sherpa_tools::ToolRunner = match env.code {
                Some(code) => code.tools,
                None => &process,
            };
            let notified = engine(inbox::notify(
                host.root(),
                host.settings(),
                &home,
                tools,
                host.now(),
            ))?;
            Ok(Outcome::ok(to_value(&notified)?))
        }
        other => Ok(Outcome::rule(&catalogue::UNBOUND).with("method", other)),
    }
}

/// The proposals changed in an accept: `[{proposal, option}]` or `[{proposal, text}]`.
fn changes(params: &Params) -> Result<Vec<interview::AcceptChange>, Box<Outcome>> {
    let mut out = Vec::new();
    for c in params
        .json("change")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let bad = || Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "change"));
        let id = c["proposal"]
            .as_str()
            .and_then(|p| p.parse().ok())
            .ok_or_else(bad)?;
        if let Some(option) = c["option"].as_u64() {
            out.push(interview::AcceptChange::Pick {
                id,
                option: usize::try_from(option).map_err(|_| bad())?,
            });
        } else if let Some(text) = c["text"].as_str() {
            out.push(interview::AcceptChange::Words {
                id,
                text: text.to_owned(),
            });
        } else {
            return Err(bad());
        }
    }
    Ok(out)
}
