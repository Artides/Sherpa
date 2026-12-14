import { readFileSync } from "node:fs";
import { join } from "node:path";
import { parseCatalog } from "../assets/csv.js";
import { linesWith } from "../generate/adapter.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { Interpreter, type TextOf, type ViewEntry } from "./run.js";

export type { ViewEntry } from "./run.js";

/** The accessibility tree the engine expects after every step of every scenario of a feature (M14, decision 0100). */
export interface ViewVectors {
  ir: string;
  version: string;
  language: string;
  scenarios: { id: string; steps: { step: number; screen: string; tree: ViewEntry[] }[] }[];
}

/** A difference between the tree a view test read and the tree the engine expects. */
export interface ViewProblem {
  rule: string;
  message: string;
  scenario?: string;
  step?: number;
}

/** The texts of the feature's catalog in its source language, with `{name}` placeholders filled in. */
function textsOf(ws: Workspace, file: IrFile): { language: string; text: TextOf } {
  const strings = file.data["strings"] as Obj | undefined;
  const language = (strings?.["language"] as string | undefined) ?? "en";
  const asset = asArray<Obj>(file.data["assets"]).find((a) => a["id"] === strings?.["catalog"]);
  const catalog = asset ? parseCatalog(readFileSync(join(ws.root, asset["path"]), "utf8")) : undefined;
  const text: TextOf = (key, args) => {
    const raw = catalog && typeof catalog !== "string" ? catalog.texts.get(key)?.[language] : undefined;
    if (raw === undefined) return key;
    return raw.replace(/\{([A-Za-z][A-Za-z0-9]*)\}/g, (whole, name: string) => (name in args ? (typeof args[name] === "string" ? args[name] : JSON.stringify(args[name])) : whole));
  };
  return { language, text };
}

/**
 * The expected trees: the scenarios run on the reference semantics, as for the vectors, and at each record the tree
 * of the screen on top is read. The vectors themselves are not changed (0050).
 */
export function viewVectors(ws: Workspace, file: IrFile): ViewVectors {
  if (file.kind !== "feature") throw new Error(`${file.id} is a ${file.kind}: only a feature has views`);
  const { language, text } = textsOf(ws, file);
  const scenarios = asArray<Obj>(file.data["scenarios"]).map((scenario) => {
    const steps: ViewVectors["scenarios"][number]["steps"] = [];
    new Interpreter(ws, file, undefined, (record, tree) => steps.push({ step: record.step, screen: record.screen, tree: tree(text) })).run(scenario);
    return { id: scenario["id"] as string, steps };
  });
  return { ir: file.id, version: file.version, language, scenarios };
}

const keyOf = (e: ViewEntry): string => (e.item !== undefined ? `${e.id}[${e.item}]` : e.id);

/**
 * One step: what the view shows against what the IR says. By node and item; the platform's kind and traits are not
 * compared, because each platform names them its own way. A node that should be there and is not is `view/missing`
 * here; across the steps of a run it becomes `view/hidden` when the view shows it elsewhere.
 */
export function compareTrees(expected: readonly ViewEntry[], observed: readonly ViewEntry[]): ViewProblem[] {
  const problems: ViewProblem[] = [];
  const seen = new Map(observed.map((e) => [keyOf(e), e]));
  const wanted = new Map(expected.map((e) => [keyOf(e), e]));
  for (const e of expected) {
    const o = seen.get(keyOf(e));
    if (!o) {
      problems.push({ rule: "view/missing", message: `${keyOf(e)} is not in the accessibility tree and the IR shows it` });
      continue;
    }
    if (e.label !== undefined && o.label !== e.label) problems.push({ rule: "view/label", message: `${keyOf(e)} is read as ${JSON.stringify(o.label ?? null)} and the IR says ${JSON.stringify(e.label)}` });
    if (e.enabled !== undefined && (o.enabled ?? true) !== e.enabled) problems.push({ rule: "view/enabled", message: `${keyOf(e)} is ${o.enabled === false ? "disabled" : "enabled"} and the IR says it is ${e.enabled ? "enabled" : "disabled"}` });
  }
  for (const o of observed) if (!wanted.has(keyOf(o))) problems.push({ rule: "view/extra", message: `${keyOf(o)} is in the accessibility tree and the IR does not show it here` });
  const order = (list: readonly ViewEntry[], other: Map<string, ViewEntry>) => list.map(keyOf).filter((k) => other.has(k));
  const a = order(expected, seen);
  const b = order(observed, wanted);
  if (a.join("\u0000") !== b.join("\u0000")) problems.push({ rule: "view/order", message: `the reading order is ${b.join(", ")} and the IR says ${a.join(", ")}` });
  return problems;
}

/**
 * What a view test printed (`SHERPA-VIEW {suite, scenario, step, tree}` lines) against the expected trees: every step
 * observed, every tree the IR's.
 */
export function viewObservationProblems(expected: ViewVectors, output: string, suite: string): ViewProblem[] {
  const lines = new Map<string, ViewEntry[]>();
  for (const line of linesWith(output, "SHERPA-VIEW ")) {
    try {
      const o = JSON.parse(line) as Obj;
      if (o["suite"] === suite) lines.set(`${o["scenario"]}#${o["step"]}`, asArray<ViewEntry>(o["tree"]));
    } catch {
      // A line that is not JSON says nothing; the step it was for is then unobserved.
    }
  }
  const shown = new Set([...lines.values()].flatMap((tree) => tree.map((e) => e.id)));
  const problems: ViewProblem[] = [];
  for (const scenario of expected.scenarios) {
    for (const step of scenario.steps) {
      const where = { scenario: scenario.id, step: step.step };
      const observed = lines.get(`${scenario.id}#${step.step}`);
      if (!observed) {
        problems.push({ rule: "view/unobserved", message: `${scenario.id}, step ${step.step}: the view test printed no tree`, ...where });
        continue;
      }
      for (const p of compareTrees(step.tree, observed)) {
        const id = p.message.split(/[ []/)[0]!;
        const rule = p.rule === "view/missing" && shown.has(id) ? "view/hidden" : p.rule;
        problems.push({ ...p, rule, message: `${scenario.id}, step ${step.step} on ${step.screen}: ${p.message}`, ...where });
      }
    }
  }
  return problems;
}
