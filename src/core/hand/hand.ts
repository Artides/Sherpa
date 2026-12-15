import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { signAnswer } from "../answers.js";
import { loadApprovers, personOfKey } from "../approvers.js";
import type { GateContext } from "../gates/gate.js";
import { Implementer, cachePath, type CheckResult } from "../generate/implement.js";
import { planTarget, type Unit } from "../generate/plan.js";
import { bodyOf, entryOf, fileOf, headerMark, read, readLock, recordPersonUnit, stateOf, writeLock } from "../generate/write.js";
import { gitAuthor, loadSettings, settingsDir, signingMode } from "../signing.js";
import { appendLine, writeText } from "../store.js";
import { sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { REASONS, canonicalPath, capOf, handDir, handTargets, loadHand, proposalPath, saveHand, signedOf, type CapDecision, type Choice, type HandRecord, type Reason, type Rung } from "./record.js";

function problemsText(check: CheckResult): string {
  return check.problems
    .slice(0, 8)
    .map((p) => `${p.file ?? "(build)"}${p.line ? `:${p.line}` : ""}: ${p.message}`)
    .join("; ");
}

/** The unit of a target that writes a path, given from the target's root or from the project's. */
function unitAt(implementer: Implementer, path: string): Unit {
  const local = path.startsWith(`${implementer.plan.root}/`) ? path.slice(implementer.plan.root.length + 1) : path;
  const unit = implementer.plan.units.find((u) => u.path === local);
  if (!unit) throw new Error(`no unit of ${implementer.plan.target} writes ${path}`);
  return unit;
}

/** Only code a model would write, and no test, may be a person's: a template, a data file or a test is the IR's and the pack's (0090). */
function adoptable(unit: Unit): void {
  if (unit.writer !== "model") throw new Error(`refused: ${unit.path} is written by a ${unit.writer === "data" ? "program from data" : "template"}; code people write may stand only where a model would write, and the change goes through the IR or the pack`);
  if (unit.test) throw new Error(`refused: ${unit.path} is a test; the tests are the IR's, and a person never keeps one`);
}

export interface AdoptOptions {
  rung: Rung;
  reason?: string;
  /** Who wrote the code; who adopts it by default. With `signing: ssh`, a person of the approvers file. */
  owner?: string;
  /** With `signing: ssh` only: the key that signs (0179). */
  key?: string | undefined;
  /** Proves the IR suffices with a cold generation outside the tree (a seed's condition). Given by `handAdopt`; absent in a test that has none. */
  cold?: (ir: string) => Promise<boolean>;
  /** Set by `decide` when the owner adapts the code of an escalation. */
  replacing?: boolean;
}

/** Writes the unit's header over the file's, leaving its body as the person wrote it. */
function stampHeader(ws: Workspace, plan: Implementer["plan"], unit: Unit): void {
  const content = read(ws, plan, unit);
  if (content === undefined) return;
  const lines = content.split("\n");
  const at = lines.findIndex((l) => l.includes(headerMark(plan)));
  if (at >= 0 && lines[at] !== unit.header) {
    lines[at] = unit.header;
    writeText(fileOf(ws, plan, unit), lines.join("\n"));
  }
}

/**
 * Adopts the bytes a person put in a generated file, as a seed (rung 3) or a unit (rung 4). Refused for a template, data or test
 * unit, for a unit with no reason or with `ir-gap`, and for bytes that do not pass the checks of their IR; a seed also needs a cold
 * generation of its IR to pass outside the tree. Records the lock entry with `origin: person`, the canonical copy and the signed record.
 */
export async function adopt(ctx: GateContext, target: string, path: string, options: AdoptOptions): Promise<HandRecord> {
  const implementer = new Implementer(ctx, target, ctx.exec);
  const { ws, plan } = implementer;
  const unit = unitAt(implementer, path);
  adoptable(unit);
  let reason: Reason | undefined;
  if (options.rung === "unit") {
    if (!options.reason) throw new Error(`refused: a unit of code people keep needs a reason: ${REASONS.filter((r) => r !== "ir-gap").join(", ")}`);
    if (options.reason === "ir-gap") throw new Error("refused: a gap of the IR is not kept as code: it goes back to the backport (rung 2), and the IR says what the code must do");
    if (!(REASONS as readonly string[]).includes(options.reason)) throw new Error(`refused: ${options.reason} is not a reason; one of ${REASONS.filter((r) => r !== "ir-gap").join(", ")}`);
    reason = options.reason as Reason;
  }
  // Who adopts: the git author when the project does not sign (0179); the person whose key signs when it does.
  const signs = signingMode(ws.root) === "ssh";
  const approvers = loadApprovers(ws.root);
  if (signs && options.key === undefined) throw new Error("this project signs its acts (signing: ssh), and no key was given");
  const signer = signs ? personOfKey(approvers, options.key!)?.id : gitAuthor(ws.root).name;
  if (!signer) throw new Error(`the key ${options.key} is not in the approvers file`);
  const owner = options.owner ?? signer;
  if (signs && !approvers.people.some((p) => p.id === owner)) throw new Error(`refused: the owner ${owner} is not in the approvers file; the owner is told of every event of the code`);
  const lock = readLock(ws, plan);
  implementer.lock = lock;
  const content = read(ws, plan, unit);
  if (content === undefined || content.includes("sherpa: not generated")) throw new Error(`refused: ${unit.path} holds no code a person wrote`);
  const hand = loadHand(ws.root, target);
  if (hand.files[unit.path]?.status === "escalated" && !options.replacing) throw new Error(`refused: ${unit.path} is escalated; its owner decides with "sherpa hand decide"`);

  // The bytes must pass every check of their IR: format, rules, lint, build, and the tests on the vectors and the walks.
  const check = await implementer.check(unit.ir!);
  if (!check.ok) {
    throw new Error(options.rung === "seed" ? `refused: the seed diverges from the IR at the ${check.stage} stage (${problemsText(check)}); the IR wins: change the IR (rung 2) or keep it as a unit (rung 4)` : `refused: the code fails the contract of its IR at the ${check.stage} stage (${problemsText(check)})`);
  }
  if (options.rung === "seed" && options.cold && !(await options.cold(unit.ir!))) {
    throw new Error(`refused: a cold generation of ${unit.ir} outside the tree does not pass, so the IR does not suffice to write this code again; it is a backport (rung 2) or a unit (rung 4)`);
  }

  // The header is the engine's; the body is the person's.
  stampHeader(ws, plan, unit);
  const bytes = read(ws, plan, unit)!;
  recordPersonUnit(ws, plan, lock, unit, options.rung);
  writeText(canonicalPath(ws.root, target, unit.path), bytes);
  const now = ctx.now();
  const signed = signedOf({ kind: "hand-unit", target, path: unit.path, unit: unit.id, ir: unit.ir!, rung: options.rung, ...(reason ? { reason } : {}), owner, content: sha256(bodyOf(bytes, headerMark(plan))) });
  const signature = signAnswer(ws.root, signed, options.key, now);
  const record = {
    ...(signature as unknown as HandRecord),
    key: unit.key,
    status: "current",
    keeps: 0,
    events: [{ at: now.toISOString(), event: "adopted", rung: options.rung, ...(reason ? { reason } : {}), by: signer, evidence: { stage: "test", tests: check.tests.length, passed: check.tests.filter((t) => t.passed).length, ...(options.rung === "seed" && options.cold ? { cold: "passed" } : {}) } }],
  } as HandRecord;
  hand.files[unit.path] = record;
  delete hand.declared[unit.path];
  saveHand(ws.root, target, hand);
  writeLock(ws, plan, lock);
  return record;
}

/** Declares an edit by hand as work in progress: it passes the hook (`in-change`), and G3 and G4 refuse it until it is adopted or taken back. */
export function declare(root: string, target: string, path: string, now: Date, note?: string): { path: string; state: string } {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const local = path.startsWith(`${plan.root}/`) ? path.slice(plan.root.length + 1) : path;
  const unit = plan.units.find((u) => u.path === local);
  if (!unit) throw new Error(`no unit of ${target} writes ${path}`);
  adoptable(unit);
  const hand = loadHand(root, target);
  hand.declared[unit.path] = { at: now.toISOString(), ...(note ? { note } : {}) };
  saveHand(root, target, hand);
  return { path: unit.path, state: stateOf(ws, plan, readLock(ws, plan), unit) };
}

/**
 * The owner's decision on an escalation. keep: the person's bytes go back into the tree, refused when they fail the checks, and
 * a third keep is refused (extract into a hook or L4, or adopt as a seed); accept: the proposal becomes the engine's file;
 * adapt: what the person put in the tree now, checked, becomes the kept code under a new signed record.
 */
export async function decide(ctx: GateContext, target: string, path: string, choice: Choice, key: string | undefined, answered?: Obj): Promise<{ choice: Choice; record?: HandRecord; check: { ok: boolean; stage?: string } }> {
  const implementer = new Implementer(ctx, target, ctx.exec);
  const { ws, plan } = implementer;
  const unit = unitAt(implementer, path);
  const hand = loadHand(ws.root, target);
  const record = hand.files[unit.path];
  if (!record || record.status !== "escalated") throw new Error(`${unit.path} has no escalation open`);
  const escalation = record.escalation!;
  if (!escalation.options.includes(choice)) throw new Error(`refused: ${choice} is not an option of this escalation (${escalation.kind}): ${escalation.options.join(", ")}${escalation.kind === "outside" ? "; the IR won over the seed, so its bytes do not come back" : ""}`);
  if (choice === "keep" && record.keeps >= 2) throw new Error(`refused: ${unit.path} was kept twice; extract it into a hook or L4, or adopt it again as a seed (rung 3)`);
  const lock = readLock(ws, plan);
  implementer.lock = lock;
  const now = ctx.now();
  // A flow's staging applies what its person already answered (S2-05): that answer is the record, not a second signature.
  const answer = answered ?? signAnswer(ws.root, { kind: "hand-decision", target, path: unit.path, choice, escalation: escalation.at }, key, now);
  const stub = unit.content;
  const back = (): void => writeText(fileOf(ws, plan, unit), stub);

  if (choice === "keep") {
    const copy = canonicalPath(ws.root, target, unit.path);
    writeText(fileOf(ws, plan, unit), readFileSync(copy, "utf8"));
    stampHeader(ws, plan, unit);
    const check = await implementer.check(unit.ir!);
    if (!check.ok) {
      back();
      throw new Error(`refused: keep puts back code that fails the new contract at the ${check.stage} stage (${problemsText(check)}); accept the proposal or adapt the code`);
    }
    recordPersonUnit(ws, plan, lock, unit, record.rung, record.key);
    record.key = unit.key;
    record.status = "current";
    record.keeps += 1;
    delete record.escalation;
    record.events.push({ at: now.toISOString(), event: "kept", answer });
    saveHand(ws.root, target, hand);
    writeLock(ws, plan, lock);
    return { choice, record, check: { ok: true } };
  }

  if (choice === "accept") {
    if (escalation.kind === "contract") {
      const proposal = proposalPath(ws.root, target, unit.path);
      if (!existsSync(proposal)) throw new Error(`there is no proposal for ${unit.path}`);
      writeText(fileOf(ws, plan, unit), readFileSync(proposal, "utf8"));
    }
    const check = await implementer.check(unit.ir!);
    if (!check.ok) {
      if (escalation.kind === "contract") back();
      throw new Error(`refused: the proposal fails at the ${check.stage} stage (${problemsText(check)}); adapt the code`);
    }
    const model = (((ws.config?.["roles"] as Obj | undefined)?.["implementer"] as Obj | undefined)?.["model"] as string | undefined) ?? "unknown";
    lock.files[unit.path] = entryOf(plan, unit, read(ws, plan, unit)!, model);
    writeText(cachePath(ws.root, unit.key), JSON.stringify({ content: read(ws, plan, unit), model }));
    rmSync(proposalPath(ws.root, target, unit.path), { force: true });
    rmSync(canonicalPath(ws.root, target, unit.path), { force: true });
    delete hand.files[unit.path];
    hand.retired.push({ ...record, status: "retired", events: [...record.events, { at: now.toISOString(), event: "accepted", answer }] });
    saveHand(ws.root, target, hand);
    writeLock(ws, plan, lock);
    return { choice, check: { ok: true } };
  }

  // adapt: the person wrote the file again in the tree.
  const content = read(ws, plan, unit);
  if (content === undefined || content.includes("sherpa: not generated")) throw new Error(`refused: adapt takes the code a person put in ${unit.path}, and the file is ${content === undefined ? "missing" : "its stub"}`);
  const adopted = await adopt(ctx, target, unit.path, { rung: record.rung, ...(record.reason ? { reason: record.reason } : {}), owner: record.owner, key, replacing: true }).catch((error: Error) => {
    throw new Error(error.message.replace(/^refused: /, "refused: the adapted code: "));
  });
  const after = loadHand(ws.root, target);
  after.files[unit.path]!.events = [...record.events, { at: now.toISOString(), event: "adapted", answer }, ...adopted.events];
  saveHand(ws.root, target, after);
  rmSync(proposalPath(ws.root, target, unit.path), { force: true });
  return { choice, record: after.files[unit.path]!, check: { ok: true } };
}

/** An owner accepts, signed, that an IR on a target keeps this many units of code people write, over the cap. */
export function cap(root: string, target: string, ir: string, key: string | undefined, now: Date): CapDecision {
  const ws = Workspace.load(root);
  const hand = loadHand(root, target);
  const count = Object.values(hand.files).filter((r) => r.ir === ir && r.rung === "unit").length;
  if (count <= capOf(ws.config)) throw new Error(`${ir} on ${target} keeps ${count} unit(s), within the cap of ${capOf(ws.config)}: nothing to decide`);
  const decision = signAnswer(root, { kind: "hand-cap", target, ir, count }, key, now) as unknown as CapDecision;
  hand.caps[ir] = decision;
  saveHand(root, target, hand);
  return decision;
}

/** Counts by rung and reason, open escalations and declared edits, by target: for `status` and `metrics`. */
export function handCounts(root: string): Obj {
  return Object.fromEntries(
    handTargets(root).map((target) => {
      const hand = loadHand(root, target);
      const records = Object.values(hand.files);
      const byReason: Record<string, number> = {};
      for (const r of records) if (r.reason) byReason[r.reason] = (byReason[r.reason] ?? 0) + 1;
      return [
        target,
        {
          seed: records.filter((r) => r.rung === "seed").length,
          unit: records.filter((r) => r.rung === "unit").length,
          byReason,
          escalations: records.filter((r) => r.status === "escalated").length,
          declared: Object.keys(hand.declared).length,
          retired: hand.retired.length,
        },
      ];
    }),
  );
}

/** Every record of code people write, by target. */
export function handList(root: string): { target: string; path: string; unit: string; ir: string; rung: Rung; reason?: Reason; owner: string; status: string; keeps: number; escalation?: Obj }[] {
  return handTargets(root).flatMap((target) =>
    Object.values(loadHand(root, target).files).map((r) => ({ target, path: r.path, unit: r.unit, ir: r.ir, rung: r.rung, ...(r.reason ? { reason: r.reason } : {}), owner: r.owner, status: r.status, keeps: r.keeps, ...(r.escalation ? { escalation: r.escalation as unknown as Obj } : {}) })),
  );
}

/** The rungs of the ladder of 5.1, in the order the engine tries them. */
export const RUNGS = ["token", "platform-only", "backport", "seed", "unit"] as const;
export type LadderRung = (typeof RUNGS)[number];

export interface RungAnswer {
  outcome: "taken" | "refused" | "unavailable" | "skipped";
  why?: string;
}

export interface Ladder {
  target: string;
  path: string;
  at: string;
  tried: ({ rung: LadderRung } & RungAnswer)[];
  chosen: LadderRung | null;
  /** The reason a unit was kept with, when the ladder ended there. */
  reason?: string;
}

/**
 * Tries the rungs in order and stops at the first taken; every attempt is recorded with its outcome. A rung with no probe is
 * `unavailable` (token and backport come with the Change of M13 and the loop of M8). A change a person declared platform-only
 * does not pass through the IR: before hooks exist (M14) it skips backport and seed and is kept as a unit with reason `neutral`.
 */
export async function climb(probes: Partial<Record<LadderRung, () => Promise<RungAnswer>>>, where: { target: string; path: string; at: Date }): Promise<Ladder> {
  const ladder: Ladder = { target: where.target, path: where.path, at: where.at.toISOString(), tried: [], chosen: null };
  let platformOnly = false;
  for (const rung of RUNGS) {
    if (platformOnly && (rung === "backport" || rung === "seed")) {
      ladder.tried.push({ rung, outcome: "skipped", why: "declared platform-only: it does not pass through the IR" });
      continue;
    }
    const probe = probes[rung];
    const answer: RungAnswer = probe ? await probe() : { outcome: "unavailable", why: rung === "token" || rung === "backport" ? "comes with the Change (M13) and the loop of M8" : "no probe" };
    if (rung === "platform-only" && answer.outcome === "taken") {
      // No hook yet: the code stays as a unit with reason neutral, signed as platform-only.
      platformOnly = true;
      ladder.tried.push({ rung, outcome: "refused", why: "no hook before M14: kept as a unit with reason neutral" });
      ladder.reason = "neutral";
      continue;
    }
    ladder.tried.push({ rung, ...answer });
    if (answer.outcome === "taken") {
      ladder.chosen = rung;
      break;
    }
  }
  return ladder;
}

/** Appends a ladder to `.sherpa/units/ladder.jsonl`: one line per climb, what each rung answered. */
export function recordLadder(root: string, ladder: Ladder): void {
  appendLine(join(handDir(root), "ladder.jsonl"), ladder);
}

/** The events of every record not told yet, given to `notify.command` of the person's settings once each, as questions are (0053). */
export function handNotify(root: string): { command: string | null; events: Obj[]; failed: string[] } {
  const command = loadSettings().notify?.command;
  const state = join(settingsDir(), "notified", `hand-${sha256(root).slice(7, 23)}.json`);
  const told = new Set<string>(existsSync(state) ? (JSON.parse(readFileSync(state, "utf8")) as string[]) : []);
  const events: Obj[] = [];
  for (const target of handTargets(root)) {
    const hand = loadHand(root, target);
    for (const record of [...Object.values(hand.files), ...(hand.retired as unknown as HandRecord[])]) {
      for (const e of record.events ?? []) {
        const id = `${target}:${record.path}:${e["at"]}:${e["event"]}`;
        if (told.has(id)) continue;
        events.push({ key: id, event: e["event"], target, path: record.path, owner: record.owner, people: [record.owner] });
      }
    }
  }
  if (!command) return { command: null, events, failed: [] };
  const failed: string[] = [];
  for (const e of events) {
    const run = spawnSync("sh", ["-c", command], { input: JSON.stringify(e), encoding: "utf8", env: { ...process.env, SHERPA_EVENT: `hand-${e["event"]}`, SHERPA_SUBJECT: String(e["path"]), SHERPA_TEXT: `${e["path"]} on ${e["target"]}: ${e["event"]}` } });
    if (run.status === 0) told.add(e["key"] as string);
    else failed.push(e["key"] as string);
  }
  mkdirSync(join(settingsDir(), "notified"), { recursive: true });
  writeText(state, JSON.stringify([...told].sort(), null, 2));
  return { command, events, failed };
}
