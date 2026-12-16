import { compareText } from "../util.js";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { readLines } from "../store.js";
import { Workspace } from "../workspace.js";
import { planTarget, sliceText, type Unit } from "./plan.js";

/** The kinds of unit the cold proof chooses among: those where behaviour lives (0073). */
export const COLD_KINDS = new Set(["machine", "screenModel", "useCase", "screenView"]);

export interface ColdChoice {
  unit: string;
  path: string;
  kind: string;
  /** Why it was chosen: the repairs it needed in the runs on record, or the length of its slice. */
  why: string;
}

/**
 * The units the cold proof writes from nothing (0073). First those a repair wrote in the runs on record, most repaired
 * first: what was hard to write once is what the proof must show the IR suffices for. Then, to fill `n`, the units with
 * the longest slice of the IR. Only machines, state holders, use cases that call a port, and views.
 */
export function coldUnits(root: string, target: string, n = 3): ColdChoice[] {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const eligible = plan.units.filter((u) => u.writer === "model" && COLD_KINDS.has(u.kind) && (u.kind !== "useCase" || /\bcall:/.test(sliceText(u))));
  const repairs = new Map<string, number>();
  const runs = join(root, ".sherpa", "runs");
  for (const name of existsSync(runs) ? readdirSync(runs).filter((f) => f.endsWith(".jsonl")) : [])
    for (const entry of readLines(join(runs, name))) if (entry["event"] === "repair-write" && entry["target"] === target) repairs.set(entry["unit"] as string, (repairs.get(entry["unit"] as string) ?? 0) + 1);
  const choice = (u: Unit, why: string): ColdChoice => ({ unit: u.id, path: u.path, kind: u.kind, why });
  const repaired = eligible
    .filter((u) => repairs.has(u.id))
    .sort((a, b) => repairs.get(b.id)! - repairs.get(a.id)! || compareText(a.id, b.id))
    .map((u) => choice(u, `a repair wrote it ${repairs.get(u.id)} time(s) in the runs on record`));
  const longest = eligible
    .filter((u) => !repairs.has(u.id))
    .map((u) => ({ u, size: sliceText(u).length }))
    .sort((a, b) => b.size - a.size || compareText(a.u.id, b.u.id))
    .map(({ u, size }) => choice(u, `its slice of the IR is ${size} characters long`));
  return [...repaired, ...longest].slice(0, n);
}
