//! The method table (FS-PROTO-01, FS-PROTO-02): every method of the engine, declared once. The
//! JSON-RPC front, the command line, `rpc.describe`, the usage text and the generated reference are
//! all derived from these declarations.

use serde::Serialize;
use serde_json::{Value, json};
use sherpa_base::hash::{Hashed, hash_of};
use sherpa_base::{CanonicalError, Hash};

/// Whether a method reads or writes (FS-PRIN-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Changes no byte under the project or the settings folder.
    Read,
    /// May change the project; runs one at a time under the writer lock.
    Write,
}

/// The type of a parameter's value on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// Any string.
    Text,
    /// A flow's record ID, `CH-<uuid>`.
    FlowId,
    /// A value hash, `sha256:<hex>`.
    Hash,
    /// A path relative to the project's root; never one that leaves it.
    Path,
    /// A path on the person's machine (a signing key), never key material.
    KeyPath,
    /// `true` or `false`; a flag on the command line.
    Bool,
    /// A non-negative integer.
    Count,
    /// A list of strings; the option repeated or one comma-separated value.
    List,
    /// One of these values.
    OneOf(&'static [&'static str]),
    /// A JSON value: an object or a list of objects, given as one JSON text on the command line.
    Json,
}

impl Ty {
    /// The type's name in `rpc.describe` and the reference.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Text => "string".to_owned(),
            Self::FlowId => "flow-id".to_owned(),
            Self::Hash => "hash".to_owned(),
            Self::Path => "path".to_owned(),
            Self::KeyPath => "key-path".to_owned(),
            Self::Bool => "boolean".to_owned(),
            Self::Count => "count".to_owned(),
            Self::List => "string-list".to_owned(),
            Self::OneOf(values) => format!("one of {}", values.join("|")),
            Self::Json => "json".to_owned(),
        }
    }
}

/// One named parameter of a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    /// Its name, the same on both fronts.
    pub name: &'static str,
    /// Its type.
    pub ty: Ty,
    /// Whether a call must give it.
    pub required: bool,
    /// Its default when not given, as text.
    pub default: Option<&'static str>,
    /// Whether it is an operand on the command line, in declaration order.
    pub operand: bool,
    /// One line saying what it is.
    pub doc: &'static str,
}

/// One method of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    /// Its name, `<group>.<verb>` or one word.
    pub name: &'static str,
    /// Read or write.
    pub kind: Kind,
    /// May run long: cancellable, and a write sends progress.
    pub long: bool,
    /// Records a person's act.
    pub act: bool,
    /// Takes `base`, the version of the file it changes as the client read it.
    pub base: bool,
    /// Its own parameters (the scope `flow` and `base` are added by [`Method::params`]).
    pub own: &'static [Param],
    /// What it returns.
    pub result: &'static str,
    /// The exits it may end with, besides 0.
    pub exits: &'static [u8],
    /// The rule that defines what it does.
    pub defined: &'static str,
    /// One line saying what it does.
    pub summary: &'static str,
}

const fn req(name: &'static str, ty: Ty, doc: &'static str) -> Param {
    Param {
        name,
        ty,
        required: true,
        default: None,
        operand: false,
        doc,
    }
}

const fn opt(name: &'static str, ty: Ty, doc: &'static str) -> Param {
    Param {
        name,
        ty,
        required: false,
        default: None,
        operand: false,
        doc,
    }
}

const fn operand(name: &'static str, ty: Ty, doc: &'static str) -> Param {
    Param {
        name,
        ty,
        required: true,
        default: None,
        operand: true,
        doc,
    }
}

const fn opt_operand(name: &'static str, ty: Ty, doc: &'static str) -> Param {
    Param {
        name,
        ty,
        required: false,
        default: None,
        operand: true,
        doc,
    }
}

const fn flag(name: &'static str, doc: &'static str) -> Param {
    Param {
        name,
        ty: Ty::Bool,
        required: false,
        default: Some("false"),
        operand: false,
        doc,
    }
}

const ID: Param = operand("id", Ty::FlowId, "The flow.");
const KEY: Param = opt(
    "key",
    Ty::KeyPath,
    "The path of the signing key, when the project signs.",
);
const PACKET: Param = req("packet", Ty::Hash, "The hash of the packet the person saw.");
const IR: Param = operand("id", Ty::Text, "The IR file's ID.");
const VERSION: Param = opt("version", Ty::Text, "A frozen version, read from its copy.");
const TARGET: Param = opt("target", Ty::Text, "One target; every target when omitted.");
const TARGET_REQ: Param = operand("target", Ty::Text, "The target.");
const PATH: Param = operand("path", Ty::Path, "A path relative to the project's root.");
const APP: Param = opt(
    "app",
    Ty::Text,
    "The app; the project's only app when omitted.",
);
const ENV: Param = opt(
    "env",
    Ty::OneOf(&["debug", "release"]),
    "The environment; `release` when omitted.",
);

/// The scope parameter every method outside `flow.*` and `rpc.*` takes (FS-PROTO-19).
pub const SCOPE: Param = opt(
    "flow",
    Ty::FlowId,
    "Runs the call on the worktree where this flow lives.",
);
/// The `base` parameter of the methods that take it (FS-PROTO-08).
pub const BASE: Param = opt(
    "base",
    Ty::Hash,
    "The version of the file as the client read it.",
);

const R: Kind = Kind::Read;
const W: Kind = Kind::Write;

const fn m(
    name: &'static str,
    kind: Kind,
    own: &'static [Param],
    result: &'static str,
    exits: &'static [u8],
    defined: &'static str,
    summary: &'static str,
) -> Method {
    Method {
        name,
        kind,
        long: false,
        act: false,
        base: false,
        own,
        result,
        exits,
        defined,
        summary,
    }
}

impl Method {
    const fn long(mut self) -> Self {
        self.long = true;
        self
    }

    const fn act(mut self) -> Self {
        self.act = true;
        self
    }

    const fn with_base(mut self) -> Self {
        self.base = true;
        self
    }

    /// Whether it is one of the server's own methods, with no command.
    #[must_use]
    pub fn is_rpc(&self) -> bool {
        self.name.starts_with("rpc.")
    }

    /// Whether it is a `flow.*` method, which resolves its worktree from the flow's ID.
    #[must_use]
    pub fn is_flow(&self) -> bool {
        self.name.starts_with("flow.")
    }

    /// Every parameter: its own, then `base` when it takes one, then the scope `flow` for every
    /// method outside `flow.*` and `rpc.*` that does not name a flow itself.
    #[must_use]
    pub fn params(&self) -> Vec<Param> {
        let mut all: Vec<Param> = self.own.to_vec();
        if self.base {
            all.push(BASE);
        }
        if !self.is_rpc() && !self.is_flow() && !all.iter().any(|p| p.name == "flow") {
            all.push(SCOPE);
        }
        all
    }

    /// The parameter named `name`.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<Param> {
        self.params().into_iter().find(|p| p.name == name)
    }

    /// The command words of the method (FS-PROTO-30): `flow.greenLight` is `flow green-light`.
    #[must_use]
    pub fn command(&self) -> Vec<String> {
        self.name.split('.').map(kebab).collect()
    }

    /// The flags as one string, `R`, `W L A`, … as FS-PROTO-02 writes them.
    #[must_use]
    pub fn flags(&self) -> String {
        let mut f = vec![match self.kind {
            Kind::Read => "R",
            Kind::Write => "W",
        }];
        if self.long {
            f.push("L");
        }
        if self.act {
            f.push("A");
        }
        if self.base {
            f.push("B");
        }
        f.join(" ")
    }
}

/// `greenLight` → `green-light`.
#[must_use]
pub fn kebab(word: &str) -> String {
    let mut out = String::with_capacity(word.len() + 4);
    for c in word.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `green-light` → `greenLight`.
#[must_use]
pub fn camel(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut up = false;
    for c in word.chars() {
        if c == '-' {
            up = true;
        } else if up {
            out.push(c.to_ascii_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

const STATUS: &str = "the flow's status";
const ACTED: &str = "what the act recorded, and the flow's status";

/// The method table, in FS-PROTO-02's order.
pub const METHODS: &[Method] = &[
    // Server.
    m(
        "rpc.hello",
        R,
        &[
            req(
                "protocol",
                Ty::Text,
                "The protocol version the client speaks.",
            ),
            req("client", Ty::Json, "The client's name and version."),
            opt(
                "events",
                Ty::List,
                "The event types to receive; all when omitted.",
            ),
            opt("table", Ty::Hash, "The hash of the client's method table."),
        ],
        "the protocol and engine versions, the root, the epoch and last seq, the table's hash",
        &[2],
        "FS-PROTO-20",
        "Agrees the protocol version; the first call on every connection.",
    ),
    m(
        "rpc.describe",
        R,
        &[],
        "the method table as data",
        &[2],
        "FS-PROTO-21",
        "Gives the method table, the events and the errors.",
    ),
    m(
        "rpc.since",
        R,
        &[
            req("epoch", Ty::Text, "The epoch of the client's last event."),
            req("seq", Ty::Count, "The seq of the client's last event."),
        ],
        "`gap`, and the kept events after `seq` on this connection",
        &[2],
        "FS-PROTO-27",
        "Replays the events after a seq, then the live ones.",
    ),
    m(
        "rpc.cancel",
        R,
        &[
            opt(
                "request",
                Ty::Json,
                "A request of this connection, by its ID.",
            ),
            opt("call", Ty::Text, "Any call, by the server's call ID."),
        ],
        "the call and the state it had",
        &[2],
        "FS-PROTO-09",
        "Cancels a queued or running call.",
    ),
    // Project.
    m(
        "init",
        W,
        &[],
        "the files written",
        &[2, 5],
        "FS-REC-02",
        "Creates a project's records in the current folder.",
    ),
    m(
        "workspace.state",
        R,
        &[],
        "the whole picture: briefs, IR files, flows, inbox count, targets, gates",
        &[1],
        "FS-PROTO-34",
        "Reads the project's whole state at once.",
    ),
    m(
        "check",
        R,
        &[],
        "the diagnostics, sorted by file, position and rule",
        &[1],
        "FS-PROTO-35",
        "Runs every check of the project.",
    )
    .long(),
    m(
        "gc.plan",
        R,
        &[],
        "what `gc` would remove, with sizes, ages and limits",
        &[1],
        "FS-REC-19",
        "Lists the machine files past their limits.",
    ),
    m(
        "gc",
        W,
        &[],
        "the paths removed and the bytes freed",
        &[1, 4],
        "FS-REC-20",
        "Removes the machine files past their limits.",
    ),
    m(
        "records.normalize",
        W,
        &[opt(
            "paths",
            Ty::List,
            "Only these records; every record when omitted.",
        )],
        "the paths rewritten or removed",
        &[1, 4],
        "FS-PROTO-40",
        "Rewrites committed records in canonical layout.",
    ),
    m(
        "hook.install",
        W,
        &[],
        "the hook written",
        &[1, 4],
        "FS-GEN-19",
        "Installs the commit hook that guards generated code.",
    ),
    // Brief.
    m(
        "brief.read",
        R,
        &[operand("brief", Ty::Text, "The brief's name.")],
        "the brief's text, its version and its chain",
        &[2],
        "FS-PROTO-36",
        "Reads a brief and its chain of links.",
    ),
    m(
        "brief.answer",
        W,
        &[
            operand("brief", Ty::Text, "The brief's name."),
            operand("question", Ty::Text, "The open question, `Q-n`."),
            req("answer", Ty::Text, "The person's words."),
            KEY,
        ],
        "the decision appended",
        &[2, 4, 5],
        "FS-PROTO-38",
        "Answers a brief's open question outside a flow.",
    )
    .act(),
    // Flows.
    m(
        "flow.start",
        W,
        &[
            opt(
                "kind",
                Ty::OneOf(&["create", "spec", "code"]),
                "The kind of flow.",
            ),
            opt("brief", Ty::Text, "The brief (create, feature)."),
            opt(
                "request",
                Ty::Text,
                "The person's request (create, feature).",
            ),
            opt("ir", Ty::Text, "The frozen IR file (intent, refactor)."),
            opt("intent", Ty::Text, "The person's intent (intent)."),
            opt("element", Ty::Text, "The element to rename (refactor)."),
            opt("to", Ty::Text, "The element's new name (refactor)."),
            opt(
                "derived",
                Ty::List,
                "The derived names the person ticked (refactor).",
            ),
            opt("asset", Ty::Path, "The asset a person changed (asset)."),
            opt("target", Ty::Text, "The target (diff, unit)."),
            opt(
                "diff",
                Ty::Text,
                "The unified diff of generated code (diff).",
            ),
            opt("path", Ty::Path, "The person unit's path (unit)."),
            flag("branch", "Starts a branch `flow/<id>` in git."),
            opt(
                "worktree",
                Ty::Path,
                "A code flow lives in a git worktree at this folder, on `flow/<id>` from `HEAD`.",
            ),
            KEY,
        ],
        "the new flow's ID and status",
        &[2, 3, 4, 5],
        "FS-FLOW-01",
        "Starts a flow.",
    )
    .act(),
    m(
        "flow.status",
        R,
        &[ID],
        STATUS,
        &[1, 2],
        "FS-FLOW-07",
        "Says where a flow stands and what it waits for.",
    ),
    m(
        "flow.show",
        R,
        &[ID],
        "the flow record as data and its packets by hash",
        &[1, 2],
        "FS-PROTO-36",
        "Reads a flow's record.",
    ),
    m(
        "flow.cost",
        R,
        &[ID],
        "the people's counts of the flow",
        &[1, 2],
        "FS-FLOW-70",
        "Says what a flow cost its people.",
    ),
    m(
        "flow.packetText",
        R,
        &[ID, PACKET],
        "the exact text of a packet kept by hash",
        &[1, 2],
        "FS-GATE-48",
        "Reads the text of a flow's packet.",
    ),
    m(
        "flow.briefDiff",
        R,
        &[ID],
        "the brief's changes since the flow started",
        &[1, 2],
        "FS-BRIEF-41",
        "Shows what a flow changed in its brief.",
    ),
    m(
        "flow.preview",
        R,
        &[
            req("ir", Ty::Text, "The frozen IR file."),
            req("element", Ty::Text, "The element to rename."),
            req("to", Ty::Text, "Its new name."),
        ],
        "the rename's preview: references, derived names, node IDs",
        &[2, 5],
        "FS-FLOW-20",
        "Previews a rename before it starts.",
    ),
    m(
        "flow.next",
        W,
        &[ID],
        STATUS,
        &[1, 2, 3, 4, 5],
        "FS-FLOW-09",
        "Runs one machine step of a flow.",
    )
    .long(),
    m(
        "flow.answer",
        W,
        &[
            ID,
            opt(
                "question",
                Ty::Text,
                "The question; the first waiting when omitted.",
            ),
            req(
                "text",
                Ty::Text,
                "The answer: an option, or the person's words.",
            ),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-12",
        "Answers a question of a flow.",
    )
    .act(),
    m(
        "flow.review",
        W,
        &[ID, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-BRIEF-20",
        "Asks for the review of the brief's open phase.",
    )
    .act(),
    m(
        "flow.ready",
        W,
        &[
            ID,
            req(
                "phase",
                Ty::OneOf(&["functional", "architecture"]),
                "The phase the person closes.",
            ),
            PACKET,
            opt(
                "then",
                Ty::OneOf(&["interview", "propose", "unchanged"]),
                "What follows a functional link.",
            ),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-BRIEF-22",
        "Closes a phase of the brief.",
    )
    .act(),
    m(
        "flow.propose",
        W,
        &[ID, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-BRIEF-30",
        "Asks the engine to propose the rest of a phase.",
    )
    .act(),
    m(
        "flow.accept",
        W,
        &[
            ID,
            PACKET,
            flag("all", "Accepts every proposal not named otherwise."),
            opt("named", Ty::List, "The proposals accepted by name."),
            opt(
                "change",
                Ty::Json,
                "Proposals changed: `[{proposal, text}]`.",
            ),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-BRIEF-31",
        "Accepts proposals of a packet.",
    )
    .act(),
    m(
        "flow.amend",
        W,
        &[
            ID,
            req("text", Ty::Text, "The amendment, in the person's words."),
            opt("about", Ty::List, "The brief entries it is about."),
            opt("packet", Ty::Hash, "The packet the person saw."),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-16",
        "Amends the brief of a flow.",
    )
    .act(),
    m(
        "flow.intent",
        W,
        &[
            ID,
            req("text", Ty::Text, "The intent, in the person's words."),
            flag("neutral", "The change keeps behaviour as it is."),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-18",
        "Gives the intent of a change.",
    )
    .act(),
    m(
        "flow.confirm",
        W,
        &[ID, PACKET, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-18",
        "Confirms the scenarios of an intent.",
    )
    .act(),
    m(
        "flow.acceptScenarios",
        W,
        &[
            ID,
            req("ir", Ty::Text, "The IR file the proposals are for."),
            PACKET,
            opt(
                "accept",
                Ty::List,
                "The proposals accepted; `all` for every one.",
            ),
            opt(
                "equivalent",
                Ty::Json,
                "Survivors declared equivalent: `[{mutant, reason}]`.",
            ),
            opt(
                "change",
                Ty::Text,
                "A change asked for, in the person's words.",
            ),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-24",
        "Accepts proposed scenarios for survivors.",
    )
    .act(),
    m(
        "flow.greenLight",
        W,
        &[ID, PACKET, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-31",
        "Gives the one green light of a flow.",
    )
    .act(),
    m(
        "flow.decide",
        W,
        &[
            ID,
            req(
                "choice",
                Ty::OneOf(&["continue", "park", "close"]),
                "What becomes of the flow.",
            ),
            opt("packet", Ty::Hash, "The packet the person saw."),
            KEY,
        ],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-53",
        "Continues, parks or closes a flow.",
    )
    .act(),
    m(
        "flow.resume",
        W,
        &[ID, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-54",
        "Resumes a parked flow.",
    )
    .act(),
    m(
        "flow.rebase",
        W,
        &[ID, KEY],
        ACTED,
        &[2, 3, 4, 5],
        "FS-FLOW-56",
        "Moves a flow onto the project's new base.",
    )
    .act(),
    // Inbox.
    m(
        "inbox.list",
        R,
        &[],
        "every open question, grouped by subject, with its flow and age",
        &[1],
        "FS-FLOW-68",
        "Lists the questions waiting for people.",
    ),
    m(
        "inbox.notify",
        W,
        &[],
        "what was notified",
        &[1, 4],
        "FS-FLOW-69",
        "Runs the notify command for new and overdue questions.",
    ),
    // Gates.
    m(
        "gate.results",
        R,
        &[
            opt(
                "gate",
                Ty::OneOf(&["G1", "G2", "G3", "G4", "G5"]),
                "One gate; every gate when omitted.",
            ),
            opt(
                "subject",
                Ty::Text,
                "One subject; every subject when omitted.",
            ),
        ],
        "each gate's last result per subject",
        &[1, 2],
        "FS-GATE-05",
        "Reads the gates' results.",
    ),
    m(
        "verdict.read",
        R,
        &[
            req(
                "gate",
                Ty::OneOf(&["G1", "G2", "G3", "G4", "G5"]),
                "The gate.",
            ),
            req("subject", Ty::Text, "The subject."),
        ],
        "the verdict records, newest first",
        &[1, 2],
        "FS-PROTO-37",
        "Reads a gate's verdict records on a subject.",
    ),
    m(
        "gate.run",
        W,
        &[
            req(
                "gate",
                Ty::OneOf(&["G1", "G2", "G3", "G4", "G5"]),
                "The gate.",
            ),
            opt(
                "subject",
                Ty::Text,
                "One subject; every subject when omitted.",
            ),
            TARGET,
            flag("online", "G5: run the `online` layer too."),
        ],
        "the gate's result",
        &[1, 2, 3, 4, 5],
        "FS-GATE-05",
        "Runs a gate.",
    )
    .long(),
    m(
        "gate.approve",
        W,
        &[
            operand(
                "gate",
                Ty::OneOf(&["G1", "G2", "G3", "G4", "G5"]),
                "The gate (G5 only).",
            ),
            operand(
                "subject",
                Ty::Text,
                "The artifact, `<composition>@<target>[:<env>]`.",
            ),
            PACKET,
            KEY,
        ],
        "the release approval recorded",
        &[2, 4, 5],
        "FS-REL-42",
        "Approves a G5 packet.",
    )
    .act(),
    m(
        "finding.decide",
        W,
        &[
            req("flow", Ty::FlowId, "The flow the finding belongs to."),
            operand("finding", Ty::Text, "The finding or question."),
            req("chose", Ty::Text, "The option chosen."),
            opt("reason", Ty::Text, "Why, in the person's words."),
            KEY,
        ],
        "the decision recorded",
        &[2, 3, 4, 5],
        "FS-GATE-14",
        "Decides a finding or a gate's question.",
    )
    .act(),
    // IR.
    m(
        "ir.read",
        R,
        &[
            IR,
            VERSION,
            opt(
                "view",
                Ty::OneOf(&["yaml", "markdown"]),
                "The YAML text (default) or the Markdown view.",
            ),
        ],
        "the file's text or view, its status, version and file version",
        &[1, 2],
        "FS-PROTO-36",
        "Reads an IR file.",
    ),
    m(
        "ir.refs",
        R,
        &[
            operand("ir", Ty::Text, "The IR file."),
            operand("element", Ty::Text, "The element."),
        ],
        "every reference to the element",
        &[1, 2],
        "FS-IR-68",
        "Lists the references to an element.",
    ),
    m(
        "ir.vectors",
        R,
        &[IR, VERSION],
        "the stored test vectors of the file",
        &[1, 2],
        "FS-SEM-38",
        "Reads the test vectors of a feature.",
    ),
    m(
        "ir.views",
        R,
        &[IR, VERSION],
        "the view trees of the file's scenarios",
        &[1, 2],
        "FS-SEM-43",
        "Reads the view trees a feature's scenarios reach.",
    ),
    m(
        "trace.matrix",
        R,
        &[opt(
            "brief",
            Ty::Text,
            "One brief; every brief when omitted.",
        )],
        "the trace matrix: entries, elements, scenarios, units",
        &[1],
        "FS-PROTO-37",
        "Reads the trace matrix.",
    ),
    m(
        "ir.check",
        R,
        &[opt("id", Ty::Text, "One IR file; every file when omitted.")],
        "the diagnostics",
        &[1],
        "FS-IR-83",
        "Checks the IR files.",
    )
    .long(),
    m(
        "ir.replay",
        R,
        &[],
        "the diagnostics of replaying every operation log",
        &[1],
        "FS-IR-76",
        "Replays the IR's operation logs.",
    )
    .long(),
    m(
        "ir.outline",
        R,
        &[IR, VERSION],
        "the file's tree of elements",
        &[1, 2],
        "FS-UML-25",
        "Reads the outline of an IR file.",
    ),
    m(
        "ir.diagrams",
        R,
        &[
            opt(
                "id",
                Ty::Text,
                "One IR file or brief; every subject when omitted.",
            ),
            VERSION,
        ],
        "the diagrams' IDs, kinds, titles and hashes, and the files that do not load",
        &[1, 2],
        "FS-UML-19",
        "Lists the diagrams.",
    ),
    m(
        "ir.diagram",
        R,
        &[
            operand("diagram", Ty::Text, "The diagram's ID."),
            VERSION,
            opt(
                "known",
                Ty::Hash,
                "The hash the client holds; answered `unchanged` when equal.",
            ),
        ],
        "the diagram, or `unchanged`",
        &[1, 2],
        "FS-UML-19",
        "Reads one diagram.",
    ),
    m(
        "ir.diagramText",
        R,
        &[
            operand("diagram", Ty::Text, "The diagram's ID."),
            req(
                "format",
                Ty::OneOf(&["plantuml", "mermaid"]),
                "The text format.",
            ),
            VERSION,
        ],
        "the diagram's text and what the format lost",
        &[1, 2],
        "FS-UML-18",
        "Exports a diagram as PlantUML or Mermaid.",
    ),
    m(
        "ir.storyboard",
        R,
        &[IR, VERSION],
        "the frames and routes of a feature or composition",
        &[1, 2],
        "FS-UML-26",
        "Reads a storyboard.",
    ),
    m(
        "diagram.positions",
        R,
        &[operand("diagram", Ty::Text, "The diagram's ID.")],
        "the positions kept for the diagram, and the orphans",
        &[1, 2],
        "FS-UML-29",
        "Reads the positions a person gave to a diagram's nodes.",
    ),
    m(
        "diagram.layout",
        W,
        &[
            operand("diagram", Ty::Text, "The diagram's ID."),
            req(
                "positions",
                Ty::Json,
                "The positions: `{<node ID>: {x, y}}`; null removes one.",
            ),
        ],
        "the layout file's new version",
        &[2, 4, 5],
        "FS-UML-30",
        "Keeps positions of a diagram's nodes.",
    )
    .with_base(),
    m(
        "vectors.write",
        W,
        &[IR],
        "the vectors written",
        &[1, 2, 4],
        "FS-SEM-41",
        "Writes the test vectors of a feature.",
    ),
    m(
        "walks.write",
        W,
        &[IR],
        "the walks written",
        &[1, 2, 4],
        "FS-SEM-41",
        "Writes the walks of a feature.",
    ),
    // Generation.
    m(
        "generate",
        W,
        &[TARGET],
        "the units written and the gates' results",
        &[1, 2, 4, 5],
        "FS-GEN-20",
        "Generates the code of the targets.",
    )
    .long(),
    m(
        "generate.cold",
        W,
        &[TARGET_REQ],
        "the units written from nothing",
        &[1, 2, 4, 5],
        "FS-GEN-39",
        "Generates a target's code with no cache.",
    )
    .long(),
    m(
        "generate.coldProof",
        W,
        &[
            TARGET_REQ,
            opt("k", Ty::Count, "The runs; 3 when omitted."),
            opt("n", Ty::Count, "The units chosen; 3 when omitted."),
            opt(
                "units",
                Ty::List,
                "The units to prove, instead of a choice.",
            ),
        ],
        "the proof that a cold generation equals the tree",
        &[1, 2, 4, 5],
        "FS-GEN-40",
        "Proves a cold generation reproduces the tree.",
    )
    .long(),
    m(
        "generate.reuse",
        W,
        &[
            TARGET_REQ,
            req(
                "from",
                Ty::Text,
                "The folder of the other project whose generated tree is read.",
            ),
        ],
        "the units taken from the cache",
        &[1, 2, 4, 5],
        "FS-GEN-21",
        "Writes the cached units of a target again.",
    ),
    m(
        "drift.restore",
        W,
        &[
            TARGET,
            opt(
                "path",
                Ty::Path,
                "One file; every drifted file when omitted.",
            ),
        ],
        "the files restored",
        &[1, 2, 4, 5],
        "FS-GEN-17",
        "Restores generated files edited by hand.",
    ),
    m(
        "generate.plan",
        R,
        &[TARGET],
        "the units the next generation would write",
        &[1, 2],
        "FS-GEN-12",
        "Plans a generation.",
    ),
    m(
        "drift",
        R,
        &[TARGET],
        "the generated files that differ from what the engine wrote",
        &[1, 2],
        "FS-GEN-17",
        "Finds generated files edited by hand.",
    ),
    m(
        "hand.list",
        R,
        &[TARGET],
        "the code people keep, with its fates",
        &[1, 2],
        "FS-FLOW-47",
        "Lists the code people keep.",
    ),
    m(
        "file.read",
        R,
        &[PATH],
        "the file's text or base64 bytes, and its version",
        &[1, 2],
        "FS-PROTO-36",
        "Reads a file of the project.",
    ),
    m(
        "file.provenance",
        R,
        &[PATH],
        "the lock entry of a generated file, or `unknown`",
        &[1, 2],
        "FS-PROTO-36",
        "Says where a generated file comes from.",
    ),
    m(
        "file.engine",
        R,
        &[PATH],
        "the bytes the engine would write, or `unknown`",
        &[1, 2],
        "FS-PROTO-36",
        "Reads what the engine would write for a generated file.",
    ),
    m(
        "replay",
        R,
        &[TARGET],
        "the units whose replay differs",
        &[1, 2],
        "FS-GEN-42",
        "Replays generation from the cache.",
    )
    .long(),
    // Packs.
    m(
        "pack.list",
        R,
        &[],
        "the installed packs with their versions",
        &[1],
        "FS-PACK-02",
        "Lists the installed packs.",
    ),
    m(
        "pack.check",
        R,
        &[operand("pack", Ty::Text, "The pack's target or folder.")],
        "the pack's diagnostics",
        &[1, 2],
        "FS-PACK-03",
        "Checks a pack.",
    ),
    m(
        "library.surface",
        R,
        &[operand("app", Ty::Text, "The composition."), TARGET_REQ],
        "the public surface of a library target",
        &[1, 2],
        "FS-REL-32",
        "Reads a library's public surface.",
    ),
    m(
        "pack.install",
        W,
        &[
            TARGET_REQ,
            flag("force", "Replaces an installed copy whole."),
        ],
        "the pack installed",
        &[1, 2, 4, 5],
        "FS-PACK-02",
        "Installs a pack.",
    ),
    // Targets and release.
    m(
        "target.show",
        R,
        &[TARGET, APP, ENV],
        "the targets' settings, secrets by reference only",
        &[1, 2],
        "FS-REL-08",
        "Reads the targets.",
    ),
    m(
        "release.show",
        R,
        &[APP],
        "the release record and its facts",
        &[1, 2],
        "FS-REL-26",
        "Reads the release record.",
    ),
    m(
        "release.packetText",
        R,
        &[APP, PACKET],
        "the exact text of a G5 packet",
        &[1, 2],
        "FS-REL-41",
        "Reads the text of a G5 packet.",
    ),
    m(
        "delivery.show",
        R,
        &[APP],
        "the delivery settings and their checks",
        &[1, 2],
        "FS-REL-31",
        "Reads how an app is delivered.",
    ),
    m(
        "approvers.list",
        R,
        &[],
        "the approvers and their keys",
        &[1],
        "FS-REL-20",
        "Lists the release approvers.",
    ),
    m(
        "target.link",
        W,
        &[
            TARGET_REQ,
            req(
                "set",
                Ty::Json,
                "The values: `[{field, env?, value}]`; never a secret's value.",
            ),
            APP,
            flag(
                "machine",
                "Machine values go to `machine.yaml`, for every project.",
            ),
            KEY,
        ],
        "the target linked",
        &[1, 2, 4, 5],
        "FS-REL-08",
        "Links a target to an app.",
    )
    .act()
    .with_base(),
    m(
        "target.unlink",
        W,
        &[
            TARGET_REQ,
            req(
                "fields",
                Ty::List,
                "The fields removed (`field` or `field@env`).",
            ),
            APP,
            KEY,
        ],
        "the target unlinked",
        &[1, 2, 4, 5],
        "FS-REL-25",
        "Unlinks a target from an app.",
    )
    .act()
    .with_base(),
    m(
        "target.secret",
        W,
        &[
            TARGET_REQ,
            operand("field", Ty::Text, "The secret's field."),
            opt(
                "ref",
                Ty::Text,
                "Where the secret's value is kept, never the value.",
            ),
            flag(
                "prompt",
                "Reads the value from the terminal without echo into the credential store (command line only).",
            ),
        ],
        "the secret reference recorded",
        &[1, 2, 3, 4, 5],
        "FS-REL-12",
        "Records where a target's secret is kept.",
    ),
    m(
        "approvers.simulate",
        W,
        &[],
        "the simulated approvers",
        &[1, 4, 5],
        "FS-REL-22",
        "Sets up simulated approvers in a copy.",
    ),
    m(
        "approvers.trust",
        W,
        &[operand(
            "root",
            Ty::Hash,
            "The SHA-256 of the chain's first version, as shown to the person.",
        )],
        "the root trusted",
        &[1, 2, 4, 5],
        "FS-REL-21",
        "Trusts the root of an approvers chain.",
    ),
    m(
        "target.check",
        W,
        &[
            TARGET,
            APP,
            ENV,
            flag("online", "Run the `online` checks too."),
        ],
        "the target's checks",
        &[1, 2, 4, 5],
        "FS-REL-43",
        "Checks a target's settings and tools.",
    )
    .long(),
    m(
        "run",
        W,
        &[TARGET_REQ, APP],
        "the app's run",
        &[1, 2, 4, 5],
        "FS-REL-45",
        "Builds and runs the app on a target.",
    )
    .long(),
    m(
        "release.cut",
        W,
        &[
            operand("app", Ty::Text, "The composition."),
            opt_operand(
                "version",
                Ty::Text,
                "The release's version; without it the head is shown and nothing is cut.",
            ),
            KEY,
        ],
        "the release cut",
        &[1, 2, 3, 4, 5],
        "FS-REL-26",
        "Cuts a release.",
    )
    .act(),
    m(
        "approvers.sign",
        W,
        &[
            opt(
                "add",
                Ty::Json,
                "People added: `[{id, name, key}]`, `key` the path of a public key file.",
            ),
            opt("remove", Ty::List, "The IDs of the people removed."),
            KEY,
        ],
        "the chain's next version",
        &[1, 2, 4, 5],
        "FS-REL-20",
        "Writes the next version of the approvers chain.",
    )
    .act(),
    // G0.
    m(
        "eval.check",
        R,
        &[],
        "the suite's diagnostics",
        &[1],
        "FS-EVAL-01",
        "Checks the evaluation suite.",
    ),
    m(
        "eval.calibration",
        R,
        &[],
        "the judges' calibration",
        &[1],
        "FS-EVAL-30",
        "Reads the judges' calibration.",
    ),
    m(
        "eval.run",
        W,
        &[
            opt(
                "case",
                Ty::List,
                "Only these cases; every case when omitted.",
            ),
            opt("role", Ty::Text, "Only this role's cases."),
        ],
        "the run's report",
        &[1, 2, 4, 5],
        "FS-EVAL-10",
        "Runs the evaluation suite.",
    )
    .long(),
    m(
        "eval.canary",
        W,
        &[],
        "the canary's report",
        &[1, 4, 5],
        "FS-EVAL-20",
        "Runs the canary cases.",
    )
    .long(),
    m(
        "eval.stability",
        W,
        &[],
        "the stability report",
        &[1, 4, 5],
        "FS-EVAL-25",
        "Measures the stability of the judges.",
    )
    .long(),
    m(
        "eval.accept",
        W,
        &[operand("run", Ty::Text, "The run accepted."), KEY],
        "the acceptance recorded",
        &[2, 4, 5],
        "FS-EVAL-15",
        "Accepts an evaluation run as the new baseline.",
    )
    .act(),
];

/// The method named `name`.
#[must_use]
pub fn method(name: &str) -> Option<&'static Method> {
    METHODS.iter().find(|m| m.name == name)
}

/// One parameter as data, for `rpc.describe` and the reference.
fn param_json(p: &Param) -> Value {
    json!({
        "name": p.name,
        "type": p.ty.name(),
        "required": p.required,
        "default": p.default,
        "operand": p.operand,
        "doc": p.doc,
    })
}

/// One method as data.
#[must_use]
pub fn method_json(method: &Method) -> Value {
    json!({
        "name": method.name,
        "kind": method.kind,
        "long": method.long,
        "act": method.act,
        "base": method.base,
        "params": method.params().iter().map(param_json).collect::<Vec<_>>(),
        "result": method.result,
        "exits": method.exits,
        "command": if method.is_rpc() { Value::Null } else { json!(method.command().join(" ")) },
        "defined": method.defined,
        "summary": method.summary,
    })
}

/// The table as data: what `rpc.describe` returns without its hash.
#[derive(Debug, Serialize)]
pub struct Described {
    /// The protocol version.
    pub protocol: &'static str,
    /// The methods.
    pub methods: Vec<Value>,
    /// The event types and their members.
    pub events: Value,
    /// The error codes and the rules of FS-PROTO-12.
    pub errors: Value,
}

impl Hashed for Described {
    const PURPOSE: &'static str = "protocol-table/1";
}

/// The table as data.
#[must_use]
pub fn described() -> Described {
    Described {
        protocol: crate::PROTOCOL,
        methods: METHODS.iter().map(method_json).collect(),
        events: crate::event::describe(),
        errors: crate::catalogue::describe(),
    }
}

/// The hash of the table (FS-PROTO-20, FS-PROTO-21).
///
/// # Errors
///
/// [`CanonicalError`] when the table has no canonical form.
pub fn table_hash() -> Result<Hash, CanonicalError> {
    hash_of(&described())
}
