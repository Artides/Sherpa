import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { ensureDir, writeText } from "../store.js";
import { sha256, type Obj } from "../util.js";
import type { Workspace } from "../workspace.js";
import { loadHand, recordProblem, type Rung } from "../hand/record.js";
import { NOT_GENERATED, type Plan, type Unit } from "./plan.js";

export const LOCK = "sherpa.lock.json";

export interface LockEntry {
  unit: string;
  ir?: string;
  version?: string;
  writer: string;
  /** The key of the unit when the file was written. */
  input: string;
  /** The key under which the checks last passed on these bytes. A unit is current when this is the key of the plan. */
  validatedUnder?: string;
  /** For a model unit: the half of the key that says what the file is about (slice, stub, path, wire). */
  inputs?: string;
  /** For a model unit: the half of the key that says how it is written (the implementer's model, prompts, guide and rules, the pack's version). */
  process?: string;
  /** The hash of the file as the engine left it, without its header line (format 2); of the whole file in a lock of format 1. */
  content: string;
  /** For a unit a model wrote: the model. */
  model?: string;
  /** A person wrote these bytes and a signed record keeps them (0090): a seed or a unit. Absent: the engine wrote them. */
  origin?: "person";
  rung?: Rung;
  /** For a unit a model wrote, where it came from (D3, 0070): the role's effort, the provider, and the hash of the call that wrote these bytes. In no key and no hash. */
  effort?: string;
  provider?: string;
  promptHash?: string;
}

/** What the lock records of the call that wrote a model unit's bytes. */
export type Provenance = Pick<LockEntry, "effort" | "provider" | "promptHash">;

/** The provenance an entry carries, to keep it when the bytes stay. */
export function provenanceOf(entry: Provenance | undefined): Provenance {
  return { ...(entry?.effort ? { effort: entry.effort } : {}), ...(entry?.provider ? { provider: entry.provider } : {}), ...(entry?.promptHash ? { promptHash: entry.promptHash } : {}) };
}

export interface Lock {
  /** 2: content hashes are of the body, and entries say what they were validated under. Absent: the format before M6a. */
  format?: number;
  target: string;
  pack: string;
  files: Record<string, LockEntry>;
}

export const LOCK_FORMAT = 2;

/** The text that starts every header a pack writes, whatever comment syntax the file uses. */
export function headerMark(plan: Plan): string {
  return (plan.pack.manifest["header"] as string).replace(/^\W+/, "").split("{stamp}")[0]!.trim();
}

/**
 * The file without its header line: what the header says (the version of the IR, the key, the pack) is where the file came from,
 * not what it is, so a new version of an IR that leaves the code alone leaves this hash alone.
 */
export function bodyOf(content: string, mark: string): string {
  const lines = content.split("\n");
  const at = lines.findIndex((line) => line.includes(mark));
  if (at >= 0) return [...lines.slice(0, at), ...lines.slice(at + 1)].join("\n");
  // A data file has no comment to hold a header: the version and the hash of the IR it was computed from say where it came from, as a header does.
  if (lines[0] === "{" && lines.some((line) => line.startsWith('  "irHash": '))) return lines.filter((line) => !/^ {2}"(version|irHash)": /.test(line)).join("\n");
  return content;
}

/** The hash a lock of this format keeps for a file. A binary file (an asset, M16) is hashed as its bytes. */
export function contentHash(lock: Lock, plan: Plan, content: string | Buffer): string {
  if (typeof content !== "string") return sha256(content);
  return lock.format === LOCK_FORMAT ? sha256(bodyOf(content, headerMark(plan))) : sha256(content);
}

/** A lock written before M6a is read as it is, and written only after `sherpa lock migrate`. */
function writable(ws: Workspace, plan: Plan, lock: Lock): void {
  if (lock.format !== LOCK_FORMAT && Object.keys(lock.files).length > 0) throw new Error(`the lock of ${plan.target} (${ws.rel(lockPath(ws, plan))}) is in the format before M6a: run "sherpa lock migrate" first`);
}

export function lockPath(ws: Workspace, plan: Plan): string {
  return join(ws.root, plan.root, LOCK);
}

export function readLock(ws: Workspace, plan: Plan): Lock {
  const path = lockPath(ws, plan);
  if (!existsSync(path)) return { format: LOCK_FORMAT, target: plan.target, pack: `${plan.target}@${plan.pack.manifest["version"]}`, files: {} };
  return JSON.parse(readFileSync(path, "utf8")) as Lock;
}

export function writeLock(ws: Workspace, plan: Plan, lock: Lock): void {
  writable(ws, plan, lock);
  const files = Object.fromEntries(Object.entries(lock.files).sort(([a], [b]) => a.localeCompare(b)));
  writeText(lockPath(ws, plan), `${JSON.stringify({ format: LOCK_FORMAT, target: plan.target, pack: `${plan.target}@${plan.pack.manifest["version"]}`, files }, null, 2)}\n`);
}

export function fileOf(ws: Workspace, plan: Plan, unit: Unit): string {
  return join(ws.root, plan.root, unit.path);
}

export function read(ws: Workspace, plan: Plan, unit: Unit): string | undefined {
  const path = fileOf(ws, plan, unit);
  return existsSync(path) ? readFileSync(path, "utf8") : undefined;
}

/** A unit's file as the lock hashes it: bytes for a binary unit, text for every other. */
export function readForHash(ws: Workspace, plan: Plan, unit: Unit): string | Buffer | undefined {
  const path = fileOf(ws, plan, unit);
  if (!existsSync(path)) return undefined;
  return unit.bytes !== undefined ? readFileSync(path) : readFileSync(path, "utf8");
}

/** The lock entry of a file the engine has just written or checked: validated under the key of the plan. `input` stays the key it was generated under when given. */
export function entryOf(plan: Plan, unit: Unit, content: string | Buffer, model?: string, input?: string, provenance: Provenance = {}): LockEntry {
  return {
    unit: unit.id,
    ...(unit.ir ? { ir: unit.ir, version: unit.version! } : {}),
    writer: unit.writer,
    input: input ?? unit.key,
    validatedUnder: unit.key,
    ...(unit.inputs ? { inputs: unit.inputs, process: unit.process! } : {}),
    content: typeof content === "string" ? sha256(bodyOf(content, headerMark(plan))) : sha256(content),
    ...(model ? { model } : {}),
    ...(model ? provenanceOf(provenance) : {}),
  };
}

export type UnitState = "current" | "revalidate" | "stale" | "stub" | "missing" | "edited" | "person" | "needs-revalidation" | "in-change";

/**
 * Where a unit stands on disk. current: the file is what the engine wrote, and its checks passed under this key.
 * revalidate: a model wrote it, and only how it is written changed (model, prompts, guide, rules, pack version), not what it is
 * about: its bytes are checked again before anyone writes them again. stale: what it is about changed.
 * stub: a model has not written it yet. edited: someone changed it by hand.
 * Code people write (0090): person: a person's bytes a signed record keeps, checked under this key. needs-revalidation: the
 * same bytes, and the key changed: generate checks them again. in-change: an edit declared as work in progress, not adopted.
 * A person's file whose record is missing, does not hold or says other bytes is edited.
 */
export function stateOf(ws: Workspace, plan: Plan, lock: Lock, unit: Unit): UnitState {
  const content = readForHash(ws, plan, unit);
  const entry = lock.files[unit.path];
  if (content === undefined) return "missing";
  const hand = loadHand(ws.root, plan.target);
  if (!entry || entry.content !== contentHash(lock, plan, content)) return hand.declared[unit.path] ? "in-change" : "edited";
  if (unit.writer === "model" && typeof content === "string" && content.includes(NOT_GENERATED)) return "stub";
  if (entry.origin === "person") {
    const record = hand.files[unit.path];
    if (!record || record.content !== entry.content || recordProblem(ws.root, record) !== undefined) return "edited";
    if (record.status === "stale") return "stale";
    return (entry.validatedUnder ?? entry.input) === unit.key ? "person" : "needs-revalidation";
  }
  if ((entry.validatedUnder ?? entry.input) === unit.key) return "current";
  if (unit.writer === "model" && entry.inputs !== undefined && entry.inputs === unit.inputs) return "revalidate";
  return "stale";
}

/** Where the file a model wrote for other inputs is kept while its stub stands in for it: what the implementer starts from. */
export function previousPath(root: string, target: string, path: string): string {
  return join(root, ".sherpa", "cache", "previous", target, path);
}

/**
 * Writes what programs write: every template and data unit, and a stub for each model unit that has no file
 * or was written for other inputs. A model unit written for these inputs is left as it is. Files of units that are
 * gone are removed. Gives the paths it changed.
 *
 * Why a stale model unit becomes a stub: the templates around it are written again at once, and code written against
 * the old ones may not compile against the new. The stub always compiles, so the build of every other IR in the tree
 * keeps working until the implementer writes the unit again. The old file is set aside for the implementer to start from.
 */
export function materialize(ws: Workspace, plan: Plan): { lock: Lock; changed: string[]; removed: string[] } {
  const lock = readLock(ws, plan);
  writable(ws, plan, lock);
  const changed: string[] = [];
  for (const unit of plan.units) {
    const current = read(ws, plan, unit);
    if (unit.writer === "model") {
      const entry = lock.files[unit.path];
      if (current !== undefined && entry) {
        // Left alone: what was validated for this key, what only waits to be checked again, a stub, and a file someone changed by hand (that is drift, and is reported).
        if (stateOf(ws, plan, lock, unit) !== "stale" || entry.input === "stub") continue;
        writeText(previousPath(ws.root, plan.target, unit.path), current);
      }
      writeText(fileOf(ws, plan, unit), unit.content);
      lock.files[unit.path] = { ...entryOf(plan, unit, unit.content), input: "stub", validatedUnder: "stub" };
      changed.push(unit.path);
      continue;
    }
    if (unit.bytes !== undefined) {
      const on = readForHash(ws, plan, unit);
      if (!(on instanceof Buffer) || !on.equals(unit.bytes)) {
        ensureDir(dirname(fileOf(ws, plan, unit)));
        writeFileSync(fileOf(ws, plan, unit), unit.bytes);
        changed.push(unit.path);
      }
      lock.files[unit.path] = entryOf(plan, unit, unit.bytes);
      continue;
    }
    if (current !== unit.content) {
      writeText(fileOf(ws, plan, unit), unit.content);
      changed.push(unit.path);
    }
    lock.files[unit.path] = entryOf(plan, unit, unit.content);
  }
  const planned = new Set(plan.units.map((u) => u.path));
  const removed = Object.keys(lock.files).filter((path) => !planned.has(path));
  for (const path of removed) {
    rmSync(join(ws.root, plan.root, path), { force: true });
    delete lock.files[path];
  }
  writeLock(ws, plan, lock);
  return { lock, changed, removed };
}

/** Records a file a model wrote, after the formatter ran on it. */
export function recordModelUnit(ws: Workspace, plan: Plan, lock: Lock, unit: Unit, model: string, input?: string, provenance?: Provenance): void {
  lock.files[unit.path] = entryOf(plan, unit, read(ws, plan, unit) ?? "", model, input, provenance);
}

/** Records a person's file: its bytes as they are, validated under the key of the plan (0090). */
export function recordPersonUnit(ws: Workspace, plan: Plan, lock: Lock, unit: Unit, rung: Rung, input?: string): void {
  const { model: _model, ...entry } = entryOf(plan, unit, read(ws, plan, unit) ?? "", undefined, input);
  lock.files[unit.path] = { ...entry, origin: "person", rung };
}

export function summaryOf(ws: Workspace, plan: Plan, lock: Lock): Obj[] {
  return plan.units.map((unit) => ({ unit: unit.id, path: unit.path, writer: unit.writer, state: stateOf(ws, plan, lock, unit) }));
}

export interface Migration {
  target: string;
  /** The lock was already in the current format. */
  already: boolean;
  files: number;
  /** Files whose bytes are not what the old lock says: nothing is written while there is one. */
  refused: string[];
}

/**
 * Rewrites a lock of the format before M6a: content hashes of the body, and each entry validated under the key it was
 * written under. A file that is not what the old lock says is not blessed by the migration: the lock is left as it was.
 */
export function migrateLock(ws: Workspace, plan: Plan): Migration {
  const lock = readLock(ws, plan);
  if (lock.format === LOCK_FORMAT) return { target: plan.target, already: true, files: Object.keys(lock.files).length, refused: [] };
  const units = new Map(plan.units.map((u) => [u.path, u]));
  const refused: string[] = [];
  const files: Record<string, LockEntry> = {};
  for (const [path, entry] of Object.entries(lock.files)) {
    const full = join(ws.root, plan.root, path);
    const content = existsSync(full) ? readFileSync(full, "utf8") : undefined;
    if (content === undefined || sha256(content) !== entry.content) {
      refused.push(path);
      continue;
    }
    const unit = units.get(path);
    // The halves of the key are known only when the file was written under the key the plan gives now.
    const halves = unit?.inputs && unit.key === entry.input ? { inputs: unit.inputs, process: unit.process! } : {};
    files[path] = { ...entry, validatedUnder: entry.input, ...halves, content: sha256(bodyOf(content, headerMark(plan))) };
  }
  if (refused.length === 0) writeLock(ws, plan, { ...lock, format: LOCK_FORMAT, files });
  return { target: plan.target, already: false, files: Object.keys(files).length, refused };
}
