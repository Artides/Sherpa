import { Refused } from "../refused.js";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import * as api from "../api.js";
import { ChangeStopped, behaviorOf } from "../backport/loop.js";
import { changeLimits, irsOf, loadChange, saveChange, settled, settleRunning, type ChangeRecord } from "../backport/change.js";
import { freezeOrder, type StartInput } from "../change/change.js";
import type { ChangeCount } from "../change/change.js";
import { findApproval } from "../gates/approvals.js";
import { loadBrief, openQuestions } from "../spec/brief.js";
import { allQuestions } from "../questions.js";
import { addTurn, choiceOf, loadTranscript } from "../spec/interview.js";
import { startDelta } from "../spec/delta.js";
import { Paths } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { readLog } from "../ir/operations.js";
import { Workspace } from "../workspace.js";
import { clockNow } from "../clock.js";
import { runCostUsd } from "../metrics.js";
import { editChangedWhy, heldChanged, rehold } from "../backport/hold.js";
import { refuseUnseen, storePacket, textOfObject } from "../change/packets.js";

/**
 * The two flows (0170, 0171): a thin layer over the Change record, which stays the session record of both. Flow A goes from
 * the specification to the code: an interview (a new app, or a new feature of one), a typed intent, or a direct edit of the
 * IR, then G1 when the brief changed, G2 with Verify, the Result (freeze, the code of both targets, G3) and G4. Flow B goes
 * from the code to the specification and back: a diff, the backport, then the same G2, Result and G4. `flowStatus` reads where
 * a flow stands and who must act; `flowNext` runs its one next machine step; the person acts with `flowAnswer`, `flowApprove`
 * and the Change's own acts (intent, resolve, decide, rebase).
 */

/** The shared spine; B adds `diff` and `backport` before `ir`. `freeze`, `generate` and `g3` are run by the signed Result. */
export const PHASES = ["interview", "brief", "g1", "diff", "backport", "ir", "g2", "freeze", "generate", "g3", "g4", "done"] as const;
export type Phase = (typeof PHASES)[number];

/** A question a person answers, wherever it comes from: the interviewer, the diff reader, a divergence, the reviser, G2's guesses. */
export interface FlowQuestion {
  id: string;
  /** Who asks: interviewer, reader, divergence, exception, reviser, brief, or a gate's judge (the G2 stream fills its open guesses here). */
  by: string;
  question: string;
  options?: string[];
  default?: string;
  /** The elements or statements it is about, by ID. */
  about?: string[];
}

export interface Waiting {
  /** person: any person of the project (there are no roles: P-C, 0178); machine: the engine's own next step. */
  who: "person" | "machine";
  /** What is asked: answer, intent, approve, resolve, decide, rebase, unblock. */
  what: string;
  /** The method that does it. */
  act: string;
  /** What it is about: the brief, the IR, the Change. */
  subject?: string;
  /** For `approve`: what is signed (brief, behavior, result) and the hash of the packet shown. */
  approve?: "brief" | "behavior" | "result";
  packet?: string;
  questions?: FlowQuestion[];
  /** Why the flow waits, in words, when nothing else says it. */
  why?: string;
}

export interface FlowStatus {
  id: string;
  mode: "create" | "spec" | "code";
  flow: "A" | "B";
  entry: string;
  phase: Phase;
  /** The step the flow is at: the machine step `flowNext` runs, or the act a person is asked for. */
  step: string;
  waiting: Waiting | null;
  /** The machine step `flowNext` runs, or null when a person must act first or the flow is done. */
  next: string | null;
  /** The record underneath: the same object `change.status` gave, so a 1.0 client reads it where it did. */
  change: ChangeRecord;
  behind?: string;
  count: ChangeCount;
  /** What the flow has spent so far, in dollars at the config's prices, staged runs included (S1-16, OD-11). */
  spentUsd: number;
}

/** Whether the flow goes through the loop of intent, scenarios and Behavior on one IR (an intent, or a backport). */
const loopOf = (c: ChangeRecord): boolean => (c.mode ?? "code") === "code" || c.entry === "intent" || (c.mode === "spec" && c.entry === undefined);
const modeOf = (c: ChangeRecord): FlowStatus["mode"] => c.mode ?? "code";
const done = (c: ChangeRecord, step: string): number => (c.steps ?? []).filter((s) => s === step).length;
const last = (c: ChangeRecord): string | undefined => c.steps?.at(-1);

/** Starts a flow: `flow.start`. Spec mode with an intent records it, signed, at once; the other modes start with no model call. */
export function flowStart(root: string, input: StartInput & { diffFile?: string; intent?: string; key?: string }, now = clockNow()): ChangeRecord {
  const { intent, key, ...rest } = input;
  const mode = rest.mode ?? "code";
  const spec = mode === "spec" && rest.ir !== undefined && rest.irs === undefined;
  const change = api.changeStart(root, { ...rest, ...(intent !== undefined && !spec && mode !== "create" ? { given: intent } : {}), ...(mode === "create" && intent !== undefined && rest.request === undefined ? { request: intent } : {}) }, now);
  const work = change.worktree ?? root;
  const request = rest.request ?? (mode === "create" ? intent : undefined);
  if (change.entry === "interview" && request && !loadTranscript(work, transcriptOf(change))) addTurn(work, transcriptOf(change), "developer", request);
  if (change.entry === "interview-delta") {
    // The next transcript of the brief's chain, numbered on (0172).
    const latest = loadChange(work, change.id);
    latest.transcript = startDelta(work, change.brief!, request!);
    saveChange(work, latest);
    return latest;
  }
  if (spec && intent !== undefined && change.entry === "intent") return api.changeIntent(work, change.id, intent, { ...(key ? { key } : {}) }, now);
  return change;
}

/** The transcript a flow's interview writes: the brief's own for a creation; a new one per incremental interview (0172). */
export function transcriptOf(c: ChangeRecord): string {
  return c.entry === "interview-delta" ? c.transcript! : c.brief!;
}

/** The steps that read the person's code: they wait when the edit changed since the flow started (S1-05). */
const READS_CODE = new Set(["check", "result-packet", "result"]);

/** Where a flow stands, who must act, and its one next machine step. Reads only: a base that moved is said, not recorded (S1-03). */
export function flowStatus(root: string, id: string, now = clockNow()): FlowStatus {
  const status = statusOf(root, id, now);
  const c = status.change;
  const reads = (status.next !== null && READS_CODE.has(status.next)) || status.waiting?.approve === "result";
  if (!reads || !c.held) return status;
  const changed = heldChanged(root, c);
  if (changed.length === 0) return status;
  return { ...status, step: "edit-changed", next: null, waiting: { who: "person", what: "unblock", act: "flow.next", subject: id, why: editChangedWhy(changed) } };
}

function statusOf(root: string, id: string, now: Date): FlowStatus {
  const seen = api.changeStatus(root, id, now);
  const c = seen.change;
  const mode = modeOf(c);
  const spentUsd = runCostUsd(root, id);
  const at = (phase: Phase, step: string, next: string | null, waiting: Waiting | null = null): FlowStatus => ({
    id,
    mode,
    flow: mode === "code" ? "B" : "A",
    entry: c.entry ?? (mode === "code" ? "diff" : "intent"),
    phase,
    step,
    waiting,
    next,
    change: c,
    ...(seen.behind ? { behind: seen.behind } : {}),
    count: seen.count,
    spentUsd,
  });
  // A parked flow keeps its drafts and files; a person resumes it (S1-14, OD-15).
  if (c.status === "parked") return at(phaseBefore(c), "parked", null, { who: "person", what: "resume", act: "flow.resume", subject: id, why: `${id} is parked: it keeps its drafts and files until it is resumed or closed` });
  // The stub of a flow that lives in a worktree (S1-10): it holds what the flow holds, and its steps are taken there.
  if (c.status === "elsewhere") return at(phaseBefore(c), "elsewhere", null, { who: "person", what: "unblock", act: "flow.status", subject: id, why: `this flow lives in ${c.worktree}; open a server there (sherpa serve --root ${c.worktree})` });
  if (c.status === "behind" || seen.behind) return at(phaseBefore(c), "rebase", null, { who: "person", what: "rebase", act: "flow.rebase", subject: id, why: seen.behind ?? "the base moved" });
  if (c.status === "done" || c.status === "closed") return at("done", "done", null);
  if (c.status === "exception") return at(mode === "code" ? "backport" : "g2", "decide", null, { who: "person", what: "decide", act: "flow.decide", subject: id, ...(c.exception ? { why: c.exception.reasons.join("; ") } : {}) });
  if (c.status === "result") return at("g4", "ready", "ready");
  if (["ready", "token", "neutral"].includes(c.status)) {
    if (c.asked?.what === "result") return at("g2", "approve", null, { who: "person", what: "approve", act: "flow.approve", approve: "result", packet: c.asked.packet, subject: id });
    return at("g2", "result-packet", "result-packet", c.cause ? { who: "person", what: "unblock", act: "flow.next", subject: id, why: c.cause } : null);
  }
  if (mode === "code") return codeStatus(root, c, at);
  return specStatus(root, c, at);
}

type At = (phase: Phase, step: string, next: string | null, waiting?: Waiting | null) => FlowStatus;

function phaseBefore(c: ChangeRecord): Phase {
  const before = c.before ?? "open";
  if (before === "result" || before === "done") return "g4";
  if (["ready", "token", "neutral"].includes(before)) return "g2";
  return c.mode === "code" ? "backport" : "ir";
}

function codeStatus(root: string, c: ChangeRecord, at: At): FlowStatus {
  const open = (by: string): FlowQuestion[] => c.questions.filter((q) => q.by === by && q.answer === undefined).map((q) => ({ id: q.id, by: q.by, question: q.question, options: q.options, default: q.default, ...(q.about?.length ? { about: q.about } : {}) }));
  switch (c.status) {
    case "open": {
      if (c.reads.length === 0) return at("diff", "read", "read");
      const questions = open("reader");
      if (questions.length > 0) return at("diff", "answer", null, { who: "person", what: "answer", act: "flow.answer", subject: c.id, questions });
      return at("backport", "intent", null, { who: "person", what: "intent", act: "flow.intent", subject: c.ir });
    }
    case "intent":
      return at("backport", "scenarios", "scenarios");
    case "scenarios":
      return behaviorWait(root, c, "backport", at);
    case "behavior":
      // No draft (a neutral intent, or no scenario kept): nothing to revise, the checks on the code decide (neutral or not).
      if (Workspace.load(root).file(c.ir)?.data["status"] === "frozen") return at("backport", "check", "check");
      return at("backport", "revise", "revise");
    case "revised":
      return at("backport", "check", "check");
    case "diverged":
    case "disagree": {
      const questions = open("divergence");
      if (questions.length > 0) return at("backport", "resolve", null, { who: "person", what: "resolve", act: "flow.resolve", subject: c.id, questions });
      return at("backport", "revise", "revise");
    }
  }
  return at("backport", c.status, null, { who: "person", what: "unblock", act: "flow.show", subject: c.id, why: `${c.id} is ${c.status}` });
}

function behaviorWait(root: string, c: ChangeRecord, phase: Phase, at: At): FlowStatus {
  try {
    const packet = behaviorOf(root, c.id);
    return at(phase, "approve", null, { who: "person", what: "approve", act: "flow.approve", approve: "behavior", packet: packet.hash, subject: c.ir });
  } catch (error) {
    // No scenario discriminates: the person says the intent again, or what the change is.
    return at(phase, "intent", null, { who: "person", what: "intent", act: "flow.intent", subject: c.ir, why: (error as Error).message });
  }
}

/** What a flow asks when no proposed scenario told its intent apart from what the app does now (S1-11). */
const STALL: FlowQuestion = {
  id: "intent-again",
  by: "stall",
  question: "No proposed scenario tells your intent apart from what the app does now. Say it again, or say what a user should see differently.",
  options: [],
  default: "",
};

function specStatus(root: string, c: ChangeRecord, at: At): FlowStatus {
  if (c.entry === "interview" || c.entry === "interview-delta") {
    if (c.status === "open") {
      const interview = interviewStatus(root, c, at);
      if (interview) return interview;
    }
  } else if (c.entry === "refactor") {
    // The engine makes the refactor, with no model call (S1-18); the drafts then go through Verify like any other.
    if (c.status === "open") return at("ir", "refactor", "refactor");
  } else if (c.entry === "intent" || (c.entry === undefined && c.mode === "spec")) {
    if (c.status === "open") return at("interview", "intent", null, { who: "person", what: "intent", act: "flow.intent", subject: c.ir });
    if (c.status === "intent") return at("ir", "scenarios", "scenarios");
    if (c.status === "scenarios") return behaviorWait(root, c, "ir", at);
    if (c.status === "behavior") {
      // No proposed scenario told the intent apart (S1-11, C-9, OD-9): there is no draft to revise, so the person says the
      // intent again; it opens a new round, and past the rounds the loop takes, an exception packet.
      if (Workspace.load(root).file(c.ir)?.data["status"] === "frozen") return at("ir", "intent", null, { who: "person", what: "intent", act: "flow.intent", subject: c.ir, questions: [STALL], why: STALL.question });
      return at("ir", "revise", "revise");
    }
  }
  if (c.status === "revised" || c.status === "behavior") {
    // One load of the project for what follows (S0-07).
    const ws = Workspace.load(root);
    const reviser = reviserQuestions(root, c, ws);
    if (reviser.length > 0) return at("g2", "answer", null, { who: "person", what: "answer", act: "question.close", subject: c.ir, questions: reviser });
    if (c.mode === "create" || c.entry === "interview-delta") {
      const features = irsOf(c).filter((x) => ws.file(x)?.kind === "feature" && !ws.frozen.has(x));
      if (features.length > 0 && done(c, "scenarios") === 0) return at("ir", "scenarios", "scenarios");
    }
    const verified = c.verify && irsOf(c).some((x) => ws.file(x) && ws.file(x)!.data["status"] !== "frozen") && last(c) === "verify";
    if (verified && !c.verify!.ok) {
      if (done(c, "revise") >= changeLimits(ws).revisions) return at("g2", "unblock", null, { who: "person", what: "unblock", act: "flow.show", subject: c.id, why: `Verify blocks: ${c.verify!.blocking.map((b) => b.message).join("; ")}; the reviser had its ${changeLimits(ws).revisions} attempts` });
      return at("g2", "revise", "revise");
    }
    return at("g2", "verify", "verify");
  }
  return at("ir", c.status, null, { who: "person", what: "unblock", act: "flow.show", subject: c.id, why: `${c.id} is ${c.status}` });
}

/** The questions about the flow's drafts that wait for a person (the reviser's; G2's guesses, 0160): they close before Verify goes on. */
function reviserQuestions(root: string, c: ChangeRecord, ws: Workspace): FlowQuestion[] {
  const mine = new Set(irsOf(c));
  return allQuestions(root, clockNow(), ws)
    .filter((q) => q.subject.kind === "ir" && mine.has(q.subject.id) && (q.status === "open" || q.status === "parked"))
    .map((q) => ({ id: q.id, by: "reviser", question: q.question, ...(q.options?.length ? { options: q.options } : {}), default: q.default, about: [q.subject.id] }));
}

function interviewStatus(root: string, c: ChangeRecord, at: At): FlowStatus | undefined {
  const briefId = c.brief!;
  const transcript = loadTranscript(root, transcriptOf(c));
  const brief = loadBrief(root, briefId);
  const written = brief !== undefined && briefCovers(root, brief.data, c);
  if (!written) {
    const turn = transcript?.turns.at(-1);
    if (turn && turn["by"] === "interviewer") {
      const question: FlowQuestion = { id: `T-${turn["n"]}`, by: "interviewer", question: String(turn["text"]), ...(asArray<string>(turn["options"]).length > 0 ? { options: asArray<string>(turn["options"]) } : {}), ...(typeof turn["default"] === "string" ? { default: turn["default"] } : {}) };
      return at("interview", "answer", null, { who: "person", what: "answer", act: "flow.answer", subject: briefId, questions: [question] });
    }
    return at("interview", "interview", "interview");
  }
  if (brief!.diagnostics.length > 0) return at("brief", "unblock", null, { who: "person", what: "unblock", act: "flow.show", subject: briefId, why: `the brief does not pass its checks: ${brief!.diagnostics.map((d) => `${d.ruleId} ${d.message}`).join("; ")}` });
  if (!findApproval(root, "G1", briefId, brief!.hash)) {
    if (c.asked?.what === "brief") return at("g1", "approve", null, { who: "person", what: "approve", act: "flow.approve", approve: "brief", packet: c.asked.packet, subject: briefId });
    if (c.cause && last(c) === "g1") {
      const questions = openQuestions(root, brief!).map((q) => ({ id: String(q["id"]), by: "brief", question: String(q["question"]), ...(q["default"] ? { default: String(q["default"]) } : {}), about: asArray<string>(q["about"]) }));
      return at("g1", "unblock", "g1", { who: "person", what: questions.length > 0 ? "answer" : "unblock", act: questions.length > 0 ? "question.close" : "flow.next", subject: briefId, why: c.cause, ...(questions.length > 0 ? { questions } : {}) });
    }
    return at("g1", "g1", "g1");
  }
  return at("ir", "write", "write");
}

/** Whether the brief was written from the flow's transcript: the brief's own (a creation), or a link of its chain (0172). */
function briefCovers(root: string, data: Obj, c: ChangeRecord): boolean {
  const path = new Paths(root).interview(transcriptOf(c)).slice(root.length + 1);
  const all = [data["interview"], ...asArray<Obj>(data["interviews"])].filter((x): x is Obj => x !== undefined);
  return all.some((t) => t["path"] === path);
}

export interface NextResult {
  ran: string | null;
  result?: unknown;
  status: FlowStatus;
}

/** Runs the one next machine step of a flow, and says where it stands after it. Nothing runs while a person must act. */
export async function flowNext(session: api.Session, id: string, choice: { fate?: "absorbed" | "discarded" | "platform-only"; reason?: string; confirm?: boolean } = {}): Promise<NextResult> {
  const now = session.now?.() ?? clockNow();
  let before = flowStatus(session.root, id, now);
  // A parked flow is resumed by its next step (S1-14): it goes back to the decision it parked at.
  if (before.step === "parked") return { ran: "resume", status: flowResume(session.root, id, now) };
  // The person confirms that the edit as it is now is the flow's (S1-05): its bytes are held again, and the step runs.
  if (before.step === "edit-changed" && choice.confirm) {
    const latest = loadChange(session.root, id);
    latest.held = rehold(session.root, latest);
    saveChange(session.root, latest);
    before = flowStatus(session.root, id, now);
  }
  // A person who changes the fate before signing asks for another Result packet: it is staged again (S1-07).
  const refate = before.waiting?.approve === "result" && choice.fate !== undefined && choice.fate !== before.change.asked?.fate;
  const step = refate ? "result-packet" : before.next;
  if (!step || (before.waiting && before.waiting.what !== "unblock" && !refate)) return { ran: null, status: before };
  // A cap the project set is checked before every step, whatever it is (S1-16); with none, nothing stops for money.
  api.changeCaps(session.root, id);
  const s: api.Session = { ...session, runId: id };
  // The step is recorded as running before it starts (S1-00): a step that did its work and stopped before it was marked done is
  // marked when the flow has moved on; one that stopped before its work ends runs again, and is marked once.
  const pending = loadChange(session.root, id);
  const taken = tookBriefApproval(session.root, pending);
  // The same step still marked running: it stopped part way, and runs again.
  const resumed = pending.running === step;
  if (pending.running !== step) {
    if (pending.running) pending.steps = [...(pending.steps ?? []), pending.running];
    pending.running = step;
    saveChange(session.root, pending);
  } else if (taken) saveChange(session.root, pending);
  const c = loadChange(session.root, id);
  const mark = (patch: Partial<ChangeRecord> = {}, cause?: string) => {
    const latest = loadChange(session.root, id);
    // Counted once: a step whose work saved the flow finished was counted in that write.
    const next: ChangeRecord = { ...latest, ...patch, steps: latest.running === step ? [...(latest.steps ?? []), step] : (latest.steps ?? []) };
    delete next.running;
    delete next.asked;
    if (patch.asked) next.asked = patch.asked;
    if (cause) next.cause = cause;
    else delete next.cause;
    saveChange(session.root, next);
  };
  let result: unknown;
  try {
    result = await runStep();
  } catch (error) {
    // A step that ends on purpose (an exception packet, a cap) was not done: it is not marked, as before S1-00.
    if (error instanceof ChangeStopped) {
      const latest = loadChange(session.root, id);
      if (latest.running === step) {
        delete latest.running;
        saveChange(session.root, latest);
      }
    }
    throw error;
  }
  return { ran: step, result, status: flowStatus(session.root, id, session.now?.() ?? clockNow()) };

  async function runStep(): Promise<unknown> {
    let result: unknown;
    switch (step) {
      case "interview": {
        if (c.entry === "interview-delta") {
          const out = await api.interviewDeltaRun(s, c.brief!, transcriptOf(c));
          result = out;
          mark({}, out.refused ? `the brief writer's additions were refused: ${out.refused.join("; ")}` : undefined);
        } else {
          result = await api.interviewRun(s, transcriptOf(c), {});
          mark();
        }
        break;
      }
      case "g1": {
        const out = await api.gatePacket(s, "G1", c.brief!);
        result = out;
        if (out.packetHash) {
          storePacket(session.root, id, out.packetHash, out.text ?? textOfObject(out.packet), out.packet);
          mark({ asked: { what: "brief", packet: out.packetHash, at: now.toISOString() }, shown: { ...(c.shown ?? {}), g1: now.toISOString() } });
        } else mark({}, `G1 on ${c.brief} is ${out.result.status}: ${out.result.layers.filter((l) => l.status !== "pass").flatMap((l) => l.diagnostics.filter((d) => d.severity === "error").map((d) => d.message)).join("; ") || "it has no packet for a person"}`);
        break;
      }
      case "write": {
        if (c.entry === "interview-delta") {
          const out = await api.irWriteDelta(s, c.brief!, transcriptOf(c));
          result = out;
          if (!out.ok) {
            mark({}, `the IR writer could not propose files the checks accept: ${out.diagnostics.map((d) => `${d.ruleId} ${d.message}`).join("; ")}`);
            break;
          }
          const ws = Workspace.load(session.root);
          const ids = [...out.files, ...out.edited].map((p) => ws.files.find((f) => f.path === p)?.id).filter((x): x is string => x !== undefined);
          const order = freezeOrder(ws, [...new Set(ids)]);
          // The flow's IR: a feature that had a frozen version, else a new feature, else the first file.
          const main = order.find((x) => ws.file(x)!.kind === "feature" && ws.frozen.has(x)) ?? order.find((x) => ws.file(x)!.kind === "feature") ?? order[0]!;
          const previous = ws.frozen.has(main) ? ws.previousFrozen(main, ws.file(main)!.version) : undefined;
          mark({ irs: order, ir: main, from: previous?.version ?? "", status: "revised" });
          break;
        }
        const out = await api.irWrite(s, c.brief!);
        result = out;
        if (!out.ok) {
          mark({}, `the IR writer could not write files the checks accept: ${out.diagnostics.map((d) => `${d.ruleId} ${d.message}`).join("; ")}`);
          break;
        }
        const ws = Workspace.load(session.root);
        const ids = out.files.map((p) => ws.files.find((f) => f.path === p)?.id).filter((x): x is string => x !== undefined);
        const order = freezeOrder(ws, ids);
        mark({ irs: order, ir: order.find((x) => ws.file(x)!.kind === "composition") ?? order.at(-1)!, status: "revised" });
        break;
      }
      case "scenarios": {
        if (loopOf(c)) result = await api.changeScenarios(s, id);
        else {
          const ws = Workspace.load(session.root);
          const out: unknown[] = [];
          // A new feature only: one with a frozen version keeps its locked scenarios.
          for (const ir of irsOf(c).filter((x) => ws.file(x)?.kind === "feature" && ws.file(x)!.data["status"] !== "frozen" && !ws.frozen.has(x))) {
            if (resumed && wroteScenarios(session.root, ws, ir, id)) continue;
            out.push(await api.scenarioPropose(s, ir));
          }
          result = out;
        }
        mark();
        break;
      }
      case "revise": {
        if (loopOf(c)) result = await api.changeRevise(s, id);
        else {
          const ws = Workspace.load(session.root);
          const out: unknown[] = [];
          for (const ir of irsOf(c).filter((x) => ws.file(x) && ws.file(x)!.data["status"] !== "frozen")) out.push(await api.irRevise(s, ir));
          result = out;
        }
        mark();
        break;
      }
      case "verify":
        result = await api.changeVerify(s, id);
        mark();
        break;
      case "read":
        result = await api.changeRead(s, id);
        mark();
        break;
      case "check":
        result = await api.changeCheck(s, id);
        mark();
        break;
      case "result-packet": {
        // A neutral backport's fate is the person's: set aside (the engine's choice), or kept on this platform only.
        const out = await api.changeResultPacket(s, id, choice);
        result = out;
        // The fate the packet was staged with, the engine's choice included: another fate is another packet (S1-07).
        const fate = choice.fate ?? (out.result.fate !== "none" ? out.result.fate : undefined);
        mark({ asked: { what: "result", packet: out.hash, at: now.toISOString(), ...(fate ? { fate } : {}), ...(out.result.reason ? { reason: out.result.reason } : choice.reason ? { reason: choice.reason } : {}) } });
        break;
      }
      case "refactor":
        result = api.changeRefactor(s, id);
        mark();
        break;
      case "ready":
        result = await api.changeReady(s, id);
        mark();
        break;
      default:
        throw new Error(`${id}: no machine step ${step}`);
    }
    return result;
  }
}

/** The person answers what the flow asks: the interviewer's question, or a question of the diff reader. */
export function flowAnswer(root: string, id: string, answer: string, question?: string, now = clockNow()): FlowStatus {
  const status = flowStatus(root, id, now);
  const c = status.change;
  if (status.waiting?.what !== "answer" || status.waiting.act !== "flow.answer") throw new Error(`${id} does not wait for an answer: it is at ${status.phase}, ${status.step}`);
  if (status.phase === "interview") {
    const transcript = loadTranscript(root, transcriptOf(c))!;
    const turn = transcript.turns.at(-1)!;
    if (question !== undefined && question !== `T-${turn["n"]}`) throw new Error(`the open question of ${id} is T-${turn["n"]}, not ${question}`);
    settleRunning(root, id);
    const chose = turn["kind"] === "readback" ? undefined : choiceOf(answer, turn);
    addTurn(root, transcriptOf(c), "developer", answer, chose ? { chose } : {});
  } else {
    const open = status.waiting.questions ?? [];
    const q = question ?? (open.length === 1 ? open[0]!.id : undefined);
    if (!q) throw new Error(`${id} has ${open.length} open questions: name the one you answer`);
    api.changeAnswer(root, id, q, answer, now);
  }
  return flowStatus(root, id, now);
}

/**
 * The person signs what the flow shows: the brief at G1, the Behavior packet, or the Result. One act, by what the flow waits
 * for; `packet` is the hash of the packet the person was shown, and another is refused.
 */
export async function flowApprove(session: api.Session, id: string, packet: string, options: { key?: string; fate?: "absorbed" | "discarded" | "platform-only"; reason?: string } = {}): Promise<FlowStatus> {
  const now = session.now?.() ?? clockNow();
  const status = flowStatus(session.root, id, now);
  const w = status.waiting;
  if (w?.what !== "approve" || !w.approve) throw new Error(`${id} waits for no signature: it is at ${status.phase}, ${status.step}`);
  if (w.packet !== packet) throw new Error(`the packet of ${id} is ${w.packet}, not ${packet}: what you were shown is not what waits; read the flow's status again`);
  settleRunning(session.root, id);
  const c = status.change;
  try {
    await approveWhat(session, id, w.approve, packet, c, options, now);
  } catch (error) {
    // The packet the person was shown is stale (S1-07, C-5): it is dropped, so that "flow next" stages a new one.
    if (error instanceof Refused && error.rule === "packet/stale") {
      const latest = loadChange(session.root, id);
      if (latest.asked?.packet === packet) {
        delete latest.asked;
        saveChange(session.root, latest);
      }
    }
    throw error;
  }
  return flowStatus(session.root, id, now);
}

async function approveWhat(session: api.Session, id: string, what: "brief" | "behavior" | "result", packet: string, c: ChangeRecord, options: { key?: string; fate?: "absorbed" | "discarded" | "platform-only"; reason?: string }, now: Date): Promise<void> {
  if (what === "brief") {
    refuseUnseen(session.root, id, packet);
    const out = await api.gateApprove({ ...session, runId: id }, "G1", c.brief!, packet, options.key);
    if (!out.approval) throw new Error(`G1 on ${c.brief} did not record an approval: ${out.result.status}`);
    const latest = loadChange(session.root, id);
    delete latest.asked;
    latest.g1 = { approval: out.approval.id, hash: out.result.artifactHash, at: now.toISOString() };
    saveChange(session.root, latest);
  } else if (what === "behavior") {
    api.changeBehavior(session.root, id, packet, options.key, now);
  } else {
    // The fate the packet was staged with, unless the person names one (another fate is another packet, refused by its hash).
    const fate = options.fate ?? (c.asked?.fate as typeof options.fate);
    const reason = options.reason ?? c.asked?.reason;
    // A Result that fails changes nothing (S1-02): the packet still waits, and the same act can be given again.
    await api.changeResult({ ...session, runId: id }, id, packet, { ...(options.key ? { key: options.key } : {}), ...(fate ? { fate } : {}), ...(reason ? { reason } : {}) });
    const latest = loadChange(session.root, id);
    delete latest.asked;
    saveChange(session.root, latest);
  }
}

/**
 * Whether this flow's scenario writer already wrote a feature's draft (S1-00). Stopped after that and before the step was marked
 * done, the step runs again: a feature whose log ends with this flow's scenario writer, on the draft's own bytes, is done. Asked
 * again, the writer would read a draft holding its own scenarios: another prompt, so the call would be paid twice. The draft's
 * bytes are checked too: the operation is recorded before the draft is written, and a stop between them leaves it unwritten.
 */
function wroteScenarios(root: string, ws: Workspace, ir: string, run: string): boolean {
  const file = ws.file(ir);
  const path = file && join(root, file.path);
  const last = file && readLog(root, file.path).at(-1);
  return !!path && !!last && last.role === "scenarioWriter" && last.run === run && existsSync(path) && last.to === sha256(readFileSync(path, "utf8"));
}

/**
 * The approval of the brief writes the approval, then the flow's record. Cut between the two (S1-00), the brief is approved and
 * the flow goes on, with a record that does not name the approval: the next step takes it in, as the act would have.
 */
function tookBriefApproval(root: string, c: ChangeRecord): boolean {
  if (c.asked?.what !== "brief" || !c.brief) return false;
  const brief = loadBrief(root, c.brief);
  const approval = brief && findApproval(root, "G1", c.brief, brief.hash);
  if (!approval || c.g1?.approval === approval.id) return false;
  delete c.asked;
  c.g1 = { approval: approval.id, hash: approval.artifactHash, at: approval.at };
  return true;
}

/** Whether a flow's interview transcript exists: for the IDE's tree. */
export function hasTranscript(root: string, c: ChangeRecord): boolean {
  return c.brief !== undefined && existsSync(new Paths(root).interview(transcriptOf(c)));
}

/** Resumes a parked flow (S1-14, OD-15): it goes back to the decision it parked at, with its drafts and files as they are. */
export function flowResume(root: string, id: string, now = clockNow()): FlowStatus {
  const c = loadChange(root, id);
  settled(c);
  if (c.status !== "parked") throw new Error(`${id} is ${c.status}, not parked: there is nothing to resume`);
  c.status = c.before ?? "exception";
  delete c.before;
  c.outcome = `resumed: ${id} waits again for the decision it was parked at`;
  saveChange(root, c);
  return flowStatus(root, id, now);
}
