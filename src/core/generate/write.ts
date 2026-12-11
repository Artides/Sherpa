import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { writeText } from "../store.js";
import { sha256, type Obj } from "../util.js";
import type { Workspace } from "../workspace.js";
import { NOT_GENERATED, type Plan, type Unit } from "./plan.js";

export const LOCK = "sherpa.lock.json";

export interface LockEntry {
  unit: string;
  ir?: string;
  version?: string;
  writer: string;
  /** The key of the unit when the file was written. */
  input: string;
  /** The hash of the file as the engine left it. */
  content: string;
  /** For a unit a model wrote: the model. */
  model?: string;
}

export interface Lock {
  target: string;
  pack: string;
  files: Record<string, LockEntry>;
}

export function lockPath(ws: Workspace, plan: Plan): string {
  return join(ws.root, plan.root, LOCK);
}

export function readLock(ws: Workspace, plan: Plan): Lock {
  const path = lockPath(ws, plan);
  if (!existsSync(path)) return { target: plan.target, pack: `${plan.target}@${plan.pack.manifest["version"]}`, files: {} };
  return JSON.parse(readFileSync(path, "utf8")) as Lock;
}

export function writeLock(ws: Workspace, plan: Plan, lock: Lock): void {
  const files = Object.fromEntries(Object.entries(lock.files).sort(([a], [b]) => a.localeCompare(b)));
  writeText(lockPath(ws, plan), `${JSON.stringify({ target: plan.target, pack: `${plan.target}@${plan.pack.manifest["version"]}`, files }, null, 2)}\n`);
}

export function fileOf(ws: Workspace, plan: Plan, unit: Unit): string {
  return join(ws.root, plan.root, unit.path);
}

export function read(ws: Workspace, plan: Plan, unit: Unit): string | undefined {
  const path = fileOf(ws, plan, unit);
  return existsSync(path) ? readFileSync(path, "utf8") : undefined;
}

export function entryOf(unit: Unit, content: string, model?: string): LockEntry {
  return { unit: unit.id, ...(unit.ir ? { ir: unit.ir, version: unit.version! } : {}), writer: unit.writer, input: unit.key, content: sha256(content), ...(model ? { model } : {}) };
}

export type UnitState = "current" | "stale" | "stub" | "missing" | "edited";

/**
 * Where a unit stands on disk. current: the file is what the engine wrote for this key.
 * stale: it was written for another key. stub: a model has not written it yet. edited: someone changed it by hand.
 */
export function stateOf(ws: Workspace, plan: Plan, lock: Lock, unit: Unit): UnitState {
  const content = read(ws, plan, unit);
  const entry = lock.files[unit.path];
  if (content === undefined) return "missing";
  if (!entry) return "edited";
  if (entry.content !== sha256(content)) return "edited";
  if (unit.writer === "model" && content.includes(NOT_GENERATED)) return "stub";
  return entry.input === unit.key ? "current" : "stale";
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
  const changed: string[] = [];
  for (const unit of plan.units) {
    const current = read(ws, plan, unit);
    if (unit.writer === "model") {
      const entry = lock.files[unit.path];
      if (current !== undefined && entry) {
        // Left alone: what was written for these inputs, a stub, and a file someone changed by hand (that is drift, and is reported).
        const superseded = entry.input !== unit.key && entry.input !== "stub" && entry.content === sha256(current) && !current.includes(NOT_GENERATED);
        if (!superseded) continue;
        writeText(previousPath(ws.root, plan.target, unit.path), current);
      }
      writeText(fileOf(ws, plan, unit), unit.content);
      lock.files[unit.path] = { ...entryOf(unit, unit.content), input: "stub" };
      changed.push(unit.path);
      continue;
    }
    if (current !== unit.content) {
      writeText(fileOf(ws, plan, unit), unit.content);
      changed.push(unit.path);
    }
    lock.files[unit.path] = entryOf(unit, unit.content);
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
export function recordModelUnit(ws: Workspace, plan: Plan, lock: Lock, unit: Unit, model: string): void {
  lock.files[unit.path] = entryOf(unit, read(ws, plan, unit) ?? "", model);
}

export function summaryOf(ws: Workspace, plan: Plan, lock: Lock): Obj[] {
  return plan.units.map((unit) => ({ unit: unit.id, path: unit.path, writer: unit.writer, state: stateOf(ws, plan, lock, unit) }));
}
