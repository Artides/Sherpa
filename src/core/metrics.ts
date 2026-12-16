import { compareText } from "./util.js";
import { readFileSync } from "node:fs";
import { basename, isAbsolute, join } from "node:path";
import { GREEN_LIGHT, POLICY, loadApprovals, type Approval } from "./gates/approvals.js";
import { verdictLookup } from "./gates/verdicts.js";
import { allQuestions } from "./questions.js";
import { loadLogs } from "./spec/decisions.js";
import { loadFindings } from "./gates/findings.js";
import { codeHashOf } from "./gates/g3.js";
import { driftOfPlan, targetsOf } from "./generate/drift.js";
import { planTarget } from "./generate/plan.js";
import { readLock, stateOf } from "./generate/write.js";
import { handCounts } from "./hand/hand.js";
import { Paths, jsonLines, listFiles } from "./store.js";
import type { Obj } from "./util.js";
import { Workspace } from "./workspace.js";
import { changeMetrics } from "./change/change.js";
import { clockNow } from "./clock.js";

interface Sum {
  calls: number;
  cached: number;
  costUsd: number;
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheWriteTokens: number;
  latencyMs: number;
}

const zero = (): Sum => ({ calls: 0, cached: 0, costUsd: 0, inputTokens: 0, outputTokens: 0, cacheReadTokens: 0, cacheWriteTokens: 0, latencyMs: 0 });

function add(sum: Sum, call: Obj): void {
  const usage = (call["usage"] ?? {}) as Obj;
  sum.calls += 1;
  if (call["cached"]) {
    sum.cached += 1;
    return;
  }
  sum.costUsd += (call["costUsd"] as number | undefined) ?? 0;
  sum.inputTokens += (usage["input"] as number | undefined) ?? 0;
  sum.outputTokens += (usage["output"] as number | undefined) ?? 0;
  sum.cacheReadTokens += (usage["cacheRead"] as number | undefined) ?? 0;
  sum.cacheWriteTokens += (usage["cacheWrite"] as number | undefined) ?? 0;
  sum.latencyMs += (call["latencyMs"] as number | undefined) ?? 0;
}

const round = (sum: Sum): Sum => ({ ...sum, costUsd: Number(sum.costUsd.toFixed(6)) });

function grouped(calls: readonly Obj[], key: (call: Obj) => string | undefined): Record<string, Sum> {
  const out = new Map<string, Sum>();
  for (const call of calls) {
    const name = key(call) ?? "(none)";
    if (!out.has(name)) out.set(name, zero());
    add(out.get(name)!, call);
  }
  return Object.fromEntries([...out.entries()].sort(([a], [b]) => compareText(a, b)).map(([k, v]) => [k, round(v)]));
}

/** The events of the run logs of a project, or of one run. */
/** What a run's model calls cost, cached answers excluded: the number a change's caps compare (S0-07), from its run log alone. */
export function runCostUsd(root: string, run: string): number {
  return Number(runEvents(root, run).filter((e) => e["event"] === "call" && !e["cached"]).reduce((n, e) => n + ((e["costUsd"] as number | undefined) ?? 0), 0).toFixed(6));
}

export function runEvents(root: string, run?: string): Obj[] {
  return listFiles(join(new Paths(root).dir, "runs"), ".jsonl")
    .filter((path) => run === undefined || basename(path, ".jsonl") === run)
    .flatMap((path) =>
      jsonLines(readFileSync(isAbsolute(path) ? path : join(root, path), "utf8")),
    );
}

/** How generating went, per target: how many IRs passed their first check, and how many tests passed of those that ran. */
function generationOf(events: readonly Obj[]): Obj {
  const out: Record<string, Obj> = {};
  for (const e of events.filter((x) => x["event"] === "generate" && x["status"] !== "skipped")) {
    const t = (out[e["target"] as string] ??= { irs: 0, firstPass: 0, done: 0, gaps: 0, testDefects: 0, needsHuman: 0, failedChecks: 0, tests: 0, testsPassed: 0 });
    t["irs"] += 1;
    t["firstPass"] += e["firstPass"] ? 1 : 0;
    t["done"] += e["status"] === "done" ? 1 : 0;
    t["gaps"] += e["status"] === "gap" ? 1 : 0;
    t["testDefects"] += e["status"] === "test-defect" ? 1 : 0;
    t["needsHuman"] += e["status"] === "needs-human" ? 1 : 0;
    t["failedChecks"] += e["failedChecks"] as number;
    t["tests"] += e["tests"] as number;
    t["testsPassed"] += e["testsPassed"] as number;
  }
  for (const t of Object.values(out)) Object.assign(t, { firstPassRate: t["irs"] > 0 ? Number((t["firstPass"] / t["irs"]).toFixed(3)) : null, testPassRate: t["tests"] > 0 ? Number((t["testsPassed"] / t["tests"]).toFixed(3)) : null });
  return out;
}

/** How the gates went: runs by gate and status. */
function gatesOf(events: readonly Obj[]): Obj {
  const out: Record<string, Record<string, number>> = {};
  for (const e of events.filter((x) => x["event"] === "gate")) {
    const g = (out[e["gate"] as string] ??= {});
    g[e["status"] as string] = (g[e["status"] as string] ?? 0) + 1;
  }
  return out;
}

/**
 * How long people kept the pipeline waiting: from the first gate run that ended in needs-human with a packet to the approval
 * of that same packet (by its hash), per approval. A green light is of the run of G2 on any IR it names that waited on its packet
 * (0183); a flow's own minutes are in its count. Approvals with no such run in the logs are not counted.
 */
function leadTimeOf(events: readonly Obj[], approvals: readonly Approval[]): Obj {
  const waited = new Map<string, string>();
  for (const e of events) {
    if (e["event"] !== "gate" || e["status"] !== "needs-human" || !e["packetHash"]) continue;
    const key = `${e["gate"]}|${e["artifact"]}|${e["packetHash"]}`;
    if (!waited.has(key) || String(e["at"]) < waited.get(key)!) waited.set(key, String(e["at"]));
  }
  const items = approvals
    .filter((a) => a.signature !== undefined && !POLICY.test(a.by))
    .flatMap((a) => {
      const keys = a.gate === GREEN_LIGHT ? (a.irs ?? []).map((x) => `G2|${x.ir}|${a.packetHash}`) : [`${a.gate}|${a.artifact}|${a.packetHash}`];
      const from = keys.map((k) => waited.get(k)).filter((x): x is string => x !== undefined).sort()[0];
      return from ? [{ approval: a.id, ms: Math.max(0, Date.parse(a.at) - Date.parse(from)) }] : [];
    })
    .sort((x, y) => x.ms - y.ms);
  const ms = items.map((i) => i.ms);
  return { count: items.length, medianMs: ms.length > 0 ? ms[Math.floor((ms.length - 1) / 2)]! : null, maxMs: ms.at(-1) ?? null, items };
}

/** Durations of the gates and of generating, as the run logs record them (from M6b). */
function durationsOf(events: readonly Obj[]): Obj {
  const out: Record<string, { runs: number; totalMs: number; maxMs: number }> = {};
  for (const e of events) {
    if ((e["event"] !== "gate" && e["event"] !== "generate") || typeof e["durationMs"] !== "number") continue;
    const name = e["event"] === "gate" ? String(e["gate"]) : `generate:${e["target"]}`;
    const d = (out[name] ??= { runs: 0, totalMs: 0, maxMs: 0 });
    d.runs += 1;
    d.totalMs += e["durationMs"];
    d.maxMs = Math.max(d.maxMs, e["durationMs"]);
  }
  return out;
}

/** The kind of work a call did, from its label: `g2.probe:notes.feature:ios:1` is the probe of G2. */
const workOf = (call: Obj): string => String(call["label"] ?? "").split(":")[0]!;

/**
 * What the pipeline cost and where it stands. Costs come from the run logs: every model call is there with its
 * tokens and its price at the pinned rates. A call answered by a subscription costs nothing to the account; its
 * cost here is what the same tokens cost at the API rates in the configuration.
 */
export function metricsOf(root: string, run?: string, loaded?: Workspace): Obj {
  const events = runEvents(root, run);
  const calls = events.filter((e) => e["event"] === "call");
  const total = zero();
  for (const call of calls) add(total, call);
  const paid = calls.filter((c) => !c["cached"]);
  const ws = loaded ?? Workspace.load(root);
  const approvals = loadApprovals(root);
  const verdict = verdictLookup(root);
  const byIr = grouped(calls, (c) => c["ir"] as string | undefined);
  // What people did: decisions are signed approvals (a flow's green light, a release: 0183); interactions are signed answers (a question closed or reopened, a
  // finding decided, a decision added), from the decision logs.
  const signedApprovals = approvals.filter((a) => a.signature !== undefined && !POLICY.test(a.by));
  const answers = loadLogs(root).flatMap((log) => log.entries.filter((e) => e["signature"] !== undefined).map((e) => ({ log: log.log, entry: e })));
  // Every question once, by the file it is about (S0-07): not a load of the project per file.
  const questionsBySubject = new Map<string, string[]>();
  for (const q of allQuestions(root, clockNow(), ws)) questionsBySubject.set(q.subject.id, [...(questionsBySubject.get(q.subject.id) ?? []), q.id]);
  const questionsOf = (id: string) => new Set(questionsBySubject.get(id) ?? []);
  const irs = ws.files.map((file) => {
    const findings = ["G2"].flatMap((gate) => loadFindings(root, gate, file.id));
    const about = new Set([...findings.map((f) => f.id), ...questionsOf(file.id)]);
    return {
      decisions: signedApprovals.filter((a) => a.artifact.split("@")[0] === file.id || (a.irs ?? []).some((x) => x.ir === file.id)).length,
      interactions: answers.filter((a) => about.has(String(a.entry["closes"] ?? a.entry["reopens"] ?? ""))).length,
      id: file.id,
      kind: file.kind,
      version: file.version,
      status: file.data["status"],
      costUsd: byIr[file.id]?.costUsd ?? 0,
      calls: byIr[file.id]?.calls ?? 0,
      findings: { blocking: findings.filter((f) => f.severity === "blocking").length, advisory: findings.filter((f) => f.severity === "advisory").length, open: findings.filter((f) => f.status === "open").length },
      specGaps: events.filter((e) => e["event"] === "generate" && e["ir"] === file.id && e["gap"]).length,
    };
  });
  const targets = Object.fromEntries(
    (run === undefined ? targetsOf(ws) : []).map((target) => {
      const plan = planTarget(ws, target);
      const lock = readLock(ws, plan);
      const states: Record<string, number> = {};
      for (const unit of plan.units) states[stateOf(ws, plan, lock, unit)] = (states[stateOf(ws, plan, lock, unit)] ?? 0) + 1;
      const written = plan.units.filter((u) => u.writer === "model").map((u) => lock.files[u.path]?.model ?? "not written");
      // G3 as G4 counts it: the program verdict on the code on disk, made under a green light (0183, S2-05).
      const g3 = plan.files.map((file) => {
        const units = [...plan.units.filter((u) => !u.ir), ...plan.units.filter((u) => u.ir === file.id)];
        return [file.id, verdict(`${file.id}@${target}`, codeHashOf(root, units, lock, file, target, plan.pack))] as const;
      });
      return [
        target,
        {
          units: { total: plan.units.length, template: plan.units.filter((u) => u.writer === "template").length, data: plan.units.filter((u) => u.writer === "data").length, model: plan.units.filter((u) => u.writer === "model").length },
          states,
          drift: driftOfPlan(ws, plan, lock).filter((e) => e.state === "edited" || e.state === "missing" || e.state === "unknown").length,
          // Code people write and keep (0090): by rung and by reason, with the escalations open.
          hand: handCounts(root)[target] ?? { seed: 0, unit: 0, byReason: {}, escalations: 0, declared: 0, retired: 0 },
          writtenBy: Object.fromEntries([...new Set(written)].sort().map((m) => [m, written.filter((w) => w === m).length])),
          g3: Object.fromEntries(g3.map(([id, v]) => [id, v?.id ?? null])),
        },
      ];
    }),
  );
  return {
    ...(run ? { run } : {}),
    runs: new Set(events.map((e) => e["run"])).size,
    total: round(total),
    meanLatencyMs: paid.length > 0 ? Math.round(total.latencyMs / paid.length) : 0,
    byRole: grouped(calls, (c) => c["role"] as string | undefined),
    byModel: grouped(calls, (c) => c["model"] as string | undefined),
    byProvider: grouped(calls, (c) => c["provider"] as string | undefined),
    byGate: grouped(calls, (c) => (c["gate"] as string | undefined) ?? (workOf(c) === "implement" || workOf(c) === "repair" ? "generate" : undefined)),
    byWork: grouped(calls, workOf),
    stops: { refused: events.filter((e) => e["event"] === "refused").length, paused: events.filter((e) => e["event"] === "paused").length, retries: events.filter((e) => e["event"] === "retry").length },
    generation: generationOf(events),
    gates: gatesOf(events),
    durations: durationsOf(events),
    leadTime: leadTimeOf(events, approvals),
    people: run
      ? { decisions: events.filter((e) => e["event"] === "approval").length }
      : { decisions: signedApprovals.length, interactions: answers.length, byLog: Object.fromEntries([...new Set(answers.map((a) => a.log))].sort().map((log) => [log, answers.filter((a) => a.log === log).length])) },
    irs,
    ...(run === undefined ? { targets } : {}),
    // A Change's run (M13, 0114): its decisions, interactions and human minutes beside its dollars and machine time.
    ...(run !== undefined && changeMetrics(root, run) ? { change: changeMetrics(root, run) } : {}),
  };
}
