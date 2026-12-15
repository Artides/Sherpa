import { Refused } from "../refused.js";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import * as api from "../api.js";
import { ChangeStopped, behaviorOf } from "../backport/loop.js";
import { changeLimits, irsOf, loadChange, saveChange, settled, settleRunning, type ChangeRecord } from "../backport/change.js";
import { freezeOrder, type StartInput } from "../change/change.js";
import type { ChangeCount } from "../change/change.js";
import { briefConfirmed, briefEntry } from "../gates/confirmations.js";
import { signAnswer } from "../answers.js";
import { actKey } from "../signing.js";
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
import { loadFindings, upheldWaiting, waitingOnPerson, type Finding } from "../gates/findings.js";
import { fixOf } from "../change/failure.js";
import { askEvaluator, greenLightReady } from "../change/ready.js";

/**
 * The two flows (0170, 0171): a thin layer over the Change record, which stays the session record of both. Flow A goes from
 * the specification to the code: an interview (a new app, or a new feature of one), a typed intent, or a direct edit of the
 * IR, then G1 when the brief changed, G2 with Verify, the green light (freeze, the code of both targets, G3) and G4. Flow B
 * goes from the code to the specification and back: a diff, the backport, then the same G2, green light and G4. `flowStatus`
 * reads where a flow stands and who must act; `flowNext` runs its one next machine step. The person answers (`flowAnswer`, the
 * Change's own acts: intent, resolve, decide, rebase), confirms the brief and the scenarios (`flowConfirm`), and gives one
 * approval, the green light (`flowGreenLight`, 0183): after it only programs run.
 */

/** The shared spine; B adds `diff` and `backport` before `ir`. `freeze`, `generate` and `g3` are run by the green light (0183). */
export const PHASES = ["interview", "brief", "g1", "diff", "backport", "ir", "g2", "green-light", "freeze", "generate", "g3", "g4", "done"] as const;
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
  /** A judge's question (S2-02): where `finding.decide` finds it, the gate and the file it was raised on. */
  gate?: string;
  artifact?: string;
  /** A judge's question (S2-02): which judge raised it, with which check, on which element, on what evidence, and why it did not block. */
  judged?: { judge: string; check: string; element: string; evidence: Finding["evidence"]; advisoryWhy?: string };
}

/** The two answers to a judge's question (S2-02): keep the IR as it is, saying what answers the finding, or have it changed. */
export const JUDGE_OPTIONS = ["keep: the IR is right as it is (dismiss, with what answers it: \"answered by …\")", "change: the IR must change (uphold, with what to change)"];

/**
 * What the judges of G2 ask a person about the flow's drafts and nobody answered (S2-02, 0160): the guesses of the probe, the
 * findings that do not block, and the blocking ones past the rounds. They close with `finding.decide` before the green light.
 */
export function judgeQuestions(root: string, c: ChangeRecord, ws: Workspace): FlowQuestion[] {
  return drafts(c, ws).flatMap((ir) =>
    waitingOnPerson(loadFindings(root, "G2", ir)).map((f) => ({
      id: f.id,
      by: f.question ? "g2.guess" : f.ask ? "g2.finding" : "g2.escalated",
      question: judgeText(f),
      options: JUDGE_OPTIONS,
      ...(f.ask ? { default: JUDGE_OPTIONS[f.ask.proposed === "change" ? 1 : 0]! } : {}),
      about: [f.ask?.about ?? ir, f.element],
      gate: "G2",
      artifact: ir,
      judged: { judge: f.layer, check: f.check, element: f.element, evidence: f.evidence, ...(f.advisoryWhy ? { advisoryWhy: f.advisoryWhy } : {}) },
    })),
  );
}

/** A finding said for the person: what the judge found, where, and the words it rests on. */
function judgeText(f: Finding): string {
  const quote = f.evidence.quote ?? f.evidence.detail;
  return `${f.message}${quote ? ` (it rests on: “${quote}”${f.evidence.verified ? "" : ", which a program did not find where the judge says"})` : ""}`;
}

/** The flow's drafts: the IRs it changes that are not frozen. */
function drafts(c: ChangeRecord, ws: Workspace): string[] {
  return irsOf(c).filter((x) => ws.file(x) !== undefined && ws.file(x)!.data["status"] !== "frozen");
}

/** Whether a person had a finding on the flow's drafts changed and the reviser has not done it yet (S2-02). */
function judgeChanges(root: string, c: ChangeRecord, ws: Workspace): boolean {
  return drafts(c, ws).some((ir) => loadFindings(root, "G2", ir).some((f) => upheldWaiting(f)));
}

export interface Waiting {
  /** person: any person of the project (there are no roles: P-C, 0178); machine: the engine's own next step. */
  who: "person" | "machine";
  /** What is asked: answer, intent, confirm, green-light, resolve, decide, resume, rebase, unblock. */
  what: string;
  /** The method that does it. */
  act: string;
  /** What it is about: the brief, the IR, the Change. */
  subject?: string;
  /** For `confirm`: what the person confirms, a recorded answer (the brief, the scenarios); `packet` is the hash shown (0183). */
  confirm?: "brief" | "scenarios";
  /** For `confirm` and `green-light`: the hash of the packet shown. */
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
const READS_CODE = new Set(["check", "green-light-packet"]);

/** Where a flow stands, who must act, and its one next machine step. Reads only: a base that moved is said, not recorded (S1-03). */
export function flowStatus(root: string, id: string, now = clockNow()): FlowStatus {
  const status = statusOf(root, id, now);
  const c = status.change;
  const reads = (status.next !== null && READS_CODE.has(status.next)) || status.waiting?.what === "green-light";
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
    // An edit the frozen specification holds: before it is kept on one platform or set aside, sherpa proposes how every
    // platform would do it (S2-07), and the person answers.
    if (c.status === "neutral" && c.files.length > 0 && !c.crossplatform) return at("backport", "cross-platform", "cross-platform");
    const proposed = c.questions.filter((q) => q.by === "crossplatform" && q.answer === undefined);
    if (proposed.length > 0)
      return at("backport", "answer", null, { who: "person", what: "answer", act: "flow.answer", subject: c.id, questions: proposed.map((q) => ({ id: q.id, by: q.by, question: q.question, options: q.options, default: q.default, ...(q.about ? { about: q.about } : {}) })) });
    // What the judges ask about the drafts closes before the green light (S2-02): a person keeps the IR, or has it changed.
    const ws = Workspace.load(root);
    // What failed in the staging or after the green light (S2-05): the person says what changes, then the flow goes on from there.
    const failed = c.questions.filter((q) => q.by === "failure");
    const unanswered = failed.filter((q) => q.answer === undefined);
    const unconfirmed = c.questions.filter((q) => q.by === "evaluator" && q.answer === undefined);
    if (unconfirmed.length > 0)
      return at("green-light", "answer", null, {
        who: "person",
        what: "answer",
        act: "flow.answer",
        subject: c.id,
        why: `the green light is not proposed yet: the evaluator could not confirm ${unconfirmed.length === 1 ? "one thing" : `${unconfirmed.length} things`}; say whether each is intended`,
        questions: unconfirmed.map((q) => ({ id: q.id, by: q.by, question: q.question, options: q.options, default: q.default, ...(q.about ? { about: q.about } : {}) })),
      });
    if (unanswered.length > 0) return at("green-light", "answer", null, { who: "person", what: "answer", act: "flow.answer", subject: c.id, questions: unanswered.map((q) => ({ id: q.id, by: q.by, question: q.question, options: q.options, default: q.default, ...(q.about ? { about: q.about } : {}) })) });
    const fix = fixOf(failed.at(-1)?.answer ?? "");
    if ((fix === "hand" || fix === "pack") && !c.asked)
      return at("green-light", "unblock", "green-light-packet", {
        who: "person",
        what: "unblock",
        act: "flow.next",
        subject: c.id,
        why: fix === "hand" ? "change the code people own, then flow.next stages the green light's packet again" : "the pack's owners change the pack, then flow.next stages the green light's packet again",
      });
    // A question of the brief or of the reviser still open closes first: the green light never stages with one (S2-04). A question
    // of the brief that closes at a later gate (G4) closes here too: after the green light only programs run.
    const brief = briefQuestions(root, c, ws);
    if (brief.length > 0) return at("g2", "answer", null, { who: "person", what: "answer", act: "question.close", subject: c.brief!, questions: brief });
    const reviser = reviserQuestions(root, c, ws);
    if (reviser.length > 0) return at("g2", "answer", null, { who: "person", what: "answer", act: "question.close", subject: c.ir, questions: reviser });
    const asking = judgeQuestions(root, c, ws);
    if (asking.length > 0) return at("g2", "answer", null, { who: "person", what: "answer", act: "finding.decide", subject: asking[0]!.artifact!, questions: asking });
    if (judgeChanges(root, c, ws)) return at("g2", "revise", "revise");
    if (c.asked?.what === "green-light") return at("green-light", "green-light", null, { who: "person", what: "green-light", act: "flow.greenLight", packet: c.asked.packet, subject: id });
    return at("green-light", "green-light-packet", "green-light-packet", c.cause ? { who: "person", what: "unblock", act: "flow.next", subject: id, why: c.cause } : null);
  }
  if (mode === "code") return codeStatus(root, c, at);
  return specStatus(root, c, at);
}

type At = (phase: Phase, step: string, next: string | null, waiting?: Waiting | null) => FlowStatus;

function phaseBefore(c: ChangeRecord): Phase {
  const before = c.before ?? "open";
  if (before === "result" || before === "done") return "g4";
  if (["ready", "token", "neutral"].includes(before)) return "green-light";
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
      // A change a person asked for (a cross-platform proposal accepted, S2-07; what failed after the green light, S2-05): the
      // reviser writes it into the draft before the checks on the code read it.
      if (judgeChanges(root, c, Workspace.load(root)) && last(c) !== "revise") return at("backport", "revise", "revise");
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
    return at(phase, "confirm", null, { who: "person", what: "confirm", act: "flow.confirm", confirm: "scenarios", packet: packet.hash, subject: c.ir });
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
    // A change a person asked for (a judge's finding upheld, or what failed after the green light, S2-02, S2-05): the reviser
    // makes it before Verify, whose G2 would otherwise read the draft as it was.
    if (judgeChanges(root, c, ws) && last(c) !== "revise" && done(c, "revise") < changeLimits(ws).revisions) return at("g2", "revise", "revise");
    const verified = c.verify && irsOf(c).some((x) => ws.file(x) && ws.file(x)!.data["status"] !== "frozen") && last(c) === "verify";
    if (verified && !c.verify!.ok) {
      if (done(c, "revise") >= changeLimits(ws).revisions) return at("g2", "unblock", null, { who: "person", what: "unblock", act: "flow.show", subject: c.id, why: `Verify blocks: ${c.verify!.blocking.map((b) => b.message).join("; ")}; the reviser had its ${changeLimits(ws).revisions} attempts` });
      return at("g2", "revise", "revise");
    }
    return at("g2", "verify", "verify");
  }
  return at("ir", c.status, null, { who: "person", what: "unblock", act: "flow.show", subject: c.id, why: `${c.id} is ${c.status}` });
}

/** The open questions of the flow's brief (S2-04): they close before the green light, whatever gate they close at. */
function briefQuestions(root: string, c: ChangeRecord, ws: Workspace): FlowQuestion[] {
  if (!c.brief) return [];
  return allQuestions(root, clockNow(), ws)
    .filter((q) => q.subject.kind === "brief" && q.subject.id === c.brief && (q.status === "open" || q.status === "parked"))
    .map((q) => ({ id: q.id, by: "brief", question: q.question, ...(q.options?.length ? { options: q.options } : {}), default: q.default, about: [q.subject.id] }));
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
  if (!briefConfirmed(root, briefId, brief!.hash)) {
    if (c.asked?.what === "brief") return at("g1", "confirm", null, { who: "person", what: "confirm", act: "flow.confirm", confirm: "brief", packet: c.asked.packet, subject: briefId });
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
  // A person who changes the fate before the green light asks for another packet: it is staged again (S1-07).
  const refate = before.waiting?.what === "green-light" && choice.fate !== undefined && choice.fate !== before.change.asked?.fate;
  const step = refate ? "green-light-packet" : before.next;
  if (!step || (before.waiting && before.waiting.what !== "unblock" && !refate)) return { ran: null, status: before };
  // A cap the project set is checked before every step, whatever it is (S1-16); with none, nothing stops for money.
  api.changeCaps(session.root, id);
  const s: api.Session = { ...session, runId: id };
  // The step is recorded as running before it starts (S1-00): a step that did its work and stopped before it was marked done is
  // marked when the flow has moved on; one that stopped before its work ends runs again, and is marked once.
  const pending = loadChange(session.root, id);
  // The same step still marked running: it stopped part way, and runs again.
  const resumed = pending.running === step;
  if (pending.running !== step) {
    if (pending.running) pending.steps = [...(pending.steps ?? []), pending.running];
    pending.running = step;
    saveChange(session.root, pending);
  }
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
        // A revision a person asked for after Verify passed (S2-02): the flow goes back to its drafts before the reviser runs.
        if (["ready", "token", "neutral"].includes(c.status)) {
          const back = loadChange(session.root, id);
          back.status = "revised";
          saveChange(session.root, back);
        }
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
      case "cross-platform":
        result = await api.changeCrossPlatform(s, id);
        mark();
        break;
      case "check":
        result = await api.changeCheck(s, id);
        mark();
        break;
      case "green-light-packet": {
        // A neutral backport's fate is the person's: set aside (the engine's choice), or kept on this platform only.
        const out = await api.changeResultPacket(s, id, choice);
        result = out;
        // Sherpa proposes the green light only when it is ready (S2-06): what the evaluator could not confirm is asked first,
        // and the packet is staged again once a person answered, so that it says what they answered.
        const readiness = greenLightReady(s.root, loadChange(s.root, id), Workspace.load(s.root), out.result, now);
        if (readiness.ask.length > 0) {
          askEvaluator(s.root, id, readiness.ask);
          mark();
          break;
        }
        // The fate the packet was staged with, the engine's choice included: another fate is another packet (S1-07).
        const fate = choice.fate ?? (out.result.fate !== "none" ? out.result.fate : undefined);
        mark({ asked: { what: "green-light", packet: out.hash, at: now.toISOString(), ...(fate ? { fate } : {}), ...(out.result.reason ? { reason: out.result.reason } : choice.reason ? { reason: choice.reason } : {}) } });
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
 * The person confirms what the flow shows (0183): the brief at G1, or the scenarios of a round (what Behavior was). A recorded
 * answer bound to the packet shown, not an approval; `packet` is its hash, and another is refused.
 */
export async function flowConfirm(session: api.Session, id: string, packet: string, options: { key?: string } = {}): Promise<FlowStatus> {
  const now = session.now?.() ?? clockNow();
  const status = flowStatus(session.root, id, now);
  const w = status.waiting;
  if (w?.what !== "confirm" || !w.confirm) throw new Error(`${id} waits for no confirmation: it is at ${status.phase}, ${status.step}`);
  if (w.packet !== packet) throw new Error(`the packet of ${id} is ${w.packet}, not ${packet}: what you were shown is not what waits; read the flow's status again`);
  settleRunning(session.root, id);
  const c = status.change;
  try {
    if (w.confirm === "brief") await confirmBrief(session, id, packet, c, options.key, now);
    else api.changeBehavior(session.root, id, packet, options.key, now);
  } catch (error) {
    dropStale(session.root, id, packet, error);
    throw error;
  }
  return flowStatus(session.root, id, now);
}

/** The brief, confirmed as G1 shows it now: G1 runs again (its calls cached), and the answer is kept with the flow (0183). */
async function confirmBrief(session: api.Session, id: string, packet: string, c: ChangeRecord, key: string | undefined, now: Date): Promise<void> {
  refuseUnseen(session.root, id, packet);
  const out = await api.gatePacket({ ...session, runId: id }, "G1", c.brief!);
  if (out.packetHash !== packet) throw new Refused("packet/stale", `packet/stale: the brief's packet of ${id} is ${out.packetHash ?? out.result.status}, not ${packet}: what you were shown is not what G1 shows now; it is staged again with "flow next"`);
  const brief = loadBrief(session.root, c.brief!)!;
  const answer = signAnswer(session.root, briefEntry(id, { id: c.brief!, hash: brief.hash, packet }), actKey(session.root, key), now);
  const latest = loadChange(session.root, id);
  delete latest.asked;
  latest.confirmed = { ...(latest.confirmed ?? {}), brief: { id: c.brief!, hash: brief.hash, packet, by: String(answer["by"]), at: String(answer["at"]), ...(answer["author"] ? { author: String(answer["author"]) } : {}), ...(answer["signer"] ? { signer: String(answer["signer"]), signature: String(answer["signature"]) } : {}) } };
  saveChange(session.root, latest);
}

/**
 * The flow's one approval, its green light (0183, P-A): given on the packet shown, it freezes the flow's IRs and lets the engine
 * write the code; programs decide everything after it. A green light that fails changes nothing (S1-02): its packet still
 * waits, and the same act can be given again.
 */
export async function flowGreenLight(session: api.Session, id: string, packet: string, options: { key?: string; fate?: "absorbed" | "discarded" | "platform-only"; reason?: string } = {}): Promise<FlowStatus> {
  const now = session.now?.() ?? clockNow();
  const status = flowStatus(session.root, id, now);
  if (status.waiting?.what !== "green-light") throw new Error(`${id} does not wait for its green light: it is at ${status.phase}, ${status.step}`);
  if (status.waiting.packet !== packet) throw new Error(`the packet of ${id} is ${status.waiting.packet}, not ${packet}: what you were shown is not what waits; read the flow's status again`);
  settleRunning(session.root, id);
  const c = status.change;
  // The fate the packet was staged with, unless the person names one (another fate is another packet, refused by its hash).
  const fate = options.fate ?? (c.asked?.fate as typeof options.fate);
  const reason = options.reason ?? c.asked?.reason;
  try {
    await api.changeGreenLight({ ...session, runId: id }, id, packet, { ...(options.key ? { key: options.key } : {}), ...(fate ? { fate } : {}), ...(reason ? { reason } : {}) });
  } catch (error) {
    dropStale(session.root, id, packet, error);
    throw error;
  }
  const latest = loadChange(session.root, id);
  delete latest.asked;
  saveChange(session.root, latest);
  return flowStatus(session.root, id, now);
}

/** A packet the person was shown that is stale (S1-07, C-5) is dropped, so that "flow next" stages a new one. */
function dropStale(root: string, id: string, packet: string, error: unknown): void {
  if (!(error instanceof Refused) || error.rule !== "packet/stale") return;
  const latest = loadChange(root, id);
  if (latest.asked?.packet === packet) {
    delete latest.asked;
    saveChange(root, latest);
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
