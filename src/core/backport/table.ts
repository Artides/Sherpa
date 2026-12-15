import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse, stringify } from "yaml";
import { loadFindings } from "../gates/findings.js";
import { runScenarios } from "../interpreter/run.js";
import { apply } from "../ir/operations.js";
import { validateIrText } from "../ir/validate.js";
import { metricsOf } from "../metrics.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { loadVerdict } from "../policy.js";
import { prompt } from "../prompts.js";
import { OUTPUT, contextProblems, scenarioSchemaText, toScenario, vocabularyOf, ContextRefused } from "../spec/scenarios.js";
import { Paths, writeText, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { changesDir, listChanges, refuseReaderContext, type ChangeRecord } from "./change.js";

/**
 * E1's measures (plan 4.2): an expectation held aside is turned into a scenario by the scenario writer in a new context, and
 * run on the frozen IR; the table per change gathers what the engine recorded with what the integrator adds by hand
 * (`.sherpa/changes/<CH-n>/measures.yaml`), and reads it by the rules declared before: the sequential rule, the return
 * criterion and the economic stops.
 */

/** The scenario writer on one expectation, in a context of its own: the expectation and the IR's vocabulary, nothing else. */
export async function transcribe(runner: ModelRunner, root: string, irId: string, text: string): Promise<{ scenarios: Obj[]; refused: string[] }> {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file || file.kind !== "feature") throw new Error(`${irId} is not a feature`);
  const context = [
    `An expectation a person wrote, in their words. Write it as one scenario, or as none when the vocabulary cannot say it:\n\n${quoted("expectation", text)}`,
    `The vocabulary of ${file.id} ${file.version}: what a scenario may name.\n\n${quoted("vocabulary", stringify(vocabularyOf(ws, file), { lineWidth: 0 }))}`,
  ].join("\n\n");
  const problems = contextProblems(context);
  if (problems.length > 0) throw new ContextRefused(problems.join("; "));
  refuseReaderContext(root, context, "the scenario writer");
  const reply = await runner.call<{ scenarios: Obj[] }>({
    role: "scenarioWriter",
    label: `expect.transcribe:${irId}:${sha256(text).slice(7, 19)}`,
    ir: irId,
    system: [{ text: `${prompt("scenario-writer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}\n\nThe schema of a scenario:\n\n${quoted("scenario.schema", scenarioSchemaText())}`, cache: true }],
    messages: [{ role: "user", content: context }],
    output: { schema: OUTPUT },
  });
  const scenarios: Obj[] = [];
  const refused: string[] = [];
  for (const raw of asArray<Obj>(reply.output?.scenarios)) {
    const s = toScenario(raw);
    const wrong = validateIrText(apply(file.source.text, { kind: "set", by: "scenario", set: [{ path: ["scenarios"], value: [s] }] })!, file.path).filter((d) => d.severity === "error" && d.message.startsWith("/scenarios/0"));
    if (wrong.length > 0) refused.push(`${s["id"]}: ${wrong.map((d) => d.message).join("; ")}`);
    else scenarios.push(s);
  }
  return { scenarios, refused };
}

/** Transcribed expectations on the frozen IR, in the interpreter: each passes or fails, with why. */
export function checkExpectations(root: string, irId: string, scenarios: Obj[]): { ir: string; version: string; results: { id: string; ok: boolean; failure?: string }[] } {
  const ws = Workspace.load(root);
  const working = ws.file(irId);
  if (!working) throw new Error(`there is no IR ${irId}`);
  const frozen = working.data["status"] === "frozen" ? working : ws.previousFrozen(irId, working.version);
  if (!frozen) throw new Error(`${irId} has no frozen version`);
  let results: { id: string; ok: boolean; failure?: string }[];
  try {
    results = runScenarios(ws, { ...frozen, data: { ...frozen.data, scenarios } }).map((r) => ({ id: r.id, ok: r.ok, ...(r.failure ? { failure: `step ${r.failure.step}: ${r.failure.message}` } : {}) }));
  } catch (error) {
    results = scenarios.map((s) => ({ id: String(s["id"]), ok: false, failure: (error as Error).message }));
  }
  return { ir: irId, version: frozen.version, results };
}

/** What the integrator adds to a change, by hand, from what the engine cannot know (4.2). Every field optional. */
export interface Measures {
  /** curated or one-line (4.2, the two conditions of intent). */
  intent?: "curated" | "one-line";
  /** behavior, token, neutral, platform, out-of-vocabulary (4.2, the classification). */
  class?: string;
  /** A negative control (4.2): contradicts, bug, refactor, platform-only. */
  negative?: string;
  /** Condition 1: expectations held aside, transcribed and run; those that could not be transcribed. */
  expectations?: { passed: number; total: number; inexpressible: number };
  /** Condition 3: the other target regenerated with --cold passes vectors, walks and expectations. */
  cold?: boolean;
  /** For a bug control: the transcribed wrong behavior passes on the frozen IR. */
  bugAdopted?: boolean;
  portingMinutes?: number;
  portingTimed?: boolean;
  humanMinutes?: number;
  machineMinutes?: number;
  /** The expert's answer to the Behavior packet: yes, partly, no. */
  expert?: "yes" | "partly" | "no";
  /** The same verdict in three runs of the part without a person (stability, not in the rule). */
  repeats?: boolean[];
  /** The backport brought a variance or a platform name into the IR. */
  variance?: boolean;
  /** Run again once because a judge stopped it (4.2). */
  rerun?: boolean;
}

export function loadMeasures(root: string, id: string): Measures {
  const path = join(changesDir(root), id, "measures.yaml");
  return existsSync(path) ? ((parse(readFileSync(path, "utf8")) as Measures | null) ?? {}) : {};
}

export interface Row {
  change: string;
  ir: string;
  target: string;
  arm: string;
  intent?: string;
  class?: string;
  negative?: string;
  status: string;
  /** The three conditions of 4.2: null when not measured yet. */
  irFaithful: boolean | null;
  codeHolds: boolean | null;
  coldSuffices: boolean | null;
  faithful: boolean | null;
  cause?: string;
  rounds: number;
  proposals: number;
  revisions: number;
  g2Rounds: number;
  costUsd: number;
  calls: number;
  machineMinutes: number;
  decisions: number;
  interactions: number;
  humanMinutes?: number;
  portingMinutes?: number;
  policy?: string;
  expert?: string;
  bugAdopted?: boolean;
  stable?: boolean;
  variance?: boolean;
}

const median = (values: number[]): number | null => {
  if (values.length === 0) return null;
  const s = [...values].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 === 1 ? s[m]! : (s[m - 1]! + s[m]!) / 2;
};

/** Condition 2 of 4.2 from the record: the code passes the draft's vectors and walks with no divergence open. */
function codeHolds(change: ChangeRecord): boolean | null {
  const check = change.rounds.at(-1)?.check;
  if (!check) return null;
  if (change.status === "neutral") return true;
  const open = change.rounds.flatMap((r) => r.groups).some((g) => g.status === "open" || g.status === "intent");
  // Ready, or past it: a change's draft is frozen by its Result only (S1-09), so a change that held goes on to `result` and `done`.
  return ["ready", "result", "done"].includes(change.status) && !check.stage && check.c2.failed.length === 0 && !open;
}

/** The cause of a failure, by the step that stopped (4.2). */
export function causeOf(root: string, change: ChangeRecord, m: Measures, conditions: { ir: boolean | null; code: boolean | null; cold: boolean | null }): string | undefined {
  if (conditions.ir !== false && conditions.code !== false && conditions.cold !== false) return undefined;
  const rejected = loadFindings(root, "G2", change.ir).some((f) => f.status === "rejected" && f.severity === "blocking");
  if (rejected) return "judge";
  const groups = change.rounds.flatMap((r) => r.groups);
  if (conditions.code === false && (groups.some((g) => g.status === "intent") || (change.rounds.at(-1)?.check?.c2.failed.length ?? 0) > 0)) return "code";
  if (change.rounds.every((r) => r.added.length === 0) && change.rounds.some((r) => r.dropped.length > 0)) return "scenario writer";
  if (change.exception?.reasons.some((r) => /reviser/.test(r))) return "reviser";
  if (conditions.ir === false) return "scenario writer";
  if (conditions.cold === false) return "implementer or pack";
  return change.exception ? "limits" : "code";
}

export function rowOf(root: string, change: ChangeRecord): Row {
  const m = loadMeasures(root, change.id);
  const metrics = metricsOf(root, change.id) as Obj;
  const total = (metrics["total"] ?? { costUsd: 0, calls: 0 }) as { costUsd: number; calls: number };
  const irFaithful = m.expectations ? m.expectations.passed === m.expectations.total - m.expectations.inexpressible && m.expectations.total > m.expectations.inexpressible : null;
  const code = codeHolds(change);
  const cold = m.cold ?? null;
  const faithful = irFaithful === null || code === null || cold === null ? null : irFaithful && code && cold;
  const cause = causeOf(root, change, m, { ir: irFaithful, code, cold });
  const ws = Workspace.load(root);
  const working = ws.file(change.ir);
  const version = working && working.version !== change.from ? working.version : undefined;
  const verdict = version ? loadVerdict(root, change.ir, version) : undefined;
  const g2 = ((metrics["gates"] as Obj | undefined)?.["G2"] ?? {}) as Record<string, number>;
  const machineMs = change.rounds.reduce((n, r) => n + (r.check?.machineMs ?? 0), 0);
  return {
    change: change.id,
    ir: change.ir,
    target: change.target,
    arm: change.arm,
    ...(m.intent ? { intent: m.intent } : {}),
    ...(m.class ? { class: m.class } : {}),
    ...(m.negative ? { negative: m.negative } : {}),
    status: change.status,
    irFaithful,
    codeHolds: code,
    coldSuffices: cold,
    faithful,
    ...(cause ? { cause } : {}),
    rounds: change.rounds.length,
    proposals: change.rounds.reduce((n, r) => n + r.proposals, 0),
    revisions: change.rounds.reduce((n, r) => n + r.revisions, 0),
    g2Rounds: Object.values(g2).reduce((n, x) => n + x, 0),
    costUsd: Number((total.costUsd ?? 0).toFixed(4)),
    calls: total.calls ?? 0,
    machineMinutes: Number((m.machineMinutes ?? machineMs / 60000).toFixed(1)),
    decisions: change.rounds.filter((r) => r.behavior).length + (change.exception?.decided ? 1 : 0),
    interactions: change.questions.filter((q) => q.answer !== undefined).length + (change.intent ? change.rounds.length - 1 : 0),
    ...(m.humanMinutes !== undefined ? { humanMinutes: m.humanMinutes } : {}),
    ...(m.portingMinutes !== undefined ? { portingMinutes: m.portingMinutes } : {}),
    ...(verdict ? { policy: verdict.verdict } : {}),
    ...(m.expert ? { expert: m.expert } : {}),
    ...(m.bugAdopted !== undefined ? { bugAdopted: m.bugAdopted } : {}),
    ...(m.variance !== undefined ? { variance: m.variance } : {}),
    ...(m.repeats ? { stable: m.repeats.length === 3 && m.repeats.every((x) => x === m.repeats![0]) } : {}),
  };
}

/** The sequential rule of 4.2, declared before: on 10, ≤ 4 no-go, ≥ 9 go, else 10 more; on 20, ≥ 15 go, ≤ 11 no-go, else the owner. */
export function sequentialVerdict(faithful: number, n: number): "go" | "no-go" | "ten more" | "owner decides" | "not yet" {
  if (n < 10) return "not yet";
  if (n < 20) return faithful <= 4 ? "no-go" : faithful >= 9 ? "go" : "ten more";
  return faithful >= 15 ? "go" : faithful <= 11 ? "no-go" : "owner decides";
}

export function summaryOfRows(rows: Row[]): Obj {
  const counted = rows.filter((r) => !r.negative);
  const measured = counted.filter((r) => r.faithful !== null);
  const faithful = measured.filter((r) => r.faithful).length;
  const human = median(counted.flatMap((r) => (r.humanMinutes !== undefined ? [r.humanMinutes] : [])));
  const porting = median(counted.flatMap((r) => (r.portingMinutes !== undefined ? [r.portingMinutes] : [])));
  const dollars = median(counted.map((r) => r.costUsd));
  const decisions = median(counted.map((r) => r.decisions));
  const interactions = median(counted.map((r) => r.interactions));
  const classes = counted.filter((r) => r.class);
  const stops = [
    ...(dollars !== null && dollars > 2.5 ? [`the median cost of a change is $${dollars}, above $2.5`] : []),
    ...(decisions !== null && decisions > 2 ? [`the median of decisions is ${decisions}, above 2`] : []),
    ...(interactions !== null && interactions > 8 ? [`the median of interactions is ${interactions}, above 8`] : []),
    ...(human !== null && human > 10 ? [`the median of human minutes is ${human}, above 10`] : []),
    ...(classes.length > 0 && classes.filter((r) => r.class === "out-of-vocabulary").length / classes.length > 0.5 ? ["more than half the changes are out of vocabulary"] : []),
    ...(counted.length > 0 && counted.filter((r) => r.variance).length / counted.length > 0.3 ? ["more than 30% of the backports brought a variance or a platform name"] : []),
  ];
  const negatives = rows.filter((r) => r.negative);
  const stable = counted.filter((r) => r.stable !== undefined);
  return {
    changes: counted.length,
    measured: measured.length,
    faithful,
    rule: sequentialVerdict(faithful, measured.length),
    return: human !== null && porting !== null && dollars !== null ? { holds: human <= porting / 2 && dollars < 2.5, humanMinutes: human, portingMinutes: porting, dollars } : null,
    stability: stable.length > 0 ? { share: Number((stable.filter((r) => r.stable).length / stable.length).toFixed(2)), unstable: stable.filter((r) => r.stable).length / stable.length < 0.7 } : null,
    negatives: { total: negatives.length, bugsAdopted: negatives.filter((r) => r.bugAdopted).length },
    byClass: Object.fromEntries([...new Set(classes.map((r) => r.class!))].sort().map((c) => [c, { changes: classes.filter((r) => r.class === c).length, faithful: classes.filter((r) => r.class === c && r.faithful).length }])),
    stops,
  };
}

const cell = (v: unknown): string => (v === null || v === undefined ? "—" : typeof v === "boolean" ? (v ? "yes" : "no") : String(v));

/** Writes `.sherpa/reports/e1.yaml` and `e1.md`: the row of each change, then the summary. */
export function writeE1Table(root: string): { rows: Row[]; summary: Obj; report: string; table: string } {
  const changes = listChanges(root);
  const rows = changes.map((c) => rowOf(root, c));
  const summary = summaryOfRows(rows);
  const dir = join(new Paths(root).dir, "reports");
  writeYaml(join(dir, "e1.yaml"), JSON.parse(JSON.stringify({ rows, summary })), "E1's table per change and its reading by the rules of plan 4.2. Written by the engine.");
  const head = ["change", "arm", "intent", "class", "status", "IR", "code", "cold", "faithful", "cause", "rounds", "$", "machine min", "decisions", "interactions", "human min", "porting min", "policy", "expert"];
  const lines = [
    "<!-- Written by sherpa (e1 table). Do not edit. -->",
    "",
    "# E1, per change",
    "",
    `| ${head.join(" | ")} |`,
    `|${head.map(() => "---").join("|")}|`,
    ...rows.map((r) => `| ${[r.change, r.arm, r.intent, r.negative ? `negative: ${r.negative}` : r.class, r.status, r.irFaithful, r.codeHolds, r.coldSuffices, r.faithful, r.cause, r.rounds, r.costUsd, r.machineMinutes, r.decisions, r.interactions, r.humanMinutes, r.portingMinutes, r.policy, r.expert].map(cell).join(" | ")} |`),
    "",
    `Faithful: ${summary["faithful"]} of ${summary["measured"]} measured; the sequential rule says: ${summary["rule"]}.`,
    "",
    ...(asArray<string>(summary["stops"]).length > 0 ? ["Stops:", "", ...asArray<string>(summary["stops"]).map((s) => `- ${s}`), ""] : []),
  ];
  writeText(join(dir, "e1.md"), `${lines.join("\n")}\n`);
  return { rows, summary, report: join(".sherpa", "reports", "e1.yaml"), table: join(".sherpa", "reports", "e1.md") };
}
