import { readFileSync } from "node:fs";
import { basename, isAbsolute, join } from "node:path";
import { loadApprovals } from "./gates/approvals.js";
import { loadFindings } from "./gates/findings.js";
import { codeHashOf } from "./gates/g3.js";
import { driftOfPlan, targetsOf } from "./generate/drift.js";
import { planTarget } from "./generate/plan.js";
import { readLock, stateOf } from "./generate/write.js";
import { Paths, listFiles } from "./store.js";
import type { Obj } from "./util.js";
import { Workspace } from "./workspace.js";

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
  return Object.fromEntries([...out.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([k, v]) => [k, round(v)]));
}

/** The events of the run logs of a project, or of one run. */
export function runEvents(root: string, run?: string): Obj[] {
  return listFiles(join(new Paths(root).dir, "runs"), ".jsonl")
    .filter((path) => run === undefined || basename(path, ".jsonl") === run)
    .flatMap((path) =>
      readFileSync(isAbsolute(path) ? path : join(root, path), "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => JSON.parse(line) as Obj),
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

/** The kind of work a call did, from its label: `g2.probe:notes.feature:ios:1` is the probe of G2. */
const workOf = (call: Obj): string => String(call["label"] ?? "").split(":")[0]!;

/**
 * What the pipeline cost and where it stands. Costs come from the run logs: every model call is there with its
 * tokens and its price at the pinned rates. A call answered by a subscription costs nothing to the account; its
 * cost here is what the same tokens cost at the API rates in the configuration.
 */
export function metricsOf(root: string, run?: string): Obj {
  const events = runEvents(root, run);
  const calls = events.filter((e) => e["event"] === "call");
  const total = zero();
  for (const call of calls) add(total, call);
  const paid = calls.filter((c) => !c["cached"]);
  const ws = Workspace.load(root);
  const approvals = loadApprovals(root);
  const byIr = grouped(calls, (c) => c["ir"] as string | undefined);
  const irs = ws.files.map((file) => {
    const findings = ["G2"].flatMap((gate) => loadFindings(root, gate, file.id));
    return {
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
      return [
        target,
        {
          units: { total: plan.units.length, template: plan.units.filter((u) => u.writer === "template").length, data: plan.units.filter((u) => u.writer === "data").length, model: plan.units.filter((u) => u.writer === "model").length },
          states,
          drift: driftOfPlan(ws, plan, lock).filter((e) => e.state === "edited" || e.state === "missing" || e.state === "unknown").length,
          writtenBy: Object.fromEntries([...new Set(written)].sort().map((m) => [m, written.filter((w) => w === m).length])),
          g3: Object.fromEntries(
            plan.files.map((file) => {
              const units = [...plan.units.filter((u) => !u.ir), ...plan.units.filter((u) => u.ir === file.id)];
              const hash = codeHashOf(root, units, lock, file, target);
              return [file.id, approvals.find((a) => a.gate === "G3" && a.artifact === `${file.id}@${target}` && a.artifactHash === hash)?.id ?? null];
            }),
          ),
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
    irs,
    ...(run === undefined ? { targets } : {}),
  };
}
