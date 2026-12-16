import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { writeYaml } from "../store.js";
import { asArray, type Obj, compareText } from "../util.js";
import { CASE_ROLES, loadBaseline, loadCases } from "./run.js";

/**
 * The canary (0072): the G0 cases whose labels a program computes and that measure a judge, run again on a schedule with the
 * models as they are, and compared case by case with the accepted baseline. It accepts nothing. A model that changed under
 * the same ID is seen only here, as a measured regression and not as a guarantee.
 */
export const CANARY_KINDS = ["verifier", "probe", "revise", "scenario", "skill", "risk"];

/** How far a metric of one case may fall from the same case in the baseline. Cost may rise by half. */
const FALL: Record<string, number> = { agreement: 0.15, recall: 0.34, fixed: 0.34, valid: 0.2, clean: 0.5 };
const RISE = 0.5;

/** The IDs of the cases the canary runs: a case says `canary: true` or `false`; else the kinds that measure judges. */
export function canaryCases(root: string, projectOnly = false): string[] {
  return loadCases(root, projectOnly)
    .filter((c) => (c["canary"] === undefined ? CANARY_KINDS.includes(c["kind"] as string) : c["canary"] === true))
    .map((c) => c["id"] as string);
}

/** What one case of a canary shows against the same case in the baseline: its own floors, and each metric that fell too far. */
export function caseProblems(run: Obj, accepted: Obj | undefined): string[] {
  const out = [...asArray<string>(run["failed"])];
  if (!accepted) return [...out, "not in the accepted baseline"];
  const now = (run["metrics"] ?? {}) as Obj;
  const then = (accepted["metrics"] ?? {}) as Obj;
  for (const [metric, fall] of Object.entries(FALL)) {
    const [a, b] = [now[metric], then[metric]];
    if (typeof b === "number" && (typeof a !== "number" || a < b - fall)) out.push(`${metric} fell from ${b} to ${a ?? "nothing"}`);
  }
  const [cost, costThen] = [now["costPerIr"], then["costPerIr"]];
  if (typeof cost === "number" && typeof costThen === "number" && costThen > 0 && cost > costThen * (1 + RISE)) out.push(`costPerIr rose from $${costThen} to $${cost}`);
  return out;
}

export interface Canary {
  at: string;
  /** When the baseline it was compared with was accepted. */
  baseline: string | null;
  status: "pass" | "fail";
  cases: { id: string; kind: string; problems: string[]; metrics: Obj | null }[];
  /** By role, what its cases showed. A role with nothing is not listed. */
  roles: Record<string, string[]>;
}

/** The canary of a G0 run over the canary's cases: compared case by case, written under .sherpa/evals/canary. */
export function writeCanary(root: string, result: Obj, now: Date): { canary: Canary; path: string } {
  const baseline = loadBaseline(root);
  const accepted = new Map(asArray<Obj>(baseline?.["cases"]).map((c) => [c["id"], c]));
  const cases = asArray<Obj>(result["cases"]).map((c) => ({ id: c["id"] as string, kind: c["kind"] as string, problems: caseProblems(c, accepted.get(c["id"])), metrics: (c["metrics"] as Obj | undefined) ?? null }));
  const roles: Record<string, string[]> = {};
  for (const c of cases) for (const role of c.problems.length > 0 ? (CASE_ROLES[c.kind] ?? []) : []) (roles[role] ??= []).push(...c.problems.map((p) => `${c.id}: ${p}`));
  const canary: Canary = { at: now.toISOString(), baseline: (baseline?.["acceptedAt"] as string | undefined) ?? null, status: cases.some((c) => c.problems.length > 0) ? "fail" : "pass", cases, roles };
  const path = join(root, ".sherpa", "evals", "canary", `${canary.at.replace(/[-:]/g, "").replace(/\..*$/, "")}.yaml`);
  writeYaml(path, JSON.parse(JSON.stringify(canary)), "A canary of G0: the judges' cases run again and compared with the accepted baseline. It accepted nothing (0072).");
  return { canary, path };
}

/** The last canary run since the accepted baseline, if any: an older one says nothing about the models the baseline measured. */
export function canaryOf(root: string): Canary | undefined {
  const dir = join(root, ".sherpa", "evals", "canary");
  if (!existsSync(dir)) return undefined;
  const since = loadBaseline(root)?.["acceptedAt"] as string | undefined;
  const all = readdirSync(dir)
    .filter((name) => name.endsWith(".yaml"))
    .map((name) => parse(readFileSync(join(dir, name), "utf8")) as Canary)
    .filter((c) => !since || c.at >= since)
    .sort((a, b) => compareText(a.at, b.at));
  return all.at(-1);
}
