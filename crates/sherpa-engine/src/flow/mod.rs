//! Flows (`docs/rewrite/spec/08-flows.md`): the flow record and the driver.
//!
//! The record (FS-FLOW-01, FS-FLOW-03) holds what the flow was started for, by whom and when, its
//! parameters and base, the brief it writes and its confirmation (05 FS-BRIEF-26), the IR files it
//! holds, its own questions (FS-FLOW-12), the confirmations given, the packets it staged, its
//! attempts with their green lights, and the steps it ran. Its packets are the files under
//! `.sherpa/changes/CH-<uuid>/packets/`, the links it opened are the links of the chain whose
//! `flow` names it: neither is copied here, so a stop between two writes never leaves the record
//! behind what it would repeat.
//!
//! The driver: [`start`] opens a flow, [`drive::status`] says where it stands (a pure read),
//! [`drive::next`] runs exactly one machine step, and the acts ([`acts`]) are allowed only in the
//! wait that names them. After the green light only programs run: the packet is staged in a copy
//! ([`stage`]), the green light writes one approval record ([`green`]), and the apply runs the
//! attempt's programs again and applies the copy ([`apply`]). Code people keep is adopted under
//! the green light ([`keep`]).

pub mod acts;
pub mod apply;
pub mod code;
pub mod drive;
pub mod green;
pub mod inbox;
pub mod life;
pub mod lock;
pub mod packet;
pub mod seal;
pub mod spec;
pub mod stage;
pub mod start;
pub mod survivors;
pub mod worktree;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId, Timestamp};
use sherpa_brief::write::WriteError;
use sherpa_brief::{EntryId, LinkId};
use sherpa_ir::Kind as IrKind;

use crate::gate::CHANGES_DIR;

/// A well-formed flow ID that names no flow of the project (FS-FLOW-01, exit 2).
pub const UNKNOWN: RuleId = RuleId::new("flow/unknown");
/// A start whose parameters are another entry's, or none (FS-FLOW-02, exit 2).
pub const ENTRY: RuleId = RuleId::new("flow/entry");
/// A file another flow holds (FS-FLOW-05, exit 5).
pub const HELD: RuleId = RuleId::new("flow/held");
/// An IR file that does not exist or is not frozen when the entry needs it frozen (exit 5).
pub const NOT_FROZEN: RuleId = RuleId::new("flow/not-frozen");
/// A target the project does not have (exit 2).
pub const TARGET: RuleId = RuleId::new("flow/target");
/// A brief that does not exist for `feature`, or exists for `create` (exit 5).
pub const BRIEF: RuleId = RuleId::new("flow/brief");
/// An act or step on a flow that is `done` or `closed` (FS-FLOW-59, exit 5).
pub const FINISHED: RuleId = RuleId::new("flow/finished");
/// A step that needs the code side (packs, tools, implementer) where none was given (exit 2).
pub const NO_CODE: RuleId = RuleId::new("flow/no-code");
/// An act that accepts nothing, declares nothing and changes nothing (FS-FLOW-24, exit 2).
pub const EMPTY_ACT: RuleId = RuleId::new("flow/empty-act");
/// `spec` answered on a flow with no draft left (FS-FLOW-34, exit 5).
pub const NO_DRAFT: RuleId = RuleId::new("failure/no-draft");
/// A packet staged while a question is open (FS-FLOW-30, exit 5).
pub const OPEN_QUESTION: RuleId = RuleId::new("packet/open-question");
/// A freeze or verdict the approval does not name (FS-FLOW-33, exit 5).
pub const APPROVAL_MISMATCH: RuleId = RuleId::new("approval/mismatch");
/// A rung reason that is a backport (FS-FLOW-50, exit 5).
pub const IR_GAP: RuleId = RuleId::new("hand/ir-gap");
/// A unit that is not a model unit kept as a person unit (FS-FLOW-50, exit 5).
pub const NOT_MODEL_UNIT: RuleId = RuleId::new("hand/not-model-unit");
/// An answer that is not one of a question's options where the source cannot read words
/// (exit 2).
pub const OPTION: RuleId = RuleId::new("flow/option");
/// A flow record that does not read (exit 1).
pub const UNREADABLE: RuleId = RuleId::new("flow/unreadable");

/// What the steps after the Verify of a flow need beyond the interview's [`crate::interview::Env`]:
/// the installed packs, the tools and the implementers that generate, check and gate the code
/// (FS-FLOW-28, FS-FLOW-32). Tests give tool recordings and scripted implementers.
pub struct Code<'a> {
    /// The installed pack of each target.
    pub packs: &'a BTreeMap<String, sherpa_pack::load::Pack>,
    /// What generation's plan needs.
    pub plan: &'a crate::generate::plan::Settings,
    /// The non-secret settings each target's recipes read.
    pub recipe_settings: BTreeMap<String, BTreeMap<String, String>>,
    /// The tools.
    pub tools: &'a dyn sherpa_tools::ToolRunner,
    /// The implementer.
    pub implementer: &'a dyn crate::generate::implement::Implementer,
    /// The escalation implementer.
    pub escalation: &'a dyn crate::generate::implement::Implementer,
    /// The repair bounds.
    pub limits: crate::generate::run::Limits,
    /// The cancel signal.
    pub cancel: &'a sherpa_base::Cancel,
    /// `limits.personUnits` (07 FS-GATE-46).
    pub person_units: u32,
}

impl std::fmt::Debug for Code<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Code")
            .field("targets", &self.packs.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// The format of the flow record, written `sherpa: "1.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Format {
    /// Format 1.0.
    #[default]
    #[serde(rename = "1.0")]
    V1,
}

/// The record kind, written `record: flow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FlowMarker {
    /// The only value.
    #[default]
    #[serde(rename = "flow")]
    Flow,
}

/// What a flow was started for (FS-FLOW-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// A new app.
    Create,
    /// A change of an app's specification.
    Spec,
    /// A change that starts from code (code→specification→code).
    Code,
}

/// How a flow entered (FS-FLOW-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Entry {
    /// A creation flow's interview.
    Interview,
    /// A new feature of an existing app.
    Feature,
    /// A person's intent on a frozen feature.
    Intent,
    /// A rename of an element.
    Refactor,
    /// An asset a person changed.
    Asset,
    /// A diff of one target's generated code.
    Diff,
    /// A person unit that generation escalated.
    Unit,
}

impl Entry {
    /// The kind of a flow with this entry (FS-FLOW-02).
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Interview => Kind::Create,
            Self::Feature | Self::Intent | Self::Refactor | Self::Asset => Kind::Spec,
            Self::Diff | Self::Unit => Kind::Code,
        }
    }
}

/// The state of a flow (FS-FLOW-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Running.
    Open,
    /// Parked by a person.
    Parked,
    /// Living in a worktree.
    Elsewhere,
    /// Applied.
    Done,
    /// Closed without applying.
    Closed,
}

/// The brief confirmation (05 FS-BRIEF-26): the brief hash a person readied, on which packet, by
/// which ready turn of which link, and the hashes it was carried to along verified clarify links
/// (06 FS-WRITE-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirmed {
    /// The confirmed brief hash.
    pub brief: Hash,
    /// The packet the person was shown.
    pub packet: Hash,
    /// The ready turn.
    pub turn: u32,
    /// The link that holds it.
    pub link: LinkId,
    /// The confirmation carried along clarify links, in order (FS-WRITE-09).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<Carried>,
}

impl Confirmed {
    /// The same confirmation without its carried items: what a ready turn gives.
    #[must_use]
    pub fn readied(&self) -> Self {
        Self {
            carried: Vec::new(),
            ..self.clone()
        }
    }
}

/// One carried item of the confirmation (FS-WRITE-09): the hash before the link's first merge,
/// the hash after its clean harmonise pass, the link, and the entries its merges changed, added
/// or withdrew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Carried {
    /// The confirmed hash it starts from.
    pub from: Hash,
    /// The hash it confirms.
    pub to: Hash,
    /// The clarify link.
    pub link: LinkId,
    /// The entries the link's merges changed, added or withdrew.
    pub changed: Vec<EntryId>,
}

/// Who asks one of the flow's own questions (FS-FLOW-12). The other sources (`interviewer`,
/// `irWriter`, `harmonise`, `brief`, `reviser`, `judge`, `evaluator`) keep their questions where
/// their own file says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// A model-only loop reached its bound (11 FS-MODEL-32), or the cap on person units
    /// (FS-FLOW-52).
    Cap,
    /// A program failed while the packet was staged or applied (FS-FLOW-34).
    Failure,
    /// Code people own that the new code would rewrite, or a file a person keeps (FS-FLOW-36,
    /// FS-FLOW-50).
    PersonCode,
    /// A change that needs a higher version level (FS-FLOW-14).
    Version,
    /// The diff reader (FS-FLOW-42).
    Reader,
    /// A group of scenarios where the person's code and the draft differ (FS-FLOW-45).
    Divergence,
    /// The cross-platform proposal (FS-FLOW-46).
    CrossPlatform,
    /// A person's edit that changed since the flow started (FS-FLOW-39).
    Edit,
}

/// One option of a flow question, in the order the source gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// Its text: what the person answers.
    pub text: String,
    /// What follows from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consequence: Option<String>,
}

/// A person's answer to one of the flow's questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answered {
    /// The words.
    pub text: String,
    /// For a person unit kept at its rung `unit`: the reason and the owner (FS-FLOW-50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rung: Option<RungAnswer>,
    /// The act's author.
    pub author: String,
    /// When it was given.
    pub at: Timestamp,
}

/// The rung a person keeps a file at (FS-FLOW-50, 09 FS-GEN-36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RungAnswer {
    /// `unit` or `seed`.
    pub rung: crate::generate::lock::Rung,
    /// For a unit: `pack-gap`, `model-capability`, `platform-quirk` or `neutral`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The owner the person names.
    pub owner: String,
}

/// What one of the flow's questions is about: the link or the IR kind whose step reached its
/// bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Subject {
    /// A link of the brief.
    Link(LinkId),
    /// A kind of IR file, or an IR file, by name.
    Ir(String),
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Link(l) => write!(f, "{l}"),
            Self::Ir(n) => f.write_str(n),
        }
    }
}

/// One of the flow's own questions, kept in its record (FS-FLOW-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Its ID, `Q-<uuid>`.
    pub id: RecordId,
    /// Who asks.
    pub by: Source,
    /// What it is about: the link or the kind whose step reached its bound.
    pub subject: Subject,
    /// The step that asks, as its label's area and kind (`brief.merge`), for a bound.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub step: String,
    /// The bound's name in `limits`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub limit: String,
    /// The bound's value.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bound: u32,
    /// The question in words.
    pub question: String,
    /// The options, in the order the source gives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Choice>,
    /// The proposed answer, by its text; it counts only when a person gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// The IDs it is about: IR files, units, paths, elements.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    /// The attempt it was asked in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// The person's answer, once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answered>,
    /// When it was asked: the inbox shows its age (FS-FLOW-68).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Timestamp>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The parameters a flow started with (FS-FLOW-02), as the entry needs them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Params {
    /// The frozen IR file it starts on (intent, refactor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ir: Option<String>,
    /// The person's intent, in their words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// The element a rename renames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// The element's new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The derived names the person ticked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub derived: Vec<String>,
    /// The asset a person changed, by its path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    /// The target of a code flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The files of a code flow's diff, or its person unit's path, relative to the target's root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// The flow has its own branch `flow/<id>` (FS-FLOW-60).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub branch: bool,
}

/// The base of a flow (FS-FLOW-06): what was frozen, and the commit, when it started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Base {
    /// Every frozen version, `<ir>@<version>`, with its content hash.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub frozen: BTreeMap<String, Hash>,
    /// The commit of `HEAD`, in a git repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// An IR file the flow holds (FS-FLOW-03, FS-FLOW-05): the version it came from, if any, and the
/// version it makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    /// The IR file.
    pub ir: String,
    /// The frozen version it was opened from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The version the flow makes.
    pub to: String,
}

/// A recorded answer bound to a packet: a scenarios confirmation (FS-FLOW-19). Never an approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    /// What was confirmed: `scenarios`.
    pub what: String,
    /// The IR file.
    pub ir: String,
    /// The packet's hash.
    pub packet: Hash,
    /// The person.
    pub author: String,
    /// When.
    pub at: Timestamp,
}

/// A person's decision on a flow as a whole (FS-FLOW-48, FS-FLOW-53, FS-FLOW-55).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decided {
    /// `park`, `close` or `continue`.
    pub choice: String,
    /// The person.
    pub author: String,
    /// When.
    pub at: Timestamp,
}

/// One intent of a flow (FS-FLOW-18, FS-FLOW-42): a recorded answer of the person, kept here and
/// in the brief's decision log, that opens a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Intent {
    /// The round it opens, from 1.
    pub round: u32,
    /// The person's words.
    pub text: String,
    /// The person means no change of behaviour (FS-FLOW-42).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral: bool,
    /// The person.
    pub author: String,
    /// When.
    pub at: Timestamp,
    /// Its entry in the brief's decision log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<RecordId>,
    /// Whether the scenario writer ran on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub written: bool,
    /// The scenarios it added to the draft, by ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<String>,
}

/// One frozen version of an attempt (FS-FLOW-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Froze {
    /// The IR file.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// Its content hash.
    pub hash: Hash,
}

/// How an attempt ended (FS-FLOW-32, FS-FLOW-34).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Its apply was done.
    Applied,
    /// A program failed while its packet was staged or applied after its green light.
    Failed,
}

/// The part of a flow that ends in one green light (FS-FLOW-34).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    /// Its number, from 1.
    pub n: u32,
    /// The green-light packet staged, by hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packet: Option<Hash>,
    /// The hash of what the packet was staged from: the held drafts and the brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<Hash>,
    /// The ID the green light on the staged packet takes, drawn when it was staged: the staging
    /// copy's freezes name it (07 FS-GATE-36).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<RecordId>,
    /// The green light given on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub green_light: Option<RecordId>,
    /// How it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// What it froze.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub froze: Vec<Froze>,
}

/// One machine step of the flow (FS-FLOW-09, FS-FLOW-64): its phase and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// The phase it ran in.
    pub phase: crate::interview::status::Phase,
    /// The step, with its subject (`write:domain`, `verify:lend.loans`).
    pub step: String,
}

/// The flow record `.sherpa/changes/CH-<uuid>.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowRecord {
    /// `"1.0"`.
    pub sherpa: Format,
    /// `flow`.
    pub record: FlowMarker,
    /// The flow ID.
    pub id: RecordId,
    /// The request, in the person's words.
    pub title: String,
    /// What it was started for.
    pub kind: Kind,
    /// How it entered.
    pub entry: Entry,
    /// When it opened: the time of the start act.
    pub opened: Timestamp,
    /// Who started it.
    pub author: String,
    /// Its state.
    pub state: State,
    /// The parameters it started with.
    #[serde(default, skip_serializing_if = "is_default")]
    pub params: Params,
    /// Its base.
    #[serde(default, skip_serializing_if = "is_default")]
    pub base: Base,
    /// The brief it writes or reads.
    pub brief: String,
    /// The brief confirmation, once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Confirmed>,
    /// Whether the IR writer made its first call: from then on the brief changes only when sherpa
    /// asks (FS-BRIEF-38). Set by the IR phase.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ir_started: bool,
    /// The flow's own questions, in the order they were asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
    /// Where the writing of the IR stands (06).
    #[serde(default, skip_serializing_if = "Writing::is_empty")]
    pub writing: Writing,
    /// The IR files whose versions the flow opened (an intent, a rename, an asset, a change on
    /// another file), in the order they were opened. The files a creation writes are
    /// [`Writing::kinds`]'.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub irs: Vec<Held>,
    /// The files outside the flow that its new versions take out of range and whose G2 judges
    /// asked a person at the staging (FS-FLOW-28, decision 0210), in the order they asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependents: Vec<String>,
    /// The confirmations given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirmations: Vec<Confirmation>,
    /// Every green-light packet it staged, by hash, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staged: Vec<Hash>,
    /// The attempts, from the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attempts: Vec<Attempt>,
    /// The step running, marked before its work (FS-FLOW-64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Step>,
    /// The steps done, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// The outcome, in words, once done or closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// The intents given, one per round (FS-FLOW-18, FS-FLOW-42).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intents: Vec<Intent>,
    /// Where a parked flow waited, in words (FS-FLOW-53).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parked: Option<String>,
    /// A code flow's own state (FS-FLOW-38…52).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<code::CodeState>,
    /// The worktree a flow lives in, when the record is a stub (FS-FLOW-61).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// The person's decisions on the flow as a whole: `park`, `close`, `continue` (FS-FLOW-70).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decided: Vec<Decided>,
    /// The signed acts of a project that signs (13 FS-REL-17; reading of 2026-12-18 (M10)): one per
    /// act the record holds, naming the entry and the hash of what the person gave. Empty when the
    /// project does not sign, so an unsigned record keeps every byte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acts: Vec<sherpa_sign::Act>,
    /// The person's link turns of the flow that do not count, as [`seal::counted`] found them
    /// (`<flow>#turn:<link>/<n>`); never written.
    #[serde(skip)]
    pub uncounted: Vec<String>,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// The progress of the IR phase that no other record shows (06 FS-WRITE-03, FS-WRITE-12,
/// FS-WRITE-17, FS-WRITE-28, FS-WRITE-32).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Writing {
    /// The brief hashes whose pre-flight returned no ask after the filter: writing starts there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleared: Vec<Hash>,
    /// The kinds whose turn ended, in the order they ended, with the files written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<KindTurn>,
    /// The kind's turn in progress: where each file's operations log stood when it started, so a
    /// turn run again after a stop recognises the operations it already recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnMark>,
    /// The files whose scenarios the scenario writer added in this flow.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub scenarios: BTreeSet<String>,
}

impl Writing {
    /// Whether nothing was recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cleared.is_empty()
            && self.kinds.is_empty()
            && self.turn.is_none()
            && self.scenarios.is_empty()
    }

    /// Whether writing started: a pre-flight returned no ask.
    #[must_use]
    pub fn started(&self) -> bool {
        !self.cleared.is_empty()
    }

    /// The turn of `kind` that ended, if any.
    #[must_use]
    pub fn done(&self, kind: IrKind) -> Option<&KindTurn> {
        self.kinds.iter().rev().find(|k| k.kind == kind)
    }
}

/// A kind's turn that ended (FS-WRITE-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindTurn {
    /// The kind.
    pub kind: IrKind,
    /// The brief hash it was written on.
    pub brief: Hash,
    /// The files it wrote or changed, by IR ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// Where a kind's turn, or the scenario writer's step on one file, started (FS-WRITE-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnMark {
    /// The kind.
    pub kind: IrKind,
    /// The brief hash.
    pub brief: Hash,
    /// The file, for the scenario writer's step on it (FS-WRITE-28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ir: Option<String>,
    /// The number of lines of each file's operations log at the start.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub logs: BTreeMap<String, usize>,
}

impl FlowRecord {
    /// The flow's questions no person has answered.
    pub fn open_questions(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter().filter(|q| q.answer.is_none())
    }

    /// The current attempt, if one began.
    #[must_use]
    pub fn attempt(&self) -> Option<&Attempt> {
        self.attempts.last()
    }

    /// The number of the attempt in progress: the last one, or the next after a failed one.
    #[must_use]
    pub fn attempt_number(&self) -> u32 {
        match self.attempts.last() {
            None => 1,
            Some(a) if a.outcome == Some(Outcome::Failed) => a.n + 1,
            Some(a) => a.n,
        }
    }

    /// Whether the flow runs on links of its brief: a creation or a new feature.
    #[must_use]
    pub const fn has_links(&self) -> bool {
        matches!(self.entry, Entry::Interview | Entry::Feature)
    }

    /// Whether the flow is `done` or `closed`: it takes no act and no step (FS-FLOW-59).
    #[must_use]
    pub const fn finished(&self) -> bool {
        matches!(self.state, State::Done | State::Closed)
    }

    /// Whether a green light was given in the current attempt and its apply is not done.
    #[must_use]
    pub fn applying(&self) -> bool {
        self.attempts
            .last()
            .is_some_and(|a| a.green_light.is_some() && a.outcome.is_none())
    }

    /// Whether any green light was given (06 FS-WRITE-11).
    #[must_use]
    pub fn green_lit(&self) -> bool {
        self.attempts.iter().any(|a| a.green_light.is_some())
    }
}

/// The project-relative path of the record of flow `id`.
#[must_use]
pub fn record_path(id: &RecordId) -> String {
    format!("{CHANGES_DIR}/{id}.yaml")
}

/// Why a flow record could not be read.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// No record has this ID (`flow/unknown`, exit 2).
    #[error("no flow {0}")]
    Unknown(RecordId),
    /// The record does not read or is not canonical (exit 1).
    #[error("the flow record does not read: {}", .0.rule)]
    Unreadable(Box<Diagnostic>),
}

impl RecordError {
    /// The diagnostic of the error.
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match self {
            Self::Unknown(id) => Diagnostic::error(UNKNOWN).with("flow", id.to_string()),
            Self::Unreadable(d) => (**d).clone(),
        }
    }
}

/// Reads the record of flow `id` in the project at `root`; a read.
///
/// # Errors
///
/// [`RecordError::Unknown`] when there is no such record, [`RecordError::Unreadable`] when it does
/// not read, does not have the record's shape or is not in canonical form.
pub fn read(root: &Path, id: &RecordId) -> Result<FlowRecord, RecordError> {
    let path = record_path(id);
    let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
        return Err(RecordError::Unknown(*id));
    };
    let unreadable = |reason: String| {
        RecordError::Unreadable(Box::new(
            Diagnostic::error(UNREADABLE)
                .at(path.clone(), None)
                .with("reason", reason),
        ))
    };
    let source = sherpa_text::read(&text, &path);
    if let Some(d) = source.diagnostics.first() {
        return Err(RecordError::Unreadable(Box::new(d.clone())));
    }
    let data = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    let record: FlowRecord = serde_json::from_value(data).map_err(|e| unreadable(e.to_string()))?;
    if sherpa_brief::write::to_text(&record).ok().as_deref() != Some(text.as_str()) {
        return Err(RecordError::Unreadable(Box::new(
            Diagnostic::error(sherpa_brief::load::NOT_CANONICAL).at(path, None),
        )));
    }
    Ok(record)
}

/// Writes `record` whole, in canonical form; writing the same bytes again changes nothing.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write(root: &Path, record: &FlowRecord) -> Result<(), WriteError> {
    let text = sherpa_brief::write::to_text(record)?;
    let path = root.join(record_path(&record.id));
    if std::fs::read(&path).is_ok_and(|b| b == text.as_bytes()) {
        return Ok(());
    }
    sherpa_store::write_atomic(&path, text.as_bytes())?;
    Ok(())
}

/// The records of every flow of the project, in ID order; records that do not read are left out.
#[must_use]
pub fn all(root: &Path) -> Vec<FlowRecord> {
    let Ok(entries) = std::fs::read_dir(root.join(CHANGES_DIR)) else {
        return Vec::new();
    };
    let mut ids: Vec<RecordId> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".yaml"))
                .and_then(|n| n.parse().ok())
        })
        .collect();
    ids.sort();
    ids.iter().filter_map(|id| read(root, id).ok()).collect()
}
