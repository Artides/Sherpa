import { existsSync, mkdirSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { answerProblem } from "../answers.js";
import { loadApprovers } from "../approvers.js";
import { runGate } from "../gates/freeze.js";
import type { GateResult } from "../gates/gate.js";
import { runScenarios } from "../interpreter/run.js";
import { irHash } from "../ir/link.js";
import { replay } from "../ir/operations.js";
import { runEvents } from "../metrics.js";
import { closureOf } from "../generate/view.js";
import { Paths, writeText } from "../store.js";
import type { Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { SETTLED, listChanges, loadChange, reviserQuestionsSince, saveChange, writeDiff, type ChangeRecord, type VerifyRecord } from "../backport/change.js";
import { openChange } from "../backport/loop.js";
import { baseOf, git, guard, isGitRoot } from "./base.js";
import { Steps, type ChangeSession, type Opener } from "./session.js";
import { tokenEdit } from "./token.js";

export { ChangeBehind } from "./base.js";
export { ChangeCancelled, type ChangeSession, type Progress } from "./session.js";

/**
 * The Change (M13, 0110): one object from an edit, or an intent, to G4. Code mode opens M8's record from a diff and tries the
 * token rung first; Spec mode opens it on a frozen feature with no diff. Both keep their base, and a branch and a worktree
 * when the project is a git repository and the person asks for them.
 */

export interface StartInput {
  mode?: "code" | "spec";
  target?: string;
  diff?: string;
  ir?: string;
  given?: string;
  blind?: boolean;
  /** Makes the branch `change/<CH-n>` and works on it. */
  branch?: boolean;
  /** Makes a git worktree there on the branch `change/<CH-n>`, and opens the Change in it: every later step takes that root. */
  worktree?: string;
  id?: string;
}

export function startChange(root: string, input: StartInput, now: Date): ChangeRecord {
  const mode = input.mode ?? "code";
  const wantsGit = input.branch === true || input.worktree !== undefined;
  if (wantsGit && !isGitRoot(root)) throw new Error("a Change gets a branch or a worktree only in a git repository; start it in place without them");
  const id = input.id ?? nextId(root);
  let work = root;
  const base = baseOf(root, now, wantsGit);
  if (input.worktree !== undefined) {
    const path = isAbsolute(input.worktree) ? input.worktree : resolve(root, input.worktree);
    if (existsSync(path)) throw new Error(`${path} exists; a worktree is made in a new folder`);
    mkdirSync(dirname(path), { recursive: true });
    git(root, "worktree", "add", "-q", "-b", `change/${id}`, path, "HEAD");
    work = path;
    // The edit comes with the Change: applied in the worktree, under the target's generated folder.
    if (input.diff && mode === "code") {
      const pack = Workspace.load(work).packs.get(input.target ?? "");
      const dir = (pack?.manifest["root"] as string | undefined) ?? `generated/${input.target}`;
      const patch = join(work, ".sherpa", "changes", id, "start.patch");
      writeText(patch, input.diff.endsWith("\n") ? input.diff : `${input.diff}\n`);
      git(work, "apply", `--directory=${dir}`, patch);
    }
  } else if (input.branch) git(root, "checkout", "-q", "-b", `change/${id}`);
  let change: ChangeRecord;
  if (mode === "spec") {
    if (!input.ir) throw new Error("a Spec Change names the frozen feature it changes");
    const ws = Workspace.load(work);
    const file = ws.file(input.ir);
    if (!file) throw new Error(`there is no IR ${input.ir}`);
    if (file.kind !== "feature") throw new Error(`a Spec Change changes a feature; ${input.ir} is a ${file.kind}`);
    if (file.data["status"] !== "frozen") throw new Error(`${input.ir} ${file.version} is a draft: a Change starts from a frozen version`);
    if (listChanges(work).some((c) => c.ir === input.ir && !SETTLED.includes(c.status))) throw new Error(`${input.ir} has a change open already`);
    change = { id, target: input.target ?? "", ir: input.ir, from: file.version, opened: now.toISOString(), arm: "reader", ...(input.given !== undefined ? { given: input.given } : {}), files: [], status: "open", reads: [], questions: [], rounds: [], mode: "spec" };
    writeDiff(work, id, "");
  } else {
    if (!input.target || !input.diff) throw new Error("a Code Change is opened with the target and the diff of the edit");
    // Rung 1 first, by program: the edit may be the value of a token.
    const token = tokenEdit(work, input.target, input.diff);
    change = openChange(work, { target: input.target, diff: input.diff, ...(input.given !== undefined ? { given: input.given } : {}), ...(input.blind ? { blind: true } : {}), ...(input.ir ? { ir: input.ir } : {}), id }, now);
    change.mode = "code";
    change.ladder = [token.ok ? { rung: "token", outcome: "taken" } : { rung: "token", outcome: "refused", why: token.why }];
    if (token.ok && change.status === "open") {
      change.route = "token";
      change.token = token.edit;
      change.status = "token";
      change.outcome = "a token's value: the Result writes the token file and both targets follow";
    } else if (change.status === "open") change.route = "backport";
  }
  change.base = base;
  if (wantsGit) change.branch = `change/${id}`;
  if (work !== root) change.worktree = work;
  change.shown = { opened: now.toISOString() };
  saveChange(work, change);
  return loadChange(work, id);
}

function nextId(root: string): string {
  const n = listChanges(root).reduce((m, c) => Math.max(m, Number(c.id.slice(3))), 0);
  return `CH-${n + 1}`;
}

/**
 * Verify (0113): deterministic checks that block, and the judges' reading that does not. Blocking: G2's deterministic layer on
 * the draft (schema, CEL, provenance, locked scenarios), the draft's own scenarios in the interpreter, the replay of its
 * operations. Advisory: what G2's verifier and probe find, each finding with whether a program checked its evidence. In Spec
 * mode a Verify that passes makes the Change ready.
 */
export async function verifyChange(session: ChangeSession, open: Opener, id: string): Promise<VerifyRecord> {
  const now = session.now?.() ?? new Date();
  const change = guard(session.root, id, now);
  const ws = Workspace.load(session.root);
  const file = ws.file(change.ir);
  if (!file || file.data["status"] === "frozen") throw new Error(`${id} has no draft to verify: Verify reads the draft the Change makes`);
  const steps = new Steps(session, id, "verify", 3);
  const started = performance.now();
  const blocking: VerifyRecord["blocking"] = [];
  steps.next("the draft's own scenarios and the replay of its operations");
  for (const r of runScenarios(ws, file).filter((x) => !x.ok)) blocking.push({ check: "scenario/fails", message: `the scenario ${r.id} does not pass on the draft` });
  const replayed = replay(session.root, file.path);
  if (!replayed.ok) blocking.push({ check: "ir/replay", message: `the recorded operations do not give the draft's bytes again` });
  steps.next("G2 on the draft: its deterministic layer, then its judges");
  const ctx = await open({ ...session, runId: id });
  const g2: GateResult = await steps.guard(runGate(ctx, "G2", change.ir));
  for (const d of g2.layers[0]?.diagnostics.filter((x) => x.severity === "error") ?? []) if (!blocking.some((b) => b.check === d.ruleId && b.message === d.message)) blocking.push({ check: d.ruleId, message: d.message });
  const advisory = g2.layers.slice(1).flatMap((l) => l.findings.map((f) => ({ id: f.id, severity: f.severity, message: f.message, verified: f.severity === "blocking" })));
  steps.end();
  const record: VerifyRecord = { at: now.toISOString(), hash: irHash(file.data), ok: blocking.length === 0, blocking, advisory, machineMs: Math.round(performance.now() - started) };
  const latest = loadChange(session.root, id);
  latest.verify = record;
  if (record.ok && latest.mode === "spec" && ["behavior", "revised"].includes(latest.status) && latest.rounds.at(-1)?.behavior) {
    latest.status = "ready";
    latest.outcome = "ready: Verify passed on the draft; the Result freezes it and writes the code again";
  }
  saveChange(session.root, latest);
  ctx.runner?.record({ event: "change-verify", change: id, ok: record.ok, durationMs: record.machineMs });
  return record;
}

/** Decisions and interactions of a Change, counted from its signed records and its log (R8). */
export interface ChangeCount {
  decisions: number;
  interactions: number;
  /** Each decision and interaction, from when it was shown or asked to its signed answer, at most 15 minutes each: an upper estimate. */
  humanMinutes: number;
  items: { kind: "decision" | "interaction"; what: string; holds: boolean; minutes: number }[];
}

const CAP_MINUTES = 15;
const minutesBetween = (from: string | undefined, to: string | undefined): number => {
  if (!from || !to) return CAP_MINUTES;
  const m = (Date.parse(to) - Date.parse(from)) / 60000;
  return Number.isFinite(m) && m >= 0 ? Math.min(CAP_MINUTES, Number(m.toFixed(2))) : CAP_MINUTES;
};

export function countChange(root: string, id: string): ChangeCount {
  const change = loadChange(root, id);
  const approvers = loadApprovers(root);
  const items: ChangeCount["items"] = [];
  const opened = change.shown?.["opened"] ?? change.opened;
  for (const round of change.rounds) {
    const b = round.behavior;
    if (!b) continue;
    const holds = b.signature !== undefined && answerProblem({ change: id, round: round.n, packet: b.hash, scenarios: b.scenarios, by: b.by, at: b.at, signer: b.signer, signature: b.signature }, approvers) === undefined;
    items.push({ kind: "decision", what: `behavior of round ${round.n}`, holds, minutes: minutesBetween(change.intent?.at ?? opened, b.at) });
  }
  if (change.result) {
    const r = change.result;
    const holds = answerProblem({ change: id, result: r.hash, fate: r.fate, ...(r.reason ? { reason: r.reason } : {}), by: r.by, at: r.at, signer: r.signer, signature: r.signature }, approvers) === undefined;
    items.push({ kind: "decision", what: "result", holds, minutes: minutesBetween(change.shown?.["result"], r.at) });
  }
  if (change.exception?.decided) items.push({ kind: "decision", what: "exception", holds: true, minutes: CAP_MINUTES });
  const asked = new Map(change.reads.map((r) => [r.n, r.at]));
  for (const q of change.questions.filter((x) => x.answer !== undefined && x.by !== "exception")) items.push({ kind: "interaction", what: `${q.by} ${q.id}`, holds: true, minutes: minutesBetween(q.by === "reader" ? asked.get(1) : change.rounds.at(-1)?.check?.at, q.answeredAt) });
  const reviser = reviserQuestionsSince(root, change.ir, change.opened);
  for (let i = 0; i < reviser; i++) items.push({ kind: "interaction", what: `reviser question ${i + 1}`, holds: true, minutes: CAP_MINUTES });
  // The first intent is part of Behavior; with no Behavior, or after the first, an intent is an interaction.
  const intents = change.rounds.length;
  const extra = change.rounds.some((r) => r.behavior) || (change.voided ?? []).some((v) => v.what.startsWith("behavior")) ? Math.max(0, intents - 1) : intents;
  for (let i = 0; i < extra; i++) items.push({ kind: "interaction", what: `intent ${intents - extra + i + 1}`, holds: true, minutes: minutesBetween(opened, change.intent?.at) });
  const decisions = items.filter((i) => i.kind === "decision" && i.holds).length;
  const interactions = items.filter((i) => i.kind === "interaction").length;
  return { decisions, interactions, humanMinutes: Number(items.filter((i) => i.holds).reduce((n, i) => n + i.minutes, 0).toFixed(2)), items };
}

/** The three numbers of a Change: dollars from its run log, machine minutes from its gates, generations and checks, and people. */
export function costOfChange(root: string, id: string): { change: string; costUsd: number; machineMinutes: number; people: { decisions: number; interactions: number; humanMinutes: number } } {
  loadChange(root, id);
  const events = runEvents(root, id);
  // From the run log itself, as metrics adds it: metrics reads this function back for a Change's run.
  const costUsd = Number(events.filter((e) => e["event"] === "call" && !e["cached"]).reduce((n, e) => n + ((e["costUsd"] as number | undefined) ?? 0), 0).toFixed(6));
  const ms = events.filter((e) => typeof e["durationMs"] === "number" && e["event"] !== "call").reduce((n, e) => n + (e["durationMs"] as number), 0) + events.filter((e) => e["event"] === "call" && !e["cached"]).reduce((n, e) => n + ((e["latencyMs"] as number | undefined) ?? 0), 0);
  const count = countChange(root, id);
  return { change: id, costUsd, machineMinutes: Number((ms / 60000).toFixed(4)), people: { decisions: count.decisions, interactions: count.interactions, humanMinutes: count.humanMinutes } };
}

/**
 * Ready (the plan's `ready`, 0111): G4 passes on every composition that holds the Change's IR, every decision of the Change
 * holds, the base has not moved, and the normal path asked for at most two decisions. Then the Change is `done`.
 */
export async function readyChange(session: ChangeSession, open: Opener, id: string): Promise<{ change: ChangeRecord; g4: GateResult[]; count: ChangeCount }> {
  const now = session.now?.() ?? new Date();
  const change = guard(session.root, id, now);
  if (change.status !== "result") throw new Error(`${id} is ${change.status}: a Change is ready once its Result was given`);
  const count = countChange(session.root, id);
  const failing = count.items.filter((i) => i.kind === "decision" && !i.holds);
  if (failing.length > 0) throw new Error(`refused: the ${failing.map((f) => (f.what === "result" ? "Result" : f.what)).join(", ")} of ${id} does not hold: its signature is not a listed person's over what it names`);
  if (!change.result?.applied) throw new Error(`refused: the Result of ${id} stopped part way; ask for its packet again`);
  const ws = Workspace.load(session.root);
  const compositions = ws.files.filter((f) => f.kind === "composition" && f.data["status"] === "frozen" && (f.id === change.ir || closureOf(ws, f).some((b) => b.id === change.ir)));
  const steps = new Steps(session, id, "ready", compositions.length);
  const ctx = await open({ ...session, runId: id });
  const g4: GateResult[] = [];
  for (const composition of compositions) {
    steps.next(`G4 of ${composition.id}`);
    const started = performance.now();
    const result = await steps.guard(runGate(ctx, "G4", composition.id));
    ctx.runner?.record({ event: "gate", gate: "G4", artifact: composition.id, ir: composition.id, status: result.status, change: id, durationMs: Math.round(performance.now() - started), layers: result.layers.map((l) => ({ layer: l.layer, name: l.name, status: l.status })) });
    g4.push(result);
  }
  const bad = g4.filter((g) => g.status !== "pass");
  if (bad.length > 0) throw new Error(`refused: G4 on ${bad.map((g) => `${g.artifact} is ${g.status} (${g.layers.filter((l) => l.status !== "pass").map((l) => l.name).join(", ")})`).join("; ")}: a Change is ready only on an app at G4`);
  const latest = loadChange(session.root, id);
  latest.status = "done";
  latest.outcome = `done: G4 passed; ${count.decisions} decision(s), ${count.interactions} interaction(s)`;
  saveChange(session.root, latest);
  return { change: latest, g4, count };
}

/** Where a Change's record lives: a worktree's Change lives in the worktree. */
export function changeRoot(root: string, id: string): string {
  const change = loadChange(root, id);
  return change.worktree && existsSync(join(change.worktree, ".sherpa", "changes", `${id}.yaml`)) ? change.worktree : root;
}

/** What `metrics --run CH-n` adds for a Change: its id, decisions and interactions, and human minutes. */
export function changeMetrics(root: string, run: string): Obj | undefined {
  if (!/^CH-\d+$/.test(run) || !existsSync(join(new Paths(root).dir, "changes", `${run}.yaml`))) return undefined;
  const cost = costOfChange(root, run);
  return { id: run, ...cost.people, machineMinutes: cost.machineMinutes, costUsd: cost.costUsd };
}
