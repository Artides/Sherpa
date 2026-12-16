import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { answerProblem } from "../answers.js";
import { loadApprovers } from "../approvers.js";
import { runGate } from "../gates/freeze.js";
import { approvalHolds, loadApprovals } from "../gates/approvals.js";
import { briefEntry } from "../gates/confirmations.js";
import type { GateResult } from "../gates/gate.js";
import { loadFindings, upheldWaiting } from "../gates/findings.js";
import { runScenarios } from "../interpreter/run.js";
import { irHash } from "../ir/link.js";
import { replay } from "../ir/operations.js";
import { runEvents } from "../metrics.js";
import { closureOf } from "../generate/view.js";
import { Paths, writeText } from "../store.js";
import { asArray, type Obj, compareText } from "../util.js";
import { Workspace } from "../workspace.js";
import { RELEASES_IR, filesOfDiff, holderOf, irsOf, listChanges, loadChange, reviserQuestionsSince, saveChange, writeDiff, type ChangeRecord, type VerifyRecord } from "../backport/change.js";
import { openChange } from "../backport/loop.js";
import { baseOf, git, guard, isGitRoot } from "./base.js";
import { Steps, type ChangeSession, type Opener } from "./session.js";
import { tokenEdit } from "./token.js";
import { clockNow } from "../clock.js";
import { holdFiles } from "../backport/hold.js";
import { Refused } from "../refused.js";
import { previewRefactor, type Refactor } from "./refactor.js";

export { ChangeBehind } from "./base.js";
export { ChangeCancelled, type ChangeSession, type Progress } from "./session.js";

/**
 * The Change (M13, 0110): one object from an edit, or an intent, to G4. Code mode opens M8's record from a diff and tries the
 * token rung first; Spec mode opens it on a frozen feature with no diff. Both keep their base, and a branch and a worktree
 * when the project is a git repository and the person asks for them.
 */

export interface StartInput {
  mode?: "code" | "spec" | "create";
  /** Create mode: the brief the interview writes (a new app); Spec mode with no IR: the brief an incremental interview adds to. */
  brief?: string;
  /** Create mode, or Spec mode on a new feature: what the developer asks for, the interview's first turn. */
  request?: string;
  /** Create mode from drafts the engine wrote, or Spec mode on several drafts: the IR files, by ID. */
  irs?: string[];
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
  /** Spec mode on one frozen IR: a refactor the engine makes with no model call (S1-18). */
  refactor?: Refactor;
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
    refuseUncommitted(root, mode, input);
    mkdirSync(dirname(path), { recursive: true });
    git(root, "worktree", "add", "-q", "-b", `change/${id}`, path, "HEAD");
    work = path;
    // The base is what the worktree holds, not the main tree's uncommitted work (S1-10, C-8).
    base.frozen = baseOf(work, now, false).frozen;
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
  const common = { id, target: input.target ?? "", opened: now.toISOString(), arm: "reader" as const, ...(input.given !== undefined ? { given: input.given } : {}), files: [], status: "open" as const, reads: [], questions: [], rounds: [] };
  if (mode === "create") {
    // Flow A the first time (0170): an interview for a new app, or the drafts the engine wrote; nothing is frozen of them yet.
    const ws = Workspace.load(work);
    if (input.brief !== undefined) {
      if (ws.frozen.size > 0) throw new Error(`the project has a frozen IR already: a new feature of the app is a Spec flow ("flow spec"), not a creation`);
      if (!input.request && !existsSync(new Paths(work).interview(input.brief)) && !existsSync(new Paths(work).brief(input.brief))) throw new Error("a creation from an interview starts from what the developer asks for (request)");
      change = { ...common, ir: input.brief, from: "", mode: "create", entry: "interview", brief: input.brief };
    } else {
      const ids = input.irs ?? ws.files.filter((f) => f.data["status"] !== "frozen" && !ws.frozen.has(f.id)).map((f) => f.id);
      if (ids.length === 0) throw new Error("a creation names its brief (an interview) or the drafts it freezes; there is none");
      for (const irId of ids) {
        const file = ws.file(irId);
        if (!file) throw new Error(`there is no IR ${irId}`);
        if (file.data["status"] === "frozen" || ws.frozen.has(irId)) throw new Error(`${irId} has a frozen version: a later edit is a Spec flow, not a creation`);
      }
      const order = freezeOrder(ws, ids);
      change = { ...common, ir: order.find((x) => ws.file(x)!.kind === "composition") ?? order.at(-1)!, from: "", mode: "create", entry: "drafts", irs: order, status: "revised" };
    }
    if (listChanges(work).some((c) => c.mode === "create" && !RELEASES_IR.includes(c.status))) throw new Error("a creation is open already: one app is created at a time");
    writeDiff(work, id, "");
  } else if (mode === "spec") {
    const ws = Workspace.load(work);
    if (input.refactor) {
      // A refactor a person proposes (S1-18, T9): tried at once in a copy, so a refusal comes before any flow is open.
      if (!input.ir || input.irs) throw new Error("a refactor changes one IR (ir)");
      const file = ws.file(input.ir);
      if (!file) throw new Error(`there is no IR ${input.ir}`);
      const holder = holderOf(work, input.ir);
      if (holder) throw new Error(`${input.ir} has a change open already (${holder.id}, ${holder.status})`);
      previewRefactor(work, input.ir, input.refactor, now);
      change = { ...common, ir: input.ir, from: file.version, mode: "spec", entry: "refactor", refactor: input.refactor };
    } else if (!input.ir && !input.irs) {
      // A new feature of an existing app, from an incremental interview on its brief (0172).
      if (!input.brief) throw new Error("a Spec Change names the feature it changes (ir), the drafts it freezes (irs), or the brief an incremental interview adds to (brief)");
      if (!existsSync(new Paths(work).brief(input.brief))) throw new Error(`there is no brief ${input.brief}: a new app is a creation ("flow create")`);
      if (!input.request) throw new Error("an incremental interview starts from what the developer asks for (request)");
      if (listChanges(work).some((c) => c.brief === input.brief && !RELEASES_IR.includes(c.status))) throw new Error(`the brief ${input.brief} has a change open already`);
      change = { ...common, ir: input.brief, from: "", mode: "spec", entry: "interview-delta", brief: input.brief };
    } else {
      const ids = input.irs ?? [input.ir!];
      const drafts = ids.filter((x) => ws.file(x) && ws.file(x)!.data["status"] !== "frozen");
      for (const irId of ids) {
        const file = ws.file(irId);
        if (!file) throw new Error(`there is no IR ${irId}`);
        const holder = holderOf(work, irId);
        if (holder) throw new Error(`${irId} has a change open already (${holder.id}, ${holder.status})`);
      }
      if (drafts.length === 0) {
        // A typed intent on one frozen feature: the loop of intent, scenarios, Behavior and revise (M13).
        if (ids.length !== 1) throw new Error("a Spec Change from an intent changes one frozen feature");
        const file = ws.file(ids[0]!)!;
        if (file.kind !== "feature") throw new Error(`a Spec Change from an intent changes a feature; ${ids[0]} is a ${file.kind}`);
        change = { ...common, ir: ids[0]!, from: file.version, mode: "spec", entry: "intent" };
      } else {
        // Drafts the engine wrote (S1-18: a person no longer edits the IR), each a new version of a frozen one or a new file.
        if (drafts.length !== ids.length) throw new Error(`a Spec Change on drafts names only drafts; ${ids.filter((x) => !drafts.includes(x)).join(", ")} is frozen`);
        if (!drafts.some((x) => ws.frozen.has(x))) throw new Error(`none of ${drafts.join(", ")} has a frozen version: that is a creation ("flow create"), not a change`);
        const order = freezeOrder(ws, drafts);
        const main = order.find((x) => ws.frozen.has(x))!;
        const previous = ws.previousFrozen(main, ws.file(main)!.version);
        change = { ...common, ir: main, from: previous?.version ?? "", mode: "spec", entry: "drafts", ...(order.length > 1 ? { irs: order } : {}), status: "revised" };
      }
    }
    writeDiff(work, id, "");
  } else {
    if (!input.target || !input.diff) throw new Error("a Code Change is opened with the target and the diff of the edit");
    // Rung 1 first, by program: the edit may be the value of a token.
    const token = tokenEdit(work, input.target, input.diff);
    change = openChange(work, { target: input.target, diff: input.diff, ...(input.given !== undefined ? { given: input.given } : {}), ...(input.blind ? { blind: true } : {}), ...(input.ir ? { ir: input.ir } : {}), id }, now);
    change.mode = "code";
    change.entry = "diff";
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
  if (change.mode === "code" && work === root) {
    const held = holdFiles(root, change, now);
    if (Object.keys(held).length > 0) change.held = held;
  }
  saveChange(work, change);
  // The main tree keeps a stub of a flow that lives in a worktree, so its IDs and the guards on what a flow holds see it (S1-10).
  if (work !== root) saveChange(root, { ...change, status: "elsewhere" });
  return loadChange(work, id);
}

/**
 * A worktree is made from HEAD: uncommitted work under `.sherpa/` or the target's folder would not be in it, and the flow's base
 * would not be the project's (S1-10, C-8). The files of the person's own edit are not counted: the diff brings them.
 */
function refuseUncommitted(root: string, mode: string, input: StartInput): void {
  const target = mode === "code" ? input.target : undefined;
  const dir = target ? ((Workspace.load(root).packs.get(target)?.manifest["root"] as string | undefined) ?? `generated/${target}`) : undefined;
  const own = new Set(target && input.diff ? filesOfDiff(input.diff, dir!).map((f) => `${dir}/${f}`) : []);
  // -z: entries end with NUL, untrimmed and unquoted ("XY path"; a rename adds its old path as the next entry).
  const raw = execFileSync("git", ["status", "--porcelain", "-z", "--untracked-files=all", "--", ".sherpa", ...(dir ? [dir] : [])], { cwd: root, encoding: "utf8" });
  const entries = raw.split("\0");
  const lines: string[] = [];
  for (let i = 0; i < entries.length; i++) {
    const e = entries[i]!;
    if (e.length < 4) continue;
    lines.push(e.slice(3));
    if (e[0] === "R" || e[0] === "C") i++;
  }
  const paths = lines.filter((p) => !own.has(p) && !/(^|\/)\.sherpa\/(runs|cache)\//.test(p) && !p.endsWith(".sherpa/.lock"));
  if (paths.length > 0) throw new Refused("worktree/uncommitted", `a worktree is made from the last commit, and ${paths.length === 1 ? "this file is" : "these files are"} not committed: ${paths.slice(0, 5).join(", ")}${paths.length > 5 ? ", …" : ""}. Commit ${paths.length === 1 ? "it" : "them"} first, or start the flow in place`);
}

/** The IR files given, in the order they freeze: a file after every file of the list it requires. */
export function freezeOrder(ws: Workspace, ids: readonly string[]): string[] {
  const rank: Record<string, number> = { domain: 0, port: 1, feature: 2, composition: 3 };
  const left = [...ids].sort((a, b) => (rank[ws.file(a)?.kind ?? ""] ?? 9) - (rank[ws.file(b)?.kind ?? ""] ?? 9) || compareText(a, b));
  const out: string[] = [];
  while (left.length > 0) {
    const at = left.findIndex((x) => asArray<Obj>(ws.file(x)?.data["requires"]).every((r) => !left.includes(r["ir"]) || r["ir"] === x));
    out.push(...left.splice(at < 0 ? 0 : at, 1));
  }
  return out;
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
  const now = session.now?.() ?? clockNow();
  const change = guard(session.root, id, now);
  const ws = Workspace.load(session.root);
  const files = irsOf(change).map((x) => ws.file(x)).filter((f) => f !== undefined && f.data["status"] !== "frozen");
  if (files.length === 0) throw new Error(`${id} has no draft to verify: Verify reads the draft the Change makes`);
  const file = files.find((f) => f!.id === change.ir) ?? files[0]!;
  const steps = new Steps(session, id, "verify", 1 + 2 * files.length);
  const started = performance.now();
  const blocking: VerifyRecord["blocking"] = [];
  const advisory: VerifyRecord["advisory"] = [];
  const many = files.length > 1;
  for (const draft of files) {
    steps.next(`the scenarios of ${draft!.id} and the replay of its operations`);
    for (const r of runScenarios(ws, draft!).filter((x) => !x.ok)) blocking.push({ check: "scenario/fails", message: `the scenario ${r.id} does not pass on the draft${many ? ` ${draft!.id}` : ""}` });
    const replayed = replay(session.root, draft!.path);
    if (!replayed.ok) blocking.push({ check: "ir/replay", message: `the recorded operations do not give the draft's bytes again${many ? ` (${draft!.id})` : ""}` });
  }
  const ctx = await open({ ...session, runId: id });
  // In the order they freeze: a draft's G2 reads the drafts it requires.
  for (const draft of files) {
    steps.next(`G2 on ${draft!.id}: its deterministic layer, then its judges`);
    const g2: GateResult = await steps.guard(runGate(ctx, "G2", draft!.id));
    // A provider still a draft is the flow's own: it freezes first, in the Result.
    for (const d of g2.layers[0]?.diagnostics.filter((x) => x.severity === "error" && !(many && x.ruleId.startsWith("freeze/"))) ?? []) if (!blocking.some((b) => b.check === d.ruleId && b.message === d.message)) blocking.push({ check: d.ruleId, message: d.message });
    // `verified`: a program checked the finding's evidence (S0-11, J-19). A guess blocks the freeze, yet nothing checked it.
    advisory.push(...g2.layers.slice(1).flatMap((l) => l.findings.map((f) => ({ id: f.id, severity: f.severity, message: f.message, verified: f.evidence.verified === true }))));
    // A change a person asked for on a judge's finding, that the draft does not say yet, blocks (S2-02): the reviser makes it.
    // One named for a required file is not this draft's reviser's to make: it says so (a flow on that file makes it).
    for (const f of loadFindings(session.root, "G2", draft!.id).filter((x) => x.ask && upheldWaiting(x))) {
      const elsewhere = f.ask!.about !== draft!.id ? ` (it is about ${f.ask!.about}: a flow on that file makes it)` : "";
      blocking.push({ check: "g2/asked-change", message: `a person asked for a change on ${f.element} (${f.id}) that the draft${many ? ` ${draft!.id}` : ""} does not make yet${elsewhere}: ${f.rounds.at(-1)?.evidence ?? f.message}` });
    }
  }
  steps.end();
  const record: VerifyRecord = { at: now.toISOString(), hash: irHash(file.data), ok: blocking.length === 0, blocking, advisory, machineMs: Math.round(performance.now() - started) };
  const latest = loadChange(session.root, id);
  latest.verify = record;
  // Ready on a pass: after a signed Behavior (an intent), or on drafts the engine made (the writer's, a creation, a refactor).
  if (record.ok && (latest.mode === "spec" || latest.mode === "create") && ["behavior", "revised"].includes(latest.status) && (latest.rounds.at(-1)?.behavior || latest.entry === "drafts" || latest.entry === "refactor" || latest.mode === "create" || latest.entry === "interview-delta")) {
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
  // The scenarios a person confirmed each round (what Behavior was): recorded answers, not approvals (0183).
  for (const round of change.rounds) {
    const b = round.behavior;
    if (!b) continue;
    const holds = answerProblem({ change: id, round: round.n, packet: b.hash, scenarios: b.scenarios, by: b.by, at: b.at, ...(b.signer ? { signer: b.signer } : {}), ...(b.signature ? { signature: b.signature } : {}) }, approvers) === undefined;
    items.push({ kind: "interaction", what: `scenarios of round ${round.n}`, holds, minutes: minutesBetween(change.intent?.at ?? opened, b.at) });
  }
  // The one decision of a flow: its green light (P-A, 0183), an approval record that counts.
  if (change.result) {
    const r = change.result;
    const lit = r.greenLight ? loadApprovals(root).find((a) => a.id === r.greenLight) : undefined;
    items.push({ kind: "decision", what: "green light", holds: lit !== undefined && approvalHolds(root)(lit), minutes: minutesBetween(change.shown?.["result"], r.at) });
  }
  // The brief a person confirmed, the first answer of a creation or of a new feature (0183).
  const brief = change.confirmed?.brief;
  if (brief) items.push({ kind: "interaction", what: "brief", holds: answerProblem({ ...briefEntry(id, brief), by: brief.by, at: brief.at, ...(brief.signer ? { signer: brief.signer } : {}), ...(brief.signature ? { signature: brief.signature } : {}) }, approvers) === undefined, minutes: minutesBetween(change.shown?.["g1"] ?? opened, brief.at) });
  if (change.exception?.decided) items.push({ kind: "interaction", what: "exception", holds: true, minutes: CAP_MINUTES });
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
  const now = session.now?.() ?? clockNow();
  const change = guard(session.root, id, now);
  if (change.status !== "result") throw new Error(`${id} is ${change.status}: a flow is ready once its green light was applied`);
  const count = countChange(session.root, id);
  const failing = count.items.filter((i) => i.kind === "decision" && !i.holds);
  if (failing.length > 0) throw new Error(`refused: the ${failing.map((f) => f.what).join(", ")} of ${id} does not hold: its signature is not a listed person's over what it names`);
  if (!change.result?.applied) throw new Error(`refused: the green light of ${id} was not applied; ask for its packet again`);
  const ws = Workspace.load(session.root);
  const mine = irsOf(change);
  const compositions = ws.files.filter((f) => f.kind === "composition" && f.data["status"] === "frozen" && (mine.includes(f.id) || closureOf(ws, f).some((b) => mine.includes(b.id))));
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
