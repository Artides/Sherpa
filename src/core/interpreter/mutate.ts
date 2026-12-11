import type { Path } from "../ir/document.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { runScenarios, type ScenarioResult } from "./run.js";

/** One small change to a feature IR that a good set of scenarios notices. */
export interface Mutant {
  /** Stable within one IR version: the kind of change and the element it changes. */
  id: string;
  /** Where the changed element is in the IR file. */
  path: Path;
  /** What was changed, for a person. */
  change: string;
  apply: (data: Obj) => void;
}

export interface MutationReport {
  total: number;
  /** A scenario fails on the changed IR, or records something else than on the IR itself. */
  caught: number;
  /** The changed IR cannot run at all: it says nothing about the scenarios and is left out of the score. */
  invalid: number;
  survivors: { id: string; path: Path; change: string }[];
  /** caught / (total - invalid); 1 when nothing could be changed. */
  score: number;
}

/** The changes tried on a feature IR, in the order of the file. Other kinds of IR have no scenarios and give none. */
export function mutantsOf(file: IrFile): Mutant[] {
  const mutants: Mutant[] = [];
  const add = (kind: string, element: string, path: Path, change: string, apply: (data: Obj) => void): void => {
    mutants.push({ id: `${kind}:${element}`, path, change, apply });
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
  });
  asArray<Obj>(file.data["useCases"]).forEach((useCase, u) => {
    asArray<Obj>(useCase["steps"]).forEach((step, i) => {
      if (!step["check"]) return;
      const name = `${useCase["id"]}.${step["id"]}`;
      add("dropCheck", name, ["useCases", u, "steps", i], `the use case ${useCase["id"]} no longer makes the check ${step["id"]}`, (d) => void d["useCases"][u]["steps"].splice(i, 1));
    });
  });
  return mutants;
}

const observed = (results: readonly ScenarioResult[]): string => JSON.stringify(results.map((r) => [r.id, r.ok, r.records]));

/**
 * Mutation testing of the scenarios of one IR file, on the reference interpreter alone.
 * The generated tests compare every record of every scenario, so a change the records do not show is a change no test would notice.
 */
export function mutationReport(ws: Workspace, file: IrFile): MutationReport {
  const mutants = mutantsOf(file);
  const report: MutationReport = { total: mutants.length, caught: 0, invalid: 0, survivors: [], score: 1 };
  if (mutants.length === 0) return report;
  const baseline = observed(runScenarios(ws, file));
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
    if (results.some((r) => !r.ok) || observed(results) !== baseline) report.caught += 1;
    else report.survivors.push({ id: mutant.id, path: mutant.path, change: mutant.change });
  }
  const counted = report.total - report.invalid;
  report.score = counted === 0 ? 1 : report.caught / counted;
  return report;
}
