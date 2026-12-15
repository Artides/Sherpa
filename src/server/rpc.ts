import { Refused } from "../core/refused.js";
import { signingMode } from "../core/signing.js";
import { Locked, takeLock } from "../core/lock.js";
import { spawn } from "node:child_process";
import { resolve } from "node:path";
import * as api from "../core/api.js";
import * as flow from "../core/flow/flow.js";
import type { ChangeRecord } from "../core/backport/change.js";
import { ChangeStopped } from "../core/backport/loop.js";
import { ChangeBehind } from "../core/change/base.js";
import { ChangeCancelled } from "../core/change/session.js";
import { packetText } from "../core/change/packets.js";
import type { Exec } from "../core/generate/adapter.js";
import { artifactVersion, changedStamps, releaseDeadlines, stampsOf, versionOfFile } from "../core/ide.js";
import { UnknownField } from "../core/targets.js";
import type { Level } from "../core/ir/version.js";
import { RenameRefused } from "../core/ir/rename.js";
import { RunStop } from "../core/model/types.js";
import { Waiting } from "../core/questions.js";
import type { Obj } from "../core/util.js";
import { clockNow } from "../core/clock.js";
import type { Refactor } from "../core/change/refactor.js";

/**
 * The engine over JSON-RPC 2.0 for an IDE (0033, M15: 0120–0126). `docs/protocol.md` is the reference; its method, event and
 * reserved sections are made from the tables of this file (`scripts/protocol.ts`), and a test fails when they disagree.
 */

/** The version of the protocol: a minor version adds methods, events or optional parameters; a major one removes or changes. */
export const PROTOCOL = "1.1.0";

/** One connected client: something that takes messages. */
export interface Peer {
  send(message: Obj): void;
}

export type ParamType = "string" | "boolean" | "integer" | "strings" | "objects" | "object" | "path" | "id";

export interface Param {
  name: string;
  type: ParamType;
  required?: boolean;
  /** The values a string may take. */
  values?: readonly string[];
  doc: string;
}

/** The exit code the CLI gives for a result, and how it is decided. */
export interface Exit {
  doc: string;
  of(result: any, params: Obj, root: string): number;
}

/** What a handler is given besides its parameters: the server and the connection, for the methods of the protocol itself. */
interface CallContext {
  server: RpcServer;
  connection: Connection;
}

type Handler = (params: Obj, session: api.Session, context: CallContext) => unknown | Promise<unknown>;

export interface Method {
  /** One line: what the method does. */
  doc: string;
  /** The command line it does the same as; null for the methods of the protocol itself. */
  cli: string | null;
  params?: Param[];
  /** What the result is. */
  result: string;
  /** Changes nothing and calls no model: answered at once, also while a write runs. */
  reads?: boolean;
  /** Calls models or runs tools: it can be cancelled, and it reports progress. */
  long?: boolean;
  /** Signs with the person's key (`key`, or the key of the person's settings). */
  signs?: boolean;
  /** The artifact whose version an optional `base` names: the call is refused when it changed. */
  base?: (params: Obj) => string | undefined;
  /** What the stage events name as the artifact of the call. */
  artifact?: (params: Obj) => string | undefined;
  exit?: Exit;
  /** The method this one is a deprecated alias of: it answers as that one does, for one version (0171). */
  deprecated?: string;
  run: Handler;
}

class InvalidParams extends Error {}
class Cancelled extends Error {}
class Conflict extends Error {
  constructor(
    readonly artifact: string,
    readonly base: string,
    readonly live: string | null,
  ) {
    super(`${artifact} changed since the version you name: it is ${live ?? "gone"} now, and you gave ${base}. Read it again`);
  }
}

// ---- parameters ----

const str = (name: string, doc: string, required = true): Param => ({ name, type: "string", ...(required ? { required } : {}), doc });
const opt = (name: string, doc: string): Param => str(name, doc, false);
const bool = (name: string, doc: string): Param => ({ name, type: "boolean", doc });
const oneOfParam = (name: string, values: readonly string[], doc: string, required = true): Param => ({ name, type: "string", values, ...(required ? { required } : {}), doc });
const strings = (name: string, doc: string, required = false): Param => ({ name, type: "strings", ...(required ? { required } : {}), doc });
const pathParam = (name: string, doc: string, required = true): Param => ({ name, type: "path", ...(required ? { required } : {}), doc });
const FATE: Param = oneOfParam("fate", ["absorbed", "discarded", "platform-only"], "What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash", false);
const choiceOf = (p: Obj) => ({ ...(optional(p, "fate") ? { fate: optional(p, "fate") as "absorbed" | "discarded" | "platform-only" } : {}), ...some(optional(p, "reason"), "reason"), ...(p["confirm"] === true ? { confirm: true } : {}) });
/** A refactor a person proposes (S1-18): the engine makes it as the flow's IR step, with no model call. */
const REFACTOR: Param = { name: "refactor", type: "object", doc: "spec on one frozen IR: a refactor the engine makes with no model call (S1-18), `{kind: rename, element, to, derived?: [{element, to}]}`: `derived` names the derived names ticked from `flow.preview`" };

/** The `refactor` parameter, checked. */
function refactorOf(value: unknown): Refactor {
  const r = value as Obj | null;
  const pair = (x: unknown): x is { element: string; to: string } => typeof x === "object" && x !== null && typeof (x as Obj)["element"] === "string" && typeof (x as Obj)["to"] === "string";
  if (!r || typeof r !== "object" || r["kind"] !== "rename" || !pair(r)) throw new InvalidParams("refactor is {kind: rename, element, to, derived?: [{element, to}]}");
  const derived = (value as Obj)["derived"];
  if (derived !== undefined && (!Array.isArray(derived) || !derived.every(pair))) throw new InvalidParams("refactor.derived is a list of {element, to}");
  return { kind: "rename", element: r.element, to: r.to, ...(Array.isArray(derived) && derived.length > 0 ? { derived: derived as { element: string; to: string }[] } : {}) };
}

const KEY: Param = { name: "key", type: "string", doc: "Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used" };
const TARGET_G3: Param = opt("target", "The target, for G3: the artifact is then `<IR>@<target>`");

const text = (params: Obj, name: string): string => params[name] as string;
const optional = (params: Obj, name: string): string | undefined => params[name] as string | undefined;
/** G3 runs on an IR and a target: `artifact` may carry both as `<ir>@<target>`, or the target comes beside it. */
const artifactOf = (params: Obj): string => {
  const artifact = text(params, "artifact");
  const target = optional(params, "target");
  return target && !artifact.includes("@") ? `${artifact}@${target}` : artifact;
};
const some = <T>(value: T | undefined, name: string): Record<string, T> => (value === undefined ? {} : { [name]: value });

// ---- exit codes, as the CLI gives them ----

const GATE_EXIT: Record<string, number> = { pass: 0, fail: 1, "needs-human": 3 };
const exits = {
  gate: { doc: "0 pass, 1 fail, 3 needs a person", of: (r: any) => GATE_EXIT[r?.status ?? r?.result?.status] ?? 1 } as Exit,
  ok: { doc: "0 when `ok`, else 1", of: (r: any) => (r?.ok ? 0 : 1) } as Exit,
  failed: { doc: "1 when a notification failed, else 0", of: (r: any) => ((r?.failed?.length ?? 0) > 0 ? 1 : 0) } as Exit,
  change: { doc: "3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0", of: (r: any) => changeExit(r as ChangeRecord) } as Exit,
  latestChange: { doc: "as the change's record after the step: 3 waits for a person, 1 disagrees, else 0", of: (_r: any, p: Obj, root: string) => changeExit(api.changeShow(root, text(p, "id"))[0]!) } as Exit,
  pass: { doc: "0 when `status` is pass, else 1", of: (r: any) => (r?.status === "pass" || r?.canary?.status === "pass" ? 0 : 1) } as Exit,
};

/** A change waits for a person on an exception packet or an open divergence; a build that disagrees with nothing to ask fails. */
function changeExit(change: ChangeRecord): number {
  const open = change.questions.some((q) => q.by === "divergence" && !q.answer);
  if (change.status === "exception" || change.status === "diverged" || change.status === "behind") return 3;
  if (change.status === "disagree") return open ? 3 : 1;
  return 0;
}

// ---- the methods ----

const GATES = ["G1", "G2", "G3", "G4", "G5"] as const;
const gateParams = (approvable = false): Param[] => [oneOfParam("gate", approvable ? ["G1", "G2", "G3", "G5"] : GATES, "The gate"), str("artifact", "The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5"), TARGET_G3];
const ENV = oneOfParam("env", ["debug", "release"], "The environment; release when absent", false);
const APP = opt("app", "The composition; the only one when absent");

/** The methods of the protocol itself: no command does them, because a command has no connection. */
const PROTOCOL_METHODS: Record<string, Method> = {
  "rpc.hello": {
    doc: "The first call of every connection: says the protocol the client speaks, and is told the server's",
    cli: null,
    reads: true,
    params: [str("protocol", 'The version the client speaks, "1.0" or "1.0.0": its major must be the server\'s, its minor at most the server\'s'), { name: "client", type: "object", doc: "Who the client is: `{name, version}`, for the log" }, strings("events", "The event types this connection wants; absent: every one")],
    result: "`{protocol, engine, root, methods, events, reserved, capabilities}`",
    run: (p, _s, { server, connection }) => server.hello(connection, p),
  },
  "rpc.methods": { doc: "The names of the methods and the event types", cli: null, reads: true, result: "`{methods, events}`", run: () => ({ methods: methodNames(), events: [...EVENT_TYPES] }) },
  "rpc.describe": { doc: "The method table as data: each method with its parameters, result, flags and exit codes; the events; the reserved names", cli: null, reads: true, result: "`{protocol, methods, events, reserved}`", run: () => describe() },
  "rpc.cancel": {
    doc: "Cancels a call: one still in the queue never starts; one that runs stops at its next model call or tool, as a pause",
    cli: null,
    reads: true,
    params: [{ name: "id", type: "id", doc: "The request ID of a call this connection made: a string or a number" }, opt("call", "The server's ID of a call, as every event names it")],
    result: "`{call, state}`: `queued` or `running` when it was cancelled, `done` when it had already ended",
    run: (p, _s, { server, connection }) => server.cancel(connection, p),
  },
};

export const METHODS: Record<string, Method> = {
  ...PROTOCOL_METHODS,
  status: { doc: "Where the project stands: briefs, IRs, targets, G4 and model cost", cli: "status", reads: true, result: "`{problems, unapproved?, briefs, irs, targets, g4, models}`; `unapproved` lists frozen versions whose approval has no record (S1-08); `g1`, `g2` and each target's `g3` name only approvals the gates count, and `recorded` (`g3Recorded` by IR) names a record of the same content that does not count", run: (_p, s) => api.status(s.root) },
  "workspace.state": {
    doc: "Everything an IDE's tree views show: briefs, IRs with the versions of their files, the last run of each gate, findings, approvals, changes, the inbox and code people write",
    cli: "workspace",
    reads: true,
    result: "`{root, version, briefs, irs, gates, findings, approvals, changes, inbox, hand, targets, g4, models}`; `version` changes when a file the server watches changes; each of `approvals` says whether it `counts` as the gates count it",
    run: (_p, s) => api.workspaceState(s.root, s.now?.() ?? clockNow()),
  },
  "file.read": {
    doc: "A file of the project, for an IDE that shows it: an IR, a view, a report, generated code; not in .git or the cache, at most 4 MiB",
    cli: "file read <path>",
    reads: true,
    params: [str("path", "The file, relative to the project's root (or absolute, under it)")],
    result: "`{path, version, size, encoding, text}`; `encoding` is base64 for a file that is not text",
    run: (p, s) => api.fileRead(s.root, text(p, "path")),
  },
  metrics: { doc: "What the pipeline cost and where it stands", cli: "metrics [--run <run>]", reads: true, params: [opt("run", "Only this run")], result: "The metrics, as `sherpa metrics --json` prints them", run: (p, s) => api.metrics(s.root, optional(p, "run")) },
  "interview.run": {
    doc: "Interviews the developer and writes the brief. With the answers so far, it returns the next question; there is no terminal on the server",
    cli: "interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]",
    long: true,
    base: (p) => optional(p, "brief"),
    artifact: (p) => optional(p, "brief"),
    params: [str("brief", "The brief's ID"), pathParam("fixture", "A file of recorded answers", false), opt("request", "What the developer asks for, at the start"), strings("answers", "The answers so far, in order")],
    result: "`{question}` when the interview goes on, or `{brief, diagnostics}` when the brief is written",
    exit: { doc: "3 a question waits, 1 the brief has findings, else 0", of: (r: any) => (r?.question ? 3 : (r?.diagnostics?.length ?? 0) > 0 ? 1 : 0) },
    run: (p, s) => {
      const fixture = optional(p, "fixture");
      const input: api.InterviewInput = fixture ? api.interviewFixture(fixture) : { ...some(optional(p, "request"), "request"), ...(Array.isArray(p["answers"]) ? { answers: p["answers"] as string[] } : {}) };
      return api.interviewRun(s, text(p, "brief"), input);
    },
  },
  "policy.show": { doc: "The policy's verdict at each freeze, in shadow: P1–P8 with their evidence", cli: "policy show <IR> [--version <v>]", reads: true, params: [str("ir", "The IR"), opt("version", "Only this version")], result: "A list of verdicts", run: (p, s) => api.policyShow(s.root, text(p, "ir"), optional(p, "version")) },
  "policy.showG3": { doc: "The policy's verdict on the code of an IR at G3, in shadow, per target", cli: "policy show <IR> --gate G3 [--target <target>]", reads: true, params: [str("ir", "The IR"), opt("target", "Only this target")], result: "A list of verdicts", run: (p, s) => api.policyShowG3(s.root, text(p, "ir"), optional(p, "target")) },
  "scenario.propose": { doc: "The scenario writer adds scenarios to a draft feature, from the intent", cli: "scenario propose <IR> [--intent <text>]", long: true, base: (p) => optional(p, "ir"), artifact: (p) => optional(p, "ir"), params: [str("ir", "The draft feature"), opt("intent", "What the scenarios are for")], result: "`{added, runs, refused}`", run: (p, s) => api.scenarioPropose(s, text(p, "ir"), optional(p, "intent")) },
  // ---- the two flows (0170, 0171): one contiguous block. `change.*` are the deprecated aliases of these, made below. ----
  "flow.preview": {
    doc: "What a refactor would do (S1-18), made in a copy: the versions it opens, every value it changes, the prose that names it, and the derived names to tick; writes nothing",
    cli: "flow preview --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]",
    reads: true,
    params: [str("ir", "The frozen IR"), { ...REFACTOR, required: true }],
    result: "`{ir, versions: [{ir, from, to}], changed: [{file, path, before, after}], prose, derived: [{element, to}]}`; refused with `data.rule`: rename/frozen-dependent, rename/collision, rename/ambiguous, rename/not-element, rename/name, rename/breaks, rename/not-derived, rename/draft",
    run: (p, s) => api.flowPreview(s.root, text(p, "ir"), refactorOf(p["refactor"]), s.now?.() ?? clockNow()),
  },
  "flow.start": {
    doc: "Starts a flow (0170): A from the specification (create: a new app from an interview or drafts; spec: an intent on a frozen feature, a refactor the engine makes (S1-18), drafts the engine wrote, or a new feature by an incremental interview), B from a diff of one target's code",
    cli: "flow create <brief> --request <text> · flow create --irs <a,b> · flow spec <intent> --ir <IR> [--key <file>] · flow spec --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...] · flow spec <request> --brief <brief> · flow code <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]",
    signs: true,
    artifact: (p) => optional(p, "ir") ?? optional(p, "brief") ?? optional(p, "target"),
    params: [
      oneOfParam("mode", ["create", "spec", "code"], "create, spec, or code (the default, flow B)", false),
      opt("brief", "create: the brief the interview writes; spec with no IR: the brief an incremental interview adds to"),
      opt("request", "create, or spec with a brief: what the developer asks for, the interview's first turn"),
      strings("irs", "create from drafts, or spec on several drafts: the IR files, by ID"),
      opt("target", "code: the target whose code was edited"),
      opt("diff", "code: the diff, as text"),
      pathParam("diffFile", "code: the diff, as a file", false),
      opt("ir", "spec: the frozen feature an intent changes, the frozen IR a refactor changes, or a draft the engine wrote; code: the IR it backports into, when the lock cannot say"),
      REFACTOR,
      opt("intent", "spec on a frozen feature: the intent, recorded and signed at once; code: the one line the Change comes with"),
      bool("blind", "The blind arm of E1"),
      bool("branch", "Makes the branch change/<CH-n> and works on it"),
      pathParam("worktree", "Makes a git worktree there on change/<CH-n>; the flow lives in it, so its later steps go to a server on that folder", false),
      opt("id", "The flow's ID; the next CH-n when absent"),
      KEY,
    ],
    result: "The flow's record (the Change underneath)",
    exit: exits.change,
    run: (p, s) => {
      const mode = (optional(p, "mode") ?? "code") as "create" | "spec" | "code";
      if (mode === "code" && !optional(p, "diff") && !optional(p, "diffFile")) throw new InvalidParams("flow B starts with diff (its text) or diffFile");
      if (mode === "code" && !optional(p, "target")) throw new InvalidParams("flow B names the target whose code was edited");
      if (mode === "spec" && !optional(p, "ir") && !p["irs"] && !optional(p, "brief")) throw new InvalidParams("flow A on an existing app names the feature (ir), the drafts (irs), or the brief an incremental interview adds to (brief)");
      if (mode === "create" && !optional(p, "brief") && !p["irs"] && !optional(p, "request")) throw new InvalidParams("a creation names its brief (with request), or the drafts it freezes (irs)");
      return flow.flowStart(s.root, {
        mode,
        ...some(optional(p, "brief"), "brief"),
        ...some(optional(p, "request"), "request"),
        ...some(p["irs"] as string[] | undefined, "irs"),
        ...some(optional(p, "target"), "target"),
        ...some(optional(p, "diff"), "diff"),
        ...some(optional(p, "diffFile"), "diffFile"),
        ...some(optional(p, "ir"), "ir"),
        ...(p["refactor"] !== undefined ? { refactor: refactorOf(p["refactor"]) } : {}),
        ...some(optional(p, "intent"), "intent"),
        ...some(optional(p, "worktree"), "worktree"),
        ...some(optional(p, "id"), "id"),
        ...some(optional(p, "key"), "key"),
        ...(p["blind"] === true ? { blind: true } : {}),
        ...(p["branch"] === true ? { branch: true } : {}),
      }, s.now?.() ?? clockNow());
    },
  },
  "flow.status": {
    doc: "Where a flow stands: its phase on the shared spine, its step, who must act and on what (`waiting`, with `questions?`), its one next machine step, and the record underneath",
    cli: "flow status <CH-n>",
    reads: true,
    params: [str("id", "The flow, CH-n")],
    result: "`{id, mode, flow, entry, phase, step, waiting: {who, what, act, subject?, approve?, packet?, questions?, why?} | null, next, change, behind?, count}`; `change` is the record, as `change.status` gave it",
    exit: { doc: "3 when a person must act or the flow is behind its base, 1 when it disagrees, else 0", of: (r: any) => (r?.behind || (r?.waiting && r.phase !== "done") ? 3 : changeExit(r?.change as ChangeRecord)) },
    run: (p, s) => flow.flowStatus(s.root, text(p, "id"), s.now?.() ?? clockNow()),
  },
  "flow.next": {
    doc: "Runs the one next machine step of a flow (the interviewer, G1's packet, the IR writer, the scenario writer, the reviser, Verify, the diff reader, the checks, the Result packet, G4) and says who must act after it; runs nothing while a person must act",
    cli: "flow next <CH-n>",
    long: true,
    base: (p) => optional(p, "id"),
    artifact: (p) => optional(p, "id"),
    params: [str("id", "The flow"), FATE, opt("reason", "A platform-only outcome's reason: neutral or platform-quirk"), bool("confirm", "When the flow waits because your edit changed since it started: the files as they are now are the edit, and the step runs")],
    result: "`{ran, result?, status}`: the step run (null when a person must act first), what it gave, and the flow's status after it",
    exit: { doc: "3 when a person must act after the step, else as the flow's record", of: (r: any) => (r?.status?.waiting && r.status.phase !== "done" ? 3 : changeExit(r?.status?.change as ChangeRecord)) },
    run: (p, s) => flow.flowNext(s, text(p, "id"), choiceOf(p)),
  },
  "flow.answer": {
    doc: "Answers what the flow asks: the interviewer's question, or a question of the diff reader",
    cli: "flow answer <CH-n> <answer> [--question <Q>]",
    base: (p) => optional(p, "id"),
    artifact: (p) => optional(p, "id"),
    params: [str("id", "The flow"), str("answer", "The answer, in the person's words, a number of an option, or default"), opt("question", "The question's ID (T-n of the interview; Q1, Q2, … of the diff reader and of a divergence); needed when several are open")],
    result: "The flow's status after the answer",
    run: (p, s) => {
      const c = api.changeShow(s.root, text(p, "id"))[0]!;
      // A 1.0 client answers the diff reader with change.answer: the question, then the answer, and gets the question back.
      if ((c.mode ?? "code") === "code" && optional(p, "question")) return api.changeAnswer(s.root, text(p, "id"), text(p, "question"), text(p, "answer"), s.now?.() ?? clockNow());
      return flow.flowAnswer(s.root, text(p, "id"), text(p, "answer"), optional(p, "question"), s.now?.() ?? clockNow());
    },
  },
  "flow.approve": {
    doc: "Signs what the flow waits for: the brief at G1, the Behavior packet, or the Result (one signature: the freezes, the code of both targets and every G3 approval); the packet is the one the person was shown",
    cli: "flow approve <CH-n> <hash> [--fate absorbed|discarded|platform-only] [--reason <text>] [--key <file>]",
    long: true,
    signs: true,
    base: (p) => optional(p, "id"),
    artifact: (p) => optional(p, "id"),
    params: [str("id", "The flow"), str("packet", "The hash of the packet shown, as `flow.status` gave it in `waiting.packet`"), FATE, opt("reason", "A platform-only outcome's reason"), KEY],
    result: "The flow's status after the signature",
    exit: { doc: "3 when a person must act after it, else 0", of: (r: any) => (r?.waiting && r.phase !== "done" ? 3 : 0) },
    run: (p, s) => flow.flowApprove(s, text(p, "id"), text(p, "packet"), { ...choiceOf(p), ...some(optional(p, "key"), "key") }),
  },
  "flow.open": {
    doc: "Opens a change from a diff of a target's code",
    cli: "flow open <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]",
    artifact: (p) => optional(p, "target"),
    params: [str("target", "The target whose code was edited"), opt("diff", "The diff, as text"), pathParam("diffFile", "The diff, as a file", false), opt("intent", "The one line the change comes with"), bool("blind", "The blind arm of E1: the reader gets the IR and the intent only"), opt("ir", "The IR it backports into, when the lock cannot say")],
    result: "The change's record",
    exit: exits.change,
    run: (p, s) => {
      const diff = optional(p, "diff");
      const diffFile = optional(p, "diffFile");
      if (!diff && !diffFile) throw new InvalidParams("a change is opened with diff (its text) or diffFile");
      return api.changeOpen(s.root, { target: text(p, "target"), ...(diff ? { diff } : { diffFile: diffFile! }), ...some(optional(p, "intent"), "given"), ...(p["blind"] === true ? { blind: true } : {}), ...some(optional(p, "ir"), "ir") });
    },
  },
  "flow.read": { doc: "The diff reader reads the change and asks", cli: "flow read <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change, CH-n")], result: "`{kept, refused}`: the questions kept, and why others were dropped", exit: exits.latestChange, run: (p, s) => api.changeRead(s, text(p, "id")) },
  "flow.intent": { doc: "The person's intent, in their own words, signed", cli: "flow intent <CH-n> <text> [--neutral] [--key <file>]", signs: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change"), str("text", "The intent"), bool("neutral", "The person means no change of behavior"), KEY], result: "The change's record", exit: exits.change, run: (p, s) => api.changeIntent(s.root, text(p, "id"), text(p, "text"), { ...(p["neutral"] === true ? { neutral: true } : {}), ...some(optional(p, "key"), "key") }) },
  "flow.scenarios": { doc: "The scenario writer proposes the change's scenarios; those that discriminate nothing are left out", cli: "flow scenarios <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change")], result: "`{added, dropped, refused, status}`", exit: exits.latestChange, run: (p, s) => api.changeScenarios(s, text(p, "id")) },
  "flow.packet": { doc: "The Behavior packet of a change, in words, and its hash", cli: "flow packet <CH-n>", reads: true, params: [str("id", "The change")], result: "`{text, hash, problems}`", exit: { doc: "1 when the packet is not in words, else 0", of: (r: any) => ((r?.problems?.length ?? 0) > 0 ? 1 : 0) }, run: (p, s) => api.changeBehaviorPacket(s.root, text(p, "id")) },
  "flow.packetText": { doc: "A packet a flow staged (G1, Behavior, Result), as the person was shown it: its text and its object, kept by hash with the flow (S1-12); after a restart too", cli: "flow packet-text <CH-n> <hash>", reads: true, params: [str("id", "The flow"), str("hash", "The packet's hash, as `waiting.packet` gave it")], result: "`{id, hash, text, object}`", run: (p, s) => packetText(s.root, text(p, "id"), text(p, "hash")) },
  "flow.behavior": { doc: "Signs the Behavior packet the person was shown; its new scenarios are locked", cli: "flow behavior <CH-n> <hash> [--key <file>]", signs: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change"), str("packet", "The hash of the packet shown"), KEY], result: "The round, with its Behavior signature", run: (p, s) => api.changeBehavior(s.root, text(p, "id"), text(p, "packet"), optional(p, "key")) },
  "flow.revise": { doc: "The reviser revises the draft for the change", cli: "flow revise <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change")], result: "`{answers, questions, refused, applied, ok}`", exit: { doc: "1 when the revision failed, else as the change's record", of: (r: any, p: Obj, root: string) => (r?.ok ? exits.latestChange.of(r, p, root) : 1) }, run: (p, s) => api.changeRevise(s, text(p, "id")) },
  "flow.check": { doc: "The three checks on the code: C2, C3 and the walks", cli: "flow check <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change")], result: "The change's record", exit: exits.change, run: (p, s) => api.changeCheck(s, text(p, "id")) },
  "flow.resolve": { doc: "Answers a divergence: the code is right, the intent is, or the platform", cli: "flow resolve <CH-n> <Q> code|intent|platform", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change"), str("question", "The divergence's question"), oneOfParam("answer", ["code", "intent", "platform"], "Which is right")], result: "The change's record", exit: exits.change, run: (p, s) => api.changeResolve(s.root, text(p, "id"), text(p, "question"), text(p, "answer") as "code" | "intent" | "platform") },
  "flow.resume": { doc: "Resumes a parked flow: it waits again for the decision it was parked at, with its drafts and files (`flow.next` does it too)", cli: "flow resume <CH-n>", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The flow")], result: "The flow's status", run: (p, s) => flow.flowResume(s.root, text(p, "id"), s.now?.()) },
  "flow.decide": { doc: "A person decides a change's exception packet: `freeze` makes it neutral with no draft, sends a spec flow's draft through Verify again, and makes a code flow's draft ready; `close` takes the flow's drafts back to their last frozen version and closes it; `park` keeps its drafts and files, held, until `flow.resume` (status `parked`)", cli: "flow decide <CH-n> freeze|close|park [--key <file>]", signs: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The change"), oneOfParam("choice", ["freeze", "close", "park"], "The decision"), KEY], result: "The change's record", run: (p, s) => api.changeDecide(s.root, text(p, "id"), text(p, "choice") as "freeze" | "close" | "park", optional(p, "key")) },
  "flow.show": { doc: "A change's record, or every change's", cli: "flow show [<CH-n>]", reads: true, params: [opt("id", "The change; absent: every one")], result: "A list of change records", run: (p, s) => api.changeShow(s.root, optional(p, "id")) },
  "flow.verify": { doc: "Verify: the deterministic checks on the draft block, the judges' findings advise (0113); in Spec mode a pass makes the Change ready", cli: "flow verify <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The Change")], result: "`{at, hash, ok, blocking, advisory, machineMs}`", exit: exits.ok, run: (p, s) => api.changeVerify(s, text(p, "id")) },
  "flow.resultPacket": { doc: "The Result packet: everything the Change does after its loop, staged in a copy and told in words, and its hash (0111)", cli: "flow result-packet <CH-n> [--fate absorbed|discarded|platform-only] [--reason <text>]", long: true, artifact: (p) => optional(p, "id"), params: [str("id", "The Change"), FATE, opt("reason", "A platform-only outcome's reason: neutral or platform-quirk")], result: "`{text, hash, result, problems}`", exit: { doc: "1 when the packet is not in words, else 0", of: (r: any) => ((r?.problems?.length ?? 0) > 0 ? 1 : 0) }, run: (p, s) => api.changeResultPacket(s, text(p, "id"), choiceOf(p)) },
  "flow.result": { doc: "The Result decision: one signature over the packet's hash, then the freeze, the code and every G3 approval it named", cli: "flow result <CH-n> <hash> [--fate absorbed|discarded|platform-only] [--reason <text>] [--key <file>]", long: true, signs: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The Change"), str("packet", "The hash of the Result packet shown"), FATE, opt("reason", "A platform-only outcome's reason"), KEY], result: "The Change's record", exit: exits.change, run: (p, s) => api.changeResult(s, text(p, "id"), text(p, "packet"), { ...choiceOf(p), ...some(optional(p, "key"), "key") }) },
  "flow.ready": { doc: "G4 on every composition that holds the IR, every decision holds, the base did not move: the Change is done; refused otherwise", cli: "flow ready <CH-n>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The Change")], result: "`{change, g4, count}`", exit: { doc: "0 when the Change is done, else as its record", of: (r: any) => changeExit(r?.change as ChangeRecord) }, run: (p, s) => api.changeReady(s, text(p, "id")) },
  "flow.rebase": { doc: "Takes the new base of a Change that is behind and sends it back to the first decision it lost", cli: "flow rebase <CH-n>", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The Change")], result: "The Change's record", exit: exits.change, run: (p, s) => api.changeRebase(s.root, text(p, "id")) },
  "flow.count": { doc: "The decisions and interactions of a Change, with human minutes (an upper estimate)", cli: "flow count <CH-n>", reads: true, params: [str("id", "The Change")], result: "`{decisions, interactions, humanMinutes, items}`", run: (p, s) => api.changeCount(s.root, text(p, "id")) },
  "flow.cost": { doc: "The three numbers of a Change: dollars, machine minutes and people", cli: "flow cost <CH-n>", reads: true, params: [str("id", "The Change")], result: "`{change, costUsd, machineMinutes, people}`", run: (p, s) => api.changeCost(s.root, text(p, "id")) },
  "e1.table": { doc: "E1's table per change, written to .sherpa/reports/e1.*", cli: "e1 table", result: "`{rows, report, table}`", run: (_p, s) => api.e1Table(s.root) },
  "expect.transcribe": { doc: "The scenario writer turns an expectation held aside into scenarios", cli: "expect transcribe <IR> <file>", long: true, artifact: (p) => optional(p, "ir"), params: [str("ir", "The frozen IR"), str("text", "The expectation, as text")], result: "`{scenarios, refused}`", run: (p, s) => api.expectTranscribe(s, text(p, "ir"), text(p, "text")) },
  "expect.check": { doc: "Runs transcribed scenarios on the frozen IR in the interpreter", cli: "expect check <IR> <file>", reads: true, params: [str("ir", "The frozen IR"), { name: "scenarios", type: "objects", required: true, doc: "The scenarios to run" }], result: "`{ir, version, results}`", exit: { doc: "0 when every scenario passes, else 1", of: (r: any) => ((r?.results ?? []).every((x: any) => x.ok) ? 0 : 1) }, run: (p, s) => api.expectCheck(s.root, text(p, "ir"), p["scenarios"] as Obj[]) },
  "inbox.list": { doc: "What waits for each person, with due dates", cli: "inbox list", reads: true, result: "`{entries, questions}`", run: (_p, s) => api.inboxList(s.root, s.now?.() ?? clockNow()) },
  "inbox.notify": { doc: "Runs notify.command of the person's settings for what was born, due or parked", cli: "inbox notify", result: "`{command, events, failed}`", exit: exits.failed, run: (_p, s) => api.inboxNotify(s.root) },
  "inbox.reopen": { doc: "Lets a parked question wait again, signed", cli: "inbox reopen <brief|IR> <id> [--key <file>]", signs: true, params: [str("subject", "The brief or IR"), str("question", "The question"), KEY], result: "`{decision, due}`", run: (p, s) => api.inboxReopen(s.root, text(p, "subject"), text(p, "question"), optional(p, "key")) },
  "question.close": {
    doc: "Closes an open question of a brief (Q-n) or one the reviser asked about an IR, signed; its default without an answer",
    cli: "question close <brief|IR> <id> [--answer <text>] [--convention <text>] [--key <file>]",
    signs: true,
    base: (p) => optional(p, "brief"),
    params: [str("brief", "The brief or the IR the question is of"), str("question", "The question"), opt("answer", "The answer; absent: its default"), opt("convention", "The answer also becomes a convention of the team"), KEY],
    result: "`{decision, convention?}`",
    run: (p, s) => api.questionClose(s.root, text(p, "brief"), text(p, "question"), { ...some(optional(p, "answer"), "answer"), ...some(optional(p, "convention"), "convention"), ...some(optional(p, "key"), "key") }),
  },
  "decision.add": {
    doc: "Appends a signed decision to a decision log",
    cli: "decision add <log> <text> [--supersedes <D-n>] [--side spec|code] [--touches <a,b>] [--key <file>]",
    signs: true,
    params: [str("log", "The decision log"), str("decision", "The decision"), opt("supersedes", "The decision it supersedes"), strings("rejected", "The options rejected"), oneOfParam("side", ["spec", "code"], "Which side it decides", false), strings("touches", "What it touches"), opt("change", "The change it belongs to"), KEY],
    result: "`{id}`",
    run: (p, s) =>
      api.decisionAdd(s.root, text(p, "log"), text(p, "decision"), {
        ...some(optional(p, "supersedes"), "supersedes"),
        ...(Array.isArray(p["rejected"]) ? { rejected: p["rejected"] as string[] } : {}),
        ...(optional(p, "side") ? { side: optional(p, "side") as "spec" | "code" } : {}),
        ...(Array.isArray(p["touches"]) ? { touches: p["touches"] as string[] } : {}),
        ...some(optional(p, "change"), "change"),
        ...some(optional(p, "key"), "key"),
      }),
  },
  "ir.write": { doc: "Generates the IR files from an approved brief", cli: "ir write <brief>", long: true, artifact: (p) => optional(p, "brief"), params: [str("brief", "The approved brief")], result: "`{ok, attempts, files, diagnostics}`", exit: exits.ok, run: (p, s) => api.irWrite(s, text(p, "brief")) },
  "ir.check": { doc: "The deterministic checks of G2, on every file", cli: "ir check", reads: true, result: "`{ok, files, diagnostics}`", exit: exits.ok, run: (_p, s) => api.irCheck(s.root) },
  "ir.link": { doc: "Writes interface snapshots and asset hashes", cli: "ir link", result: "`{changed}`", run: (_p, s) => api.irLink(s.root) },
  "ir.view": { doc: "Writes the Markdown views", cli: "ir view", result: "`{ok, written, problems}`", exit: exits.ok, run: (_p, s) => api.irView(s.root) },
  "ir.graph": { doc: "The projections, as Mermaid", cli: "ir graph [<IR>]", reads: true, params: [opt("id", "One IR; absent: every one and their dependencies")], result: "`{ok, graphs, problems}`", exit: exits.ok, run: (p, s) => api.irGraph(s.root, optional(p, "id")) },
  "ir.vectors": { doc: "The test vectors the core computes", cli: "ir vectors <IR>", reads: true, params: [str("id", "The IR")], result: "The vectors", run: (p, s) => api.irVectors(s.root, text(p, "id")) },
  "ir.views": { doc: "The accessibility tree the view tests of a feature must read after each step", cli: "ir views <IR>", reads: true, params: [str("id", "The feature")], result: "`{ir, scenarios}`", run: (p, s) => api.viewVectorsOf(s.root, text(p, "id")) },
  "ir.read": {
    doc: "One IR file as an editor opens it: its YAML or its Markdown view, with the version of the file",
    cli: "ir read <IR> [--view yaml|markdown]",
    reads: true,
    params: [str("id", "The IR"), oneOfParam("view", ["yaml", "markdown"], "Which text; yaml when absent", false)],
    result: "`{id, kind, version, status, path, fileVersion, view, shown, text, frozenVersions}`",
    run: (p, s) => api.irRead(s.root, text(p, "id"), (optional(p, "view") ?? "yaml") as "yaml" | "markdown"),
  },
  "ir.refs": { doc: "Where an element of an IR is named: its declaration, its references, the files that require it, the prose", cli: "ir refs <IR> <element>", reads: true, params: [str("id", "The IR"), str("element", "The element's ID")], result: "`{ir, element, declaration, references}`; each reference has `file`, `path`, `line`, `kind` and `frozen`", run: (p, s) => api.irRefs(s.root, text(p, "id"), text(p, "element")) },
  "ir.freeze": { doc: "Runs G2 and freezes", cli: "ir freeze <IR>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The IR")], result: "`{result, frozen}`: the gate's result, and what was frozen", exit: exits.gate, run: (p, s) => api.irFreeze(s, text(p, "id")) },
  "ir.revise": { doc: "The reviser answers the open findings of G2", cli: "ir revise <IR>", long: true, base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The draft")], result: "`{ok, answers, questions, refused, applied, diagnostics}`", exit: exits.ok, run: (p, s) => api.irRevise(s, text(p, "id")) },
  "ir.replay": { doc: "Applies the recorded operations of the drafts again, with no model, and compares the bytes", cli: "ir replay [<IR>]", reads: true, params: [opt("id", "One IR")], result: "`{ok, files}`", exit: exits.ok, run: (p, s) => api.irReplay(s.root, optional(p, "id")) },
  "ir.bump": { doc: "Opens a new version of a frozen IR", cli: "ir bump <IR> <patch|minor|major>", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The frozen IR"), oneOfParam("level", ["patch", "minor", "major"], "The level")], result: "`{version, impact, report}`", run: (p, s) => api.irBump(s.root, text(p, "id"), text(p, "level") as Level) },
  "gate.run": { doc: "Runs a gate", cli: "gate run <G1|G2|G3|G4|G5> <artifact> [--target <target>]", long: true, base: artifactOf, artifact: artifactOf, params: gateParams(), result: "The gate's result: `{gate, artifact, status, layers, packet?, approval?}`", exit: exits.gate, run: (p, s) => api.gateRun(s, text(p, "gate"), artifactOf(p)) },
  "gate.approve": {
    doc: "Approves the packet a person was shown, signed with their SSH key",
    cli: "gate approve <G1|G2|G3|G5> <artifact> [--target <target>] --packet <hash> [--key <file>]",
    long: true,
    signs: true,
    base: artifactOf,
    artifact: artifactOf,
    params: [...gateParams(true), str("packet", "The hash of the packet shown, from gate.packet"), KEY],
    result: "`{result, approval}`: the gate's result, and the approval's ID or null",
    exit: exits.gate,
    run: async (p, s) => {
      const { result, approval } = await api.gateApprove(s, text(p, "gate"), artifactOf(p), text(p, "packet"), optional(p, "key"));
      return { result, approval: approval?.id ?? null };
    },
  },
  "gate.packet": { doc: "What a person approves at a gate, and its hash", cli: "gate packet <G1|G2|G3|G5> <artifact> [--target <target>]", long: true, artifact: artifactOf, params: gateParams(true), result: "`{result, packet, packetHash, text?}`", exit: exits.gate, run: (p, s) => api.gatePacket(s, text(p, "gate"), artifactOf(p)) },
  "approvers.list": { doc: "Who may approve, and whether the approvers file holds and is trusted here", cli: "approvers list", reads: true, result: "`{ok, people, versions, problems}`", exit: exits.ok, run: (_p, s) => api.approversList(s.root) },
  "approvers.simulate": { doc: "On a copy with no approvers file: a throwaway signer, simulated-owner", cli: "approvers simulate", signs: true, result: "`{key, person, ratified}`", run: (_p, s) => api.approversSimulate(s.root) },
  "approvers.sign": { doc: "Signs the next version of the approvers file (a listed person's key)", cli: "approvers sign <people.yaml> [--key <file>]", signs: true, params: [pathParam("people", "The file of people"), KEY], result: "`{path, version, root?}`", run: (p, s) => api.approversSign(s.root, text(p, "people"), optional(p, "key")) },
  "approvers.trust": { doc: "Trusts, in the person's settings, the first version of this project's approvers file", cli: "approvers trust", result: "`{root, settings}`", run: (_p, s) => api.approversTrust(s.root) },
  "approvals.ratify": { doc: "Accepts once the approvals and the G0 baseline made before M6a", cli: "approvals ratify [--key <file>]", signs: true, params: [KEY], result: "`{records, baseline}`", run: (p, s) => api.approvalsRatify(s.root, optional(p, "key")) },
  "finding.list": { doc: "The findings of a gate on an artifact", cli: "finding list <G1|G2|G3> <artifact>", reads: true, params: gateParams(true), result: "`{findings}`", run: (p, s) => api.findingList(s.root, text(p, "gate"), artifactOf(p)) },
  "finding.answer": { doc: "Accepts or rejects a finding, with evidence", cli: "finding accept|reject <gate> <artifact> <id> [--evidence <text>]", base: artifactOf, artifact: artifactOf, params: [...gateParams(true), str("id", "The finding"), oneOfParam("action", ["accept", "reject"], "The answer"), opt("evidence", "Why")], result: "The finding", run: (p, s) => api.findingAnswer(s.root, text(p, "gate"), artifactOf(p), text(p, "id"), text(p, "action") as "accept" | "reject", optional(p, "evidence")) },
  "finding.decide": { doc: "Upholds or dismisses a finding, with a reason, signed", cli: "finding uphold|dismiss <gate> <artifact> <id> --reason <text> [--key <file>]", signs: true, base: artifactOf, artifact: artifactOf, params: [...gateParams(true), str("id", "The finding"), oneOfParam("action", ["uphold", "dismiss"], "The decision"), str("reason", "Why"), KEY], result: "The finding", run: (p, s) => api.findingDecide(s.root, text(p, "gate"), artifactOf(p), text(p, "id"), text(p, "action") as "uphold" | "dismiss", text(p, "reason"), optional(p, "key")) },
  "pack.install": { doc: "Copies a pack of the engine into .sherpa/packs", cli: "pack install <target> [--force]", params: [str("target", "The target"), bool("force", "Over a pack already there")], result: "`{path, files}`", run: (p, s) => api.packInstall(s.root, text(p, "target"), p["force"] === true) },
  "generate.plan": { doc: "What generate would write, per unit", cli: "generate --target <target> --plan", reads: true, params: [str("target", "The target")], result: "`{root, units, waiting}`", run: (p, s) => api.generatePlan(s.root, text(p, "target")) },
  "generate.run": {
    doc: "Generates code from the frozen IR files; with cold, every model unit again in a copy, with no cache",
    cli: "generate [<IR>] --target <target> [--cold]",
    long: true,
    artifact: (p) => `${optional(p, "ir") ?? "*"}@${optional(p, "target") ?? ""}`,
    params: [str("target", "The target"), opt("ir", "One IR"), bool("cold", "In a copy, every model unit written again, no cache")],
    result: "`{ok, root, written, irs, waiting}`",
    exit: { doc: "0 when ok; 3 when an IR waits for a person (a gap, a test defect, an escalation of code people write); else 1", of: (r: any) => (r?.ok ? 0 : (r?.irs ?? []).some((i: any) => i.status === "needs-human" || i.status === "gap" || i.status === "test-defect" || (i.escalations ?? []).length > 0) ? 3 : 1) },
    run: (p, s) => (p["cold"] === true ? api.generateCold(s, text(p, "target"), optional(p, "ir")) : api.generateRun(s, text(p, "target"), optional(p, "ir"))),
  },
  "generate.coldProof": {
    doc: "The cold proof: the chosen units written from nothing k times, each on a fresh copy",
    cli: "generate --target <target> --cold --proof [--k <n>] [--units <a,b>]",
    long: true,
    artifact: (p) => `*@${optional(p, "target") ?? ""}`,
    params: [str("target", "The target"), { name: "k", type: "integer", doc: "How many runs per unit, above zero; 3 when absent (the plan's k = 3, decision 0073)" }, strings("units", "The units; absent: the rule picks")],
    result: "`{target, k, chosen, runs, holds, report}`",
    exit: { doc: "0 when the proof holds, else 1", of: (r: any) => (r?.holds ? 0 : 1) },
    run: (p, s) => {
      const k = p["k"];
      if (k !== undefined && !((k as number) > 0)) throw new InvalidParams("k is a whole number above zero");
      return api.coldProof(s, text(p, "target"), { ...(k !== undefined ? { k: k as number } : {}), ...(Array.isArray(p["units"]) ? { units: p["units"] as string[] } : {}) });
    },
  },
  "hand.adopt": {
    doc: "Keeps a person's bytes in a generated file, signed: a seed, or a unit with a reason and an owner",
    cli: "hand adopt <file> --target <target> --rung <seed|unit> [--reason <reason>] [--owner <person>] [--key <file>]",
    long: true,
    signs: true,
    artifact: (p) => optional(p, "path"),
    params: [str("target", "The target"), str("path", "The generated file"), oneOfParam("rung", ["seed", "unit"], "The rung"), opt("reason", "Why, for a unit"), opt("owner", "Who owns it"), KEY],
    result: "The record of code people write",
    run: (p, s) => api.handAdopt(s, text(p, "target"), text(p, "path"), { rung: text(p, "rung") as "seed" | "unit", ...some(optional(p, "reason"), "reason"), ...some(optional(p, "owner"), "owner"), ...some(optional(p, "key"), "key") }),
  },
  "hand.declare": { doc: "Declares an edit by hand as work in progress", cli: "hand declare <file> --target <target> [--note <text>]", artifact: (p) => optional(p, "path"), params: [str("target", "The target"), str("path", "The generated file"), opt("note", "A note")], result: "`{path, state}`", run: (p, s) => api.handDeclare(s.root, text(p, "target"), text(p, "path"), optional(p, "note")) },
  "hand.decide": { doc: "A person's decision on an escalated file, signed", cli: "hand decide <file> <keep|accept|adapt> --target <target> [--key <file>]", long: true, signs: true, artifact: (p) => optional(p, "path"), params: [str("target", "The target"), str("path", "The generated file"), oneOfParam("choice", ["keep", "accept", "adapt"], "The decision"), KEY], result: "`{choice, check}`", exit: { doc: "0 when the check after the decision passes, else 1", of: (r: any) => (r?.check?.ok ? 0 : 1) }, run: (p, s) => api.handDecide(s, text(p, "target"), text(p, "path"), text(p, "choice") as "keep" | "accept" | "adapt", optional(p, "key")) },
  "hand.cap": { doc: "A person accepts, signed, more units of code people write than limits.personUnits", cli: "hand cap <IR> --target <target> [--key <file>]", signs: true, artifact: (p) => optional(p, "ir"), params: [str("target", "The target"), str("ir", "The IR"), KEY], result: "`{ir, target, count, by}`", run: (p, s) => api.handCap(s.root, text(p, "target"), text(p, "ir"), optional(p, "key")) },
  "hand.list": { doc: "Every record of code people write, and the counts per target", cli: "hand list", reads: true, result: "`{records, counts}`", run: (_p, s) => api.handStatus(s.root) },
  "hand.notify": { doc: "Runs notify.command of the person's settings for what happened to code people write", cli: "hand notify", result: "`{command, events, failed}`", exit: exits.failed, run: (_p, s) => api.handNotifyRun(s.root) },
  "tools.ensure": { doc: "Fetches the tools the packs pin into the person's cache, each checked against its pinned hash; replaces tools.gradle", cli: "tools ensure [<target>] [--tool <name>]", long: true, params: [opt("target", "One target"), opt("tool", "One tool")], result: "`{tools: [{target, name, path, version, downloaded}]}`", run: (p, s) => api.toolsEnsure(s.root, optional(p, "target"), optional(p, "tool")) },
  "tools.gradle": { doc: "Deprecated alias of tools.ensure for the Gradle the Android pack pins, kept for one version", cli: "tools gradle [--version <v>]", long: true, params: [opt("version", "The pinned version; another is refused")], result: "`{version, path, downloaded}`", run: (p, s) => api.toolsGradle(s.root, optional(p, "version")) },
  "target.show": { doc: "Every setting the packs declare, by target: value or reference, scope, where it came from", cli: "target show [<target>] [--app <composition>] [--env <env>] [--group <g>]", reads: true, params: [opt("target", "One target"), APP, ENV, opt("group", "One group: build, release or publish")], result: "`{targets: [{target, settings}], problems}`", run: (p, s) => api.targetShow(s.root, optional(p, "target"), { ...some(optional(p, "app"), "app"), ...some(optional(p, "env") as "debug" | "release" | undefined, "env"), ...some(optional(p, "group"), "group") }) },
  "target.link": {
    doc: "Sets settings of a target: identity fields as a new owner-signed version of the release record, the others where their scope says",
    cli: "target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]",
    signs: true,
    artifact: (p) => optional(p, "target"),
    params: [str("target", "The target"), strings("set", "`<field>[@<env>]=<value>`, one per setting; never a secret, which target.secret records by reference", true), APP, bool("perProject", "A machine value for this project only"), KEY],
    result: "`{written, record?}`: the settings written, and the record's new version when an identity field changed",
    run: (p, s) => api.targetLink(s.root, text(p, "target"), p["set"] as string[], { ...some(optional(p, "app"), "app"), ...some(optional(p, "key"), "key"), ...(p["perProject"] === true ? { perProject: true } : {}) }),
  },
  "target.unlink": { doc: "Removes settings of a target; identity fields as a new owner-signed version of the release record", cli: "target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]", signs: true, artifact: (p) => optional(p, "target"), params: [str("target", "The target"), strings("fields", "`<field>[@<env>]`, one per setting", true), APP, bool("perProject", "A machine value of this project only"), KEY], result: "`{removed, record?}`", run: (p, s) => api.targetUnlink(s.root, text(p, "target"), p["fields"] as string[], { ...some(optional(p, "app"), "app"), ...some(optional(p, "key"), "key"), ...(p["perProject"] === true ? { perProject: true } : {}) }) },
  "target.secret": { doc: "Records where a secret is: a reference only (keychain:, env:, file:), never its value; typing the value in is the command line's --prompt", cli: "target secret <target> <field> (--ref <ref> | --prompt)", artifact: (p) => optional(p, "target"), params: [str("target", "The target"), str("field", "The secret setting"), str("ref", "Where the secret is: keychain:<item>, env:<VARIABLE> or file:<path>")], result: "`{field, reference, path}`", run: (p, s) => api.targetSecret(s.root, text(p, "target"), text(p, "field"), { ref: text(p, "ref") }) },
  "target.check": { doc: "What G5's record, store floors and local layers would say for a target; builds and signs nothing", cli: "target check [<target>] [--app <composition>] [--env <env>] [--online]", long: true, params: [opt("target", "One target"), APP, ENV, bool("online", "Ask the stores too")], result: "`{status, targets: [{target, status, diagnostics, missing}]}`", exit: exits.gate, run: (p, s) => api.targetCheck(s.root, optional(p, "target"), { ...some(optional(p, "app"), "app"), ...some(optional(p, "env") as "debug" | "release" | undefined, "env"), ...(p["online"] === true ? { online: true } : {}) }) },
  "release.cut": { doc: "A new version of the app's release record, with a new version and the next build number on every target, signed", cli: "release cut <app> <version> [--key <file>]", signs: true, artifact: (p) => optional(p, "app"), params: [str("app", "The composition"), str("version", "x.y.z, not below the current release"), KEY], result: "`{app, version, build, record}`", run: (p, s) => api.releaseCut(s.root, text(p, "app"), text(p, "version"), optional(p, "key")) },
  "release.propose": { doc: "What the next release of a library must at least be, and why; for an app, the owner's choice (M17)", cli: "release propose [<app>]", reads: true, params: [opt("app", "The composition; the only one when absent")], result: "the proposal: the least version and its reasons", run: (p, s) => api.releasePropose(s.root, optional(p, "app")) },
  "delivery.show": { doc: "How each target delivers the composition (app or library form) and where that comes from: the brief, the config or the default (M17)", cli: "delivery show [<app>]", reads: true, params: [opt("app", "The composition; the only one when absent")], result: "`{app, targets: {<t>: {form, source, offered, brief?, config?}}}`", run: (p, s) => api.deliveryShow(s.root, optional(p, "app")) },
  "library.surface": { doc: "The public surface of a library on a target, as its api.json holds it (M17)", cli: "library surface <app> --target <t>", reads: true, params: [str("app", "The composition"), str("target", "The target")], result: "the surface: the modules and their public declarations", run: (p, s) => api.librarySurfaceOf(s.root, text(p, "app"), text(p, "target")) },
  "release.show": { doc: "The release record's head and history, and why it does not hold, if it does not", cli: "release show [<app>]", reads: true, params: [opt("app", "The composition; the only one when absent")], result: "`{app, head?, history, problems}`", run: (p, s) => api.releaseShow(s.root, optional(p, "app")) },
  "app.facts": { doc: "The neutral facts of an app on a target, as the project templates and G4 read them: capabilities, data, ports, icon, languages", cli: "app facts <composition> --target <target>", reads: true, params: [str("app", "The composition"), str("target", "The target")], result: "The app's facts", run: (p, s) => api.appFactsOf(s.root, text(p, "app"), text(p, "target")) },
  "replay.run": { doc: "What generate would write and call on every target, drift, and the replay of every draft; no model, no tool", cli: "replay", reads: true, result: "`{ok, targets, drift, provenance}`", exit: exits.ok, run: (_p, s) => api.replayRun(s.root) },
  "vectors.write": { doc: "Computes the frozen IR's vectors again with this engine's oracle; reopens G3", cli: "vectors write <IR>", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The frozen IR")], result: "`{ir, file, changed, records}`", run: (p, s) => api.oracleWrite(s.root, text(p, "id"), "vectors") },
  "walks.write": { doc: "Computes the frozen feature's random walks again with this engine's oracle; reopens G3", cli: "walks write <IR>", base: (p) => optional(p, "id"), artifact: (p) => optional(p, "id"), params: [str("id", "The frozen feature")], result: "`{ir, file, changed, records}`", run: (p, s) => api.oracleWrite(s.root, text(p, "id"), "walks") },
  "lock.migrate": { doc: "Rewrites the generated trees' locks made before M6a", cli: "lock migrate [--target <target>]", params: [opt("target", "One target")], result: "`{ok, targets}`", exit: exits.ok, run: (p, s) => api.lockMigrate(s.root, optional(p, "target")) },
  "generate.reuse": { doc: "Takes the files models wrote from another copy of the project, where their lock says so", cli: "generate --target <target> --reuse <folder>", params: [pathParam("from", "The other copy")], result: "`{taken, skipped}`", run: (p, s) => api.generateReuse(s.root, text(p, "from")) },
  "drift.check": { doc: "Where generated code is not what the engine wrote", cli: "drift [--target <target>]", reads: true, params: [opt("target", "One target")], result: "`{entries}`", exit: { doc: "1 when a file was edited, is missing or unknown, else 0", of: (r: any) => ((r?.entries ?? []).some((e: any) => e.state === "edited" || e.state === "missing" || e.state === "unknown") ? 1 : 0) }, run: (p, s) => api.driftCheck(s.root, optional(p, "target")) },
  "drift.restore": { doc: "Puts back what the engine wrote, where it can", cli: "drift [--target <target>] --restore", params: [opt("target", "One target")], result: "`{restored, left}`", exit: { doc: "1 when something is left, else 0", of: (r: any) => ((r?.left?.length ?? 0) > 0 ? 1 : 0) }, run: (p, s) => api.driftRestore(s.root, optional(p, "target")) },
  "hook.install": { doc: "Refuses commits of generated code edited by hand", cli: "hook install", result: "`{path}`", run: (_p, s) => api.hookInstall(s.root) },
  "eval.check": { doc: "Whether anything G0 watches changed since the baseline", cli: "eval --check", reads: true, result: "`{ok, changed, baseline}`", exit: exits.ok, run: (_p, s) => api.evalCheck(s.root) },
  "eval.blocked": { doc: "The roles a real run may not call now, each with what changed since the baseline", cli: "eval --blocked", reads: true, result: "role → what changed", exit: { doc: "1 when a role is blocked, else 0", of: (r: any) => (Object.keys(r ?? {}).length > 0 ? 1 : 0) }, run: (_p, s) => api.evalBlocked(s.root) },
  "eval.canary": { doc: "Runs the judges' cases again and compares each with the baseline; accepts nothing", cli: "eval --canary [--case <ids>] [--keep]", long: true, params: [strings("cases", "Only these cases"), bool("keep", "Keep the copies")], result: "`{canary, path}`", exit: exits.pass, run: (p, s) => api.evalCanary(s, { ...(Array.isArray(p["cases"]) ? { cases: p["cases"] as string[] } : {}), keep: p["keep"] === true }) },
  "eval.run": {
    doc: "G0: runs the golden cases against the accepted baseline; with accept, signs a passing result as the new one",
    cli: "eval [--case <id,...>] [--keep] [--accept [--key <file>]]",
    long: true,
    signs: true,
    params: [strings("cases", "Only these cases"), bool("keep", "Keep the copies"), bool("accept", "Sign a passing result as the baseline"), KEY],
    result: "`{status, cases, summary, baseline, regressed, accepted?}`",
    exit: exits.pass,
    run: (p, s) => api.evalRun(s, { ...(Array.isArray(p["cases"]) ? { cases: p["cases"] as string[] } : {}), keep: p["keep"] === true, ...(p["accept"] === true ? { accept: optional(p, "key") ?? "" } : {}) }),
  },
};

/**
 * The deprecated aliases of protocol 1.0 (0171): `change.<step>` is `flow.<step>`, the same method with the same run, kept for
 * one version and marked in `rpc.describe`. `change.start` keeps its own run: a 1.0 client's `intent` there is the one line a
 * Change comes with, where `flow.start` records a Spec flow's intent, signed.
 */
const CHANGE_CLI: Record<string, string> = {
  answer: "change answer <CH-n> <Q> <answer>",
};
const OWN_RUN: Record<string, Method> = {
  start: {
    doc: "Starts a Change (M13, 0110): Code mode from a diff of one target's code, the token rung tried first; Spec mode on a frozen feature, with no diff",
    cli: "change start <target> <patch>|--diff-file <file> [--branch] [--worktree <dir>] [--intent <text>] [--blind] [--ir <id>] · change start --spec <IR> [--branch] [--worktree <dir>]",
    artifact: (p) => optional(p, "ir") ?? optional(p, "target"),
    params: [
      oneOfParam("mode", ["code", "spec"], "code (the default) or spec", false),
      opt("target", "Code mode: the target whose code was edited"),
      opt("diff", "Code mode: the diff, as text"),
      pathParam("diffFile", "Code mode: the diff, as a file", false),
      opt("ir", "Spec mode: the frozen feature; Code mode: the IR it backports into, when the lock cannot say"),
      opt("intent", "The one line the Change comes with"),
      bool("blind", "The blind arm of E1"),
      bool("branch", "Makes the branch change/<CH-n> and works on it"),
      pathParam("worktree", "Makes a git worktree there on change/<CH-n>; the Change lives in it, so its later steps go to a server on that folder", false),
      opt("id", "The Change's ID; the next CH-n when absent"),
    ],
    result: "The Change's record",
    exit: exits.change,
    run: (p, s) => {
      const spec = optional(p, "mode") === "spec";
      if (!spec && !optional(p, "diff") && !optional(p, "diffFile")) throw new InvalidParams("a Code Change starts with diff (its text) or diffFile");
      if (!spec && !optional(p, "target")) throw new InvalidParams("a Code Change names the target whose code was edited");
      if (spec && !optional(p, "ir")) throw new InvalidParams("a Spec Change names the frozen feature, ir");
      return api.changeStart(s.root, {
        ...(spec ? { mode: "spec" as const } : {}),
        ...some(optional(p, "target"), "target"),
        ...some(optional(p, "diff"), "diff"),
        ...some(optional(p, "diffFile"), "diffFile"),
        ...some(optional(p, "ir"), "ir"),
        ...some(optional(p, "intent"), "given"),
        ...some(optional(p, "worktree"), "worktree"),
        ...some(optional(p, "id"), "id"),
        ...(p["blind"] === true ? { blind: true } : {}),
        ...(p["branch"] === true ? { branch: true } : {}),
      });
    },
  },
};
for (const [name, m] of Object.entries(METHODS).filter(([n]) => n.startsWith("flow."))) {
  const step = name.slice("flow.".length);
  // Methods added in Stream S get no alias: there is no compatibility to keep (OD-30).
  if (step === "next" || step === "approve" || step === "packetText" || step === "resume" || step === "preview") continue;
  const own = OWN_RUN[step];
  METHODS[`change.${step}`] = { ...(own ?? m), doc: `Deprecated alias of ${name}, for one version (0171). ${(own ?? m).doc}`, cli: own?.cli ?? CHANGE_CLI[step] ?? m.cli!.replace(/^flow /, "change "), deprecated: name };
}


/**
 * Names kept for what arrives later, so that a client written now does not take them for something else. A call of one is
 * refused with -32601 and `data.reserved`; when the milestone lands, the name moves into `METHODS` (and out of here).
 */
export const RESERVED = {
  methods: {} as Record<string, string>,
  events: {} as Record<string, string>,
  /**
   * A parameter every method may take later: the Change in whose worktree the call runs. M13 keeps a worktree's Change in the
   * worktree, so today its steps go to a server started on that folder (`sherpa serve --root <worktree>`). Refused, unless a
   * method declares it.
   */
  params: { change: "a later minor version" } as Record<string, string>,
};

export interface EventDoc {
  type: string;
  when: string;
  carries: string;
}

/** Every event, sent as a notification of the method `event` with `params.type`. */
export const EVENTS: EventDoc[] = [
  { type: "stage", when: "a call that changes the project started, finished, failed or was cancelled", carries: "`call`, `method`, `artifact?`, `phase` (started, finished, failed, cancelled), `status?`, `exit?`, `message?`; `request` to the connection that made the call" },
  { type: "progress", when: "a long call wrote an entry of the run log (a model call, a retry, a gate, a generation), or a Change's step started one of its parts", carries: "`call`, `method`, `artifact?`, `calls` (model calls so far), `costUsd` (so far), `step` (the entry's event and label, or the Change's step); for a Change's part also `change`, `done`, `of` (parts done and parts known), `what`, `at`; `request` to its connection" },
  { type: "finding", when: "a gate found something, or a person answered or decided a finding", carries: "`gate`, `artifact`, `id`, `severity`, `status`" },
  { type: "approval", when: "a person approved at a gate", carries: "`gate`, `artifact`, `approval`, `by`" },
  { type: "waiting", when: "a call ended because a person must act (a question, a cap, an exception packet, a Change behind its base): exit 3", carries: "`call`, `method`, `artifact?`, `reason`, `subject?`, `questions?`" },
  { type: "workspace", when: "files the server watches changed: after a call that changes the project, or at the periodic check for a change no call made", carries: "`changed`: `[{path, version}]` (`version` null when the file went away), `by`: the call's ID or `outside`" },
  { type: "inbox", when: "at the periodic check, an entry of the inbox was born, changed (due, delegated, parked) or went away", carries: "`entries`: `[{change, person, subject, question, status, due?, delegated?, text}]`" },
  { type: "release", when: "a target.* or release.* call changed a setting or the release record; or, at the periodic check, a store floor or signing material falls due (floors within 90 days, signing within 30)", carries: "after a call: `call`, `method`, `target?`, `app?`, `exit`; at the check: `entries`: `[{kind: floor|signing, target?, artifact?, rule?, expires?, message}]`" },
  { type: "log", when: "an entry was written to the run log", carries: "`entry`: a model call with tokens and cost, a retry, a stop, a gate, a generation" },
];
const EVENT_TYPES = EVENTS.map((e) => e.type);

export const ERRORS = {
  parse: -32700,
  request: -32600,
  method: -32601,
  params: -32602,
  engine: -32000,
  conflict: -32001,
  hello: -32002,
  protocol: -32003,
  remote: -32004,
  cancelled: -32800,
} as const;

/** Every error, with the CLI's exit code that matches it. */
export const ERROR_DOCS: { code: number; name: string; when: string; exit: string; data: string }[] = [
  { code: ERRORS.parse, name: "parse", when: "the message is not JSON", exit: "2", data: "" },
  { code: ERRORS.request, name: "request", when: "the message is not a JSON-RPC 2.0 request", exit: "2", data: "" },
  { code: ERRORS.method, name: "method", when: "there is no such method", exit: "2", data: "`reserved`: the milestone a reserved name arrives with" },
  { code: ERRORS.params, name: "params", when: "a parameter is missing, of the wrong type, not one of its values, or unknown", exit: "2", data: "`exit`" },
  { code: ERRORS.engine, name: "engine", when: "the engine refused or failed, with its words", exit: "1; 3 when a person must act (`waiting`); 4 paused (`paused: true`); 5 refused (`stop`, `rule`)", data: "`exit`; `stop` and `paused` when a run stopped; `waiting`, `subject`, `questions` when a person must act; `rule` for a rename refused" },
  { code: ERRORS.conflict, name: "conflict", when: "`base` names a version of the artifact that is no longer the live one", exit: "5", data: "`exit`, `artifact`, `base`, `live`" },
  { code: ERRORS.hello, name: "hello", when: "a call came before `rpc.hello` on this connection", exit: "2", data: "`exit`" },
  { code: ERRORS.protocol, name: "protocol", when: "`rpc.hello` names a version this server does not speak", exit: "2", data: "`exit`, `server`: the version it speaks" },
  { code: ERRORS.remote, name: "remote", when: "a method that signs was called from a connection that is not on this machine", exit: "5", data: "`exit`" },
  { code: ERRORS.cancelled, name: "cancelled", when: "the call was cancelled with `rpc.cancel`", exit: "4", data: "`exit`, `cancelled: true`, `call`, `started`" },
];

const methodNames = (): string[] => Object.keys(METHODS).sort();

/** The method table as data, for `rpc.describe` and the protocol document. */
export function describe(): Obj {
  return {
    protocol: PROTOCOL,
    methods: methodNames().map((name) => {
      const m = METHODS[name]!;
      return {
        name,
        doc: m.doc,
        cli: m.cli,
        params: [...(m.params ?? []), ...(m.base ? [BASE] : [])],
        result: m.result,
        reads: m.reads === true,
        long: m.long === true,
        signs: m.signs === true,
        exit: m.exit?.doc ?? "0",
        ...(m.deprecated ? { deprecated: true, replacedBy: m.deprecated } : {}),
      };
    }),
    events: EVENTS,
    errors: ERROR_DOCS,
    reserved: RESERVED,
  };
}

const BASE: Param = { name: "base", type: "string", doc: "The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one" };

/** A path, a key file or a public key's file: never the bytes of a key. */
const KEY_MATERIAL = /[\r\n]|-----BEGIN|PRIVATE KEY|^(ssh-(ed25519|rsa|dss)|ecdsa-sha2-|sk-ssh-|sk-ecdsa-)/;
const PRIVATE_KEY = /-----BEGIN [A-Z ]*PRIVATE KEY-----/;

/** Checks the parameters against the table: what is missing, of the wrong type, not among the values, or unknown. */
function checkParams(name: string, method: Method, params: Obj, root: string): Obj {
  const known = [...(method.params ?? []), ...(method.base ? [BASE] : [])];
  const names = new Set(known.map((p) => p.name));
  for (const given of Object.keys(params)) {
    if (names.has(given)) continue;
    if (given === "by") throw new InvalidParams('"by" is no longer taken: an answer is signed with the key of the person (give "key", or set it in the settings)');
    if (RESERVED.params[given]) throw new InvalidParams(`${given} is reserved: it arrives with ${RESERVED.params[given]}`);
    throw new InvalidParams(`${name} takes no parameter ${given}; it takes ${known.map((p) => p.name).join(", ") || "none"}`);
  }
  const out: Obj = { ...params };
  for (const p of known) {
    const value = params[p.name];
    if (value === undefined) {
      if (p.required) throw new InvalidParams(`${p.name} is required and is ${p.type === "objects" ? "a list" : p.type === "strings" ? "a list of strings" : `a ${p.type === "path" ? "string" : p.type}`}`);
      continue;
    }
    const ok =
      p.type === "string" || p.type === "path"
        ? typeof value === "string" && (value !== "" || !p.required)
        : p.type === "boolean"
          ? typeof value === "boolean"
          : p.type === "integer"
            ? typeof value === "number" && Number.isInteger(value)
            : p.type === "strings"
              ? Array.isArray(value) && value.every((v) => typeof v === "string")
              : p.type === "id"
                ? typeof value === "string" || typeof value === "number"
                : p.type === "objects"
                ? Array.isArray(value) && value.every((v) => v !== null && typeof v === "object" && !Array.isArray(v))
                : value !== null && typeof value === "object" && !Array.isArray(value);
    if (!ok) {
      if (p.name === "k") throw new InvalidParams("k is a whole number above zero");
      throw new InvalidParams(p.required && (p.type === "string" || p.type === "path") ? `${p.name} is required and is a string` : `${p.name} is ${p.type === "strings" ? "a list of strings" : p.type === "objects" ? "a list" : `a ${p.type === "path" ? "string" : p.type}`}`);
    }
    if (p.values && !p.values.includes(value as string)) throw new InvalidParams(`${p.name} is one of ${p.values.join(", ")}`);
    if (p.name === "key" && KEY_MATERIAL.test(value as string)) throw new InvalidParams("key names a key file on the server's machine, or the public key file of a key ssh-agent holds; the key itself is never sent to the server");
    if (p.type === "path") out[p.name] = resolve(root, value as string);
  }
  return out;
}

/** A tool run that stops when the call is cancelled. Without a given one, the programs run as `realExec` runs them. */
function cancellable(signal: AbortSignal, inner?: Exec): Exec {
  return (program, args, options) => {
    if (signal.aborted) return Promise.reject(new Cancelled(`cancelled before ${program} ran`));
    if (inner) {
      return new Promise((done, fail) => {
        const stop = () => fail(new Cancelled(`cancelled while ${program} ran`));
        signal.addEventListener("abort", stop, { once: true });
        inner(program, args, options).then(done, fail).finally(() => signal.removeEventListener("abort", stop));
      });
    }
    return new Promise((done, fail) => {
      let output = "";
      let timedOut = false;
      const child = spawn(program, args, { cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"] });
      const stop = () => {
        child.kill("SIGTERM");
        fail(new Cancelled(`cancelled while ${program} ran`));
      };
      signal.addEventListener("abort", stop, { once: true });
      const timer = setTimeout(() => {
        timedOut = true;
        child.kill("SIGKILL");
      }, options.timeoutMs);
      child.stdout.on("data", (d) => (output += d));
      child.stderr.on("data", (d) => (output += d));
      child.on("error", (error) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", stop);
        done({ code: null, output: `${program} could not start: ${error.message}`, timedOut });
      });
      child.on("close", (code) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", stop);
        done({ code, output, timedOut });
      });
    });
  };
}

/** A check the server runs at each tick of its periodic check; M16 adds the release deadlines (event `release`). */
export interface PeriodicCheck {
  event: string;
  run(root: string, now: Date): Obj[];
}

/** The periodic check of signing deadlines and store floors (M16's event `release`). */
export const RELEASE_CHECK: PeriodicCheck = { event: "release", run: (root, now) => releaseDeadlines(root, now) };

interface Subscriber {
  peer: Peer;
  events?: Set<string> | undefined;
}

/** One client, as a transport opened it: it must say hello first. */
export class Connection {
  greeted = false;
  /** Request ID → the server's call ID, for `rpc.cancel`. */
  readonly requests = new Map<string, string>();
  readonly subscriber: Subscriber | undefined;

  constructor(
    private readonly server: RpcServer,
    peer: Peer | undefined,
    /** On this machine: a connection that is not cannot sign. */
    readonly local: boolean,
  ) {
    this.subscriber = peer ? { peer } : undefined;
  }

  handle(raw: string): Promise<Obj | Obj[] | undefined> {
    return this.server.handleOn(this, raw);
  }

  close(): void {
    this.server.disconnect(this);
  }
}

interface Running {
  call: string;
  method: string;
  artifact?: string;
  connection: Connection;
  request: unknown;
  controller: AbortController;
  state: "queued" | "running" | "done";
  calls: number;
  costUsd: number;
}

export interface ServerOptions {
  /** The engine's own version, for the handshake. */
  engine?: string;
  /** Checks the periodic tick runs besides the workspace and the inbox. */
  checks?: PeriodicCheck[];
  /** How often `serve` runs the periodic check, in seconds; 0 for never. Told in the handshake. */
  watchSeconds?: number;
}

/**
 * The engine over JSON-RPC 2.0. One instance serves one project root to any number of clients.
 * Calls that change the project run one at a time, in the order they came; calls that only read are answered at once.
 * Every client gets every event as a notification of the method `event` (see EVENTS).
 */
export class RpcServer {
  private readonly subscribers = new Set<Subscriber>();
  private queue: Promise<unknown> = Promise.resolve();
  private readonly running = new Map<string, Running>();
  private counter = 0;
  private stamps: Map<string, string> | undefined;
  private inbox: Map<string, string> | undefined;
  private readonly lastChecks = new Map<string, string>();
  /** The caller in this process (tests, a program that embeds the server): trusted, and greeted. */
  private readonly inProcess: Connection;

  constructor(
    private readonly root: string,
    /** Replaces parts of the session every call runs with. For tests. */
    private readonly base: Partial<api.Session> = {},
    private readonly options: ServerOptions = {},
  ) {
    this.inProcess = new Connection(this, undefined, true);
    this.inProcess.greeted = true;
  }

  /** Sends every event to this peer, with no connection of its own. */
  attach(peer: Peer): void {
    this.subscribers.add({ peer });
  }

  detach(peer: Peer): void {
    for (const s of this.subscribers) if (s.peer === peer) this.subscribers.delete(s);
  }

  /** A connection a transport opened: it gets the events, and must say `rpc.hello` before anything else. */
  connect(peer: Peer, options: { local?: boolean } = {}): Connection {
    const connection = new Connection(this, peer, options.local ?? true);
    this.subscribers.add(connection.subscriber!);
    return connection;
  }

  disconnect(connection: Connection): void {
    if (connection.subscriber) this.subscribers.delete(connection.subscriber);
  }

  /** Waits until every call taken so far has been answered. */
  async idle(): Promise<void> {
    await this.queue.catch(() => undefined);
  }

  hello(connection: Connection, p: Obj): Obj {
    const given = String(p["protocol"]);
    const match = /^(\d+)\.(\d+)(?:\.(\d+))?$/.exec(given) ?? /^(\d+)$/.exec(given);
    if (!match) throw new InvalidParams('protocol is a version: "1.0" or "1.0.0"');
    const [major, minor] = PROTOCOL.split(".").map(Number) as [number, number];
    const wantMajor = Number(match[1]);
    const wantMinor = Number(match[2] ?? 0);
    if (wantMajor !== major || wantMinor > minor) throw new ProtocolMismatch(given);
    connection.greeted = true;
    if (connection.subscriber) connection.subscriber.events = Array.isArray(p["events"]) ? new Set(p["events"] as string[]) : undefined;
    return {
      protocol: PROTOCOL,
      engine: { name: "sherpa", version: this.options.engine ?? "0.0.0" },
      root: this.root,
      methods: methodNames(),
      events: [...EVENT_TYPES],
      reserved: RESERVED,
      // signing: whether the project signs its acts (0179); acts: whether this connection may give them (a loopback one only).
      capabilities: { cancel: true, progress: true, versions: true, signing: signingMode(this.root), acts: connection.local ? "local" : "none", watchSeconds: this.options.watchSeconds ?? 0 },
    };
  }

  cancel(connection: Connection, p: Obj): Obj {
    const byRequest = p["id"] !== undefined ? connection.requests.get(String(p["id"])) : undefined;
    const call = optional(p, "call") ?? byRequest;
    if (p["id"] === undefined && p["call"] === undefined) throw new InvalidParams("rpc.cancel takes id (a request of this connection) or call (the server's ID)");
    const running = call ? this.running.get(call) : undefined;
    if (!running) {
      if (call) return { call, state: "done" };
      throw new Error(`there is no call of the request ${String(p["id"])} on this connection`);
    }
    const state = running.state;
    running.controller.abort();
    return { call: running.call, state };
  }

  private send(subscriber: Subscriber, message: Obj): void {
    // The last guard: whatever a use case returned, a private key's armour never goes on the wire.
    if (PRIVATE_KEY.test(JSON.stringify(message))) return;
    subscriber.peer.send(message);
  }

  private emit(type: string, params: Obj, own?: Running): void {
    for (const s of this.subscribers) {
      if (s.events && !s.events.has(type)) continue;
      const mine = own && own.connection.subscriber === s && own.request !== null && own.request !== undefined;
      this.send(s, { jsonrpc: "2.0", method: "event", params: { type, ...params, ...(mine ? { request: own.request } : {}) } });
    }
  }

  private onLog(entry: Obj, running?: Running): void {
    // A Change's step tells its parts (0114) through the same listener: one progress event, with the step's fields added.
    if (entry["event"] === "progress") {
      if (running) this.emit("progress", { call: running.call, method: running.method, ...some(running.artifact, "artifact"), calls: running.calls, costUsd: running.costUsd, change: entry["change"], step: entry["step"], done: entry["done"], of: entry["of"], what: entry["what"], at: entry["at"] }, running);
      return;
    }
    this.emit("log", { entry });
    if (entry["event"] === "gate") {
      for (const f of (entry["findings"] ?? []) as Obj[]) this.emit("finding", { gate: entry["gate"], artifact: entry["artifact"], ...f });
    }
    if (entry["event"] === "approval") this.emit("approval", { gate: entry["gate"], artifact: entry["artifact"], approval: entry["approval"], by: entry["by"] });
    if (running) {
      if (entry["event"] === "call") {
        running.calls++;
        running.costUsd = Number((running.costUsd + ((entry["costUsd"] as number | undefined) ?? 0)).toFixed(6));
      }
      this.emit("progress", { call: running.call, method: running.method, ...some(running.artifact, "artifact"), calls: running.calls, costUsd: running.costUsd, step: [entry["event"], entry["label"] ?? entry["gate"] ?? entry["ir"]].filter(Boolean).join(" ") }, running);
    }
  }

  /** Tells what changed in the watched files since the last look, by whom. */
  private looked(by: string): void {
    const now = stampsOf(this.root);
    const before = this.stamps;
    this.stamps = now;
    if (!before) return;
    const changed = changedStamps(before, now);
    if (changed.length > 0) this.emit("workspace", { changed: changed.map((path) => ({ path, version: versionOfFile(this.root, path) })), by });
  }

  /**
   * The periodic check of `serve`: files changed outside the server, the inbox's entries that were born, changed or went away,
   * and the checks given (M16's release deadlines). The first tick sets what the next ones compare with.
   */
  tick(now: Date = this.base.now?.() ?? clockNow()): void {
    if (this.running.size === 0) this.looked("outside");
    const entries = api.inboxList(this.root, now).entries as unknown as Obj[];
    const seen = new Map(entries.map((e) => [`${e["person"]}|${e["subject"]}|${e["question"]}`, JSON.stringify(e)]));
    if (this.inbox) {
      const changes: Obj[] = [];
      for (const [key, value] of seen) if (this.inbox.get(key) !== value) changes.push({ change: this.inbox.has(key) ? "changed" : "new", ...(JSON.parse(value) as Obj) });
      for (const [key, value] of this.inbox) if (!seen.has(key)) changes.push({ change: "gone", ...(JSON.parse(value) as Obj) });
      if (changes.length > 0) this.emit("inbox", { entries: changes });
    }
    this.inbox = seen;
    for (const check of this.options.checks ?? [RELEASE_CHECK]) {
      const found = check.run(this.root, now);
      const key = JSON.stringify(found);
      if (found.length > 0 && this.lastChecks.get(check.event) !== key) this.emit(check.event, { entries: found });
      this.lastChecks.set(check.event, key);
    }
  }

  /** Runs the periodic check every `seconds`; gives the function that stops it. */
  watch(seconds: number): () => void {
    if (seconds <= 0) return () => undefined;
    this.tick();
    const timer = setInterval(() => {
      try {
        this.tick();
      } catch {
        // A check that fails at one tick is tried again at the next; the server goes on.
      }
    }, seconds * 1000);
    timer.unref();
    return () => clearInterval(timer);
  }

  private async call(name: string, method: Method, params: Obj, running: Running): Promise<unknown> {
    const signal = running.controller.signal;
    const session: api.Session = { ...this.base, root: this.root, onEvent: (entry) => this.onLog(entry, running), signal, exec: cancellable(signal, this.base.exec) };
    const stage = { call: running.call, method: name, ...some(running.artifact, "artifact") };
    if (signal.aborted) {
      if (!method.reads) this.emit("stage", { ...stage, phase: "cancelled", message: "cancelled before it started", exit: 4 }, running);
      throw new Cancelled("cancelled before it started");
    }
    running.state = "running";
    // What changed since the last call was done by nobody this server knows.
    if (!method.reads) this.looked("outside");
    if (method.base && params["base"] !== undefined) {
      const artifact = method.base(params);
      const live = artifact ? artifactVersion(this.root, artifact) : null;
      if (artifact && live !== params["base"]) throw new Conflict(artifact, String(params["base"]), live);
    }
    if (!method.reads) this.emit("stage", { ...stage, phase: "started" }, running);
    // One writer at a time across processes (S1-04): a write holds the project's lock while it runs, not the server's lifetime.
    let release: () => void = () => undefined;
    try {
      if (!method.reads) release = takeLock(this.root, `serve: ${name}`);
      const result = (await method.run(params, session, { server: this, connection: running.connection })) as Obj | undefined;
      if (signal.aborted) throw new Cancelled("cancelled while it ran; what it finished stays");
      if (!method.reads) {
        const status = (result?.["status"] ?? (result?.["result"] as Obj | undefined)?.["status"] ?? (typeof result?.["ok"] === "boolean" ? (result["ok"] ? "pass" : "fail") : undefined)) as string | undefined;
        const exit = method.exit?.of(result, params, this.root) ?? 0;
        this.emit("stage", { ...stage, phase: "finished", ...some(status, "status"), exit }, running);
        // A finding a person answered or decided is told like one a gate found.
        if (name.startsWith("finding.") && result) this.emit("finding", { gate: params["gate"], artifact: running.artifact, id: result["id"], severity: result["severity"], status: result["status"] });
        if (exit === 3) this.emit("waiting", { ...stage, reason: status ?? "a person must act" }, running);
        if (name.startsWith("target.") || name.startsWith("release.")) this.emit("release", { call: running.call, method: name, ...some(optional(params, "target"), "target"), ...some(optional(params, "app"), "app"), exit }, running);
        this.looked(running.call);
      }
      return result ?? null;
    } catch (error) {
      const cancelled = signal.aborted || error instanceof Cancelled || error instanceof ChangeCancelled || (error instanceof RunStop && error.code === "cancelled");
      if (!method.reads) {
        this.emit("stage", { ...stage, phase: cancelled ? "cancelled" : "failed", message: (error as Error).message, exit: exitOf(error, cancelled) }, running);
        if (!cancelled && (error instanceof Waiting || error instanceof ChangeStopped || error instanceof ChangeBehind)) this.emit("waiting", { ...stage, reason: (error as Error).message, ...(error instanceof Waiting ? { subject: error.subject, questions: error.questions.map((q) => q.id) } : {}) }, running);
        this.looked(running.call);
      }
      throw cancelled ? new Cancelled((error as Error).message) : error;
    } finally {
      release();
    }
  }

  private async one(connection: Connection, request: unknown): Promise<Obj | undefined> {
    const invalid = (message: string): Obj => ({ jsonrpc: "2.0", id: null, error: { code: ERRORS.request, message, data: { exit: 2 } } });
    if (request === null || typeof request !== "object" || Array.isArray(request)) return invalid("a request is an object");
    const r = request as Obj;
    const id = r["id"];
    const notification = !("id" in r);
    if (r["jsonrpc"] !== "2.0" || typeof r["method"] !== "string") return invalid('a request has "jsonrpc": "2.0" and a method');
    if (!notification && id !== null && typeof id !== "string" && typeof id !== "number") return invalid("an id is a string, a number or null");
    const answer = (body: Obj): Obj | undefined => (notification ? undefined : { jsonrpc: "2.0", id, ...body });
    const name = r["method"] as string;
    if (!connection.greeted && name !== "rpc.hello") return answer({ error: { code: ERRORS.hello, message: 'say rpc.hello first: {"protocol": "1.0"}', data: { exit: 2 } } });
    const method = METHODS[name];
    if (!method) {
      const reserved = RESERVED.methods[name];
      return answer({ error: { code: ERRORS.method, message: reserved ? `${name} is reserved: it arrives with ${reserved}` : `there is no method ${name}; rpc.methods lists them`, data: { exit: 2, ...(reserved ? { reserved } : {}) } } });
    }
    const raw = r["params"] ?? {};
    if (raw === null || typeof raw !== "object" || Array.isArray(raw)) return answer({ error: { code: ERRORS.params, message: "params is an object of named values", data: { exit: 2 } } });
    let params: Obj;
    try {
      params = checkParams(name, method, raw as Obj, this.root);
    } catch (error) {
      return answer({ error: { code: ERRORS.params, message: (error as Error).message, data: { exit: 2 } } });
    }
    if (method.signs && !connection.local) return answer({ error: { code: ERRORS.remote, message: `${name} signs with a key of this machine, and this connection is not on it: sign where the key is`, data: { exit: 5 } } });
    const running: Running = { call: `c${++this.counter}`, method: name, ...some(method.artifact?.(params), "artifact"), connection, request: id, controller: new AbortController(), state: "queued", calls: 0, costUsd: 0 };
    if (!notification && id !== null) connection.requests.set(String(id), running.call);
    this.running.set(running.call, running);
    const run = (): Promise<unknown> => this.call(name, method, params, running);
    try {
      // Calls that change the project wait for the one before; a failed call does not stop the next.
      const result = method.reads ? await run() : await (this.queue = this.queue.catch(() => undefined).then(run));
      return answer({ result });
    } catch (error) {
      return answer({ error: errorOf(error, running) });
    } finally {
      running.state = "done";
      this.running.delete(running.call);
      if (!notification && id !== null && connection.requests.get(String(id)) === running.call) connection.requests.delete(String(id));
    }
  }

  /** Takes one message as it came off the wire and gives what goes back, if anything. The caller is this process: trusted. */
  handle(raw: string): Promise<Obj | Obj[] | undefined> {
    return this.handleOn(this.inProcess, raw);
  }

  /** Takes one message of a connection. */
  async handleOn(connection: Connection, raw: string): Promise<Obj | Obj[] | undefined> {
    let message: unknown;
    try {
      message = JSON.parse(raw);
    } catch {
      return { jsonrpc: "2.0", id: null, error: { code: ERRORS.parse, message: "the message is not JSON", data: { exit: 2 } } };
    }
    if (Array.isArray(message)) {
      if (message.length === 0) return { jsonrpc: "2.0", id: null, error: { code: ERRORS.request, message: "a batch has at least one request", data: { exit: 2 } } };
      const answers = (await Promise.all(message.map((m) => this.one(connection, m)))).filter((a): a is Obj => a !== undefined).map(guarded);
      return answers.length > 0 ? answers : undefined;
    }
    const answer = await this.one(connection, message);
    return answer === undefined ? undefined : guarded(answer);
  }
}

class ProtocolMismatch extends Error {
  constructor(readonly given: string) {
    super(`this server speaks protocol ${PROTOCOL}; a client of ${given} needs a server of the same major version and at least its minor`);
  }
}

/** An answer that would carry a private key is not sent: an error says why. */
function guarded(answer: Obj): Obj {
  if (!PRIVATE_KEY.test(JSON.stringify(answer))) return answer;
  return { jsonrpc: "2.0", id: answer["id"] ?? null, error: { code: ERRORS.engine, message: "the answer held a private key and was not sent", data: { exit: 5 } } };
}

function exitOf(error: unknown, cancelled = false): number {
  if (cancelled || error instanceof Cancelled || error instanceof ChangeCancelled) return 4;
  if (error instanceof InvalidParams || error instanceof UnknownField) return 2;
  if (error instanceof Conflict || error instanceof RenameRefused || error instanceof Refused) return 5;
  if (error instanceof RunStop) return error.pause ? 4 : 5;
  if (error instanceof Waiting || error instanceof ChangeStopped || error instanceof ChangeBehind) return 3;
  if (error instanceof Locked) return 4;
  return 1;
}

function errorOf(error: unknown, running: Running): Obj {
  const exit = exitOf(error);
  if (error instanceof Cancelled) return { code: ERRORS.cancelled, message: `the call ${running.call} was cancelled: ${error.message}`, data: { exit, cancelled: true, call: running.call, started: running.state !== "queued" } };
  if (error instanceof InvalidParams || error instanceof UnknownField) return { code: ERRORS.params, message: error.message, data: { exit } };
  if (error instanceof ProtocolMismatch) return { code: ERRORS.protocol, message: error.message, data: { exit: 2, server: PROTOCOL } };
  if (error instanceof Conflict) return { code: ERRORS.conflict, message: error.message, data: { exit, artifact: error.artifact, base: error.base, live: error.live } };
  const data = error instanceof RunStop ? { stop: error.code, paused: error.pause } : error instanceof Waiting ? { waiting: error.status, subject: error.subject, questions: error.questions.map((q) => q.id) } : error instanceof ChangeStopped ? { waiting: "needs-human" } : error instanceof ChangeBehind ? { waiting: "behind" } : error instanceof RenameRefused || error instanceof Refused ? { rule: error.rule } : error instanceof Locked ? { paused: true, holder: error.holder } : {};
  return { code: ERRORS.engine, message: (error as Error).message, data: { exit, ...data } };
}
