import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import type { Path } from "../ir/document.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { Interpreter, runScenarios, type ScenarioResult } from "./run.js";
import { buildWalks } from "./walks.js";

/** One small change to a feature IR that a good set of scenarios notices. */
export interface Mutant {
  /** Stable within one IR version: the kind of change and the element it changes. */
  id: string;
  /** Where the changed element is in the IR file. */
  path: Path;
  /** What was changed, for a person. */
  change: string;
  apply: (data: Obj) => void;
  /** False when no record of the interpreter can show the change (whether a node is enabled): listed, not scored (0074). */
  observable?: false;
}

export interface MutationReport {
  /** The observable mutants tried. */
  total: number;
  /** A scenario fails on the changed IR, or records something else than on the IR itself. */
  caught: number;
  /** The changed IR cannot run at all: it says nothing about the scenarios and is left out of the score. */
  invalid: number;
  /** Not caught. A survivor declared equivalent stays here when a walk refutes the declaration, with that walk. */
  survivors: { id: string; path: Path; change: string; counterexample?: string }[];
  /** caught / (total - invalid - equivalent); 1 when nothing could be changed. */
  score: number;
  /** Changes no record shows: tried by nobody, out of the score. */
  unobservable: { id: string; change: string }[];
  /** Survivors declared equivalent that no walk refutes: out of the score, with the reason given. */
  equivalent: { id: string; change: string; reason: string; by: string }[];
}

/** The nodes of a screen's view with their paths, depth first. */
function nodesOf(nodes: unknown, path: Path): { node: Obj; path: Path }[] {
  return asArray<Obj>(nodes).flatMap((node, i) => [{ node, path: [...path, i] }, ...nodesOf(node["children"], [...path, i, "children"])]);
}

/** Follows a path into the data. */
function atPath(data: Obj, path: Path): Obj {
  return path.reduce<Obj>((o, k) => o[k as never], data);
}

/** The changes tried on a feature IR, in the order of the file. Other kinds of IR have no scenarios and give none. */
export function mutantsOf(file: IrFile): Mutant[] {
  const mutants: Mutant[] = [];
  const add = (kind: string, element: string, path: Path, change: string, apply: (data: Obj) => void, observable = true): void => {
    mutants.push({ id: `${kind}:${element}`, path, change, apply, ...(observable ? {} : { observable: false as const }) });
  };
  asArray<Obj>(file.data["screens"]).forEach((screen, s) => {
    const machine = (screen["viewState"] ?? {}) as Obj;
    const at = (data: Obj): Obj => data["screens"][s]["viewState"];
    const states = asArray<Obj>(machine["states"]).map((x) => x["id"] as string);
    asArray<Obj>(machine["transitions"]).forEach((t, i) => {
      const name = `${screen["id"]}.${t["id"]}`;
      const path: Path = ["screens", s, "viewState", "transitions", i];
      add("removeTransition", name, path, `the transition ${name} is removed`, (d) => void at(d)["transitions"].splice(i, 1));
      if (typeof t["guard"] === "string") {
        add("negateGuard", name, [...path, "guard"], `the guard of ${name} is negated`, (d) => void (at(d)["transitions"][i]["guard"] = `!(${t["guard"]})`));
        add("dropGuard", name, [...path, "guard"], `the guard of ${name} is removed`, (d) => void delete at(d)["transitions"][i]["guard"]);
      }
      const other = states.find((id) => id !== t["to"]);
      if (other) add("retarget", name, [...path, "to"], `${name} leads to ${other} and not to ${t["to"]}`, (d) => void (at(d)["transitions"][i]["to"] = other));
      for (const field of Object.keys((t["assign"] ?? {}) as Obj)) {
        add("dropAssign", `${name}.${field}`, [...path, "assign", field], `${name} no longer assigns ${field}`, (d) => void delete at(d)["transitions"][i]["assign"][field]);
      }
      asArray<Obj>(t["effects"]).forEach((effect, e) => {
        const what = effect["run"] ? `run ${effect["run"]}` : effect["navigate"] ? `navigate ${effect["navigate"]}` : `effect ${e}`;
        add("dropEffect", `${name}.${e}`, [...path, "effects", e], `${name} no longer does "${what}"`, (d) => void at(d)["transitions"][i]["effects"].splice(e, 1));
      });
    });
    asArray<Obj>(machine["derived"]).forEach((derived, i) => {
      if (derived["type"] !== "bool") return;
      const name = `${screen["id"]}.${derived["id"]}`;
      add("negateDerived", name, ["screens", s, "viewState", "derived", i, "expr"], `the derived value ${name} is negated`, (d) => void (at(d)["derived"][i]["expr"] = `!(${derived["expr"]})`));
    });
    // What a person sees and can use on the screen (0074).
    for (const { node, path } of nodesOf((screen["view"] as Obj | undefined)?.["nodes"], ["screens", s, "view", "nodes"])) {
      const name = `${screen["id"]}.${node["id"]}`;
      if (typeof node["visibleWhen"] === "string") {
        add("negateVisible", name, [...path, "visibleWhen"], `${name} shows when it is hidden now, and the other way round`, (d) => void (atPath(d, path)["visibleWhen"] = `!(${node["visibleWhen"]})`));
        add("dropVisible", name, [...path, "visibleWhen"], `${name} always shows`, (d) => void delete atPath(d, path)["visibleWhen"]);
      }
      if (typeof node["enabledWhen"] === "string") {
        add("negateEnabled", name, [...path, "enabledWhen"], `${name} can be used when it cannot now, and the other way round`, (d) => void (atPath(d, path)["enabledWhen"] = `!(${node["enabledWhen"]})`), false);
      }
    }
  });
  asArray<Obj>(file.data["useCases"]).forEach((useCase, u) => {
    const errors = asArray<string>(useCase["errors"]);
    const another = (error: unknown): string | undefined => errors.find((e) => e !== error);
    asArray<Obj>(useCase["steps"]).forEach((step, i) => {
      const name = `${useCase["id"]}.${step["id"]}`;
      const path: Path = ["useCases", u, "steps", i];
      if (step["check"]) add("dropCheck", name, path, `the use case ${useCase["id"]} no longer makes the check ${step["id"]}`, (d) => void d["useCases"][u]["steps"].splice(i, 1));
      // The error a step gives, changed for another error of the use case (0074).
      for (const kind of ["check", "apply"] as const) {
        const given = (step[kind] as Obj | undefined)?.["else"];
        const other = another(given);
        if (typeof given === "string" && other) add("swapError", name, [...path, kind, "else"], `the step ${name} gives ${other} and not ${given}`, (d) => void (d["useCases"][u]["steps"][i][kind]["else"] = other));
      }
      for (const [portError, given] of Object.entries(((step["call"] as Obj | undefined)?.["errors"] ?? {}) as Obj)) {
        const other = another(given);
        if (other) add("swapError", `${name}.${portError}`, [...path, "call", "errors", portError], `the step ${name} gives ${other} and not ${given} when the port fails with ${portError}`, (d) => void (d["useCases"][u]["steps"][i]["call"]["errors"][portError] = other));
      }
    });
  });
  return mutants;
}

const observed = (results: readonly ScenarioResult[]): string => JSON.stringify(results.map((r) => [r.id, r.ok, r.records]));

/** The mutants declared equivalent for a version of an IR: `.sherpa/mutants/<ir>.yaml`. A declaration of another version is void. */
export function declaredEquivalent(root: string, file: IrFile): Map<string, { reason: string; by: string }> {
  const path = join(root, ".sherpa", "mutants", `${file.id}.yaml`);
  if (!existsSync(path)) return new Map();
  const data = (parse(readFileSync(path, "utf8")) ?? {}) as Obj;
  if (data["version"] !== file.version) return new Map();
  return new Map(asArray<Obj>(data["equivalent"]).map((e) => [String(e["mutant"]), { reason: String(e["reason"] ?? ""), by: String(e["by"] ?? "") }]));
}

/**
 * A walk whose records differ between the IR and the IR with the mutant: the feature's walks, and the walks drawn from the
 * mutated IR, each run on both. The ID of the first that differs, or nothing: then no walk refutes that the change is equivalent.
 */
export function counterexampleOf(ws: Workspace, file: IrFile, mutantId: string): string | undefined {
  const mutant = mutantsOf(file).find((m) => m.id === mutantId);
  if (!mutant) return undefined;
  const data = structuredClone(file.data);
  mutant.apply(data);
  const changed: IrFile = { ...file, data };
  const sets: { prefix: string; walks: Obj[] }[] = [];
  for (const [prefix, of] of [["", file], ["mutated:", changed]] as const) {
    try {
      sets.push({ prefix, walks: buildWalks(ws, of).walks.map((w) => ({ id: w.id, start: w.start, steps: w.steps, ports: w.ports })) });
    } catch {
      // A mutated IR that cannot draw walks gives none of its own.
    }
  }
  const run = (f: IrFile, walk: Obj): string => {
    try {
      const r = new Interpreter(ws, f).run(walk);
      return JSON.stringify([r.ok, r.records]);
    } catch (error) {
      return `error: ${(error as Error).message}`;
    }
  };
  for (const { prefix, walks } of sets) for (const walk of walks) if (run(file, walk) !== run(changed, walk)) return `${prefix}${walk["id"]}`;
  return undefined;
}

/**
 * Mutation testing of the scenarios of one IR file, on the reference interpreter alone.
 * The generated tests compare every record of every scenario, so a change the records do not show is a change no test would notice.
 */
export function mutationReport(ws: Workspace, file: IrFile): MutationReport {
  const all = mutantsOf(file);
  const mutants = all.filter((m) => m.observable !== false);
  const report: MutationReport = { total: mutants.length, caught: 0, invalid: 0, survivors: [], score: 1, unobservable: all.filter((m) => m.observable === false).map((m) => ({ id: m.id, change: m.change })), equivalent: [] };
  if (mutants.length === 0) return report;
  const baseline = observed(runScenarios(ws, file));
  const declared = declaredEquivalent(ws.root, file);
  for (const mutant of mutants) {
    const data = structuredClone(file.data);
    mutant.apply(data);
    let results: ScenarioResult[];
    try {
      results = runScenarios(ws, { ...file, data });
    } catch {
      report.invalid += 1;
      continue;
    }
    if (results.some((r) => !r.ok) || observed(results) !== baseline) {
      report.caught += 1;
      continue;
    }
    const declaration = declared.get(mutant.id);
    // Declared equivalent: out of the score only if no walk shows a difference (0074).
    const counterexample = declaration ? counterexampleOf(ws, file, mutant.id) : undefined;
    if (declaration && counterexample === undefined) report.equivalent.push({ id: mutant.id, change: mutant.change, reason: declaration.reason, by: declaration.by });
    else report.survivors.push({ id: mutant.id, path: mutant.path, change: mutant.change, ...(counterexample ? { counterexample } : {}) });
  }
  const counted = report.total - report.invalid - report.equivalent.length;
  report.score = counted === 0 ? 1 : report.caught / counted;
  return report;
}
