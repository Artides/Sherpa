//! `flow.start` (FS-FLOW-01…06): the one write that opens a flow. It names a kind and an entry by
//! the parameters it is given; every check it can make is made before anything is written, so a
//! refused start opens nothing (FS-FLOW-04). The record holds the base (FS-FLOW-06): every frozen
//! version with its content hash, and the commit of `HEAD` in a git repository.
//!
//! A creation or new-feature flow starts its interview ([`crate::interview::acts::start`]); an
//! intent opens the next minor version of its feature and records the intent; a refactor and an
//! asset flow record what they will change and open their versions in their one `ir` step; a code
//! flow keeps the person's diff and holds their files ([`super::code`]).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use sherpa_base::{Diagnostic, RecordId, RecordKind};
use sherpa_ir::model::Status as IrStatus;
use sherpa_ir::project::Snapshot;

use super::{Base, Entry, FlowRecord, Held, Intent, Kind, Params, State};
use crate::interview::{Env, InterviewError};

/// A branch or worktree asked outside a git repository (FS-FLOW-60, exit 5).
pub const NO_GIT: sherpa_base::RuleId = sherpa_base::RuleId::new("flow/no-git");
/// A git command the flow needs failed (exit 5).
pub const GIT: sherpa_base::RuleId = sherpa_base::RuleId::new("flow/git");

/// The parameters of `flow.start`, as a client gives them: the kind, and the parameters of exactly
/// one entry (FS-FLOW-02).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// The kind: `create`, `spec` or `code`.
    pub kind: Option<Kind>,
    /// The brief (create, feature).
    pub brief: Option<String>,
    /// The person's request (create, feature).
    pub request: Option<String>,
    /// The frozen IR file (intent, refactor).
    pub ir: Option<String>,
    /// The person's intent (intent).
    pub intent: Option<String>,
    /// The element to rename (refactor).
    pub element: Option<String>,
    /// The element's new name (refactor).
    pub to: Option<String>,
    /// The derived names the person ticked (refactor).
    pub derived: Vec<String>,
    /// The path of the asset a person changed (asset).
    pub asset: Option<String>,
    /// The target (diff, unit).
    pub target: Option<String>,
    /// The unified diff of the target's generated code (diff).
    pub diff: Option<String>,
    /// The person unit's path in the target's tree (unit).
    pub path: Option<String>,
    /// A branch `flow/<id>` (FS-FLOW-60).
    pub branch: bool,
    /// A code flow's worktree folder, read from the project's root when relative (FS-FLOW-61).
    pub worktree: Option<String>,
    /// The person.
    pub author: String,
}

fn given(v: Option<&String>) -> bool {
    v.is_some_and(|s| !s.trim().is_empty())
}

/// The entry a start's parameters name (FS-FLOW-02): exactly one entry's parameters, with its
/// kind; anything else is `flow/entry` (exit 2).
///
/// # Errors
///
/// [`InterviewError::Usage`] with `flow/entry`.
pub fn entry_of(r: &Request) -> Result<Entry, InterviewError> {
    let has = [
        ("brief", given(r.brief.as_ref())),
        ("request", given(r.request.as_ref())),
        ("ir", given(r.ir.as_ref())),
        ("intent", given(r.intent.as_ref())),
        ("element", given(r.element.as_ref())),
        ("to", given(r.to.as_ref())),
        ("derived", !r.derived.is_empty()),
        ("asset", given(r.asset.as_ref())),
        ("target", given(r.target.as_ref())),
        ("diff", given(r.diff.as_ref())),
        ("path", given(r.path.as_ref())),
    ];
    let named: Vec<&str> = has.iter().filter(|(_, g)| *g).map(|(n, _)| *n).collect();
    let is = |want: &[&str], optional: &[&str]| {
        want.iter().all(|w| named.contains(w))
            && named
                .iter()
                .all(|n| want.contains(n) || optional.contains(n))
    };
    let entry = match r.kind {
        Some(Kind::Create) if is(&["brief", "request"], &[]) => Entry::Interview,
        Some(Kind::Spec) if is(&["brief", "request"], &[]) => Entry::Feature,
        Some(Kind::Spec) if is(&["ir", "intent"], &[]) => Entry::Intent,
        Some(Kind::Spec) if is(&["ir", "element", "to"], &["derived"]) => Entry::Refactor,
        Some(Kind::Spec) if is(&["asset"], &[]) => Entry::Asset,
        Some(Kind::Code) if is(&["target", "diff"], &[]) => Entry::Diff,
        Some(Kind::Code) if is(&["target", "path"], &[]) => Entry::Unit,
        _ => {
            return Err(InterviewError::Usage(Box::new(
                Diagnostic::error(super::ENTRY).with("given", named.join(", ")),
            )));
        }
    };
    Ok(entry)
}

/// The base of a flow (FS-FLOW-06): the latest frozen version of every IR file with its content
/// hash, and the commit of `HEAD` when the project is a git repository.
///
/// # Errors
///
/// [`InterviewError`] when the project does not read.
pub fn base_of(root: &Path) -> Result<Base, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let mut frozen = BTreeMap::new();
    for (id, copies) in &snapshot.frozen {
        if let Some((v, e)) = copies.last_key_value() {
            frozen.insert(format!("{id}@{v}"), sherpa_ir::hash::content_hash(&e.data)?);
        }
    }
    Ok(Base {
        frozen,
        commit: head_commit(root),
    })
}

/// The commit `HEAD` names in the git repository at `root`, read from its files; none outside a
/// repository.
#[must_use]
pub fn head_commit(root: &Path) -> Option<String> {
    let git = git_dir(root)?;
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(r) = head.strip_prefix("ref: ") else {
        return Some(head.to_owned());
    };
    let common = std::fs::read_to_string(git.join("commondir"))
        .ok()
        .map_or_else(|| git.clone(), |c| git.join(c.trim()));
    for dir in [&git, &common] {
        if let Ok(c) = std::fs::read_to_string(dir.join(r)) {
            return Some(c.trim().to_owned());
        }
        if let Ok(packed) = std::fs::read_to_string(dir.join("packed-refs")) {
            for line in packed.lines() {
                if let Some((c, name)) = line.split_once(' ')
                    && name == r
                {
                    return Some(c.to_owned());
                }
            }
        }
    }
    None
}

fn git_dir(root: &Path) -> Option<std::path::PathBuf> {
    let dot = root.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let text = std::fs::read_to_string(&dot).ok()?;
    let dir = text.trim().strip_prefix("gitdir: ")?;
    let p = Path::new(dir);
    Some(if p.is_absolute() {
        p.to_owned()
    } else {
        root.join(p)
    })
}

/// The flow that holds IR file `ir`, if any (FS-FLOW-05): an `open`, `parked` or `elsewhere` flow
/// whose held files name it.
#[must_use]
pub fn holder(root: &Path, ir: &str) -> Option<FlowRecord> {
    super::all(root).into_iter().find(|f| {
        matches!(f.state, State::Open | State::Parked | State::Elsewhere)
            && holds(root, f).iter().any(|h| h == ir)
    })
}

/// The IR files flow `f` holds: those its kinds' turns wrote, the versions it opened, and those a
/// code flow will change.
#[must_use]
pub fn holds(_root: &Path, f: &FlowRecord) -> Vec<String> {
    let mut out = crate::write::verify::drafts(f);
    if let Some(ir) = &f.params.ir
        && !out.contains(ir)
    {
        out.push(ir.clone());
    }
    if let Some(c) = &f.code {
        for ir in &c.irs {
            if !out.contains(ir) {
                out.push(ir.clone());
            }
        }
    }
    out
}

/// The refusal of a file another flow holds (FS-FLOW-05).
#[must_use]
pub fn held_by(ir: &str, holder: &FlowRecord) -> InterviewError {
    InterviewError::refused(
        Diagnostic::error(super::HELD)
            .with("ir", ir.to_owned())
            .with("flow", holder.id.to_string())
            .with("title", holder.title.clone()),
    )
}

/// The brief an IR file belongs to: the brief of the last flow that froze it, else the project's
/// only brief.
#[must_use]
pub fn brief_of(root: &Path, ir: &str) -> Option<String> {
    let flows = super::all(root);
    let froze = flows
        .iter()
        .rev()
        .find(|f| {
            f.attempts
                .iter()
                .any(|a| a.froze.iter().any(|x| x.ir == ir))
        })
        .map(|f| f.brief.clone());
    froze.or_else(|| {
        let mut briefs: Vec<String> = std::fs::read_dir(root.join(".sherpa/briefs"))
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|n| n.strip_suffix(".brief.yaml"))
                    .map(str::to_owned)
            })
            .collect();
        briefs.sort();
        (briefs.len() == 1).then(|| briefs.remove(0))
    })
}

fn frozen_working(snapshot: &Snapshot, ir: &str) -> Result<(), InterviewError> {
    match snapshot.working.get(ir) {
        Some(e) if e.ir.header().status == IrStatus::Frozen => Ok(()),
        _ => Err(InterviewError::refused(
            Diagnostic::error(super::NOT_FROZEN).with("ir", ir.to_owned()),
        )),
    }
}

fn check_held(root: &Path, irs: &[String]) -> Result<(), InterviewError> {
    for ir in irs {
        if let Some(h) = holder(root, ir) {
            return Err(held_by(ir, &h));
        }
    }
    Ok(())
}

fn new_record(env: &Env<'_>, entry: Entry, title: &str, brief: &str, author: &str) -> FlowRecord {
    FlowRecord {
        sherpa: super::Format::V1,
        record: super::FlowMarker::Flow,
        id: RecordId::draw(RecordKind::Flow, env.ids),
        title: title.to_owned(),
        kind: entry.kind(),
        entry,
        opened: env.clock.now(),
        author: author.to_owned(),
        state: State::Open,
        params: Params::default(),
        base: Base::default(),
        brief: brief.to_owned(),
        confirmed: None,
        ir_started: false,
        questions: Vec::new(),
        writing: super::Writing::default(),
        irs: Vec::new(),
        dependents: Vec::new(),
        confirmations: Vec::new(),
        staged: Vec::new(),
        attempts: Vec::new(),
        running: None,
        steps: Vec::new(),
        outcome: None,
        intents: Vec::new(),
        parked: None,
        code: None,
        worktree: None,
        decided: Vec::new(),
        acts: Vec::new(),
        uncounted: Vec::new(),
    }
}

fn brief_exists(root: &Path, brief: &str) -> bool {
    root.join(sherpa_brief::write::brief_path(brief)).exists()
}

/// `flow.start` (FS-FLOW-01): checks everything first, then writes the flow record and what the
/// entry needs. Returns the flow's ID.
///
/// # Errors
///
/// `flow/entry`, `flow/target` (exit 2); `flow/not-frozen`, `flow/held`, `flow/brief`,
/// `brief/busy`, a refused rename, `diff/paths`, `diff/no-unit`, `answer/leak` (exit 5); a write
/// error.
pub fn start(env: &Env<'_>, r: &Request) -> Result<RecordId, InterviewError> {
    let _held = crate::flow::lock::hold(env, "flow.start")?;
    let entry = entry_of(r)?;
    // FS-FLOW-60: a branch outside a git repository is refused.
    if r.branch && git_dir(env.root).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(NO_GIT)));
    }
    // FS-FLOW-61: a worktree is a code flow's.
    if r.worktree.is_some() && !matches!(entry, Entry::Diff | Entry::Unit) {
        return Err(InterviewError::Usage(Box::new(
            Diagnostic::error(super::ENTRY).with("given", "worktree"),
        )));
    }
    if sherpa_sign::Author::parse(&r.author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    match entry {
        Entry::Interview | Entry::Feature => {
            let brief = r.brief.clone().unwrap_or_default();
            let exists = brief_exists(env.root, &brief);
            if exists == (entry == Entry::Interview) {
                return Err(InterviewError::refused(
                    Diagnostic::error(super::BRIEF).with("brief", brief),
                ));
            }
            let id = crate::interview::acts::start(
                env,
                &crate::interview::acts::Start {
                    brief,
                    request: r.request.clone().unwrap_or_default(),
                    author: r.author.clone(),
                    kind: entry.kind(),
                },
            )?;
            if r.branch {
                // The interview's start writes its own record: the branch follows at once, from
                // the same `HEAD`, and the record names it.
                branch(env, &id)?;
                let mut record = env.record(&id)?;
                record.params.branch = true;
                record.base = base_of(env.root)?;
                super::write(env.root, &record)?;
            }
            Ok(id)
        }
        Entry::Intent => start_intent(env, r),
        Entry::Refactor => super::spec::start_refactor(env, r),
        Entry::Asset => super::spec::start_asset(env, r),
        Entry::Diff | Entry::Unit => super::code::start(env, r, entry),
    }
}

/// Opens a record for a spec or code flow after its checks: the record with its base, written.
pub(crate) fn open_record(
    env: &Env<'_>,
    entry: Entry,
    title: &str,
    brief: &str,
    params: Params,
    r: &Request,
) -> Result<FlowRecord, InterviewError> {
    let mut record = new_record(env, entry, title, brief, &r.author);
    record.params = params;
    if r.branch {
        // FS-FLOW-60: the branch is made and checked out before the record is written.
        branch(env, &record.id)?;
        record.params.branch = true;
    }
    record.base = base_of(env.root)?;
    Ok(record)
}

/// The branch of flow `id` (FS-FLOW-60).
#[must_use]
pub fn branch_name(id: &RecordId) -> String {
    format!("flow/{id}")
}

/// Creates the branch of flow `id` from `HEAD` and checks it out (FS-FLOW-60). The engine never
/// merges, rebases, deletes or pushes a branch.
fn branch(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    git(env, &["checkout", "-b", &branch_name(id)]).map(|_| ())
}

/// Runs git in the project with `args`, through the code side's tools when given.
///
/// # Errors
///
/// `flow/git` (exit 5) when git fails, with its words.
pub(crate) fn git(env: &Env<'_>, args: &[&str]) -> Result<String, InterviewError> {
    let call = sherpa_tools::ToolCall::new("git", args.iter().copied(), Duration::from_secs(60));
    let local;
    let (tools, cancel): (&dyn sherpa_tools::ToolRunner, sherpa_base::Cancel) =
        if let Some(c) = env.code {
            (c.tools, c.cancel.clone())
        } else {
            local = sherpa_tools::ProcessRunner::new(env.root);
            (&local, sherpa_base::Cancel::new())
        };
    let refused = |words: String| {
        InterviewError::refused(
            Diagnostic::error(GIT)
                .with("git", args.join(" "))
                .with("reason", words),
        )
    };
    match tools.run(&call, &cancel) {
        Ok(o) if o.exit == sherpa_tools::Exit::Code(0) => Ok(o.stdout),
        Ok(o) => Err(refused(o.stderr.trim().to_owned())),
        Err(e) => Err(refused(e.to_string())),
    }
}

fn start_intent(env: &Env<'_>, r: &Request) -> Result<RecordId, InterviewError> {
    let ir = r.ir.clone().unwrap_or_default();
    let text = r.intent.clone().unwrap_or_default();
    let snapshot = Snapshot::read(env.root)?;
    // FS-FLOW-05: a file another flow holds names its holder first.
    check_held(env.root, std::slice::from_ref(&ir))?;
    frozen_working(&snapshot, &ir)?;
    crate::interview::acts::person_text(env, &text)?;
    let Some(brief) = brief_of(env.root, &ir) else {
        return Err(InterviewError::refused(
            Diagnostic::error(super::BRIEF).with("ir", ir),
        ));
    };
    let params = Params {
        ir: Some(ir.clone()),
        intent: Some(text.clone()),
        ..Params::default()
    };
    let mut record = open_record(env, Entry::Intent, &text, &brief, params, r)?;
    let from = snapshot
        .working
        .get(&ir)
        .map_or(sherpa_ir::version::Version::new(0, 0, 0), |e| {
            e.ir.header().version
        });
    record.irs.push(Held {
        ir: ir.clone(),
        from: Some(from.to_string()),
        to: from.bump(sherpa_ir::version::Level::Minor).to_string(),
    });
    record.intents.push(Intent {
        round: 1,
        text: text.clone(),
        neutral: false,
        author: r.author.clone(),
        at: env.clock.now(),
        decision: Some(RecordId::draw(RecordKind::Decision, env.ids)),
        written: false,
        scenarios: Vec::new(),
    });
    super::write(env.root, &record)?;
    env.fail("start.record")?;
    super::spec::settle(env, &record.id)?;
    // FS-FLOW-18: the start opens the next minor version; a start stopped before it leaves the
    // `open` step next.
    super::spec::open(env, &record.id, &ir)?;
    Ok(record.id)
}
