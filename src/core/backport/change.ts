import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { readLock } from "../generate/write.js";
import { planTarget } from "../generate/plan.js";
import { writeText, writeYaml } from "../store.js";
import { asArray, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { runHash, runsOf, sharedRun } from "./text.js";
import type { Refactor } from "../change/refactor.js";

/**
 * A change backported from code into the IR (plan 2.4): its record, `.sherpa/changes/<CH-n>.yaml`, written by the engine only.
 * It holds what the loop needs between the steps a person takes: the diff, the reader's questions and the person's answers,
 * the intent, the Behavior signature, the rounds with their checks and divergences, and the outcome. M13 makes it the Change.
 */

export type ChangeStatus = "open" | "intent" | "scenarios" | "behavior" | "revised" | "diverged" | "disagree" | "ready" | "neutral" | "exception" | "closed" | "token" | "result" | "behind" | "done" | "elsewhere" | "parked";

/** The IR files a Change makes or changes: its list, or its one IR. */
export const irsOf = (change: ChangeRecord): string[] => change.irs ?? [change.ir];

/**
 * The statuses in which a change no longer holds its IR: another may start on it, and a freeze is not refused because of it
 * (S1-09, C-7). A flow waiting for its Result (`ready`, `neutral`, `token`) or between its Result and G4 (`result`) still
 * holds it.
 */
export const RELEASES_IR: readonly ChangeStatus[] = ["closed", "done"];

/** The change that holds an IR open, if any, other than `except`. */
export function holderOf(root: string, irId: string, except?: string): ChangeRecord | undefined {
  return listChanges(root).find((c) => c.id !== except && irsOf(c).includes(irId) && !RELEASES_IR.includes(c.status));
}

export interface ReaderQuestion {
  question: string;
  options: string[];
  default: string;
  /** The IR elements the question is about, by ID. */
  about: string[];
  /** The lines of the diff it cites, as `path:line` of the file after the change. */
  cites: string[];
}

export interface ChangeQuestion {
  id: string;
  /** failure: a program failed after the green light, or while its packet was staged (S2-05). */
  by: "reader" | "divergence" | "exception" | "failure" | "evaluator" | "crossplatform";
  /** On a failure question about code people own (S2-05, T2): which file. */
  hand?: { target: string; path: string };
  /** evaluator: a condition of the policy it could not confirm on a staged packet (S2-06). */
  evaluator?: { ir: string; version: string; condition: string };
  question: string;
  options: string[];
  default: string;
  /** For a reader's question. */
  about?: string[];
  cites?: string[];
  /** For a divergence: the cause of its group. */
  group?: string;
  answer?: string;
  answeredAt?: string;
}

export interface Divergence {
  scenario: string;
  step: number;
  /** The screen and state before the step, and what the step did. */
  before: { screen: string; state: string };
  action: string;
  /** The fields that differ, first the one the group is keyed on. */
  fields: string[];
  expected: unknown;
  observed: unknown;
}

export interface DivergenceGroup {
  cause: string;
  divergences: Divergence[];
  question: string;
  status: "open" | "code" | "intent" | "platform";
}

export interface CheckRecord {
  at: string;
  /** C1 in the interpreter: the new scenarios that fail on the last frozen version, and those that do not. */
  c1: { discriminating: string[]; notDiscriminating: string[] };
  /** C2: the new scenarios on the code with the draft's vectors; C3: the existing ones. */
  c2: { passed: string[]; failed: string[] };
  c3: { passed: string[]; failed: string[] };
  /** The walks of the draft on the code. */
  walks: { passed: number; failed: string[] };
  /** Where the code stopped before the tests: format, rules, lint or build. */
  stage?: string;
  problems?: string[];
  machineMs: number;
}

export interface Round {
  n: number;
  intent: string;
  proposals: number;
  added: string[];
  dropped: string[];
  refused: string[];
  behavior?: { hash: string; by: string; at: string; author?: string; signer?: string; signature?: string; scenarios: string[] };
  revisions: number;
  check?: CheckRecord;
  groups: DivergenceGroup[];
}

export interface ChangeRecord {
  id: string;
  target: string;
  ir: string;
  /** The version of the IR the change starts from: its last frozen one. */
  from: string;
  opened: string;
  /** reader: the diff reader reads the diff (2.4); blind: it reads the IR and the intent only (4.2, arm a). */
  arm: "reader" | "blind";
  /** The intent the change came with, when it came with one (a one-line intent of E1). */
  given?: string;
  files: string[];
  status: ChangeStatus;
  reads: { n: number; at: string; kept: number; refused: string[]; withheld: string[] }[];
  questions: ChangeQuestion[];
  intent?: { text: string; decision: string; neutral: boolean; at: string };
  rounds: Round[];
  exception?: { reasons: string[]; packet: string; hash: string; decided?: { choice: string; by: string; at: string } };
  outcome?: string;
  /** What stopped the change, by the step that stopped (4.2, the cause of a failure). */
  cause?: string;
  /** M13 (0110–0114): the Change. Every field below is optional, so a record of M8 reads as a Change in Code mode. */
  mode?: "code" | "spec" | "create";
  /**
   * How the flow was entered (0170): an interview (a new app), an incremental interview on an existing app, a direct edit of
   * the IR (a draft the person made with the engine's operations), a typed intent on a frozen feature, or a diff of the code.
   */
  entry?: "interview" | "interview-delta" | "drafts" | "intent" | "refactor" | "diff";
  /** A refactor proposed by a person (S1-18): the engine makes it with no model call as the flow's IR step. */
  refactor?: Refactor;
  /** The IR files the flow makes or changes, in the order they freeze; absent: `ir` alone. */
  irs?: string[];
  /** The brief the flow's interview writes or adds to. */
  brief?: string;
  /** An incremental interview's transcript, `<brief>.<n>` (0172). */
  transcript?: string;
  /** What the person confirmed (0183): recorded answers bound to the packet shown, not approvals. The scenarios' are in `rounds`. */
  confirmed?: { brief?: BriefConfirmation };
  /** The packet the flow last staged for a person, by what it is for: the brief to confirm, or the green light (0183). */
  asked?: { what: "brief" | "green-light"; packet: string; at: string; fate?: string; reason?: string };
  /** The machine steps of the flow done, in order (`flow.next`): what the next step is read from. */
  steps?: string[];
  /** The machine step `flow.next` started and has not marked done (S1-00): what a stop in the middle of a step leaves. */
  running?: string;
  base?: ChangeBase;
  /** The branch the Change works on, and its worktree when it has one. */
  branch?: string;
  worktree?: string;
  /** The person's files of an in-place code flow and the hash each had at its start (S1-05): held until its Result or close. */
  held?: Record<string, string>;
  /** The rung of the ladder the Change took (5.1); `create` for flow A's first time (the Result of a new app). Flow A on
   *  an existing app (`spec`) records no route. */
  route?: "token" | "platform-only" | "backport" | "neutral" | "create";
  ladder?: { rung: string; outcome: "taken" | "refused" | "unavailable"; why?: string }[];
  token?: { file: string; edits: { token: string; before: Obj; after: Obj }[]; before: string; after: string };
  verify?: VerifyRecord;
  /** What the cross-platform proposal said on a neutral edit (S2-07). */
  crossplatform?: import("./crossplatform.js").CrossPlatform;
  result?: ResultRecord;
  /** When each packet was shown and each question asked, by key: what human minutes are counted from. */
  shown?: Record<string, string>;
  /** Decisions that no longer count, and why: the base moved under them. */
  voided?: { what: string; at: string; why: string; approvals?: string[] }[];
  /** The versions this Change froze, `id@version`: its own work, never a move of its base. */
  made?: string[];
  /** The status the Change was in when it fell behind: where a rebase takes it back. */
  before?: ChangeStatus;
}

/** What a Change started from: the frozen IRs, and in a git repository the branch and commit it was made from. */
export interface ChangeBase {
  at: string;
  /** `id@version` → hash, for every frozen version in the project when the Change started. */
  frozen: Record<string, string>;
  branch?: string;
  commit?: string;
}

export interface VerifyRecord {
  at: string;
  /** The hash of the IR the checks ran on. */
  hash: string;
  ok: boolean;
  /** Deterministic: they block. */
  blocking: { check: string; message: string }[];
  /** The judges' findings: advisory, with whether a program checked their evidence. */
  advisory: { id: string; severity: string; message: string; verified: boolean }[];
  machineMs: number;
}

/** The person's confirmation of a brief (0183): a recorded answer, bound to the brief's hash and to the G1 packet shown. */
export interface BriefConfirmation {
  id: string;
  hash: string;
  packet: string;
  by: string;
  at: string;
  author?: string;
  signer?: string;
  signature?: string;
}

export interface ResultRecord {
  hash: string;
  by: string;
  at: string;
  /** The git author of a Result the project did not sign (0179); `signer` and `signature` when it signs. */
  author?: string;
  signer?: string;
  signature?: string;
  /** What the person chose for the hand code: absorbed, kept as a seed, kept as a unit (platform-only), or set aside. */
  fate: string;
  reason?: string;
  /** The green light this decision is (0183): the flow's one approval record. */
  greenLight?: string;
  /** The approvals this decision gave, by ID: the green light alone (0183). */
  approvals: string[];
  /** G3's program verdicts made under it, by ID (S2-05). */
  verdicts?: string[];
  /** The versions the Result froze. */
  frozen: string[];
  applied: boolean;
}

export const changesDir = (root: string): string => join(root, ".sherpa", "changes");
export const changePath = (root: string, id: string): string => join(changesDir(root), `${id}.yaml`);
export const diffPath = (root: string, id: string): string => join(changesDir(root), id, "diff.patch");

export function loadChange(root: string, id: string): ChangeRecord {
  const path = changePath(root, id);
  if (!existsSync(path)) throw new Error(`there is no change ${id}`);
  return parse(readFileSync(path, "utf8")) as ChangeRecord;
}

/** A long step's record changed under it (S1-03, C-16): it saves nothing, and is run again. */
export class ChangeMoved extends Error {}

/** The bytes of a change's record as they are now: what a long step keeps when it loads, to compare before it saves. */
export function recordText(root: string, id: string): string {
  return readFileSync(changePath(root, id), "utf8");
}

/** Saves the change a long step loaded as `seen`, refusing when its record changed while the step ran (S1-03, C-16). */
export function saveChangeFrom(root: string, seen: string, change: ChangeRecord): void {
  if (recordText(root, change.id) !== seen) throw new ChangeMoved(`change/moved: the record of ${change.id} changed while this step ran; nothing was saved, run the step again`);
  saveChange(root, change);
}

/**
 * A person acts only on a flow that waits for them, so the step that asked them did its work: a step still marked running (it
 * stopped after its work, before its mark) is counted now, before the act is recorded. Without this, a step that runs again
 * after the act (another interview round) would be taken for the same run of it, and the finished run would never count (S1-00).
 */
export function settleRunning(root: string, id: string): void {
  const change = loadChange(root, id);
  if (settled(change)) saveChange(root, change);
}

/** The same, on a record the act is about to save: the step is counted in the act's own write. Gives whether it changed. */
export function settled(change: ChangeRecord): boolean {
  if (!change.running) return false;
  change.steps = [...(change.steps ?? []), change.running];
  delete change.running;
  return true;
}

export function saveChange(root: string, change: ChangeRecord): void {
  // A flow saved as finished by its last step's own work counts that step done in the same write (S1-00): there is no later
  // step to fold it in, and a stop just after this write must leave the end a run nobody stopped leaves.
  if (change.running && ["done", "closed", "elsewhere"].includes(change.status)) {
    change = { ...change, steps: [...(change.steps ?? []), change.running] };
    delete change.running;
  }
  writeYaml(changePath(root, change.id), JSON.parse(JSON.stringify(change)), "A change backported from code into the IR (plan 2.4). Written by the engine; never edited by hand.");
}

export function listChanges(root: string): ChangeRecord[] {
  const dir = changesDir(root);
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((n) => /^CH-\d+\.yaml$/.test(n))
    .sort((a, b) => Number(a.slice(3, -5)) - Number(b.slice(3, -5)))
    .map((n) => parse(readFileSync(join(dir, n), "utf8")) as ChangeRecord);
}

export function nextChangeId(root: string): string {
  const n = listChanges(root).reduce((m, c) => Math.max(m, Number(c.id.slice(3))), 0);
  return `CH-${n + 1}`;
}

/** The files a unified diff changes, by their path after the change, relative to the target's root when they are under it. */
export function filesOfDiff(diff: string, root: string): string[] {
  const out = new Set<string>();
  for (const m of diff.matchAll(/^\+\+\+ (?:b\/)?(.+?)\s*$/gm)) if (m[1] !== "/dev/null") out.add(m[1]!.startsWith(`${root}/`) ? m[1]!.slice(root.length + 1) : m[1]!);
  return [...out];
}

/** The IRs whose units the files are, by the target's lock and plan. */
export function irsOfFiles(ws: Workspace, target: string, files: readonly string[]): string[] {
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  const irs = new Set<string>();
  for (const path of files) {
    const unit = plan.units.find((u) => u.path === path);
    const ir = unit?.ir ?? lock.files[path]?.ir;
    if (ir) irs.add(ir);
  }
  return [...irs];
}

export function writeDiff(root: string, id: string, diff: string): void {
  writeText(diffPath(root, id), diff.endsWith("\n") ? diff : `${diff}\n`);
}

export function readDiff(root: string, id: string): string {
  return existsSync(diffPath(root, id)) ? readFileSync(diffPath(root, id), "utf8") : "";
}

/** The limits of one change (plan 2.4 step 7, 6.2): rounds, questions in all, and the calls of each role. */
export function changeLimits(ws: Workspace): { rounds: number; questions: number; reads: number; proposals: number; revisions: number } {
  const limits = (ws.config?.["limits"] ?? {}) as Obj;
  return {
    rounds: (limits["changeRounds"] as number | undefined) ?? 3,
    questions: (limits["changeQuestions"] as number | undefined) ?? 8,
    reads: 3,
    proposals: 4,
    revisions: 4,
  };
}

/** The reviser's questions on the change's IR since the change opened: they count in the same eight (2.4 step 7). */
export function reviserQuestionsSince(root: string, ir: string, since: string): number {
  const path = join(root, ".sherpa", "questions", `${ir}.yaml`);
  if (!existsSync(path)) return 0;
  return asArray<Obj>(parse(readFileSync(path, "utf8"))).filter((q) => String(q["at"] ?? "") >= since).length;
}

export function questionsAsked(root: string, change: ChangeRecord): number {
  return change.questions.filter((q) => q.by !== "exception").length + reviserQuestionsSince(root, change.ir, change.opened);
}

/** Every run of words a reader's output holds that the IR it read does not: what no other context may contain (2.4 step 1). */
export function withheldRuns(root: string): Set<string> {
  return new Set(listChanges(root).flatMap((c) => c.reads.flatMap((r) => r.withheld)));
}

/** The runs of a reader's answer that are its own: not already in the IR it was given, nor in the intent it was given. */
export function ownRuns(texts: readonly string[], seen: readonly string[]): string[] {
  const known = new Set(seen.flatMap((t) => runsOf(t)).map(runHash));
  return [...new Set(texts.flatMap((t) => runsOf(t)).map(runHash))].filter((h) => !known.has(h)).sort();
}

export class ReaderContextRefused extends Error {}

/** Refuses a context that holds a reader's words (`backport/context`): its output enters no other context (2.4 step 1). */
export function refuseReaderContext(root: string, text: string, role: string): void {
  const run = sharedRun(text, withheldRuns(root));
  if (run) throw new ReaderContextRefused(`backport/context: the context of ${role} would hold words of the diff reader ("${run}"): its output enters no other context`);
}

/**
 * Why the IR may not be frozen here: a change holds it (2.4: the patch stays a draft until the checks pass; S1-09: then its own
 * Result freezes it). `by` is the change whose Result freezes it, which its own hold does not refuse.
 */
export function freezeBlocked(root: string, irId: string, by?: string): string | undefined {
  const open = holderOf(root, irId, by);
  return open ? `${irId} is held by the change ${open.id}, which is ${open.status}: it is frozen by that change's Result, not directly` : undefined;
}
