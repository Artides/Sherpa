import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { answerProblem } from "../answers.js";
import { loadApprovers } from "../approvers.js";
import { canonical } from "../signing.js";
import { writeYaml } from "../store.js";
import type { Obj } from "../util.js";

/**
 * Code people write, kept (decision 0090). A file a model would write may hold a person's bytes on two rungs of the
 * ladder of 5.1: a **seed**, which stays while it passes the checks of the IR and gives way to the IR when it does not,
 * and a **unit**, which stays with a reason and an owner, is renewed by a program while it passes, and escalates when it
 * does not. Each is a signed record in `.sherpa/units/<target>.yaml`, with its canonical copy beside it.
 */
export type Rung = "seed" | "unit";
export const REASONS = ["ir-gap", "pack-gap", "model-capability", "platform-quirk", "neutral"] as const;
export type Reason = (typeof REASONS)[number];
export type Choice = "keep" | "accept" | "adapt";

export interface Escalation {
  /** contract: a unit's code fails its checks after its key changed. outside: a seed was written again and a region changed outside its changed element. */
  kind: "contract" | "outside";
  at: string;
  stage?: string;
  problems: string[];
  /** Under `.sherpa/units/<target>/proposals/`: what the implementer wrote in minimal-diff from the person's bytes. */
  proposal?: string;
  proposalPasses?: boolean;
  regions?: string[];
  options: Choice[];
  default: Choice;
}

export interface HandRecord {
  /** Signed. */
  kind: "hand-unit";
  target: string;
  path: string;
  unit: string;
  ir: string;
  rung: Rung;
  reason?: Reason;
  owner: string;
  /** The hash of the body, as the lock keeps it. */
  content: string;
  by: string;
  at: string;
  /** The git author when the project does not sign (0179); `signer` and `signature` when it does. */
  author?: string;
  signer?: string;
  signature?: string;
  /** Written by programs, not signed: the key the bytes were last checked under, where the record stands, how often a person kept it. */
  key: string;
  status: "current" | "stale" | "escalated";
  keeps: number;
  escalation?: Escalation;
  events: Obj[];
}

export interface CapDecision {
  kind: "hand-cap";
  target: string;
  ir: string;
  count: number;
  by: string;
  at: string;
  author?: string;
  signer?: string;
  signature?: string;
}

export interface HandFile {
  files: Record<string, HandRecord>;
  /** Edits declared as work in progress (`in-change`): they pass the hook and fail G3 and G4. */
  declared: Record<string, { at: string; note?: string }>;
  caps: Record<string, CapDecision>;
  /** Records that ended: a seed that gave way to the IR, a unit whose proposal was accepted. */
  retired: Obj[];
}

export function handDir(root: string): string {
  return join(root, ".sherpa", "units");
}

export function handPath(root: string, target: string): string {
  return join(handDir(root), `${target}.yaml`);
}

/** The canonical copy of a person's file: what the tree is put back from. */
export function canonicalPath(root: string, target: string, path: string): string {
  return join(handDir(root), target, "files", path);
}

export function proposalPath(root: string, target: string, path: string): string {
  return join(handDir(root), target, "proposals", path);
}

const cache = new Map<string, { stamp: string; file: HandFile }>();

/** The records of a target, or none. Read again only when the file changed. */
export function loadHand(root: string, target: string): HandFile {
  const path = handPath(root, target);
  if (!existsSync(path)) return { files: {}, declared: {}, caps: {}, retired: [] };
  const stat = statSync(path);
  const stamp = `${stat.mtimeMs}:${stat.size}`;
  const known = cache.get(path);
  if (known && known.stamp === stamp) return structuredClone(known.file);
  const data = (parse(readFileSync(path, "utf8")) ?? {}) as Partial<HandFile>;
  const file: HandFile = { files: data.files ?? {}, declared: data.declared ?? {}, caps: data.caps ?? {}, retired: data.retired ?? [] };
  cache.set(path, { stamp, file });
  return structuredClone(file);
}

export function saveHand(root: string, target: string, file: HandFile): void {
  const path = handPath(root, target);
  writeYaml(path, JSON.parse(JSON.stringify(file)), "Code people write and keep, by target (decision 0090). Written by sherpa hand; the signed fields are never edited by hand.");
  cache.delete(path);
}

/** The targets that have records. */
export function handTargets(root: string): string[] {
  const dir = handDir(root);
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((n) => n.endsWith(".yaml"))
    .map((n) => n.slice(0, -5))
    .sort();
}

/** What a person signed of a record: never what programs write after (the key, the status, the events). */
export function signedOf(record: Pick<HandRecord, "kind" | "target" | "path" | "unit" | "ir" | "rung" | "reason" | "owner" | "content">): Obj {
  return { kind: record.kind, target: record.target, path: record.path, unit: record.unit, ir: record.ir, rung: record.rung, ...(record.reason ? { reason: record.reason } : {}), owner: record.owner, content: record.content };
}

const verified = new Map<string, string | undefined>();

function problemOf(root: string, entry: Obj): string | undefined {
  const id = `${root}\n${canonical(entry)}`;
  if (!verified.has(id)) verified.set(id, answerProblem(entry, loadApprovers(root)));
  return verified.get(id);
}

/** Why a record does not count, or nothing: its signature must hold over what it says. */
export function recordProblem(root: string, record: HandRecord): string | undefined {
  if (record.kind !== "hand-unit") return "it is not a record of code people write";
  return problemOf(root, { ...signedOf(record), by: record.by, at: record.at, signer: record.signer, signature: record.signature });
}

export function capProblem(root: string, cap: CapDecision): string | undefined {
  return problemOf(root, { kind: cap.kind, target: cap.target, ir: cap.ir, count: cap.count, by: cap.by, at: cap.at, signer: cap.signer, signature: cap.signature });
}

/**
 * What a model's context may never hold: the path of a file people wrote and keep, or of `.sherpa/units/`. The seed is never
 * an input of `ir.write`, `ir.revise` or the scenario writer (0090); the check refuses the call before it is made.
 */
export function handContextProblems(root: string, text: string): string[] {
  const out: string[] = [];
  if (text.includes(".sherpa/units/")) out.push("the context would hold .sherpa/units/, where code people write is kept");
  for (const target of handTargets(root)) {
    for (const path of Object.keys(loadHand(root, target).files)) {
      if (text.includes(path)) out.push(`the context would hold ${path} of ${target}, code a person wrote`);
    }
  }
  return out;
}

export class HandContextRefused extends Error {}

/** Throws before a call whose context would carry code people write. */
export function refuseHandContext(root: string, text: string, role: string): void {
  const problems = handContextProblems(root, text);
  if (problems.length > 0) throw new HandContextRefused(`hand/context: the context of ${role} is refused: ${problems.join("; ")}`);
}

/** The cap of person units per IR and target (`limits.personUnits`, default 2). */
export function capOf(config: Obj | undefined): number {
  return ((config?.["limits"] as Obj | undefined)?.["personUnits"] as number | undefined) ?? 2;
}

/** The problems G3 and G4 report for the records of a target: an escalation open, a record whose signature does not hold, a cap passed without a decision. */
export function handProblems(root: string, target: string, config: Obj | undefined, irs?: ReadonlySet<string>): { path: string; ir: string; rule: string; message: string; waits: boolean }[] {
  const hand = loadHand(root, target);
  const out: { path: string; ir: string; rule: string; message: string; waits: boolean }[] = [];
  for (const record of Object.values(hand.files)) {
    if (irs && !irs.has(record.ir)) continue;
    const problem = recordProblem(root, record);
    if (problem) out.push({ path: record.path, ir: record.ir, rule: "hand/record", message: `the record of the code people wrote in ${record.path} does not count: ${problem}`, waits: false });
    if (record.status === "escalated") {
      const e = record.escalation!;
      out.push({ path: record.path, ir: record.ir, rule: "hand/escalation", message: `${record.path} is escalated (${e.kind}): its owner ${record.owner} decides with "sherpa hand decide" (${e.options.join(", ")}; recommended: ${e.default})`, waits: false });
    }
  }
  const cap = capOf(config);
  const byIr = new Map<string, number>();
  for (const record of Object.values(hand.files)) if (record.rung === "unit" && (!irs || irs.has(record.ir))) byIr.set(record.ir, (byIr.get(record.ir) ?? 0) + 1);
  for (const [ir, count] of byIr) {
    if (count <= cap) continue;
    const decided = hand.caps[ir];
    if (decided && decided.count >= count && !capProblem(root, decided)) continue;
    out.push({ path: "", ir, rule: "hand/cap", message: `${ir} on ${target} has ${count} units of code people keep, over the cap of ${cap}: a person decides with "sherpa hand cap ${ir} --target ${target}", or the code goes back to the IR, a hook or L4`, waits: true });
  }
  return out;
}
