import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { linesWith } from "../generate/adapter.js";
import { driftOfPlan } from "../generate/drift.js";
import { Implementer } from "../generate/implement.js";
import { waitingOf } from "../generate/plan.js";
import { closureOf } from "../generate/view.js";
import { readLock } from "../generate/write.js";
import { Paths, writeYaml } from "../store.js";
import { asArray, canonicalJson, hashOf, type Obj } from "../util.js";
import { oracleProblems } from "../interpreter/oracle.js";
import { Workspace, type IrFile } from "../workspace.js";
import { loadApprovals } from "./approvals.js";
import { codeHashOf } from "./g3.js";
import { handProblems } from "../hand/record.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";

function diagnostic(file: string, ruleId: string, message: string, severity: Diagnostic["severity"] = "error"): Diagnostic {
  const at = { line: 0, character: 0 };
  return { file, range: { start: at, end: at }, severity, ruleId, message };
}

/** A value without what two platforms spell differently for the same thing: a null and nothing. Numbers are already one kind in JSON. */
function plain(value: unknown): unknown {
  if (Array.isArray(value)) return value.map((v) => plain(v) ?? null);
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value as Obj)
        .map(([k, v]) => [k, plain(v)] as const)
        .filter(([, v]) => v !== null && v !== undefined),
    );
  }
  return value;
}

/** What the tests of a target printed that they observed, by suite, scenario and step. */
export function observationsOf(output: string): Map<string, unknown> {
  const out = new Map<string, unknown>();
  for (const line of linesWith(output, "SHERPA-OBSERVED ")) {
    try {
      const seen = JSON.parse(line) as Obj;
      out.set(`${seen["suite"]} ${seen["scenario"]} ${seen["step"]}`, plain(seen["observed"]));
    } catch {
      // A line cut by the tool that ran the tests is no observation; the count below notices what is missing.
    }
  }
  return out;
}

/** Where two observations differ, as paths into them. */
export function differences(a: unknown, b: unknown, path = ""): string[] {
  if (canonicalJson(a) === canonicalJson(b)) return [];
  const both = (x: unknown): x is Obj => x !== null && typeof x === "object" && !Array.isArray(x);
  if (both(a) && both(b)) return [...new Set([...Object.keys(a), ...Object.keys(b)])].sort().flatMap((key) => differences(a[key], b[key], path ? `${path}.${key}` : key));
  return [path || "(all)"];
}

/**
 * G4, the gate of an app: the generated trees are what the engine writes from the frozen inputs (drift), every
 * module of every target builds and passes its tests, the end-to-end tests through the composition root included
 * (integrated), the targets observe the same thing at every step of every scenario unless a variance says
 * otherwise (parity), and the code of every IR below passed its own gate (pipeline).
 */
export async function runG4(ctx: GateContext, irId: string): Promise<GateResult> {
  const ws = Workspace.load(ctx.root);
  const file = ws.file(irId);
  const refuse = (why: string): GateResult => gateOf("G4", irId, "", [{ layer: 1, name: "drift", status: "fail", diagnostics: [diagnostic(file?.path ?? ".sherpa/ir", "g4/composition", why)], findings: [] }]);
  if (!file) return refuse(`there is no IR ${irId}`);
  if (file.kind !== "composition") return refuse(`G4 runs on a composition IR, and ${irId} is a ${file.kind}`);
  if (file.data["status"] !== "frozen") return refuse(`${irId} is not frozen; an app is integrated from frozen IR files only`);
  const waits = waitingOf(ws, file);
  if (waits) return refuse(`${irId} cannot be integrated yet: ${waits}`);
  const targets = asArray<string>(file.data["app"]?.["targets"]);
  const below = closureOf(ws, file);
  const implementers = new Map(targets.map((t) => [t, new Implementer(ctx, t, ctx.exec)]));
  const status: Record<string, Obj> = Object.fromEntries(targets.map((t) => [t, {}]));
  const artifactHash = hashOf({ ir: file.data["frozen"]?.["hash"], code: targets.map((t) => [t, readLock(ws, implementers.get(t)!.plan).files]) });
  const layers: LayerResult[] = [];
  const done = (packet?: Obj): GateResult => gateOf("G4", irId, artifactHash, layers, packet);

  // Layer 1: nothing in the generated trees differs from what the engine writes for the frozen inputs.
  const drift: Diagnostic[] = [];
  for (const [target, implementer] of implementers) {
    const entries = driftOfPlan(ws, implementer.plan);
    status[target]!["drift"] = entries.length;
    const waiting = new Set(["stale", "stub", "revalidate", "needs-revalidation", "in-change"]);
    for (const e of entries) drift.push(diagnostic(e.path, waiting.has(e.state) ? `g4/${e.state}` : "g4/drift", waiting.has(e.state) ? e.message : `${e.message}${e.restorable ? "; sherpa drift --restore puts the engine's file back" : ""}`));
    // Code people write: no escalation open, every record signed (0090). The cap waits for a person at layer 4.
    for (const p of handProblems(ws.root, target, ws.config).filter((p) => !p.waits)) drift.push(diagnostic(`${implementer.plan.root}/${p.path}`, p.rule, p.message));
  }
  // The stored oracles of the app and of every IR below it are what the engine computes, under its own oracle version.
  for (const ir of [file, ...below]) for (const p of oracleProblems(ws, ir)) drift.push(diagnostic(p.file, p.rule, p.message));
  layers.push({ layer: 1, name: "drift", status: drift.length > 0 ? "fail" : "pass", diagnostics: drift, findings: [] });
  if (drift.length > 0) return done({ targets: status, complete: false });

  // Layer 2: every module builds and passes its tests on every target; each scenario of each feature runs through the composition root.
  const integrated: Diagnostic[] = [];
  const observed = new Map<string, Map<string, unknown>>();
  const features = asArray<Obj>(file.data["features"]).map((f) => ws.providerOf(file, asArray<Obj>(file.data["requires"]).find((r) => r["as"] === f["feature"]) ?? {})).filter((f): f is IrFile => f !== undefined);
  for (const [target, implementer] of implementers) {
    implementer.lock = readLock(ws, implementer.plan);
    const seen = new Map<string, unknown>();
    let tests = 0;
    let ok = true;
    for (const ir of implementer.plan.files.filter((f) => f.id === irId || below.some((b) => b.id === f.id))) {
      const check = await implementer.check(ir.id);
      tests += check.tests.filter((t) => t.passed).length;
      if (!check.ok) {
        ok = false;
        for (const p of check.problems) integrated.push(diagnostic(p.file ? `${implementer.plan.root}/${p.file}` : implementer.plan.root, `g4/${check.stage}`, `${ir.id} on ${target}: ${p.message}`));
        continue;
      }
      for (const [key, value] of observationsOf(check.output ?? "")) seen.set(key, value);
      if (ir.id !== irId) continue;
      const passed = new Set(check.tests.filter((t) => t.passed).map((t) => t.name));
      for (const feature of features) {
        for (const scenario of asArray<Obj>(feature.data["scenarios"])) {
          if (!passed.has(`test_${scenario["id"]}`)) integrated.push(diagnostic(implementer.plan.root, "g4/end-to-end", `the scenario ${scenario["id"]} of ${feature.id} did not run through the composition root on ${target}`));
        }
      }
    }
    if (!implementer.plan.files.some((f) => f.id === irId)) {
      ok = false;
      integrated.push(diagnostic(file.path, "g4/root", `the pack ${target} generates nothing from a composition IR, so there is no app to integrate`));
    }
    observed.set(target, seen);
    Object.assign(status[target]!, { build: ok ? "pass" : "fail", tests, observations: seen.size });
  }
  layers.push({ layer: 2, name: "integrated", status: integrated.length > 0 ? "fail" : "pass", diagnostics: integrated, findings: [] });
  if (integrated.length > 0) return done({ targets: status, complete: false });

  // Layer 3: the targets observed the same at every step. A difference is allowed only where a variance declares it.
  const parity: Diagnostic[] = [];
  const variances = [file, ...below].flatMap((f) => asArray<Obj>(f.data["variances"]).map((v): Obj => ({ ...v, ir: f.id, name: String(v["element"]).split(".").at(-1)! })));
  const used = new Set<string>();
  const [base, ...others] = targets;
  let compared = 0;
  const declared: Obj[] = [];
  for (const other of base ? others : []) {
    const [a, b] = [observed.get(base!)!, observed.get(other)!];
    for (const key of [...new Set([...a.keys(), ...b.keys()])].sort()) {
      const [suite, scenario, step] = key.split(" ");
      const where = `${suite}, scenario ${scenario}, step ${step}`;
      if (!a.has(key) || !b.has(key)) {
        parity.push(diagnostic(file.path, "g4/parity", `${where}: ${a.has(key) ? other : base} observed nothing where ${a.has(key) ? base : other} did`));
        continue;
      }
      compared++;
      for (const path of differences(a.get(key), b.get(key))) {
        const names = new Set([scenario!, ...path.split("."), String((a.get(key) as Obj)["screen"]), String((b.get(key) as Obj)["screen"])]);
        const variance = variances.find((v) => names.has(v["name"]) && v["targets"]?.[base!] !== undefined && v["targets"]?.[other] !== undefined);
        const get = (value: unknown): string => canonicalJson(path.split(".").reduce<unknown>((at, k) => (at as Obj | undefined)?.[k], value) ?? null);
        if (variance) {
          used.add(variance["id"]);
          declared.push({ variance: variance["id"], at: where, path });
        } else parity.push(diagnostic(file.path, "g4/parity", `${where}: ${path} is ${get(a.get(key))} on ${base} and ${get(b.get(key))} on ${other}, and no variance declares the difference`));
      }
    }
  }
  if (compared === 0 && targets.length > 1) parity.push(diagnostic(file.path, "g4/parity", "the tests of the targets printed nothing to compare; the scenario tests of a pack print one SHERPA-OBSERVED line per step"));
  for (const v of variances) if (!used.has(v["id"]) && targets.length > 1) parity.push(diagnostic(file.path, "g4/variance-unused", `the variance ${v["id"]} of ${v["ir"]} declares a difference on ${v["element"]} that no scenario shows`, "warning"));
  const report = { ir: irId, version: file.version, targets, compared, declared, differences: parity.filter((d) => d.severity === "error").map((d) => d.message) };
  const reportPath = join(new Paths(ctx.root).dir, "reports", `parity-${irId}.yaml`);
  writeYaml(reportPath, JSON.parse(JSON.stringify(report)), "What the targets observed against each other, step by step. Written by the engine at G4.");
  const failed = parity.some((d) => d.severity === "error");
  layers.push({ layer: 3, name: "parity", status: failed ? "fail" : "pass", diagnostics: parity, findings: [] });
  const parityPacket = { compared, declared: declared.length, report: ws.rel(reportPath) };
  if (failed) return done({ targets: status, parity: parityPacket, complete: false });

  // Layer 4: the code of every IR below passed its own gate, a person's review included.
  const approvals = loadApprovals(ctx.root);
  const open: string[] = [];
  for (const [target, implementer] of implementers) {
    const lock = readLock(ws, implementer.plan);
    const mine = { approved: [] as string[], open: [] as string[] };
    for (const ir of implementer.plan.files.filter((f) => f.id === irId || below.some((b) => b.id === f.id))) {
      const artifact = `${ir.id}@${target}`;
      const units = [...implementer.plan.units.filter((u) => !u.ir), ...implementer.unitsOf(ir.id)];
      const hash = codeHashOf(ctx.root, units, lock, ir, target, implementer.plan.pack);
      (approvals.some((a) => a.gate === "G3" && a.artifact === artifact && a.artifactHash === hash) ? mine.approved : mine.open).push(artifact);
    }
    status[target]!["g3"] = mine;
    open.push(...mine.open);
  }
  // Over the cap of units of code people keep, an owner decides (0090).
  const capped = targets.flatMap((target) => handProblems(ws.root, target, ws.config).filter((p) => p.waits).map((p) => diagnostic(file.path, p.rule, p.message, "warning")));
  const pending = open.length > 0 || capped.length > 0;
  const notes = [...(open.length > 0 ? [`the code of ${open.join(", ")} has no approval at G3 for what is on disk; a person gives it with "sherpa approve G3"`] : []), ...capped.map((d) => d.message)];
  layers.push({
    layer: 4,
    name: "pipeline",
    status: pending ? "needs-human" : "pass",
    diagnostics: capped,
    findings: [],
    ...(notes.length > 0 ? { note: notes.join("; ") } : {}),
  });
  return done({ targets: status, parity: parityPacket, complete: !pending });
}
