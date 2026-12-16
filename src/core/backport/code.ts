import { cpSync, rmSync, writeFileSync } from "node:fs";
import { tempFolder } from "../random.js";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Exec } from "../generate/adapter.js";
import { linesWith } from "../generate/adapter.js";
import { Implementer, type CheckResult } from "../generate/implement.js";
import { planTarget } from "../generate/plan.js";
import { fileOf } from "../generate/write.js";
import { computeOracles } from "../interpreter/oracle.js";
import type { StepRecord } from "../interpreter/run.js";
import { apply } from "../ir/operations.js";
import { Paths, writeText } from "../store.js";
import { asArray, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { clockNow } from "../clock.js";

/**
 * The checks of a backport on the code a person edited (plan 4.3): in a copy of the project the IR is staged as the tests
 * would see it frozen (its vectors and walks computed by the engine, never stored in the project), the target's template and
 * data units are written again, the model units keep the bytes on disk, and the pack builds and runs the IR's tests. What each
 * step observed is compared with the IR's record of it. Nothing in the project changes.
 */

export interface StepObservation {
  scenario: string;
  step: number;
  expected: Obj;
  /** What the code printed for the step; absent when it printed nothing. */
  observed?: Obj;
  /** The record before this step and this step's action: the cause of a divergence is told from them. */
  before: { screen: string; state: string };
  action: string;
}

export interface CodeRun {
  check: CheckResult;
  /** Every step of every scenario and walk of the IR, with what the code observed. */
  steps: StepObservation[];
  /** The IDs of the scenarios and of the walks. */
  scenarios: string[];
  walks: string[];
  machineMs: number;
}

/** What a scenario test prints of a step, from the record the engine computed: the fields the tests observe. */
export function observable(record: StepRecord): Obj {
  const { stack, screen, state, viewState, derived, visible } = record;
  return plain({ stack, screen, state, viewState, derived, visible, calls: record.calls.map((c) => ({ operation: c.operation, args: c.args })) }) as Obj;
}

function plain(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(plain);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value as Obj).filter(([, v]) => v !== null && v !== undefined).map(([k, v]) => [k, plain(v)]));
}

function actionOf(record: StepRecord): string {
  return record.action.kind === "send" ? record.action.event : record.action.kind;
}

/** Runs the IR's tests on the code of a target as it is on disk, with the IR's records; the IR may be a draft. */
export async function runOnCode(root: string, target: string, irId: string, exec?: Exec, now: () => Date = () => clockNow()): Promise<CodeRun> {
  const started = performance.now();
  const copy = tempFolder(join(tmpdir(), "sherpa-backport-"));
  try {
    cpSync(root, copy, { recursive: true, filter: (from) => !/\/(\.git|\.sherpa\/cache|\.sherpa\/runs|\.swiftpm|\.build|build|\.gradle|DerivedData)$/.test(from) });
    let ws = Workspace.load(copy);
    const file = ws.file(irId);
    if (!file) throw new Error(`there is no IR ${irId}`);
    // The IR as the tests read it: frozen, with the oracles the engine computes now. Only in the copy.
    const oracles = computeOracles(ws, file);
    const dir = new Paths(copy).tests(file.id, file.version);
    for (const [kind, bytes] of Object.entries(oracles)) writeText(join(dir, `${kind}.json`), bytes);
    if (file.data["status"] !== "frozen") writeFileSync(join(copy, file.path), apply(file.source.text, { kind: "set", by: "freeze", set: [{ path: ["status"], value: "frozen" }] })!);
    ws = Workspace.load(copy);
    const plan = planTarget(ws, target);
    if (!plan.files.some((f) => f.id === irId)) throw new Error(`${irId} is not generated for ${target}`);
    // What programs write, written again for this IR; the model units are the person's bytes.
    for (const unit of plan.units.filter((u) => u.writer !== "model" && (!u.ir || u.ir === irId))) writeText(fileOf(ws, plan, unit), unit.content);
    const implementer = new Implementer({ root: copy, now }, target, exec);
    const check = await implementer.behaviorCheck(irId);
    const seen = new Map<string, Obj>();
    for (const line of linesWith(check.output ?? "", "SHERPA-OBSERVED ")) {
      try {
        const o = JSON.parse(line) as Obj;
        seen.set(`${o["scenario"]}#${o["step"]}`, plain(o["observed"]) as Obj);
      } catch {
        // A line the tool cut is no observation: the step counts as unobserved.
      }
    }
    const vectors = JSON.parse(oracles.vectors!) as Obj;
    const walks = oracles.walks ? asArray<Obj>((JSON.parse(oracles.walks) as Obj)["walks"]) : [];
    const runs = [...asArray<Obj>(vectors["scenarios"]).map((s) => ({ id: s["id"] as string, records: asArray<StepRecord>(s["records"]) })), ...walks.map((w) => ({ id: w["id"] as string, records: asArray<StepRecord>(w["records"]) }))];
    const steps: StepObservation[] = [];
    for (const run of runs) {
      run.records.forEach((record, i) => {
        const prior = run.records[i - 1];
        const observed = seen.get(`${run.id}#${record.step}`);
        steps.push({ scenario: run.id, step: record.step, expected: observable(record), ...(observed ? { observed } : {}), before: { screen: prior?.screen ?? "", state: prior?.state ?? "" }, action: actionOf(record) });
      });
    }
    const { output: _output, ...kept } = check;
    return { check: kept, steps, scenarios: asArray<Obj>(vectors["scenarios"]).map((s) => s["id"] as string), walks: walks.map((w) => w["id"] as string), machineMs: Math.round(performance.now() - started) };
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

