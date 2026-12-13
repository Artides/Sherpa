import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import type { MutationReport } from "../interpreter/mutate.js";
import { runScenarios, type ScenarioResult, type StepRecord } from "../interpreter/run.js";
import { loadBrief, openQuestions } from "../spec/brief.js";
import { loadLog, loadLogs } from "../spec/decisions.js";
import { isFindingDecision } from "../questions.js";
import { asArray, hashOf, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { lintPacket } from "./lint.js";
import { Words } from "./words.js";

/**
 * The behavior packet (R1): what a person approves instead of IR text, rendered by a program from the IR, its last frozen
 * version and the interpreter's records. Words come from titles, descriptions and the catalog; identifiers go only to the
 * references. The object is what is hashed and signed; `renderPacket` is how a person reads it, computed from the object.
 */
export interface BehaviorPacket {
  kind: "behavior";
  /** The file in words: its title and what kind of file it is. */
  subject: string;
  version: string;
  /** The version it follows, or none for a first version. */
  since: string | null;
  intent: string;
  scenarios: { title: string; status: "new" | "changed"; story: string[] }[];
  /** Scenarios that say and compute what they did in the last frozen version. */
  unchangedScenarios: number;
  /** Before and after, one entry per transition, view element, use-case step, invariant or operation that changed. */
  changes: { what: string; before?: string; after?: string }[];
  assumptions: string[];
  questions: { question: string; options: string[]; default: string }[];
  findings: string[];
  risk: string;
  ladder: string[];
  mutants: { score: number; tried: number; noticed: number; unnoticed: string[]; equivalent?: string[] } | null;
  /** Why a person, and which person, must sign it; present only for a file a policy may never attest. */
  exception: { reasons: string[]; signer: string } | null;
  /** Conditions the packet could not put in words: present means the packet is not complete. */
  unrendered: string[];
  references: Obj;
}

export interface PacketInputs {
  assumptions: { statement: string; reason?: string }[];
  findings: { id: string; message: string }[];
  /** What the high-risk reviewer did, said to the person. */
  review?: string;
  mutation?: MutationReport;
  /** Set when the file is classified high risk, or was in its last frozen version. */
  highRisk: boolean;
  lowered?: { from: string; to: string };
}

const KINDS: Record<string, string> = { feature: "feature", domain: "domain model", port: "port", composition: "app" };

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Free text an author or a model wrote, with any identifier of the IR it names replaced by that element's name. */
/** Whether a reviewer's note, put in words, reads as words: a model may quote an expression in it. */
function inWords(words: Words, f: { message: string }): boolean {
  return lintPacket(prose(words, f.message), words.ids).length === 0;
}

/**
 * A reviewer's note as the body of a packet shows it. A note that quotes an expression or YAML is not shown in the body (R1):
 * the body says which element it is about, and its text is in the references (0059 §10).
 */
function findingWords(words: Words, f: { id: string; message: string }): string {
  if (inWords(words, f)) return prose(words, f.message);
  const element = f.id.slice(f.id.indexOf(":") + 1).split(/[.:\s]/).find((part) => words.ids.has(part)) ?? "";
  return `A reviewer noted something about ${element ? words.name(element) : "this file"} in terms of the specification's own expressions; its text is in the references.`;
}

function prose(words: Words, text: unknown): string {
  return String(text ?? "")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\b[A-Za-z_][\w]*(?:\.[A-Za-z_][\w]*)+\b/g, (path) => path.split(".").map((p) => (words.ids.has(p) ? words.name(p) : p)).join(" "))
    .replace(/\b[A-Za-z_]\w*\b/g, (token) => (words.ids.has(token) && isIdentifierShaped(token) ? words.name(token) : token));
}

/** An identifier no one would write as a word: a capital inside it, a digit, an underscore or a hyphen. */
export function isIdentifierShaped(token: string): boolean {
  return /[a-z][A-Z]|\d|_|-/.test(token);
}

class Story {
  constructor(private readonly words: Words) {}

  private screen(record: StepRecord): string {
    return this.words.name(record.screen);
  }

  private shown(ids: readonly string[]): string {
    return ids.map((id) => this.words.nodeWords(id)).join(", ");
  }

  private calls(record: StepRecord): string[] {
    return record.calls.map((c) => {
      const [port, operation] = c.operation.split(".");
      const asked = `the app asks the ${this.words.name(port).toLowerCase()} to ${this.words.name(operation).toLowerCase()}`;
      return c.fails !== undefined ? `${asked}, which fails (${this.words.name(c.fails).toLowerCase()})` : `${asked}, which answers ${this.words.value(c.returns)}`;
    });
  }

  private outcome(before: StepRecord | undefined, after: StepRecord): string[] {
    const out: string[] = [];
    if (!before || before.screen !== after.screen) out.push(`the screen ${this.screen(after)} is on top, ${this.words.name(after.state).toLowerCase()}`);
    else if (before.state !== after.state) out.push(`${this.screen(after)} becomes ${this.words.name(after.state).toLowerCase()}`);
    if (!before || before.screen !== after.screen) out.push(after.visible.length > 0 ? `it shows ${this.shown(after.visible)}` : "it shows nothing");
    else {
      const appear = after.visible.filter((v) => !before.visible.includes(v));
      const gone = before.visible.filter((v) => !after.visible.includes(v));
      if (appear.length > 0) out.push(`${this.shown(appear)} ${appear.length > 1 ? "appear" : "appears"}`);
      if (gone.length > 0) out.push(`${this.shown(gone)} ${gone.length > 1 ? "go" : "goes"} away`);
    }
    if (before && before.screen === after.screen) {
      for (const [field, value] of Object.entries(after.viewState)) {
        if (JSON.stringify(before.viewState[field]) !== JSON.stringify(value)) out.push(`${this.words.name(field).toLowerCase()} is now ${this.words.value(value)}`);
      }
    }
    return out;
  }

  /** A scenario as given, when and then, the outcome being what the interpreter computed. */
  tell(scenario: Obj, result: ScenarioResult): string[] {
    const lines: string[] = [];
    const [start, ...rest] = result.records;
    if (!start) return ["The scenario does not start: the interpreter refused it."];
    const opened = scenario["start"]?.["entry"] !== undefined ? `the person opens the app at ${this.screen(start)}` : `${this.screen(start)} is opened${Object.keys(start.action.kind === "start" ? start.action.params : {}).length > 0 ? ` with ${Object.values((start.action as { params: Obj }).params).map((v) => this.words.value(v)).join(", ")}` : ""}`;
    lines.push(`Given ${[opened, ...this.calls(start)].join("; ")}.`);
    lines.push(`Then ${this.outcome(undefined, start).join("; ")}.`);
    let previous = start;
    for (const record of rest) {
      if (record.action.kind !== "send") continue;
      const args = Object.values(record.action.args);
      lines.push(`When ${this.words.name(record.action.event).toLowerCase()}${args.length > 0 ? ` (${args.map((v) => this.words.value(v)).join(", ")})` : ""}${record.calls.length > 0 ? `, ${this.calls(record).join("; ")}` : ""}.`);
      const outcome = this.outcome(previous, record);
      lines.push(`Then ${outcome.length > 0 ? outcome.join("; ") : "nothing a person sees changes"}.`);
      previous = record;
    }
    return lines.map(capital);
  }
}

/** The behavior of each element that can change, in words, keyed so that two versions can be compared. */
function behaviors(words: Words, file: IrFile): Map<string, { what: string; text: string }> {
  const out = new Map<string, { what: string; text: string }>();
  const d = file.data;
  const effects = (t: Obj): string[] =>
    asArray<Obj>(t["effects"]).map((e) => (e["run"] ? `it runs ${words.name(e["run"]).toLowerCase()}` : e["navigate"] ? `it goes ${words.name(e["navigate"]).toLowerCase()}` : "it does something"));
  const machine = (owner: string, m: Obj, key: string): void => {
    for (const t of asArray<Obj>(m["transitions"])) {
      const from = asArray<string>(Array.isArray(t["from"]) ? t["from"] : [t["from"]]).map((s) => words.name(s).toLowerCase()).join(" or ");
      const sets = Object.keys((t["assign"] ?? {}) as Obj).map((f) => words.name(f).toLowerCase());
      const parts = [
        `When ${owner} is ${from} and ${words.name(t["event"]).toLowerCase()} happens${t["guard"] ? `, if ${words.condition(t["guard"])}` : ""}, it becomes ${words.name(t["to"]).toLowerCase()}`,
        ...(sets.length > 0 ? [`it sets ${sets.join(", ")}`] : []),
        ...effects(t),
      ];
      out.set(`${key}/transition/${t["id"]}`, { what: `${capital(words.name(t["id"]))}, on ${owner}`, text: `${parts.join("; ")}.` });
    }
  };
  for (const screen of asArray<Obj>(d["screens"])) {
    const name = words.name(screen["id"]);
    machine(name, (screen["viewState"] ?? {}) as Obj, `screen/${screen["id"]}`);
    for (const derived of asArray<Obj>(screen["viewState"]?.["derived"])) {
      out.set(`screen/${screen["id"]}/derived/${derived["id"]}`, { what: `${capital(words.name(derived["id"]))}, on ${name}`, text: `${capital(words.name(derived["id"]))} holds when ${words.condition(String(derived["expr"]))}.` });
    }
    const visit = (nodes: unknown, parent?: string): void => {
      for (const node of asArray<Obj>(nodes)) {
        const shown = node["visibleWhen"] ? `shown when ${words.condition(node["visibleWhen"])}${parent ? `, inside ${words.name(parent).toLowerCase()}` : ""}` : parent ? `shown with ${words.name(parent).toLowerCase()}` : "always shown";
        const parts = [`${capital(words.nodeWords(node["id"]))} is ${shown}`];
        if (node["enabledWhen"]) parts.push(`it can be used when ${words.condition(node["enabledWhen"])}`);
        if (node["send"]?.["event"]) parts.push(`using it is ${words.name(node["send"]["event"]).toLowerCase()}`);
        out.set(`screen/${screen["id"]}/node/${node["id"]}`, { what: `${capital(words.name(node["id"]))}, on ${name}`, text: `${parts.join("; ")}.` });
        visit(node["children"], node["id"]);
      }
    };
    visit(screen["view"]?.["nodes"]);
  }
  for (const m of [...asArray<Obj>(d["stateMachines"]), ...(d["stateMachine"] ? [d["stateMachine"] as Obj] : [])]) machine(words.name(m["id"]).toLowerCase(), m, `machine/${m["id"]}`);
  for (const useCase of asArray<Obj>(d["useCases"])) {
    const name = words.name(useCase["id"]);
    asArray<Obj>(useCase["steps"]).forEach((step, i) => {
      const call = step["call"] as Obj | undefined;
      const fails = call ? Object.entries((call["errors"] ?? {}) as Obj).map(([from, to]) => `if that fails (${words.name(from).toLowerCase()}), ${name.toLowerCase()} fails (${words.name(to as string).toLowerCase()})`) : [];
      const text = [`Step ${i + 1} of ${name.toLowerCase()}: ${words.name(step["id"]).toLowerCase()}`, ...(call ? [`it asks the ${words.name(String(call["operation"]).split(".")[0]).toLowerCase()} to ${words.name(String(call["operation"]).split(".")[1]).toLowerCase()}`] : []), ...fails].join("; ");
      out.set(`useCase/${useCase["id"]}/step/${step["id"]}`, { what: `${capital(words.name(step["id"]))}, in ${name.toLowerCase()}`, text: `${text}.` });
    });
  }
  for (const type of asArray<Obj>(d["types"])) {
    for (const inv of asArray<Obj>(type["invariants"])) {
      out.set(`type/${type["id"]}/invariant/${inv["id"]}`, { what: `${capital(words.name(inv["id"]))}, a rule of ${words.name(type["id"]).toLowerCase()}`, text: `${capital(words.name(type["id"]))} must satisfy: ${words.name(inv["id"]).toLowerCase()} (${prose(words, inv["description"]).replace(/\.+$/, "")}).` });
    }
  }
  for (const op of asArray<Obj>(d["operations"])) {
    const conditions = [...asArray<Obj>(op["preconditions"]).map((p) => `before: ${words.name(p["id"]).toLowerCase()}`), ...asArray<Obj>(op["postconditions"]).map((p) => `after: ${words.name(p["id"]).toLowerCase()}`)];
    const errors = asArray<string>(op["errors"]).map((e) => words.name(e).toLowerCase());
    // What the operation promises in words is in its description: without it a person signs conditions without their meaning (0059 §15).
    const said = op["description"] ? ` (${prose(words, op["description"]).replace(/\.+$/, "")})` : "";
    out.set(`operation/${op["id"]}`, { what: capital(words.name(op["id"])), text: `${capital(words.name(op["id"]))}${said}${conditions.length > 0 ? `, with ${conditions.join(", ")}` : ""}${errors.length > 0 ? `; it may fail (${errors.join(", ")})` : ""}.` });
  }
  // A composition: what the app holds, where it starts, what each port serves and for how long, and the moves between features (0059 §19).
  const said = (e: Obj) => (e["description"] ? ` (${prose(words, e["description"]).replace(/\.+$/, "")})` : "");
  for (const f of asArray<Obj>(d["features"])) out.set(`feature/${f["id"]}`, { what: capital(words.name(f["id"])), text: `The app holds the feature ${words.name(f["id"])}${said(f)}.` });
  // A feature is named in a composition by the alias it is required as; a person reads its title.
  const featureName = (alias: string) => {
    const f = asArray<Obj>(d["features"]).find((x) => x["feature"] === alias);
    return f ? words.name(f["id"]) : words.name(alias);
  };
  const entry = d["entry"] as Obj | undefined;
  if (entry) {
    const [alias, point] = String(entry["to"]).split(".");
    out.set("entry", { what: "Where the app starts", text: `The app starts at ${words.name(point).toLowerCase()}, in the feature ${featureName(alias!)}${said(entry)}.` });
  }
  const scopes: Record<string, string> = { app: "one instance for the life of the app", feature: "a new instance each time a feature is entered" };
  for (const w of asArray<Obj>(d["wiring"])) {
    const consumers = asArray<string>(w["consumers"]).map((c) => `the feature ${featureName(c)}`).join(", ");
    out.set(`wiring/${w["id"]}`, { what: capital(words.name(w["id"])), text: `${capital(words.name(w["id"]))} serves ${consumers || "no feature"}, ${scopes[String(w["scope"])] ?? `scope ${w["scope"]}`}${said(w)}.` });
  }
  for (const n of asArray<Obj>(d["navigation"])) out.set(`navigation/${n["id"]}`, { what: capital(words.name(n["id"])), text: `From ${words.name(String(n["from"]).split(".").at(-1)).toLowerCase()} in the feature ${featureName(String(n["from"]).split(".")[0]!)} the app goes to ${words.name(String(n["to"]).split(".").at(-1)).toLowerCase()} in the feature ${featureName(String(n["to"]).split(".")[0]!)}${said(n)}.` });
  return out;
}

/** A surviving mutant, said as the change no scenario notices. */
function mutantWords(words: Words, id: string): string {
  const [kind, element = ""] = id.split(":");
  const [owner, name, extra] = element.split(".");
  const t = `“${words.name(name)}” on ${words.name(owner)}`;
  switch (kind) {
    case "removeTransition":
      return `If ${t} did not exist`;
    case "negateGuard":
      return `If the condition of ${t} were reversed`;
    case "dropGuard":
      return `If ${t} had no condition`;
    case "retarget":
      return `If ${t} led to another state`;
    case "dropAssign":
      return `If ${t} no longer set ${words.name(extra).toLowerCase()}`;
    case "dropEffect":
      return `If ${t} no longer did one of its effects`;
    case "negateDerived":
      return `If ${t} meant its opposite`;
    case "dropCheck":
      return `If ${words.name(owner).toLowerCase()} no longer made the check “${words.name(name)}”`;
    case "negateVisible":
      return `If ${t} showed when it is hidden, and the other way round`;
    case "dropVisible":
      return `If ${t} always showed`;
    case "negateEnabled":
      return `If ${t} could be used when it cannot, and the other way round`;
    case "swapError":
      return `If the step “${words.name(name)}” of ${words.name(owner).toLowerCase()} gave another failure`;
    default:
      return "If a part of the file changed";
  }
}

/** Builds the behavior packet of an IR file. */
export function behaviorPacket(ws: Workspace, file: IrFile, inputs: PacketInputs): BehaviorPacket {
  const words = new Words(ws, file);
  const previous = ws.previousFrozen(file.id, file.version);
  const story = new Story(words);

  // Scenarios: new and changed ones are told; the others are counted.
  const results = file.kind === "feature" ? runScenarios(ws, file) : [];
  const before = previous && previous.kind === "feature" ? new Map(runScenarios(ws, previous).map((r) => [r.id, r])) : new Map<string, ScenarioResult>();
  const old = new Map(asArray<Obj>(previous?.data["scenarios"]).map((s) => [s["id"], s]));
  const scenarios: BehaviorPacket["scenarios"] = [];
  let unchanged = 0;
  asArray<Obj>(file.data["scenarios"]).forEach((scenario, i) => {
    const result = results[i]!;
    const was = old.get(scenario["id"]);
    const same = was && hashOf(was) === hashOf(scenario) && JSON.stringify(before.get(scenario["id"])?.records) === JSON.stringify(result.records);
    if (same) return void (unchanged += 1);
    scenarios.push({ title: prose(words, scenario["title"] ?? words.name(scenario["id"])), status: was ? "changed" : "new", story: story.tell(scenario, result) });
  });

  // Behavior that changed, before and after.
  const now = behaviors(words, file);
  const then = previous ? behaviors(new Words(ws, previous), previous) : new Map<string, { what: string; text: string }>();
  const changes: BehaviorPacket["changes"] = [];
  for (const [key, b] of now) {
    const a = then.get(key);
    if (!a) changes.push({ what: b.what, after: b.text });
    else if (a.text !== b.text) changes.push({ what: b.what, before: a.text, after: b.text });
  }
  for (const [key, a] of then) if (!now.has(key)) changes.push({ what: a.what, before: a.text });

  // Questions still open: the brief's and the reviser's. A reviser's question is closed by the n-th answer to its finding (0059 §12).
  const answered = new Map<string, number>();
  for (const l of loadLogs(ws.root)) if (l.log === file.data["log"]) for (const e of l.entries) if (typeof e["closes"] === "string" && !isFindingDecision(e)) answered.set(e["closes"], (answered.get(e["closes"]) ?? 0) + 1);
  const open = (finding: string, nth: number) => nth >= (answered.get(finding) ?? 0);
  const log = typeof file.data["log"] === "string" ? loadLog(ws.root, file.data["log"]) : undefined;
  const brief = log?.brief ? loadBrief(ws.root, log.brief) : undefined;
  const questions = [
    ...(brief ? openQuestions(ws.root, brief).map((q) => ({ question: prose(words, q["question"]), options: asArray<string>(q["options"]).map((o) => prose(words, o)), default: prose(words, q["default"]) })) : []),
    ...reviserQuestions(ws.root, file.id, open).map((q) => ({ question: prose(words, q["question"]), options: asArray<string>(q["options"]).map((o) => prose(words, o)), default: prose(words, q["default"]) })),
  ];

  const risk = file.data["risk"] as Obj | undefined;
  const level = String(risk?.["level"] ?? "low");
  const riskText = [`The risk is ${level}`, ...asArray<string>(risk?.["reasons"]).map((r) => prose(words, r)), ...(inputs.lowered ? [`it was ${inputs.lowered.from} in the last frozen version`] : []), ...(inputs.review ? [inputs.review] : [])].join("; ");
  const ladder = asArray<Obj>(file.data["ladder"]).map((l) => {
    const why = log?.entries.find((e) => e["id"] === l["decision"])?.["decision"];
    const because = why ? prose(words, why).replace(/\.+$/, "") : "";
    return `${capital(words.name(l["element"]))} is at rung ${l["rung"]}${because ? `, because ${because.charAt(0).toLowerCase()}${because.slice(1)}` : ""}.`;
  });

  // A file a policy may never attest goes to a person on an exception packet: here, its reasons and who signs.
  const reasons: string[] = [];
  if (previous && Number(file.version.split(".")[0]) > Number(previous.version.split(".")[0])) reasons.push("This is a major version: what other files rely on may change.");
  if (inputs.highRisk) reasons.push(`The file is high risk${asArray<string>(risk?.["reasons"]).length > 0 ? `: ${asArray<string>(risk?.["reasons"]).map((r) => prose(words, r)).join("; ")}` : ""}.`);
  if (file.kind === "port") reasons.push(`It is a port to code people write (rung L4): its owner, ${prose(words, file.data["owner"])}, signs.`);
  if (inputs.lowered) reasons.push(`Its risk was lowered from ${inputs.lowered.from} to ${inputs.lowered.to}.`);
  // What the app asks of the person and does with their data, new in this version or said in other words (M16, 0140 q10).
  const usesOf = (data: Obj | undefined): { capabilities: Map<string, string>; data: Set<string> } => ({
    capabilities: new Map(asArray<Obj>(data?.["capabilities"]).map((c) => [String(c["capability"]), JSON.stringify(c["purpose"] ?? {})])),
    data: new Set(asArray<Obj>(data?.["data"]).map((d) => `${d["kind"]}${d["leaves"] ? ", leaving the device" : ""}${d["linked"] ? ", linked to the person" : ""}${d["tracking"] ? ", tracking" : ""}`)),
  });
  // A packet is in words: `background.after-restart` is said "background after restart".
  const said = (id: string): string => id.replace(/[.-]/g, " ");
  const usesNow = usesOf(file.data);
  const usesBefore = usesOf(previous?.data);
  for (const [capability, purpose] of usesNow.capabilities) {
    if (!usesBefore.capabilities.has(capability)) reasons.push(`It asks the person for ${said(capability)}, new in this version.`);
    else if (usesBefore.capabilities.get(capability) !== purpose) reasons.push(`It says in other words why it asks for ${said(capability)}.`);
  }
  for (const use of usesNow.data) if (!usesBefore.data.has(use)) reasons.push(`It handles ${said(use)}, new in this version.`);
  const exception = reasons.length > 0 ? { reasons, signer: file.kind === "port" ? "the owner of the port, who writes its modules (its port owner in the approvers file)" : "an owner of the project" } : null;

  const survivors = inputs.mutation?.survivors ?? [];
  const packet: BehaviorPacket = {
    kind: "behavior",
    subject: `${words.name(file.id) === file.id ? capital(KINDS[file.kind] ?? file.kind) : prose(words, file.data["title"] ?? KINDS[file.kind])}, ${/^[aeiou]/i.test(KINDS[file.kind] ?? file.kind) ? "an" : "a"} ${KINDS[file.kind] ?? file.kind}`,
    version: file.version,
    since: previous?.version ?? null,
    intent: prose(words, file.data["description"] ?? ""),
    scenarios,
    unchangedScenarios: unchanged,
    changes,
    assumptions: inputs.assumptions.map((a) => (a.reason ? `${prose(words, a.statement).replace(/\.+$/, "")} (stated as a fact from a document that does not say it: ${prose(words, a.reason).replace(/\.+$/, "")}).` : prose(words, a.statement))),
    questions,
    findings: inputs.findings.map((f) => findingWords(words, f)),
    risk: `${riskText}.`,
    ladder,
    mutants: inputs.mutation ? { score: Number(inputs.mutation.score.toFixed(3)), tried: inputs.mutation.total - inputs.mutation.invalid, noticed: inputs.mutation.caught, unnoticed: survivors.map((m) => `${mutantWords(words, m.id)}, no scenario would notice.`), ...(inputs.mutation.equivalent?.length ? { equivalent: inputs.mutation.equivalent.map((m) => `${mutantWords(words, m.id)}, nothing anyone could see would change: so declared, and no random walk shows otherwise.`) } : {}) } : null,
    exception,
    unrendered: [...new Set(words.unrendered)],
    references: {
      ir: file.id,
      kind: file.kind,
      version: file.version,
      ...(previous ? { since: previous.version } : {}),
      scenarios: asArray<Obj>(file.data["scenarios"]).map((s) => s["id"]),
      changed: [...changedKeys(now, then)],
      findings: inputs.findings.map((f) => f.id),
      ...(inputs.findings.some((f) => !inWords(words, f)) ? { findingTexts: Object.fromEntries(inputs.findings.filter((f) => !inWords(words, f)).map((f) => [f.id, f.message])) } : {}),
      risk: { level, ...(inputs.lowered ? { lowered: inputs.lowered } : {}), review: inputs.highRisk ? "run" : "not required" },
      ...(survivors.length > 0 ? { unnoticed: survivors.map((m) => m.id) } : {}),
      ...(inputs.mutation?.equivalent?.length ? { equivalent: inputs.mutation.equivalent.map((m) => ({ mutant: m.id, reason: m.reason, by: m.by })) } : {}),
      ...(words.unrendered.length > 0 ? { unrendered: [...new Set(words.unrendered)] } : {}),
    },
  };
  return packet;
}

function changedKeys(now: Map<string, { text: string }>, then: Map<string, { text: string }>): string[] {
  return [...new Set([...now.keys(), ...then.keys()])].filter((k) => now.get(k)?.text !== then.get(k)?.text).sort();
}

/** The reviser's questions on an IR that no answer has closed: an answered one is a decision of the log, not an open question (0059 §15). */
function reviserQuestions(root: string, irId: string, open: (finding: string, nth: number) => boolean): Obj[] {
  const path = join(root, ".sherpa", "questions", `${irId}.yaml`);
  if (!existsSync(path)) return [];
  const seen = new Map<string, number>();
  return asArray<Obj>(parse(readFileSync(path, "utf8"))).filter((q) => {
    const nth = seen.get(q["finding"]) ?? 0;
    seen.set(q["finding"], nth + 1);
    return open(q["finding"], nth);
  });
}

/** The packet as a person reads it: Markdown, the body first, the references last. */
export function renderPacket(p: BehaviorPacket): string {
  const out: string[] = [];
  out.push(`# ${p.subject}, version ${p.version}`, "");
  out.push(p.since ? `This version follows version ${p.since}.` : "This is the first version.", "");
  if (p.intent) out.push(`**What it is for.** ${p.intent}`, "");
  if (p.exception) {
    out.push("## Why a person signs this", "", ...p.exception.reasons.map((r) => `- ${r}`), "", `Who signs: ${p.exception.signer}.`, "");
  }
  out.push("## Scenarios", "");
  if (p.scenarios.length === 0) out.push(p.unchangedScenarios > 0 ? `No scenario is new or changed; ${p.unchangedScenarios} stay as they were.` : "This file has no scenarios of its own.", "");
  else if (p.unchangedScenarios > 0) out.push(`${p.unchangedScenarios} other scenario(s) stay as they were.`, "");
  for (const s of p.scenarios) out.push(`### ${s.title} (${s.status})`, "", ...s.story.map((l) => `- ${l}`), "");
  out.push(p.since ? "## What changes" : "## What it does", "");
  if (p.changes.length === 0) out.push("No behavior changes.", "");
  for (const c of p.changes) {
    if (c.before && c.after) out.push(`- **${c.what}.** Before: ${c.before} After: ${c.after}`);
    else if (c.after) out.push(`- ${p.since ? "New. " : ""}${c.after}`);
    else out.push(`- **${c.what}** is gone. Before: ${c.before}`);
  }
  out.push("");
  out.push("## Assumptions", "", ...(p.assumptions.length > 0 ? p.assumptions.map((a) => `- ${a}`) : ["None."]), "");
  out.push("## Open questions", "");
  if (p.questions.length === 0) out.push("None.");
  for (const q of p.questions) out.push(`- ${q.question}${q.options.length > 0 ? ` Options: ${q.options.join("; ")}.` : ""} If nobody answers: ${q.default}`);
  out.push("");
  if (p.findings.length > 0) out.push("## What the reviewers noted", "", ...p.findings.map((f) => `- ${f}`), "");
  out.push("## Risk", "", p.risk, "");
  if (p.ladder.length > 0) out.push("## Where people's code is used", "", ...p.ladder.map((l) => `- ${l}`), "");
  if (p.mutants) {
    out.push("## How well the scenarios catch mistakes", "", `They notice ${Math.round(p.mutants.score * 100)}% of the small changes tried on the file.`, "");
    if (p.mutants.unnoticed.length > 0) out.push(...p.mutants.unnoticed.map((m) => `- ${m}`), "");
    if (p.mutants.equivalent?.length) out.push("Left out of that share:", "", ...p.mutants.equivalent.map((m) => `- ${m}`), "");
  }
  if (p.unrendered.length > 0) out.push("## Not said in words", "", `${p.unrendered.length} condition(s) could not be put in words; they are in the references. This packet is not complete.`, "");
  out.push(REFERENCES, "", "```json", JSON.stringify(p.references, null, 2), "```", "");
  return out.join("\n");
}

export const REFERENCES = "## References";
