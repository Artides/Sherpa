import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { linesWith } from "../generate/adapter.js";
import { driftOfPlan } from "../generate/drift.js";
import { Implementer } from "../generate/implement.js";
import { hostOnlyOf, waitingOf, type Plan } from "../generate/plan.js";
import { closureOf, moduleOf, namesOf } from "../generate/view.js";
import { read, readLock } from "../generate/write.js";
import { Paths, writeYaml } from "../store.js";
import { asArray, canonicalJson, hashOf, type Obj } from "../util.js";
import { oracleProblems } from "../interpreter/oracle.js";
import { Workspace, type IrFile, type Pack } from "../workspace.js";
import { appFacts, deliveryChoiceProblems, deliveryOf, moduleDir, type AppFacts } from "../app.js";
import { exposedFiles, libraryName, surfaceProblems } from "../library.js";
import { checkObservation } from "../interpreter/samples.js";
import { approvalLookup } from "./approvals.js";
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
  // How each target delivers the composition: the config agrees with the brief approved at G1, and the pack offers the form (M17).
  for (const d of deliveryChoiceProblems(ws).filter((d) => d.file === file.path || d.ruleId === "delivery/mismatch")) drift.push(d);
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
  // The approvals G3 itself counts (S0-09): a record that does not hold is not a review.
  const approved = approvalLookup(ctx.root);
  const open: string[] = [];
  for (const [target, implementer] of implementers) {
    const lock = readLock(ws, implementer.plan);
    const mine = { approved: [] as string[], open: [] as string[] };
    for (const ir of implementer.plan.files.filter((f) => f.id === irId || below.some((b) => b.id === f.id))) {
      const artifact = `${ir.id}@${target}`;
      const units = [...implementer.plan.units.filter((u) => !u.ir && (!u.gates || u.gates.includes(ir.kind))), ...implementer.unitsOf(ir.id)];
      const hash = codeHashOf(ctx.root, units, lock, ir, target, implementer.plan.pack);
      (approved("G3", artifact, hash).approval ? mine.approved : mine.open).push(artifact);
    }
    status[target]!["g3"] = mine;
    open.push(...mine.open);
  }
  // Over the cap of units of code people keep, a person decides (0090).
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
  if (pending) return done({ targets: status, parity: parityPacket, complete: false });

  // Layer 5, for a target that delivers the composition (M16, 0146; M17): reproducible, with the pinned tools and nothing else.
  // An app is checked by its unsigned release build (project); a library by a consumer app that uses its packaged form (consumer).
  const delivering = targets.filter((t) => deliveryOf(ws, file, t) !== undefined);
  if (delivering.length === 0) return done({ targets: status, parity: parityPacket, complete: true });
  const project: Diagnostic[] = [];
  const delivered: Obj = {};
  const checks = new Set<string>();
  for (const target of delivering) {
    const implementer = implementers.get(target)!;
    const form = deliveryOf(ws, file, target)!;
    const facts = appFacts(ws, file, target);
    const deliver = (implementer.plan.pack.manifest["deliver"] ?? {}) as Obj;
    checks.add((((deliver[form] as Obj | undefined)?.["check"] as string | undefined) ?? (form === "app" ? "project" : "consumer")));
    implementer.adapter.form = form;
    implementer.adapter.env = "release";
    // What only the test host may name (0109): never in the sources of what ships, generated or owned, for any form, a library
    // included, nor in its release product.
    const hostOnly = hostOnlyOf(implementer.plan.pack);
    for (const p of hostOnlySourceProblems(ws, implementer.plan, facts, hostOnly)) project.push(diagnostic(p.file, "project/private-api", `${target}: ${p.message}`));
    if (form === "library") {
      // The library's stage and declared commands do not read {hostOnly}; its sources were checked above.
      const names: Record<string, string> = { ...namesOf(irId), module: moduleOf(irId), Product: facts.Product, Library: libraryName(ws, file, target) };
      const result = await consumerCheck(ws, implementer, file, target, facts, names);
      project.push(...result.diagnostics);
      delivered[target] = result.packet;
      continue;
    }
    const names: Record<string, string> = { ...namesOf(irId), module: moduleOf(irId), Product: facts.Product, hostOnly: hostOnly.join(",") };
    const built = await implementer.adapter.run("release", names);
    if (built.code !== 0) {
      project.push(diagnostic(implementer.plan.root, "project/release", `${target}: the unsigned release build fails: ${built.output.trim().slice(-1200) || `exit ${built.code}`}`));
      delivered[target] = { release: "fail" };
      continue;
    }
    const read = await implementer.adapter.run("declared", names);
    const compared = declaredProblems(implementer.plan.pack, facts, read.output);
    for (const p of compared.problems) project.push(diagnostic(implementer.plan.root, p.rule, `${target}: ${p.message}`, p.severity));
    if (read.code !== 0 && compared.seen === 0) project.push(diagnostic(implementer.plan.root, "project/declared", `${target}: the product's declarations could not be read: ${read.output.trim().slice(-600) || `exit ${read.code}`}`));
    delivered[target] = { release: "pass", declared: compared.seen, expected: compared.expected, ...(facts.placeholderIcon ? { icon: "placeholder" } : {}) };
  }
  // One name per form: project for an app, consumer for a library; a composition delivered both ways names both.
  const check = [...checks].join("+");
  const projectFailed = project.some((d) => d.severity === "error");
  layers.push({ layer: 5, name: check, status: projectFailed ? "fail" : "pass", diagnostics: project, findings: [] });
  return done({ targets: status, parity: parityPacket, [check]: delivered, complete: !projectFailed });
}

/**
 * G4's layer 5 for a library (M17, study §3.2): the library's surface still holds; its packaged form is staged where an outsider
 * finds it; a generated consumer app that uses only the surface builds against it (library/consumer-build); what the consumer's
 * product declares is what the app facts derive (library/undeclared, library/extra); and the consumer's own implementation of
 * the port it overrides passes the port's contract (library/override).
 */
async function consumerCheck(ws: Workspace, implementer: Implementer, file: IrFile, target: string, facts: AppFacts, names: Record<string, string>): Promise<{ diagnostics: Diagnostic[]; packet: Obj }> {
  const out: Diagnostic[] = [];
  const root = implementer.plan.root;
  const surface = surfaceProblems(ws, file, target, exposedFiles(ws, file, target, implementer.plan.units, root));
  for (const p of surface) out.push(diagnostic(p.file, p.rule, `${target}: ${p.message}`));
  const staged = await implementer.adapter.run("stage", names);
  if (staged.code !== 0) {
    out.push(diagnostic(root, "library/stage", `${target}: the library could not be put in its packaged form: ${staged.output.trim().slice(-1200) || `exit ${staged.code}`}`));
    return { diagnostics: out, packet: { stage: "fail" } };
  }
  const built = await implementer.adapter.run("buildConsumer", names);
  if (built.code !== 0) {
    out.push(diagnostic(root, "library/consumer-build", `${target}: the consumer app does not build against the packaged library alone: ${built.output.trim().slice(-1200) || `exit ${built.code}`}`));
    return { diagnostics: out, packet: { stage: "pass", consumer: "fail" } };
  }
  const read = await implementer.adapter.run("declared", names);
  const compared = declaredProblems(implementer.plan.pack, facts, read.output, "library");
  for (const p of compared.problems) out.push(diagnostic(root, p.rule, `${target}: ${p.message}`, p.severity));
  if (read.code !== 0 && compared.seen === 0) out.push(diagnostic(root, "library/declared", `${target}: the consumer's declarations could not be read: ${read.output.trim().slice(-600) || `exit ${read.code}`}`));
  // The port the consumer overrides: its own implementation, run through the contract the library ships as a test kit.
  const port = facts.ports.find((p) => p.module) ?? facts.ports[0];
  let override: Obj = { port: port?.ir ?? null };
  if (port) {
    const ran = await implementer.adapter.run("override", { ...names, port: port.Port, portModule: port.Module });
    const portFile = ws.file(port.ir)!;
    const seen = linesWith(ran.output, "SHERPA-CONTRACT ").flatMap((line) => {
      try {
        return [JSON.parse(line) as Obj];
      } catch {
        return [];
      }
    });
    const cases = asArray<Obj>((JSON.parse(readFileSync(join(new Paths(ws.root).tests(portFile.id, portFile.version), "vectors.json"), "utf8")) as Obj)["cases"]);
    let checked = 0;
    if (seen.length === 0) out.push(diagnostic(root, "library/override", `${target}: the contract of ${port.ir} did not run on the consumer's own implementation: ${ran.output.trim().slice(-600) || `exit ${ran.code}`}`));
    else {
      for (const item of cases) {
        for (const [index, call] of asArray<Obj>(item["calls"]).entries()) {
          const observation = seen.find((o) => o["case"] === item["id"] && o["call"] === index);
          const problem = !observation ? "the consumer's implementation gave no observation" : checkObservation(ws, portFile, observation);
          if (problem) out.push(diagnostic(root, "library/override", `${target}: the consumer's ${port.Port} breaks the contract the library ships, case ${item["id"]}, call ${index} (${call["operation"]}): ${problem}`));
          else checked++;
        }
      }
    }
    override = { port: port.ir, calls: checked };
  }
  return { diagnostics: out, packet: { stage: "pass", consumer: "pass", declared: compared.seen, expected: compared.expected, surface: surface.length === 0 ? "pass" : "fail", override } };
}

/**
 * Where the app's sources name what only the test host may (0109): every unit of the plan that is not hosted, and the
 * sources of the modules people own that the app links. The test host is the one place a private API is allowed.
 */
export function hostOnlySourceProblems(ws: Workspace, plan: Plan, facts: AppFacts, hostOnly: readonly string[]): { file: string; message: string }[] {
  if (hostOnly.length === 0) return [];
  const problems: { file: string; message: string }[] = [];
  const look = (file: string, text: string): void => {
    for (const name of hostOnly) if (text.includes(name)) problems.push({ file, message: `${file} names ${name}, which only the test host of the view tests may name; it must never reach the app target or its release product` });
  };
  for (const unit of plan.units.filter((u) => !u.hosted && u.bytes === undefined)) look(`${plan.root}/${unit.path}`, read(ws, plan, unit) ?? "");
  const walk = (dir: string): string[] => readdirSync(dir).flatMap((name) => (name.startsWith(".") || name === "build" ? [] : statSync(join(dir, name)).isDirectory() ? walk(join(dir, name)) : [join(dir, name)]));
  for (const port of facts.ports.filter((p) => p.module)) {
    const dir = moduleDir(ws, port.module!);
    if (!existsSync(dir)) continue;
    for (const path of walk(dir).filter((f) => /\.(swift|kt|java|m|mm|c|h)$/.test(f))) look(ws.rel(path), readFileSync(path, "utf8"));
  }
  return problems;
}

/**
 * What a built product declares against what the IR derives (M16, 0146): the pack's `declared` command prints one fact per line,
 * `SHERPA-DECLARED {"kind": …, "value": …}`, and the engine compares, as with SHERPA-OBSERVED. A derived value the product lacks
 * is project/undeclared; a value of a compared kind nobody explains is project/extra, unless the pack lists it as `implicit`
 * (what the build tools add). A placeholder icon is a warning here and refused at G5.
 */
export function declaredProblems(pack: Pack, facts: AppFacts, output: string, form: "app" | "library" = "app"): { problems: { rule: string; message: string; severity: Diagnostic["severity"] }[]; seen: number; expected: number } {
  const deliver = (pack.manifest["deliver"] ?? {}) as Obj;
  // The same comparison for a library's consumer app (M17), under the library's rule names; an app's icon is no library's concern.
  const rule = (name: string): string => (form === "library" ? `library/${name}` : `project/${name}`);
  const marker = (((pack.manifest["read"] as Obj | undefined)?.["declared"] as string | undefined) ?? "SHERPA-DECLARED") + " ";
  const seen = new Map<string, Set<string>>();
  let count = 0;
  for (const line of linesWith(output, marker)) {
    try {
      const fact = JSON.parse(line) as Obj;
      const kind = String(fact["kind"]);
      (seen.get(kind) ?? seen.set(kind, new Set()).get(kind)!).add(String(fact["value"]));
      count++;
    } catch {
      // A line cut by the tool is no fact; what is missing is reported below.
    }
  }
  const compared = new Set<string>();
  for (const table of ["capabilities", "data"]) for (const entry of Object.values((deliver[table] ?? {}) as Record<string, Obj>)) for (const kind of Object.keys((entry["declares"] ?? {}) as Obj)) compared.add(kind);
  const implicit = asArray<string>((deliver[form] as Obj | undefined)?.["implicit"]).map((p) => new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replaceAll("*", ".*")}$`));
  const isImplicit = (kind: string, value: string): boolean => implicit.some((r) => r.test(value) || r.test(`${kind}:${value}`));
  const problems: { rule: string; message: string; severity: Diagnostic["severity"] }[] = [];
  let expected = 0;
  for (const [kind, values] of Object.entries(facts.declares)) {
    for (const value of values) {
      expected++;
      if (!seen.get(kind)?.has(value)) problems.push({ rule: rule("undeclared"), message: `the IR derives the ${kind} ${value} (${facts.capabilities.filter((c) => asArray<string>(c.declares[kind]).includes(value)).map((c) => c.capability).join(", ") || "a data use"}), and the built ${form === "library" ? "consumer app" : "product"} does not declare it${form === "library" ? ": the library's INTEGRATION.md says the consuming app declares it" : ""}`, severity: "error" });
    }
  }
  for (const kind of compared) {
    for (const value of seen.get(kind) ?? []) {
      if (facts.declares[kind]?.includes(value) || isImplicit(kind, value)) continue;
      problems.push({ rule: rule("extra"), message: `the built ${form === "library" ? "consumer app" : "product"} declares the ${kind} ${value}, which no capability of the IR explains and the pack does not list as implicit${form === "library" ? ": the library brings it" : ""}`, severity: "error" });
    }
  }
  const categories = new Set(facts.data.filter((d) => d.leaves && d.category).map((d) => d.category!));
  // A product that holds what only the test host may name (0109), for every form: one rule, as for the sources (project/private-api).
  for (const value of seen.get("private-api") ?? []) problems.push({ rule: "project/private-api", message: `the release ${form === "library" ? "consumer app" : "product"} contains ${value}, which only the test host of the view tests may hold`, severity: "error" });
  for (const category of categories) if (seen.has("privacy") && !seen.get("privacy")!.has(category)) problems.push({ rule: rule("undeclared"), message: `the privacy declarations of the product lack ${category}, which the IR's data uses derive`, severity: "error" });
  if (form === "library") return { problems, seen: count, expected };
  if (seen.get("name") && !seen.get("name")!.has(facts.name)) problems.push({ rule: "project/name", message: `the product is named ${[...seen.get("name")!].join(", ")}, and the composition names the app ${facts.name}`, severity: "error" });
  if (facts.placeholderIcon || seen.get("icon")?.has("placeholder")) problems.push({ rule: "project/icon", message: "the app has a placeholder icon: bind app.icon to a png asset before G5, which refuses it", severity: "warning" });
  return { problems, seen: count, expected };
}
