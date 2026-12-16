import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parse, parseDocument } from "yaml";
import { baselineProblem, blockedRoles, loadBaseline, loadCases, shortOf } from "./eval/run.js";
import { canaryOf } from "./eval/canary.js";
import { loadApprovals } from "./gates/approvals.js";
import { loadFindings } from "./gates/findings.js";
import type { GateResult } from "./gates/gate.js";
import { apply, handEdited, readLog } from "./ir/operations.js";
import { runEvents } from "./metrics.js";
import { scenarioHash } from "./spec/scenarios.js";
import { writeYaml } from "./store.js";
import { asArray, type Obj, compareText } from "./util.js";
import type { IrFile, Workspace } from "./workspace.js";

/**
 * The policy's verdict on a version at freeze (R5, 0057): could a program have attested it in a person's place? Eight
 * conditions, each computed by a program from what the engine recorded. In shadow: the verdict is written beside the
 * person's approval and decides nothing.
 */
export type Holds = "holds" | "fails" | "unmeasured";

export interface Condition {
  id: "P1" | "P2" | "P3" | "P4" | "P5" | "P6" | "P7" | "P8";
  title: string;
  holds: Holds;
  evidence: string[];
}

export interface Verdict {
  ir: string;
  version: string;
  /** attest: every condition holds; refuse: one fails at least; unmeasured: none fails, and one cannot be measured. */
  verdict: "attest" | "refuse" | "unmeasured";
  shadow: true;
  approval: string | null;
  at: string;
  conditions: Condition[];
}

/** What the verdict reads, gathered by `policyInputs`; plain data, so that each condition can be tested alone. */
export interface PolicyInputs {
  ir: string;
  version: string;
  kind: string;
  /** P1 */
  layer1: string[];
  chain: string | null;
  /** P2: per scenario of the version, the role that last wrote it, whether a signed packet showed it, whether it is locked. Null for a file that is not a feature. */
  scenarios: { id: string; author: string | null; shown: boolean; locked: boolean }[] | null;
  /** P3: absent when no mutation was run. */
  mutation: { score: number; survivorsOnChanged: string[] } | null;
  threshold: number;
  /** P4 */
  uncovered: string[];
  newAssumptions: string[];
  downgraded: string[];
  /** P5 */
  openBlocking: string[];
  /** P6 */
  exceptions: string[];
  newVariances: string[];
  /** P7: per judge role involved. */
  judges: { role: string; state: "over" | "under" | "drifted" | "unmeasured"; evidence: string }[];
  /** P8 */
  exhausted: string[];
}

const TITLES: Record<Condition["id"], string> = {
  P1: "the deterministic checks are clean and the draft is the end of its recorded chain",
  P2: "every scenario was written by the scenario writer, shown to a person, and is locked",
  P3: "the scenarios notice enough small changes, and every change to a changed element",
  P4: "coverage holds both ways, with no new assumption and no downgraded fact",
  P5: "no blocking finding of the verifier or the probe is open",
  P6: "nothing makes this version an exception a person must sign",
  P7: "every judge involved is measured by G0 over its floor, on what G0 accepted",
  P8: "no attempt limit or budget ran out",
};

/** The verdict from its inputs: a pure function. */
export function policyVerdict(inputs: PolicyInputs, meta: { approval: string | null; at: string }): Verdict {
  const condition = (id: Condition["id"], holds: Holds, evidence: string[]): Condition => ({ id, title: TITLES[id], holds, evidence });
  const plain = (id: Condition["id"], problems: string[], fine: string): Condition => condition(id, problems.length === 0 ? "holds" : "fails", problems.length === 0 ? [fine] : problems);

  const p1 = plain("P1", [...inputs.layer1, ...(inputs.chain ? [inputs.chain] : [])], "layer 1 of G2 is clean and the replay of the operation log gives the draft");

  let p2: Condition;
  if (inputs.scenarios === null) p2 = condition("P2", "holds", [`a ${inputs.kind} file has no scenarios`]);
  else {
    const problems = inputs.scenarios.flatMap((s) => [
      ...(s.author !== "scenarioWriter" ? [`${s.id} was last written by ${s.author ?? "nobody the log knows"}, not the scenario writer`] : []),
      ...(!s.shown ? [`${s.id} was never shown to a person`] : []),
      ...(!s.locked ? [`${s.id} is not locked`] : []),
    ]);
    if (inputs.scenarios.length === 0) problems.push("the feature has no scenarios");
    p2 = plain("P2", problems, `${inputs.scenarios.length} scenario(s), each by the scenario writer, shown and locked`);
  }

  let p3: Condition;
  if (inputs.scenarios === null) p3 = condition("P3", "holds", [`a ${inputs.kind} file has no scenarios to mutate`]);
  else if (!inputs.mutation) p3 = condition("P3", "unmeasured", ["no mutation score was computed for this version"]);
  else {
    const problems = [
      ...(inputs.mutation.score < inputs.threshold ? [`the mutation score is ${inputs.mutation.score.toFixed(3)}, under ${inputs.threshold}`] : []),
      ...inputs.mutation.survivorsOnChanged.map((m) => `a change to ${m}, an element this version changed, survives`),
    ];
    p3 = plain("P3", problems, `the mutation score is ${inputs.mutation.score.toFixed(3)}, over ${inputs.threshold}, and no change to a changed element survives`);
  }

  const p4 = plain(
    "P4",
    [...inputs.uncovered.map((f) => `not covered or not traced: ${f}`), ...inputs.newAssumptions.map((a) => `a new assumption: ${a}`), ...inputs.downgraded.map((d) => `a fact downgraded to an assumption: ${d}`)],
    "nothing is uncovered or untraced, no assumption is new, no fact was downgraded",
  );
  const p5 = plain("P5", inputs.openBlocking.map((f) => `open: ${f}`), "no blocking finding of the verifier or the probe is open");
  const p6 = plain("P6", [...inputs.exceptions, ...inputs.newVariances.map((v) => `a new variance between targets: ${v}`)], "not major, not high risk, not a port, no lowered risk, no new variance");

  const judges = inputs.judges;
  const p7 =
    judges.some((j) => j.state === "under" || j.state === "drifted")
      ? condition("P7", "fails", judges.filter((j) => j.state !== "over").map((j) => `${j.role}: ${j.evidence}`))
      : judges.some((j) => j.state === "unmeasured")
        ? condition("P7", "unmeasured", judges.map((j) => `${j.role}: ${j.evidence}`))
        : condition("P7", "holds", judges.map((j) => `${j.role}: ${j.evidence}`));
  const p8 = plain("P8", inputs.exhausted, "no attempt limit or budget ran out");

  const conditions = [p1, p2, p3, p4, p5, p6, p7, p8];
  const verdict = conditions.some((c) => c.holds === "fails") ? "refuse" : conditions.some((c) => c.holds === "unmeasured") ? "unmeasured" : "attest";
  return { ir: inputs.ir, version: inputs.version, verdict, shadow: true, approval: meta.approval, at: meta.at, conditions };
}

/** The roles that judge a version at G2, with the kind of G0 case that measures each. */
const JUDGES: Record<string, string> = { verifier: "verifier", implementerProxy: "probe", highRiskReviewer: "risk", scenarioWriter: "scenario" };

/** The role that last changed each scenario, replaying the operation log: a lock is not a change. */
export function scenarioAuthors(root: string, file: IrFile): Map<string, string | null> {
  const authors = new Map<string, string | null>();
  let text: string | null = null;
  let before = new Map<string, string>();
  for (const line of readLog(root, file.path)) {
    try {
      text = apply(text, line.op);
    } catch {
      break;
    }
    const now = new Map<string, string>();
    for (const s of asArray<Obj>(text === null ? [] : (parse(text) as Obj | null)?.["scenarios"])) now.set(String(s["id"]), scenarioHash(s));
    for (const [id, hash] of now) if (before.get(id) !== hash) authors.set(id, line.role ?? null);
    before = now;
  }
  return authors;
}

/** The elements of the file that differ from the previous frozen version, as "<list>/<id>"; every element when there is none. */
function changedElements(file: IrFile, previous: IrFile | undefined): Set<string> {
  const out = new Set<string>();
  for (const [key, value] of Object.entries(file.data)) {
    if (!Array.isArray(value)) continue;
    const old = new Map(asArray<Obj>(previous?.data[key]).map((e) => [e?.["id"], JSON.stringify(e)]));
    for (const e of value as Obj[]) if (e && typeof e === "object" && old.get(e["id"]) !== JSON.stringify(e)) out.add(`${key}/${e["id"]}`);
  }
  return out;
}

/** Gathers what the verdict reads, for the version G2 just passed on. */
export function policyInputs(ws: Workspace, file: IrFile, result: GateResult, confirmed: ReadonlySet<string> = new Set()): PolicyInputs {
  const root = ws.root;
  const previous = ws.previousFrozen(file.id, file.version);
  const limits = (ws.config?.["limits"] as Obj | undefined) ?? {};
  const findings = loadFindings(root, "G2", file.id).filter((f) => f.artifactHash === result.artifactHash || f.status === "open");
  const approval = result.approval ? loadApprovals(root).find((a) => a.id === result.approval) : undefined;
  // Shown: in the packet a person approved, confirmed in the flow's rounds (0183), or as it was in the previous frozen version,
  // where it was shown when it was written.
  const shownIds = new Set([...(approval?.signature ? asArray<string>((approval.packet["references"] as Obj | undefined)?.["scenarios"]) : []), ...confirmed]);
  const before = new Map(asArray<Obj>(previous?.data["scenarios"]).map((s) => [String(s["id"]), scenarioHash(s)]));

  let scenarios: PolicyInputs["scenarios"] = null;
  if (file.kind === "feature") {
    const authors = scenarioAuthors(root, file);
    scenarios = asArray<Obj>(file.data["scenarios"]).map((s) => ({
      id: String(s["id"]),
      author: authors.get(String(s["id"])) ?? null,
      shown: shownIds.has(s["id"]) || before.get(String(s["id"])) === scenarioHash(s),
      // The freeze sets the locks of this version in the same operation; a scenario locked before keeps the lock it had.
      locked: s["lock"] === undefined || s["lock"] === scenarioHash(s),
    }));
  }

  const changed = changedElements(file, previous);
  const mutation = result.signals?.mutation;
  const survivorsOnChanged = previous && mutation ? mutation.survivors.map((p) => elementOf(file, p)).filter((e): e is string => e !== undefined && changed.has(e)) : [];

  const coverage = findings.filter((f) => (f.check === "g2.coverage" || f.check === "g2.trace") && ["open", "escalated", "upheld"].includes(f.status));
  const oldAssumptions = new Set(asArray<Obj>(previous?.data["assumptions"]).map((a) => String(a["statement"])));
  const newAssumptions = [...asArray<Obj>(file.data["assumptions"]).map((a) => String(a["statement"])).filter((s) => !oldAssumptions.has(s)), ...(result.signals?.assumed ?? [])];

  const exceptions = asArray<string>(((result.packet as Obj | undefined)?.["exception"] as Obj | null | undefined)?.["reasons"]);
  const oldVariances = new Set(asArray<Obj>(previous?.data["variances"]).map((v) => JSON.stringify(v)));
  const newVariances = asArray<Obj>(file.data["variances"]).filter((v) => !oldVariances.has(JSON.stringify(v))).map((v) => String(v["element"]));

  // The judges involved: the verifier and the probe always; the high-risk reviewer when its layer ran; the scenario writer when it wrote a scenario.
  const roles = ["verifier", "implementerProxy"];
  if (result.layers.some((l) => l.name === "risk-based review" && !l.note)) roles.push("highRiskReviewer");
  if (scenarios?.some((s) => s.author === "scenarioWriter")) roles.push("scenarioWriter");
  const judges = judgesOf(root, roles);

  const since = (previous?.data["frozen"] as Obj | undefined)?.["at"] as string | undefined;
  const stops = runEvents(root)
    .filter((e) => e["ir"] === file.id && (e["event"] === "paused" || e["event"] === "refused") && ["budget", "iterations", "timeout"].includes(String(e["reason"])) && (!since || String(e["at"]) > since))
    .map((e) => `the run ${e["run"]} stopped on ${e["reason"]}: ${e["message"]}`);
  // Escalated after the rounds: a guess or a judge's question goes to a person at once (0161, S2-02), and is no exhausted round.
  const escalated = findings.filter((f) => f.status === "escalated" && !f.question && !f.ask).map((f) => `${f.id} was escalated to a person after the rounds the configuration allows`);

  return {
    ir: file.id,
    version: file.version,
    kind: file.kind,
    layer1: (result.layers[0]?.diagnostics ?? []).filter((d) => d.severity === "error").map((d) => `${d.ruleId}: ${d.message}`),
    chain: file.data["status"] === "frozen" ? null : (handEdited(root, file.path, file.source.text) ?? null),
    scenarios,
    mutation: mutation ? { score: mutation.score, survivorsOnChanged: [...new Set(survivorsOnChanged)] } : null,
    threshold: (limits["mutationScore"] as number | undefined) ?? 0.8,
    uncovered: coverage.map((f) => `${f.id}: ${f.message}`),
    newAssumptions,
    downgraded: result.signals?.downgraded ?? [],
    openBlocking: findings.filter((f) => (f.layer === "verifier" || f.layer === "probe") && f.severity === "blocking" && f.status === "open").map((f) => `${f.id}: ${f.message}`),
    exceptions,
    newVariances,
    judges,
    exhausted: [...stops, ...escalated],
  };
}

/** The element a path into the file falls in, as "<list>/<id>". */
function elementOf(file: IrFile, path: (string | number)[]): string | undefined {
  const [key, index] = path;
  if (typeof key !== "string" || typeof index !== "number") return undefined;
  const element = asArray<Obj>(file.data[key])[index];
  return element?.["id"] !== undefined ? `${key}/${element["id"]}` : undefined;
}

/** For each judge role: measured over its floors by the accepted baseline, under them, drifted from it, or never measured. */
export function judgesOf(root: string, roles: string[], kindOf: Record<string, string> = JUDGES): PolicyInputs["judges"] {
  const baseline = loadBaseline(root);
  const problem = baseline ? baselineProblem(root) : "there is no accepted baseline";
  // By the judge's own group when the baseline has the role groups (0070); before them, any change of prompts, models or cases (0057).
  const blocked = baseline && !problem ? blockedRoles(root, baseline) : {};
  const canary = canaryOf(root);
  const config = existsSync(join(root, ".sherpa", "config.yaml")) ? (parse(readFileSync(join(root, ".sherpa", "config.yaml"), "utf8")) as Obj) : {};
  const cases = loadCases(root);
  return roles.map((role) => {
    const mine = cases.filter((c) => c["kind"] === kindOf[role]);
    if (mine.length === 0) return { role, state: "unmeasured" as const, evidence: `no G0 case measures it` };
    if (problem) return { role, state: "drifted" as const, evidence: `G0's baseline does not count: ${problem}` };
    const model = ((config["roles"] as Obj | undefined)?.[role] as Obj | undefined)?.["model"];
    const measured = (baseline!["models"] as Obj | undefined)?.[role];
    if (measured !== model) return { role, state: "drifted" as const, evidence: `the baseline measured ${measured ?? "no model"}, the role now runs ${model}` };
    const drift = blocked[role] ?? [];
    if (drift.length > 0) return { role, state: "drifted" as const, evidence: `G0 has not seen the ${drift.join(", ")} in use` };
    // The last canary since the baseline: a case of the role that fell under its floor or regressed (0072).
    const fell = canary?.roles[role];
    if (fell && fell.length > 0) return { role, state: "drifted" as const, evidence: `the canary of ${canary!.at} found ${fell.join("; ")}` };
    const short = mine.flatMap((c) => {
      const run = asArray<Obj>(baseline!["cases"]).find((b) => b["id"] === c["id"]);
      return run ? shortOf(c["expect"] as Record<string, number> | undefined, run["metrics"] as Obj).map((s) => `${c["id"]}: ${s}`) : [`${c["id"]} is not in the accepted baseline`];
    });
    return short.length > 0 ? { role, state: "under" as const, evidence: short.join("; ") } : { role, state: "over" as const, evidence: `${mine.map((c) => c["id"]).join(", ")} over their floors` };
  });
}

export const policyPath = (root: string, ir: string, version: string): string => join(root, ".sherpa", "policy", `${ir}-${version}.yaml`);

export function writeVerdict(root: string, verdict: Verdict): string {
  const path = policyPath(root, verdict.ir, verdict.version);
  writeYaml(path, verdict, "The policy's verdict at freeze, in shadow: it decided nothing. Written by the engine (0057).");
  return path;
}

export function loadVerdict(root: string, ir: string, version: string): Verdict | undefined {
  const path = policyPath(root, ir, version);
  return existsSync(path) ? (parseDocument(readFileSync(path, "utf8")).toJS() as Verdict) : undefined;
}

/**
 * The policy's verdict on the code of an IR on one target, at G3 (D-12, 0075): could a program have approved it in a person's
 * place? Eight conditions from what the engine recorded; written beside the person's approval, in shadow.
 */
export type G3Condition = Omit<Condition, "id"> & { id: "Q1" | "Q2" | "Q3" | "Q4" | "Q5" | "Q6" | "Q7" | "Q8" };

export interface G3Verdict {
  ir: string;
  version: string;
  target: string;
  code: string;
  verdict: "attest" | "refuse" | "unmeasured";
  shadow: true;
  approval: string | null;
  at: string;
  conditions: G3Condition[];
}

export interface G3Inputs {
  ir: string;
  version: string;
  target: string;
  code: string;
  /** Q1: errors of G3's first layer. */
  layer1: string[];
  /** Q2: blocking findings of the verifier open, and findings of the high-risk reviewer. */
  openBlocking: string[];
  /** Q3: what makes this code one a person must read (high risk, a port and its module, code people own). */
  exceptions: string[];
  /** Q4: the units that did not pass on their first writing in the last generation; null when no generation of this IR is on record. */
  repaired: string[] | null;
  /** Q5: regions a model changed outside the element that changed. */
  outside: string[];
  /** Q6: the G3 verifier, measured by a G0 case of kind `skill`. */
  judge: PolicyInputs["judges"][number];
  /** Q7: the policy's verdict on the IR at G2. */
  g2: Verdict["verdict"] | null;
  /** Q8 */
  exhausted: string[];
}

const G3_TITLES: Record<G3Condition["id"], string> = {
  Q1: "the deterministic checks are clean: every file current, the oracles, the trace, the build and the tests",
  Q2: "no blocking finding of the verifier is open and the high-risk reviewer found nothing",
  Q3: "nothing makes this code an exception a person must read",
  Q4: "every unit passed on its first writing, with no repair",
  Q5: "no model changed a region outside the element that changed",
  Q6: "the G3 verifier is measured by G0 over its floor, on what G0 accepted",
  Q7: "the policy did not refuse the IR at G2",
  Q8: "no attempt limit or budget ran out",
};

/** The G3 verdict from its inputs: a pure function. */
export function g3Verdict(inputs: G3Inputs, meta: { approval: string | null; at: string }): G3Verdict {
  const condition = (id: G3Condition["id"], holds: Holds, evidence: string[]): G3Condition => ({ id, title: G3_TITLES[id], holds, evidence });
  const plain = (id: G3Condition["id"], problems: string[], fine: string): G3Condition => condition(id, problems.length === 0 ? "holds" : "fails", problems.length === 0 ? [fine] : problems);
  const conditions = [
    plain("Q1", inputs.layer1, "the first layer of G3 is clean"),
    plain("Q2", inputs.openBlocking, "no blocking finding is open"),
    plain("Q3", inputs.exceptions, "not high risk, not a port, no code people own"),
    inputs.repaired === null ? condition("Q4", "unmeasured", ["no generation of this IR on this target is on record"]) : plain("Q4", inputs.repaired.map((u) => `${u} needed a repair`), "every unit passed on its first writing"),
    plain("Q5", inputs.outside.map((r) => `a region outside the changed element changed: ${r}`), "no region outside the changed element changed"),
    condition("Q6", inputs.judge.state === "over" ? "holds" : inputs.judge.state === "unmeasured" ? "unmeasured" : "fails", [`${inputs.judge.role}: ${inputs.judge.evidence}`]),
    inputs.g2 === null ? condition("Q7", "unmeasured", ["no verdict of the policy at G2 on this version"]) : inputs.g2 === "refuse" ? condition("Q7", "fails", ["the policy refused the IR at G2"]) : condition("Q7", "holds", [`the policy's verdict at G2 is ${inputs.g2}`]),
    plain("Q8", inputs.exhausted, "no attempt limit or budget ran out"),
  ];
  const verdict = conditions.some((c) => c.holds === "fails") ? "refuse" : conditions.some((c) => c.holds === "unmeasured") ? "unmeasured" : "attest";
  return { ir: inputs.ir, version: inputs.version, target: inputs.target, code: inputs.code, verdict, shadow: true, approval: meta.approval, at: meta.at, conditions };
}

/** Gathers what the G3 verdict reads, for the code G3 just passed on. */
export function g3Inputs(ws: Workspace, file: IrFile, target: string, result: GateResult): G3Inputs {
  const root = ws.root;
  const report = join(root, ".sherpa", "reports", `generate-${target}.yaml`);
  const outcome = existsSync(report) ? asArray<Obj>((parse(readFileSync(report, "utf8")) as Obj | null)?.["irs"]).find((o) => o["ir"] === file.id) : undefined;
  const failedChecks = asArray<Obj>(outcome?.["attempts"]).reduce((n, a) => n + ((a["checks"] as number | undefined) ?? 0), 0);
  const repaired = outcome
    ? [...new Set([...asArray<Obj>(outcome["units"]).filter((u) => u["how"] === "repair").map((u) => String(u["unit"])), ...(failedChecks > 0 ? [`${file.id}, whose checks failed ${failedChecks} time(s),`] : [])])]
    : null;
  const risk = (file.data["risk"] ?? {}) as Obj;
  const exceptions = [
    ...(risk["level"] === "high" ? ["the IR is high risk: a person reads its code"] : []),
    ...(file.kind === "port" ? ["a port (L4): its module is written by people and checked against the contract"] : []),
  ];
  const findings = result.layers.flatMap((l) => l.findings);
  const since = (file.data["frozen"] as Obj | undefined)?.["at"] as string | undefined;
  const stops = runEvents(root)
    .filter((e) => e["ir"] === file.id && (e["event"] === "paused" || e["event"] === "refused") && ["budget", "iterations", "timeout"].includes(String(e["reason"])) && (!since || String(e["at"]) > since))
    .map((e) => `the run ${e["run"]} stopped on ${e["reason"]}: ${e["message"]}`);
  return {
    ir: file.id,
    version: file.version,
    target,
    code: result.artifactHash,
    layer1: (result.layers[0]?.diagnostics ?? []).filter((d) => d.severity === "error").map((d) => `${d.ruleId}: ${d.message}`),
    openBlocking: findings.filter((f) => (f.layer === "verifier" && f.severity === "blocking" && f.status === "open") || f.layer === "risk").map((f) => `${f.id}: ${f.message}`),
    exceptions,
    repaired,
    outside: asArray<Obj>(outcome?.["outside"]).map((o) => `${o["unit"]} ${o["region"]}`),
    judge: judgesOf(root, ["verifier"], { verifier: "skill" })[0]!,
    g2: loadVerdict(root, file.id, file.version)?.verdict ?? null,
    exhausted: stops,
  };
}

export const g3PolicyPath = (root: string, ir: string, target: string, code: string): string => join(root, ".sherpa", "policy", "g3", `${ir}@${target}-${code.replace(/^sha256:/, "").slice(0, 12)}.yaml`);

/** Writes the G3 verdict once per code hash; a verdict already there is kept as it was written. */
export function writeG3Verdict(root: string, verdict: G3Verdict): string {
  const path = g3PolicyPath(root, verdict.ir, verdict.target, verdict.code);
  if (!existsSync(path)) writeYaml(path, verdict, "The policy's verdict at G3, in shadow: it decided nothing. Written by the engine (0075).");
  return path;
}

/** The G3 verdicts on an IR, on one target or all, oldest first. */
export function loadG3Verdicts(root: string, ir: string, target?: string): G3Verdict[] {
  const dir = join(root, ".sherpa", "policy", "g3");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => name.startsWith(`${ir}@`) && name.endsWith(".yaml"))
    .map((name) => parseDocument(readFileSync(join(dir, name), "utf8")).toJS() as G3Verdict)
    .filter((v) => v.ir === ir && (!target || v.target === target))
    .sort((a, b) => compareText(a.at, b.at));
}
