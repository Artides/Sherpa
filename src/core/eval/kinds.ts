import { existsSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { checkWorkspace } from "../ir/checks.js";
import { Implementer } from "../generate/implement.js";
import { contentHash, readLock, writeLock } from "../generate/write.js";
import type { GateContext } from "../gates/gate.js";
import { settle } from "../gates/findings.js";
import { verifySkills } from "../gates/g3.js";
import { runScenarios } from "../interpreter/run.js";
import { writeIr } from "../spec/writer.js";
import { asArray, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";

/** What a case of these kinds found, scored by its labels as the verifier's and the probe's are. */
export type Found = { id: string; severity: string; element: string; message: string };

/**
 * The kinds of G0 case for the roles G2's verifier and probe cases do not measure (0077), run on a working copy:
 * - `skill`, the G3 verifier: one generated file (`<ir>@<target>:<path>`) against the pack's checklist and the team's rules;
 * - `write`, the IR writer: the files of a brief written again, each found `loads:<ir>` when it loads clean, and each golden
 *   scenario `golden:<id>` that runs on the written feature;
 * - `repair`, the escalation implementer: one IR's code, checked as it is (with a seeded break the lock accepts), repaired by
 *   that role alone; `passed:<ir>` when the check passes after, `wrote:<unit>` for each unit it wrote.
 */
export async function inspectKind(ctx: GateContext, artifact: string, kind: "skill" | "write" | "repair"): Promise<Found[]> {
  if (kind === "write") return written(ctx, artifact);
  const [subject, path] = artifact.split(":");
  const [ir, target] = (subject ?? "").split("@");
  if (!ir || !target) throw new Error(`a ${kind} case names <ir>@<target>[:<path>]; got ${artifact}`);
  const implementer = new Implementer(ctx, target, ctx.exec);
  const units = implementer.unitsOf(ir).filter((u) => u.writer === "model" && (!path || u.path === path));
  if (units.length === 0) throw new Error(`${artifact} names no unit a model writes`);
  if (kind === "skill") return settle(await verifySkills(ctx, implementer, ir, units)).kept.map((f) => ({ id: f.id, severity: f.severity, element: f.element, message: f.message }));

  // The seeded break is in the tree; the lock accepts it, as it would bytes a model wrote, so the role starts from a failing check.
  const lock = readLock(implementer.ws, implementer.plan);
  for (const unit of units) {
    const entry = lock.files[unit.path];
    const file = join(ctx.root, implementer.plan.root, unit.path);
    if (entry && existsSync(file)) entry.content = contentHash(lock, implementer.plan, readFileSync(file, "utf8"));
  }
  writeLock(implementer.ws, implementer.plan, lock);
  implementer.lock = lock;
  const limits = (implementer.ws.config?.["limits"] ?? {}) as Obj;
  const { first, last, outcome } = await implementer.checkAndRepair(ir, "escalationImplementer", (limits["escalationAttempts"] as number | undefined) ?? 2);
  return [
    ...(first.ok ? [{ id: `unbroken:${ir}`, severity: "advisory", element: ir, message: "the seeded break did not fail the check" }] : []),
    ...(last.ok ? [{ id: `passed:${ir}`, severity: "advisory", element: ir, message: "the check passes after the repair" }] : []),
    ...outcome.units.filter((u) => u.how === "repair").map((u) => ({ id: `wrote:${u.unit}`, severity: "advisory", element: u.unit, message: `the repair wrote ${u.path}` })),
  ];
}

/** The writer's case: the IR files of a brief are taken away and written again from the approved brief, one kind at a time (0056). */
async function written(ctx: GateContext, briefId: string): Promise<Found[]> {
  const before = Workspace.load(ctx.root);
  const golden = asArray<Obj>(before.files.find((f) => f.kind === "feature")?.data["scenarios"]);
  const dir = join(ctx.root, ".sherpa", "ir");
  for (const name of existsSync(dir) ? readdirSync(dir) : []) rmSync(join(dir, name), { recursive: true, force: true });
  const attempts = (((before.config?.["limits"] ?? {}) as Obj)["writerAttempts"] as number | undefined) ?? 3;
  if (!ctx.runner) throw new Error("the writer's case needs a model");
  await writeIr(ctx.runner, ctx.root, briefId, attempts, { now: ctx.now() });
  const ws = Workspace.load(ctx.root);
  // The scenarios are the scenario writer's (0055): a feature without them is what the writer is asked for.
  const errors = checkWorkspace(ws).filter((d) => d.severity === "error" && !d.ruleId.startsWith("scenario/"));
  const out: Found[] = ws.files.filter((f) => !errors.some((d) => d.file === f.path)).map((f) => ({ id: `loads:${f.id}`, severity: "advisory", element: f.id, message: `${f.path} loads and passes the deterministic checks` }));
  const feature = ws.files.find((f) => f.kind === "feature");
  if (feature && golden.length > 0) {
    let results: { id: string; ok: boolean }[] = [];
    try {
      results = runScenarios(ws, { ...feature, data: { ...feature.data, scenarios: golden } });
    } catch {
      results = [];
    }
    for (const r of results.filter((x) => x.ok)) out.push({ id: `golden:${r.id}`, severity: "advisory", element: r.id, message: `the golden scenario ${r.id} runs on the written feature` });
  }
  return out;
}
