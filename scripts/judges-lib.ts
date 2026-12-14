/**
 * The judges' harness, one reading at a time (S0-03, J-0, J-7, J-20): every flag each judge raised on a file, what `settle`
 * did with it and why it did not block, each call's raw answer, and the cost by judge. `scripts/judges.ts` runs the suite
 * with it; the tests run it with recorded answers.
 *
 * Blind (0108, §2.1.12): a held-out case never gets a record of its own. Only counts and tallies by reason, with no ID,
 * leave a held-out reading.
 */
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { contextOf } from "../src/core/api.js";
import { blocking, escalated, mergeFindings, settleTraced, type Finding, type Flag } from "../src/core/gates/findings.js";
import { elementHashOf, layerFlags } from "../src/core/gates/g2.js";
import { irHash } from "../src/core/ir/link.js";
import type { Provider } from "../src/core/model/types.js";
import { Paths } from "../src/core/store.js";
import { hashOf, type Obj } from "../src/core/util.js";
import { Workspace } from "../src/core/workspace.js";

export type CaseSet = "tuning" | "held-out" | "sound";
export interface JudgeCase {
  id: string;
  file: string;
  edits: { find: string; replace: string }[];
  expected: string[];
  set: CaseSet;
  kind?: string;
}
export type Judge = "verifier" | "probe" | "risk";
const ROLE_OF: Record<Judge, string> = { verifier: "verifier", probe: "implementerProxy", risk: "highRiskReviewer" };
const JUDGE_OF: Record<string, Judge> = { verifier: "verifier", implementerProxy: "probe", highRiskReviewer: "risk" };

/** One flag as the judge raised it, and what became of it. */
export interface FlagRecord {
  judge: Judge;
  id: string;
  check: string;
  layer: string;
  element: string;
  message: string;
  blocks: boolean;
  verified: boolean;
  evidence?: Obj;
  question?: Finding["question"];
  /** kept, discarded-empty-evidence, or merged into the first flag of its ID. */
  outcome: "kept" | "discarded-empty-evidence" | "merged";
  into?: string;
  /** For a kept flag: the finding's severity, and why it did not block when it is advice. */
  severity?: Finding["severity"];
  advisoryWhy?: Finding["advisoryWhy"];
}

/** One reading of one file: what the harness keeps of it. */
export interface ReadingRecord {
  case: string;
  set: CaseSet;
  reading: number;
  file: string;
  judges: Judge[];
  /** How each judge's role samples: one call per check unless its role says otherwise (S0-05). */
  sampling: Partial<Record<Judge, Obj>>;
  flags: FlagRecord[];
  /** The findings as `settle` keeps them, by judge: what a person would be shown. */
  findings: (Pick<Finding, "id" | "severity" | "element" | "message" | "question" | "advisoryWhy" | "merged"> & { judge: Judge })[];
  /** Every model call, with its raw answer: the probe's per-call guesses are there. */
  calls: { label: string; role: string; judge?: Judge; cached: boolean; costUsd: number; answer?: unknown }[];
  costUsd: number;
  costByJudge: Partial<Record<Judge, number>>;
  /** With `layered`: where G2's layers, run in order with `mergeFindings`, would have stopped, and what each showed (J-20). */
  layered?: { stoppedAt: Judge | null; layers: { judge: Judge; status: "pass" | "fail" | "needs-human"; findings: { id: string; severity: string; status: string }[] }[] };
  error?: string;
}

/** The file under review at G2 is a draft of a new major version; the files it requires stay frozen. */
export function asDraft(text: string): string {
  const cut = text.indexOf("\nfrozen:\n");
  return (cut >= 0 ? text.slice(0, cut + 1) : text).replace(/^status: frozen$/m, "status: draft").replace(/^version: (\d+)\.\d+\.\d+$/m, (_, major) => `version: ${Number(major) + 1}.0.0`);
}

export function copyOf(base: string): string {
  const dir = mkdtempSync(join(tmpdir(), "judges-"));
  cpSync(base, dir, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs|reports|findings)|generated|build|\.build|\.gradle|\.swiftpm)$/.test(from) });
  return dir;
}

export function applied(dir: string, c: Pick<JudgeCase, "file" | "edits">): void {
  const path = join(dir, c.file);
  let text = readFileSync(path, "utf8");
  for (const e of c.edits) {
    if (text.split(e.find).length !== 2) throw new Error(`an edit does not apply once to ${c.file}`);
    text = text.replace(e.find, () => e.replace);
  }
  writeFileSync(path, asDraft(text));
}

/** A reading of one case in a fresh copy of `base`: no answer comes from an earlier reading's cache. */
export async function readCase(base: string, c: JudgeCase, n: number, options: { provider?: Provider; layered?: boolean } = {}): Promise<ReadingRecord> {
  const dir = copyOf(base);
  try {
    if (c.edits.length > 0) applied(dir, c);
    else writeFileSync(join(dir, c.file), asDraft(readFileSync(join(dir, c.file), "utf8")));
    const ws = Workspace.load(dir);
    const file = ws.files.find((f) => f.path === c.file)!;
    const ctx = await contextOf({ root: dir, runId: `judges-${c.id}-${n}`, ...(options.provider ? { provider: options.provider } : {}) } as never);
    const judges: Judge[] = ["verifier", "probe", ...((file.data["risk"] as Obj | undefined)?.["level"] === "high" ? (["risk"] as const) : [])];
    const record: ReadingRecord = { case: c.id, set: c.set, reading: n, file: c.file, judges, sampling: {}, flags: [], findings: [], calls: [], costUsd: 0, costByJudge: {} };
    const raised = new Map<Judge, Flag[]>();
    for (const judge of judges) {
      record.sampling[judge] = ctx.runner!.sampling(ROLE_OF[judge]) as unknown as Obj;
      const flags = await layerFlags(ctx, file.id, judge);
      raised.set(judge, flags);
      const settled = settleTraced(flags);
      flags.forEach((f, i) => {
        const outcome = settled.outcomes[i]!;
        const kept = outcome.outcome === "kept" ? settled.kept.find((k) => k.id === f.id) : undefined;
        record.flags.push({
          judge,
          id: f.id,
          check: f.check,
          layer: f.layer,
          element: f.element,
          message: f.message,
          blocks: f.blocks,
          verified: f.verified,
          ...(f.evidence ? { evidence: f.evidence as unknown as Obj } : {}),
          ...(f.question ? { question: f.question } : {}),
          outcome: outcome.outcome,
          ...(outcome.outcome === "merged" ? { into: outcome.into } : {}),
          ...(kept ? { severity: kept.severity, ...(kept.advisoryWhy ? { advisoryWhy: kept.advisoryWhy } : {}) } : {}),
        });
      });
      for (const k of settled.kept) record.findings.push({ judge, id: k.id, severity: k.severity, element: k.element, message: k.message, ...(k.question ? { question: k.question } : {}), ...(k.advisoryWhy ? { advisoryWhy: k.advisoryWhy } : {}), ...(k.merged ? { merged: k.merged } : {}) });
    }
    // Every call, with its raw answer from the cache of the copy.
    const paths = new Paths(dir);
    const runs = join(dir, ".sherpa", "runs");
    const entries = existsSync(runs) ? readdirSync(runs).flatMap((r) => readFileSync(join(runs, r), "utf8").trim().split("\n")).filter((l) => l.trim() !== "").map((l) => JSON.parse(l) as Obj) : [];
    for (const e of entries.filter((x) => x["event"] === "call")) {
      const key = hashOf({ model: e["model"], label: e["label"], promptHash: e["promptHash"] }).slice(7);
      const cached = paths.callCache(key);
      const judge = JUDGE_OF[String(e["role"])];
      const costUsd = Number(e["costUsd"] ?? 0);
      record.calls.push({ label: String(e["label"]), role: String(e["role"]), ...(judge ? { judge } : {}), cached: e["cached"] === true, costUsd, ...(existsSync(cached) ? { answer: (JSON.parse(readFileSync(cached, "utf8")) as Obj)["blocks"] } : {}) });
      record.costUsd += costUsd;
      if (judge) record.costByJudge[judge] = (record.costByJudge[judge] ?? 0) + costUsd;
    }
    if (options.layered) record.layered = layeredStop(dir, file.id, irHash(file.data), file.data, judges, raised, Number((ws.config?.["limits"] as Obj | undefined)?.["findingRounds"] ?? 2));
    return record;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * G2's layers as production runs them, offline (J-20): each judge's flags settled and merged with `mergeFindings` in order,
 * stopping at the first layer that does not pass. What the harness counts (every judge on every reading) is not what a
 * person is shown; this says where the gate would have stopped.
 */
function layeredStop(dir: string, irId: string, hash: string, data: Obj, judges: Judge[], raised: Map<Judge, Flag[]>, rounds: number): NonNullable<ReadingRecord["layered"]> {
  const layers: NonNullable<ReadingRecord["layered"]>["layers"] = [];
  const at = new Date("2026-12-14T00:00:00Z");
  for (const judge of judges) {
    const layer = judge === "risk" ? "risk" : judge === "probe" ? "probe" : "verifier";
    const merged = mergeFindings(dir, "G2", irId, hash, settleTraced(raised.get(judge) ?? []), [layer], rounds, at, elementHashOf(data)).filter((f) => f.layer === layer);
    const status = blocking(merged).length > 0 ? "fail" : escalated(merged).length > 0 ? "needs-human" : "pass";
    layers.push({ judge, status, findings: merged.map((f) => ({ id: f.id, severity: f.severity, status: f.status })) });
    if (status !== "pass") return { stoppedAt: judge, layers };
  }
  return { stoppedAt: null, layers };
}

/**
 * Writes the readings of one case: `<dir>/<case>.json` for a tuning case or a sound file. A held-out case writes nothing of
 * its own; what it may give is in `heldOutTally`.
 */
export function writeCase(dir: string, c: JudgeCase, readings: ReadingRecord[]): string | undefined {
  if (c.set === "held-out") return undefined;
  mkdirSync(dir, { recursive: true });
  const path = join(dir, `${c.id}.json`);
  writeFileSync(path, `${JSON.stringify({ case: c.id, set: c.set, ...(c.kind ? { kind: c.kind } : {}), file: c.file, expected: c.expected, readings }, null, 2)}\n`);
  return path;
}

/** What the held-out readings may say: counts, and flags tallied by judge, outcome and reason, with no case ID or text. */
export function heldOutTally(readings: ReadingRecord[]): Obj {
  const held = readings.filter((r) => r.set === "held-out");
  const tally: Record<string, number> = {};
  for (const f of held.flatMap((r) => r.flags)) {
    const key = `${f.judge} ${f.outcome}${f.severity ? ` ${f.severity}` : ""}${f.advisoryWhy ? ` ${f.advisoryWhy}` : ""}`;
    tally[key] = (tally[key] ?? 0) + 1;
  }
  return { cases: new Set(held.map((r) => r.case)).size, readings: held.length, errors: held.filter((r) => r.error).length, costUsd: Number(held.reduce((a, r) => a + r.costUsd, 0).toFixed(4)), flags: Object.fromEntries(Object.entries(tally).sort()) };
}
