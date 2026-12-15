import { writeText } from "../store.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { stringify } from "yaml";
import { runScenarios, type ScenarioResult } from "../interpreter/run.js";
import { apply, record } from "../ir/operations.js";
import type { ModelRunner } from "../model/runner.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { ENGINE_ROOT, validateIrText } from "../ir/validate.js";
import { asArray, hashOf, type Obj } from "../util.js";
import { Workspace, type IrFile } from "../workspace.js";
import { loadBrief } from "./brief.js";
import { conventionsHash, conventionsText } from "./conventions.js";
import { authorsText, loadLogs } from "./decisions.js";
import { listChanges, refuseReaderContext } from "../backport/change.js";
import { renamedValue } from "../ir/rename.js";

/**
 * The scenario writer (R4, 0055). It writes scenarios from the intent and the vocabulary of the IR, never from how the IR does
 * what it does: its context is built here from an allowlist, and checked again before the call is made.
 */

/** The keys of the IR that may reach the scenario writer: names, titles and types. Anything else is left out. */
const ALLOWED = new Set(["id", "title", "description", "kind", "type", "identity", "fields", "values", "states", "events", "params", "input", "output", "errors", "terminal", "elements", "signature", "operations", "outcomes", "role", "text", "sends", "startsIn", "screen", "derived", "nodes", "args", "subject", "field"]);

function allowed(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(allowed);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value as Obj).filter(([k]) => ALLOWED.has(k)).map(([k, v]) => [k, allowed(v)]));
}

function nodesOf(nodes: unknown): Obj[] {
  return asArray<Obj>(nodes).flatMap((n) => [
    { id: n["id"], kind: n["kind"], title: n["title"], ...(n["description"] ? { description: n["description"] } : {}), ...(n["text"] ? { text: n["text"] } : {}), ...(n["role"] ? { role: n["role"] } : {}), ...(n["send"]?.["event"] ? { sends: n["send"]["event"] } : {}) },
    ...nodesOf(n["children"]),
  ]);
}

/** The vocabulary of a feature: what can be named in a scenario, and nothing of the transitions, guards, steps or expressions. */
export function vocabularyOf(ws: Workspace, file: IrFile): Obj {
  const d = file.data;
  const catalog = catalogTexts(ws, file);
  // Each part goes through the allowlist of keys: names, titles and types only.
  return {
    id: d["id"],
    title: d["title"],
    description: d["description"],
    useCases: allowed(asArray<Obj>(d["useCases"])),
    errors: allowed(asArray<Obj>(d["errors"])),
    screens: asArray<Obj>(d["screens"]).map((s) =>
      allowed({
        id: s["id"],
        title: s["title"],
        description: s["description"],
        params: s["params"],
        fields: s["viewState"]?.["fields"],
        derived: s["viewState"]?.["derived"],
        startsIn: s["viewState"]?.["initial"],
        states: s["viewState"]?.["states"],
        events: s["viewState"]?.["events"],
        nodes: nodesOf(s["view"]?.["nodes"]),
      }),
    ),
    entries: allowed(asArray<Obj>(d["navigation"]?.["entries"]).map((e) => ({ id: e["id"], screen: e["screen"], title: e["title"], description: e["description"] }))),
    texts: allowed(asArray<Obj>(d["strings"]?.["keys"]).map((k) => ({ id: k["id"], description: k["description"], ...(catalog.get(k["id"]) ? { text: catalog.get(k["id"]) } : {}), ...(k["args"] ? { args: k["args"] } : {}) }))),
    // What it requires, as the snapshots give it: types, values, states and events, operations.
    requires: asArray<Obj>(d["requires"]).map((r) => ({ as: r["as"], ir: r["ir"], elements: allowed(r["snapshot"]?.["elements"]) })),
  };
}

function catalogTexts(ws: Workspace, file: IrFile): Map<string, string> {
  const out = new Map<string, string>();
  const strings = file.data["strings"] as Obj | undefined;
  const asset = asArray<Obj>(file.data["assets"]).find((a) => a["id"] === strings?.["catalog"]);
  if (!asset) return out;
  try {
    const lines = readFileSync(join(ws.root, asset["path"]), "utf8").split("\n").filter((l) => l.trim() !== "");
    const header = lines[0]!.split(",");
    const col = header.indexOf(strings!["language"]);
    for (const line of lines.slice(1)) {
      const cells = line.match(/("([^"]|"")*"|[^,]*)(,|$)/g)?.map((c) => c.replace(/,$/, "").replace(/^"|"$/g, "").replace(/""/g, '"')) ?? [];
      if (cells[0] && col > 0 && cells[col]) out.set(cells[0], cells[col]!);
    }
  } catch {
    // A missing catalog leaves the texts out; the keys and their descriptions remain.
  }
  return out;
}

/** What may never reach the scenario writer. Each is a refusal before the call (`scenario/context`). */
const FORBIDDEN: [RegExp, string][] = [
  [/(^|[\s{,])(transitions|guard|visibleWhen|enabledWhen|assign|effects|postconditions|invariants|expr|call|return)\s*:/m, "a transition, a guard, an expression or a use-case step"],
  [/(^|[\s"'`(/])(generated|native)\//m, "a path of code"],
  [/\.sherpa\/units\//, "a unit people own"],
  [/diff reader|diffReader/i, "the diff reader's output"],
];

export function contextProblems(text: string): string[] {
  return FORBIDDEN.filter(([re]) => re.test(text)).map(([, what]) => `the context of the scenario writer would hold ${what}`);
}

export class ContextRefused extends Error {}

/** The context of a call, assembled from the allowlist and checked. Throws `ContextRefused` before any call when it is not clean. */
export function scenarioContext(ws: Workspace, file: IrFile, intent?: string): string {
  const logs = loadLogs(ws.root).filter((l) => l.log === file.data["log"]);
  const briefId = logs[0]?.brief;
  const brief = briefId ? loadBrief(ws.root, briefId) : undefined;
  const conventions = conventionsText(ws.root);
  const existing = asArray<Obj>(file.data["scenarios"]);
  const parts = [
    intent !== undefined ? `The intent of this change, in the person's words:\n\n${quoted("intent", intent)}` : "",
    brief ? `The approved brief:\n\n${quoted(brief.loaded.source.file, brief.loaded.source.text)}` : "The approved brief: none",
    `The decisions in force:\n\n${logs.map((l) => quoted(l.loaded.source.file, authorsText(l))).join("\n\n") || "none"}`,
    `The team's conventions:\n\n${conventions !== undefined ? quoted(".sherpa/conventions.yaml", conventions) : "none"}`,
    `The vocabulary of ${file.id} ${file.version}: what a scenario may name.\n\n${quoted("vocabulary", stringify(vocabularyOf(ws, file), { lineWidth: 0 }))}`,
    `The scenarios it has:\n\n${existing.length > 0 ? quoted("scenarios", stringify(existing, { lineWidth: 0 })) : "none"}`,
  ].filter(Boolean);
  const text = parts.join("\n\n");
  // The existing scenarios may hold CEL in `where`: they are scenarios, allowed. The check reads everything else.
  const problems = contextProblems(parts.filter((p) => !p.startsWith("The scenarios it has")).join("\n\n"));
  if (problems.length > 0) throw new ContextRefused(problems.join("; "));
  // The diff reader's output enters no other context (2.4 step 1): no run of its words, whatever it is called (0060).
  refuseReaderContext(ws.root, text, "the scenario writer");
  return text;
}

/** The scenario schema of the feature schema, as the writer reads it. */
export function scenarioSchemaText(): string {
  const schema = JSON.parse(readFileSync(join(ENGINE_ROOT, "schemas", "ir", "feature.schema.json"), "utf8"));
  return JSON.stringify(schema["$defs"]["scenario"], null, 1);
}

/** What the model returns: flat, within what every provider takes (no oneOf); turned into the schema's form by program. */
export const OUTPUT = {
  type: "object",
  required: ["scenarios"],
  additionalProperties: false,
  properties: {
    scenarios: {
      type: "array",
      items: {
        type: "object",
        required: ["id", "title", "description", "origin", "covers", "start", "ports", "steps"],
        additionalProperties: false,
        properties: {
          // Said, not enforced here: a hard limit would make one long title fail the whole answer; the program refuses that scenario alone.
          id: { type: "string", description: "lowerCamelCase: a letter, then letters and digits only, no dashes or underscores." },
          title: { type: "string", description: "One line, at most 80 characters." },
          description: { type: "string" },
          origin: { type: "string", description: "The decision it comes from, as D-n." },
          covers: { type: "array", items: { type: "string" } },
          start: {
            type: "object",
            required: ["entry", "screen", "with"],
            additionalProperties: false,
            properties: {
              entry: { type: "string", description: "An entry ID, or empty." },
              screen: { type: "string", description: "A screen ID, or empty." },
              with: { type: "array", description: "The parameters of the screen, when it starts on one.", items: { type: "object", required: ["name", "value"], additionalProperties: false, properties: { name: { type: "string" }, value: { type: "string" } } } },
            },
          },
          ports: {
            type: "array",
            items: {
              type: "object",
              required: ["operation", "expect", "returns", "fails"],
              additionalProperties: false,
              properties: {
                operation: { type: "string" },
                expect: { type: "array", description: "What the arguments of the call must satisfy, in CEL; may be empty.", items: { type: "string" } },
                returns: { type: "string", description: "A CEL value, or empty when it fails." },
                fails: { type: "string", description: "An error ID, or empty when it returns." },
              },
            },
          },
          steps: {
            type: "array",
            items: {
              type: "object",
              required: ["send", "with", "screen", "state", "where", "visible", "hidden"],
              additionalProperties: false,
              properties: {
                send: { type: "string", description: "An event to send, or empty for a step that only states what must hold." },
                with: { type: "array", items: { type: "object", required: ["name", "value"], additionalProperties: false, properties: { name: { type: "string" }, value: { type: "string" } } } },
                screen: { type: "string", description: "For an expectation: the screen on top. Empty with send." },
                state: { type: "string" },
                where: { type: "array", items: { type: "string" } },
                visible: { type: "array", items: { type: "string" } },
                hidden: { type: "array", items: { type: "string" } },
              },
            },
          },
        },
      },
    },
  },
};

const pairs = (value: unknown): Obj | undefined => (asArray<Obj>(value).length > 0 ? Object.fromEntries(asArray<Obj>(value).map((w) => [w["name"], w["value"]])) : undefined);
const unpairs = (value: unknown): Obj[] => Object.entries((value as Obj | undefined) ?? {}).map(([name, v]) => ({ name, value: v }));

/** A scenario of the schema in the flat form the scenario writer answers with: the inverse of `toScenario`. */
export function toFlat(s: Obj): Obj {
  return {
    id: s["id"],
    title: s["title"],
    description: s["description"],
    origin: s["origin"]?.["ref"] ?? "",
    covers: s["covers"],
    start: { entry: s["start"]?.["entry"] ?? "", screen: s["start"]?.["screen"] ?? "", with: unpairs(s["start"]?.["with"]) },
    ports: asArray<Obj>(s["ports"]).map((p) => ({ operation: p["operation"], expect: asArray(p["expect"]), returns: p["returns"] ?? "", fails: p["fails"] ?? "" })),
    steps: asArray<Obj>(s["steps"]).map((st) =>
      st["send"]
        ? { send: st["send"], with: unpairs(st["with"]), screen: "", state: "", where: [], visible: [], hidden: [] }
        : { send: "", with: [], screen: st["expect"]["screen"], state: st["expect"]["state"], where: asArray(st["expect"]["where"]), visible: asArray(st["expect"]["visible"]), hidden: asArray(st["expect"]["hidden"]) },
    ),
  };
}

/** The model's flat answer, in the form of the schema. */
export function toScenario(s: Obj): Obj {
  const steps = asArray<Obj>(s["steps"]).map((st) =>
    st["send"]
      ? { send: st["send"], ...(pairs(st["with"]) ? { with: pairs(st["with"]) } : {}) }
      : { expect: { screen: st["screen"], state: st["state"], ...(asArray(st["where"]).length ? { where: st["where"] } : {}), ...(asArray(st["visible"]).length ? { visible: st["visible"] } : {}), ...(asArray(st["hidden"]).length ? { hidden: st["hidden"] } : {}) } },
  );
  return {
    id: s["id"],
    title: s["title"],
    description: s["description"],
    origin: { type: "decision", ref: s["origin"] },
    covers: s["covers"],
    start: s["start"]?.["entry"] ? { entry: s["start"]["entry"] } : { screen: s["start"]?.["screen"], ...(pairs(s["start"]?.["with"]) ? { with: pairs(s["start"]["with"]) } : {}) },
    ports: asArray<Obj>(s["ports"]).map((p) => ({ operation: p["operation"], ...(asArray(p["expect"]).length > 0 ? { expect: p["expect"] } : {}), ...(p["fails"] ? { fails: p["fails"] } : { returns: p["returns"] }) })),
    steps,
  };
}

/** The hash a locked scenario carries: of the scenario without its lock. */
export function scenarioHash(scenario: Obj): string {
  const { lock: _lock, ...rest } = scenario;
  return hashOf(rest);
}

export interface ProposeResult {
  ir: string;
  added: string[];
  /** How each new scenario runs on the draft as it is: a failure is a disagreement between the intent and the IR, for G2. */
  runs: { id: string; ok: boolean; failure?: string }[];
  refused: string[];
  /** Scenarios whose port answers were completed once, after they stopped at a call the writer could not foresee (0059 §9). */
  repaired: string[];
}

const PORT_ITEM = (OUTPUT.properties.scenarios.items.properties as Obj)["ports"] as Obj;
const PORTS_OUTPUT = {
  type: "object",
  required: ["scenarios"],
  additionalProperties: false,
  properties: { scenarios: { type: "array", items: { type: "object", required: ["id", "ports"], additionalProperties: false, properties: { id: { type: "string" }, ports: PORT_ITEM } } } },
};

/**
 * A failure of plumbing, not of behavior: the scenario stopped at a call to an operation it already answers elsewhere, made
 * once more than it answered or in another order. Anything else (a screen, a state, a condition, an argument) is behavior.
 */
export function plumbingCall(scenario: Obj, result: ScenarioResult): string | undefined {
  const message = result.failure?.message ?? "";
  const called = /^(\S+) is called and the scenario has no answer left$/.exec(message)?.[1] ?? /^(\S+) is called, but the next answer of the scenario is for \S+$/.exec(message)?.[1];
  if (!called) return undefined;
  return asArray<Obj>(scenario["ports"]).some((p) => p["operation"] === called) ? called : undefined;
}

/** Whether `after` only inserts answers without `expect` into `before`: every answer of `before` kept, unchanged and in order. */
export function onlyInserts(before: Obj[], after: Obj[]): boolean {
  let i = 0;
  for (const answer of after) {
    if (i < before.length && hashOf(answer) === hashOf(before[i])) i++;
    else if (asArray(answer["expect"]).length > 0) return false;
  }
  return i === before.length;
}

/**
 * Proposes scenarios for a draft feature, from its intent and vocabulary; a program adds them to the draft as a recorded
 * operation. A locked scenario is kept as it is; an ID that already exists is refused.
 */
export async function proposeScenarios(runner: ModelRunner, root: string, irId: string, options: { intent?: string; now: Date }): Promise<ProposeResult> {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (file.kind !== "feature") throw new Error(`${irId} is a ${file.kind}: scenarios belong to a feature`);
  if (file.data["status"] === "frozen") throw new Error(`${irId} ${file.version} is frozen; a change needs a new version`);
  const context = scenarioContext(ws, file, options.intent);
  const reply = await runner.call<{ scenarios: Obj[] }>({
    role: "scenarioWriter",
    label: `scenario.propose:${irId}`,
    ir: irId,
    system: [{ text: `${prompt("scenario-writer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}\n\nThe schema of a scenario:\n\n${quoted("scenario.schema", scenarioSchemaText())}`, cache: true }],
    messages: [{ role: "user", content: context }],
    output: { schema: OUTPUT },
  });
  const result: ProposeResult = { ir: irId, added: [], runs: [], refused: [], repaired: [] };
  const existing = asArray<Obj>(file.data["scenarios"]);
  const ids = new Set(existing.map((s) => s["id"]));
  const fresh: Obj[] = [];
  for (const raw of reply.output?.scenarios ?? []) {
    const s = toScenario(raw);
    if (ids.has(s["id"])) {
      result.refused.push(`${s["id"]}: there is already a scenario with this ID`);
      continue;
    }
    // A scenario the schema of the IR refuses is refused alone: the file is never written in a form that does not load.
    const at = `/scenarios/${existing.length}`;
    const wrong = validateIrText(apply(file.source.text, { kind: "set", by: "scenario", set: [{ path: ["scenarios"], value: [...existing, s] }] })!, file.path)
      .filter((d) => d.severity === "error" && (d.message.startsWith(`${at}/`) || d.message.startsWith(`${at} `)))
      .map((d) => d.message.replace(at, ""));
    if (wrong.length > 0) {
      result.refused.push(`${s["id"]}: ${wrong.join("; ")}`);
      continue;
    }
    ids.add(s["id"]);
    fresh.push(s);
  }
  if (fresh.length === 0) return result;
  await completePorts(runner, ws, file, existing, fresh, result);
  const op = { kind: "set" as const, by: "scenario" as const, set: [{ path: ["scenarios"], value: [...existing, ...fresh] }] };
  const before = file.source.text;
  const after = apply(before, op)!;
  record(root, file.path, before, after, op, { role: "scenarioWriter", run: runner.runId, at: options.now, conventions: conventionsHash(root) });
  writeText(join(root, file.path), after);
  result.added = fresh.map((s) => s["id"]);
  const again = Workspace.load(root);
  const draft = again.file(irId)!;
  result.runs = runScenarios(again, draft)
    .filter((r) => result.added.includes(r.id))
    .map((r) => ({ id: r.id, ok: r.ok, ...(r.failure ? { failure: `step ${r.failure.step}: ${r.failure.message}` } : {}) }));
  return result;
}

/**
 * The renames an open refactor flow makes in this file, as they are written in it (S1-18): `Note` in the renamed IR,
 * `domain.Note` in a file of the flow that requires it. What a locked scenario may differ by.
 */
function refactorNames(ws: Workspace, file: IrFile): [string, string][] {
  for (const c of listChanges(ws.root)) {
    if (c.entry !== "refactor" || !c.refactor || ["done", "closed", "elsewhere"].includes(c.status)) continue;
    const pairs: [string, string][] = [[c.refactor.element, c.refactor.to], ...(c.refactor.derived ?? []).map((d): [string, string] => [d.element, d.to])];
    if (file.id === c.ir) return pairs;
    const alias = asArray<Obj>(file.data["requires"]).find((r) => r["ir"] === c.ir)?.["as"];
    if (typeof alias === "string" && (c.irs ?? []).includes(file.id)) return pairs.map(([a, b]): [string, string] => [`${alias}.${a}`, `${alias}.${b}`]);
  }
  return [];
}

/**
 * The scenarios a person approved in a behavior packet are locked: at freeze each gets `lock`, the hash of what it says. A
 * refactor's renames do not change what a scenario says (S1-18): one that is its approved text with them applied is kept.
 * A later patch that changes or removes one fails G2 layer 1 with `scenario/locked`.
 */
export function lockedProblems(ws: Workspace, file: IrFile): { index: number; message: string }[] {
  const previous = ws.previousFrozen(file.id, file.version);
  const now = new Map(asArray<Obj>(file.data["scenarios"]).map((s, i) => [s["id"] as string, { s, i }]));
  const out: { index: number; message: string }[] = [];
  // A change's Behavior signature locks its new scenarios in the draft (0062): changed or removed, they are refused as a frozen one is.
  for (const [id, { s, i }] of now) if (s["lock"] !== undefined && scenarioHash(s) !== s["lock"] && !asArray<Obj>(previous?.data["scenarios"]).some((o) => o["id"] === id && o["lock"] === s["lock"])) out.push({ index: i, message: `the scenario ${id} was changed after a person signed it in a Behavior packet` });
  for (const change of listChanges(ws.root).filter((c) => c.ir === file.id)) {
    for (const id of change.rounds.flatMap((r) => r.behavior?.scenarios ?? [])) if (!now.has(id) && file.version !== change.from) out.push({ index: -1, message: `the scenario ${id}, signed in the Behavior packet of ${change.id}, was removed` });
  }
  if (!previous) return out;
  const renames = refactorNames(ws, file);
  for (const old of asArray<Obj>(previous.data["scenarios"])) {
    if (!old["lock"]) continue;
    const mine = now.get(old["id"]);
    if (mine && renames.length > 0 && mine.s["lock"] === old["lock"] && scenarioHash(mine.s) === scenarioHash(renamedValue(old, renames) as Obj)) continue;
    if (!mine) out.push({ index: -1, message: `the locked scenario ${old["id"]} of ${previous.version} was removed` });
    else if (scenarioHash(mine.s) !== old["lock"] || mine.s["lock"] !== old["lock"]) out.push({ index: mine.i, message: `the locked scenario ${old["id"]} was changed; a person approved it as it was in ${previous.version}` });
  }
  return out;
}

/** The locks a freeze sets: every scenario of the version gets the hash of what it says. */
export function locksOf(file: IrFile): { path: (string | number)[]; value: string }[] {
  return asArray<Obj>(file.data["scenarios"]).map((s, i) => ({ path: ["scenarios", i, "lock"], value: scenarioHash(s) }));
}

/**
 * Runs the new scenarios on the draft; those that stopped at a call they could not foresee go back to the writer once, with
 * the calls the feature made, to add answers and nothing else. The program keeps a repair only if it inserts answers without
 * `expect` and the schema takes it; a scenario that fails on behavior never goes back (0059 §9).
 */
async function completePorts(runner: ModelRunner, ws: Workspace, file: IrFile, existing: Obj[], fresh: Obj[], result: ProposeResult): Promise<void> {
  const draft = { ...file, data: { ...file.data, scenarios: [...existing, ...fresh] } };
  const stopped = runScenarios(ws, draft)
    .map((run) => ({ run, scenario: fresh.find((s) => s["id"] === run.id) }))
    .filter((x): x is { run: ScenarioResult; scenario: Obj } => x.scenario !== undefined && !x.run.ok && plumbingCall(x.scenario, x.run) !== undefined);
  if (stopped.length === 0) return;
  const listed = stopped.map(({ run, scenario }) => ({
    scenario: toFlat(scenario),
    callsMade: run.records.flatMap((r) => r.calls.map((c) => c.operation)),
    stoppedAt: plumbingCall(scenario, run),
    failure: run.failure!.message,
  }));
  const reply = await runner.call<{ scenarios: Obj[] }>({
    role: "scenarioWriter",
    label: `scenario.propose.ports:${file.id}`,
    ir: file.id,
    system: [{ text: `${prompt("scenario-ports")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: quoted("stopped scenarios", stringify(listed)) }],
    output: { schema: PORTS_OUTPUT },
  });
  for (const answer of reply.output?.scenarios ?? []) {
    const index = fresh.findIndex((s) => s["id"] === answer["id"]);
    if (index < 0 || !stopped.some((x) => x.scenario["id"] === answer["id"])) continue;
    const before = asArray<Obj>(fresh[index]!["ports"]);
    const after = asArray<Obj>(toScenario({ ports: answer["ports"] })["ports"]);
    if (!onlyInserts(before, after)) continue;
    const candidate: Obj = { ...fresh[index]!, ports: after };
    const at = `/scenarios/${existing.length + index}`;
    const all = fresh.map((s, i) => (i === index ? candidate : s));
    const wrong = validateIrText(apply(file.source.text, { kind: "set", by: "scenario", set: [{ path: ["scenarios"], value: [...existing, ...all] }] })!, file.path).filter(
      (d) => d.severity === "error" && (d.message.startsWith(`${at}/`) || d.message.startsWith(`${at} `)),
    );
    if (wrong.length > 0) continue;
    fresh[index] = candidate;
    result.repaired.push(candidate["id"] as string);
  }
}
