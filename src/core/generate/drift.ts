import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { writeText } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { Workspace, type Pack } from "../workspace.js";
import { canonicalPath } from "../hand/record.js";
import { cachePath } from "./implement.js";
import { planTarget, type Plan, type Unit } from "./plan.js";
import { LOCK, contentHash, fileOf, readForHash, readLock, stateOf, type Lock, type UnitState } from "./write.js";

/**
 * One way the generated tree of a target is not what the engine would write from the frozen inputs.
 * edited, missing, unknown: the tree changed and no input did; this is drift. stale, stub: an input changed
 * and the code was not generated again; `sherpa generate` settles it.
 */
export interface DriftEntry {
  target: string;
  /** From the project root. */
  path: string;
  unit?: string;
  state: Exclude<UnitState, "current" | "person"> | "unknown";
  /** Whether `sherpa drift --restore` can put the engine's file back without a model. */
  restorable: boolean;
  message: string;
}

/** Not part of what the engine wrote: the output of builds. A pack names the rest its tools keep for themselves (`deliver.ignore`, 0145). */
const BUILD_OUTPUT = new Set(["build", "DerivedData"]);

/** The names a pack's tools keep for themselves: xcuserdata, a .xcuserstate, local.properties. A `*` matches any characters. */
export function ignoredBy(pack: Pack | undefined): (name: string) => boolean {
  // A glob names a file or folder anywhere in the tree (`**/xcuserdata/**`, `*.xcuserstate`): it is matched on each name.
  const patterns = asArray<string>((pack?.manifest["deliver"] as Obj | undefined)?.["ignore"]).map((g) => g.replace(/^\*\*\//, "").replace(/\/\*\*$/, "")).map((p) => new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*")}$`));
  return (name) => BUILD_OUTPUT.has(name) || patterns.some((p) => p.test(name));
}

function filesUnder(dir: string, ignored: (name: string) => boolean, rel = ""): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .sort()
    .flatMap((name) => {
      const full = join(dir, name);
      if (ignored(name)) return [];
      if (statSync(full).isDirectory()) return name.startsWith(".") ? [] : filesUnder(full, ignored, `${rel}${name}/`);
      return [`${rel}${name}`];
    });
}

const SAY: Record<DriftEntry["state"], string> = {
  edited: "the file is not what the engine wrote: generated code is never edited by hand; the change goes through the IR",
  missing: "the file the engine wrote is gone",
  unknown: "the engine did not write this file: nothing is added to the generated tree by hand",
  stale: "an input of the file changed since it was generated; run sherpa generate",
  revalidate: "only how the file is written changed (model, prompts, guide, rules, pack version): sherpa generate checks its bytes again before anyone writes it again",
  stub: "a model has not written the file yet; run sherpa generate",
  "needs-revalidation": "code a person wrote and a record keeps, and its key changed: sherpa generate checks its bytes again, and renews the record or escalates",
  "in-change": "an edit by hand declared as work in progress (sherpa hand declare): it passes the hook, and G3 and G4 refuse it until it is adopted or undone",
};

/** What the engine would write for a unit without a model, if it can say. For a person's file: its canonical copy. */
function engineContent(root: string, plan: Plan, unit: Unit, lock: Lock): string | Buffer | undefined {
  if (unit.bytes !== undefined) return unit.bytes;
  if (unit.writer !== "model") return unit.content;
  if (lock.files[unit.path]?.origin === "person") {
    const copy = canonicalPath(root, plan.target, unit.path);
    if (!existsSync(copy)) return undefined;
    const content = readFileSync(copy, "utf8");
    return contentHash(lock, plan, content) === lock.files[unit.path]?.content ? content : undefined;
  }
  const cached = cachePath(root, unit.key);
  if (!existsSync(cached)) return undefined;
  const content = (JSON.parse(readFileSync(cached, "utf8")) as { content: string }).content;
  // The cache holds the file before its header was restamped; it is the engine's only if the lock agrees.
  return contentHash(lock, plan, content) === lock.files[unit.path]?.content ? content : undefined;
}

export function driftOfPlan(ws: Workspace, plan: Plan, lock: Lock = readLock(ws, plan)): DriftEntry[] {
  const out: DriftEntry[] = [];
  const at = (path: string): string => `${plan.root}/${path}`;
  for (const unit of plan.units) {
    const found = stateOf(ws, plan, lock, unit);
    if (found === "current" || found === "person") continue;
    // A file the engine never wrote is not gone: it waits for the first generation.
    const fresh = found === "missing" && lock.files[unit.path] === undefined;
    const state = fresh ? "stale" : found;
    if (fresh) {
      out.push({ target: plan.target, path: at(unit.path), unit: unit.id, state, restorable: false, message: "the file was not generated yet; run sherpa generate" });
      continue;
    }
    const drifted = state === "edited" || state === "missing";
    out.push({ target: plan.target, path: at(unit.path), unit: unit.id, state, restorable: drifted && (lock.files[unit.path]?.validatedUnder ?? lock.files[unit.path]?.input) === unit.key && engineContent(ws.root, plan, unit, lock) !== undefined, message: SAY[state] });
  }
  const planned = new Set(plan.units.map((u) => u.path));
  for (const path of filesUnder(join(ws.root, plan.root), ignoredBy(plan.pack))) {
    if (path === LOCK || planned.has(path)) continue;
    // A file the engine wrote for an IR that is being revised: it stays as it was written until the new version is frozen and generated.
    const entry = lock.files[path];
    const bytes = readFileSync(join(ws.root, plan.root, path));
    if (entry && (entry.content === contentHash(lock, plan, bytes.toString("utf8")) || entry.content === contentHash(lock, plan, bytes))) {
      out.push({ target: plan.target, path: at(path), unit: entry.unit, state: "stale", restorable: false, message: "the file was generated from an IR that is not frozen at that version now; sherpa generate settles it once the IR is frozen" });
      continue;
    }
    out.push({ target: plan.target, path: at(path), ...(entry ? { unit: entry.unit } : {}), state: entry ? "edited" : "unknown", restorable: false, message: entry ? SAY.edited : SAY.unknown });
  }
  return out;
}

/** The targets a project generates code for: those of its frozen compositions, else every pack that can generate. */
export function targetsOf(ws: Workspace): string[] {
  const named = ws.files.filter((f) => f.kind === "composition").flatMap((f) => (f.data["app"]?.["targets"] ?? []) as string[]);
  const usable = [...ws.packs.values()].filter((p) => p.manifest["root"] && p.manifest["types"]).map((p) => p.target);
  return [...new Set(named.length > 0 ? named.filter((t) => usable.includes(t)) : usable)].sort();
}

/** Drift of every target, or of one. Calls no model and runs no tool. */
export function driftOf(root: string, target?: string): DriftEntry[] {
  const ws = Workspace.load(root);
  return (target ? [target] : targetsOf(ws)).flatMap((t) => driftOfPlan(ws, planTarget(ws, t)));
}

/**
 * Puts back the files the engine wrote, where it can do so without a model: what programs write, and what a model
 * wrote when the local cache still holds it. Files nobody generated are left for a person to remove.
 */
/** `only`: the units' paths (in the target's folder) to restore, or a test on them; the others are left as they are (S1-05: a flow restores its own files). */
export function restoreDrift(root: string, target?: string, only?: readonly string[] | ((path: string) => boolean)): { restored: string[]; left: DriftEntry[] } {
  const wanted = (path: string): boolean => (only === undefined ? true : typeof only === "function" ? only(path) : only.includes(path));
  const ws = Workspace.load(root);
  const restored: string[] = [];
  const left: DriftEntry[] = [];
  for (const t of target ? [target] : targetsOf(ws)) {
    const plan = planTarget(ws, t);
    const lock = readLock(ws, plan);
    for (const entry of driftOfPlan(ws, plan, lock)) {
      const unit = plan.units.find((u) => u.id === entry.unit);
      if (only !== undefined && (!unit || !wanted(unit.path))) continue;
      const content = unit && entry.restorable ? engineContent(ws.root, plan, unit, lock) : undefined;
      if (!unit || content === undefined) {
        left.push(entry);
        continue;
      }
      if (typeof content === "string") writeText(fileOf(ws, plan, unit), content);
      else writeText(fileOf(ws, plan, unit), content);
      if (contentHash(lock, plan, readForHash(ws, plan, unit) ?? "") === lock.files[unit.path]?.content) restored.push(entry.path);
      else left.push(entry);
    }
  }
  return { restored, left };
}
