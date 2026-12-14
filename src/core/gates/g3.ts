import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { linesWith, problemsOf, type Problem } from "../generate/adapter.js";
import { Implementer } from "../generate/implement.js";
import { sliceText, viewHostOf, viewTestsHosted, walksFileOf, walksOf, type Unit } from "../generate/plan.js";
import { oracleProblems } from "../interpreter/oracle.js";
import { skillItems } from "../generate/static.js";
import { moduleOf } from "../generate/view.js";
import { read, stateOf, readLock, type Lock } from "../generate/write.js";
import type { IrFile, Pack, Workspace } from "../workspace.js";
import { appFacts, deliveryOf, portReasons } from "../app.js";
import { exposedFiles, libraryName, surfaceProblems } from "../library.js";
import { hookBodies, hookProblems, hooksHash, observationDifferences, observationsOf } from "./hooks.js";
import { viewObservationProblems, type ViewVectors } from "../interpreter/views.js";
import { defaultAnswer } from "../interpreter/defaults.js";
import { namesOf } from "../generate/view.js";
import { checkObservation } from "../interpreter/samples.js";
import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { Paths, writeYaml } from "../store.js";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import { rulesFor } from "../workspace.js";
import { findApproval } from "./approvals.js";
import { handProblems } from "../hand/record.js";
import { advisory, blocking, escalated, mergeFindings, settle, summary, type Finding, type Flag } from "./findings.js";
import { judged } from "./samples.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";
import { riskReview } from "./risk.js";
import { g3Inputs, g3Verdict, writeG3Verdict } from "../policy.js";

const SKILL_SCHEMA = {
  type: "object",
  additionalProperties: false,
  required: ["holds", "quote", "reason"],
  properties: { holds: { type: "boolean" }, quote: { type: "string" }, reason: { type: "string" } },
};

function diagnostic(file: string, ruleId: string, message: string, line = 1): Diagnostic {
  const at = { line: Math.max(0, line - 1), character: 0 };
  return { file, range: { start: at, end: at }, severity: "error", ruleId, message };
}

function fromProblems(root: string, stage: string, problems: readonly Problem[]): Diagnostic[] {
  return problems.map((p) => diagnostic(p.file ? (p.file.startsWith("/") ? p.file : `${root}/${p.file}`) : root, `g3/${stage}`, p.message, p.line));
}

/** The hash of a folder people own: what the approval of a port's implementation is bound to. */
function folderHash(dir: string): string {
  const entries: [string, string][] = [];
  const walk = (at: string, rel: string): void => {
    for (const name of readdirSync(at).sort()) {
      // Not what people wrote: hidden files and the output of a build.
      if (name.startsWith(".") || name === "build") continue;
      const full = join(at, name);
      if (statSync(full).isDirectory()) walk(full, `${rel}${name}/`);
      else entries.push([`${rel}${name}`, sha256(readFileSync(full))]);
    }
  };
  walk(dir, "");
  return hashOf(entries);
}

/** What an approval at G3 is bound to: the files of the IR as the engine left them and, for a port, the module people own. */
export function codeHashOf(root: string, units: readonly Unit[], lock: Lock, file: IrFile, target: string, pack?: Pack): string {
  const module = file.kind === "port" ? ((file.data["implementations"] as Obj | undefined)?.[target]?.["module"] as string | undefined) : undefined;
  const dir = module ? resolve(root, module) : undefined;
  // The bodies of a feature's neutral hooks are code people own, as a port's module is (M14, 0101).
  const hooks = hooksHash(root, pack, file);
  return hashOf({ files: hashed(units, file).map((u) => [u.path, lock.files[u.path]?.content ?? ""]), ...(dir && existsSync(dir) ? { native: folderHash(dir) } : {}), ...(hooks ? { hooks } : {}) });
}

/**
 * The units an approval at G3 is bound to, of those given: a unit of the project only for the kinds its `gates` name (0145),
 * and never a `release` unit, whose values G5 approves (0142).
 */
export function hashed(units: readonly Unit[], file: IrFile): Unit[] {
  return units.filter((u) => u.data !== "release" && (u.ir || !u.gates || u.gates.includes(file.kind)));
}

/**
 * What G3 reads in code people own, against what the IR declares (M16, 0144). capability/undeclared: a source uses an API the
 * pack ties to a capability the port does not declare, or a hook body uses one at all. privacy/reason: a source uses a
 * required-reason API and no mark of the port gives a reason. port/provider: a port's module on a target that delivers an app
 * exports no factory.
 */
export function deliveryProblems(ws: Workspace, pack: Pack, file: IrFile, target: string, sources: RegExp): { file: string; rule: string; message: string; line: number }[] {
  const deliver = (pack.manifest["deliver"] ?? {}) as Obj;
  const out: { file: string; rule: string; message: string; line: number }[] = [];
  const files: { path: string; text: string }[] = [];
  const module = file.kind === "port" ? ((file.data["implementations"] as Obj | undefined)?.[target]?.["module"] as string | undefined) : undefined;
  if (module) files.push(...sourceFiles(resolve(ws.root, module), sources).map((f) => ({ path: `${module}/${f.path}`, text: f.text })));
  const bodies = hookBodies(ws.root, pack, file);
  for (const body of bodies) files.push(body);
  const declared = new Set(asArray<Obj>(file.data["capabilities"]).map((c) => c["capability"] as string));
  const marks = portReasons(file, target);
  const lineOf = (text: string, at: number): number => text.slice(0, at).split("\n").length;
  for (const source of files) {
    const isBody = bodies.some((b) => b.path === source.path);
    for (const [capability, entry] of Object.entries((deliver["capabilities"] ?? {}) as Record<string, Obj>)) {
      if (!isBody && declared.has(capability)) continue;
      for (const api of asArray<string>(entry["apis"])) {
        const m = new RegExp(api, "m").exec(source.text);
        if (!m) continue;
        out.push({ file: source.path, rule: "capability/undeclared", line: lineOf(source.text, m.index), message: isBody ? `the hook body uses ${m[0].trim()}, which needs ${capability}; a hook refines a view and asks the platform for nothing: a capability belongs to a port` : `the module uses ${m[0].trim()}, which needs ${capability}, and ${file.id} does not declare it: add {capability: ${capability}, purpose: …} to the port's capabilities` });
        break;
      }
    }
    for (const [reason, entry] of Object.entries((deliver["reasons"] ?? {}) as Record<string, Obj>)) {
      if (marks[reason]?.length) continue;
      for (const api of asArray<string>(entry["apis"])) {
        const m = new RegExp(api, "m").exec(source.text);
        if (!m) continue;
        out.push({ file: source.path, rule: "privacy/reason", line: lineOf(source.text, m.index), message: `the code uses ${m[0].trim()}, a required-reason API (${reason}), and no mark of ${file.id} on ${target} gives its reason: add annotations.marks.${target}.reasons.${reason}: [${asArray<string>(entry["codes"]).join(" | ")}]` });
        break;
      }
    }
  }
  const factory = (pack.manifest["read"] as Obj | undefined)?.["factory"] as string | undefined;
  if (module && factory && (deliver["app"] || deliver["library"]) && existsSync(resolve(ws.root, module))) {
    const pattern = new RegExp(factory.replaceAll("{Port}", namesOf(file.id).Port), "m");
    if (!files.some((f) => !bodies.some((b) => b.path === f.path) && pattern.test(f.text))) out.push({ file: module, rule: "port/provider", line: 1, message: `the module exports no factory make${namesOf(file.id).Port}(environment): the generated app makes the module only through it (0144)` });
  }
  return out;
}

/** The source files of a module people wrote, without what a build leaves behind. */
function sourceFiles(dir: string, sources: RegExp, under = ""): { path: string; text: string }[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => !e.name.startsWith(".") && !["build", "DerivedData", "node_modules"].includes(e.name))
    .sort((x, y) => x.name.localeCompare(y.name))
    .flatMap((e) => {
      const path = under ? `${under}/${e.name}` : e.name;
      if (e.isDirectory()) return sourceFiles(join(dir, e.name), sources, path);
      return sources.test(path) ? [{ path, text: readFileSync(join(dir, e.name), "utf8") }] : [];
    });
}

function statusOf(findings: readonly Finding[]): "pass" | "fail" | "needs-human" {
  return blocking(findings).length > 0 ? "fail" : escalated(findings).length > 0 ? "needs-human" : "pass";
}

/**
 * G3, the gate of the code of one IR on one target: deterministic checks (headers and hashes, rules, architecture,
 * origin of public symbols, traceability, linter, build, tests, port contract), the verifier on the pack's
 * checklist, the risk-based review of a high-risk IR and the review of a person.
 */
export async function runG3(ctx: GateContext, irId: string, target: string): Promise<GateResult> {
  const artifact = `${irId}@${target}`;
  const implementer = new Implementer(ctx, target, ctx.exec);
  const { ws, plan } = implementer;
  const file = plan.files.find((f) => f.id === irId);
  if (!file) {
    const known = ws.file(irId);
    const why = !known ? `there is no IR ${irId}` : known.data["status"] !== "frozen" ? `${irId} is not frozen; code is generated from frozen IR files only` : `the pack ${target} generates nothing from a ${known.kind} IR`;
    return gateOf("G3", artifact, "", [{ layer: 1, name: "deterministic", status: "fail", diagnostics: [diagnostic(known?.path ?? ".sherpa/ir", "g3/frozen", why)], findings: [] }]);
  }
  const lock = readLock(ws, plan);
  implementer.lock = lock;
  const units = [...plan.units.filter((u) => !u.ir && (!u.gates || u.gates.includes(file.kind))), ...implementer.unitsOf(irId)];
  const at = (unit: Unit): string => `${plan.root}/${unit.path}`;
  const diagnostics: Diagnostic[] = [];

  // Every file is the one the engine wrote for the frozen inputs: no stub, no stale file, no edit by hand.
  const say: Record<string, string> = {
    missing: "the file is not generated yet; run sherpa generate",
    stub: "the file is still a stub; run sherpa generate",
    stale: "the file was generated from other inputs than the frozen ones; run sherpa generate",
    edited: "the file is not what the engine wrote: generated code is never edited by hand; run sherpa generate to restore it and change the IR instead",
    revalidate: "only how the file is written changed; run sherpa generate to check it again",
    "needs-revalidation": "the file is code a person wrote, and its key changed since it was checked: run sherpa generate to renew its record or escalate it",
    "in-change": "the file is an edit by hand declared as work in progress: adopt it (sherpa hand adopt) or take it back before G3",
  };
  for (const unit of units) {
    const state = stateOf(ws, plan, lock, unit);
    // Code a person wrote, kept by a signed record and checked under this key, stands where the engine's would (0090).
    if (state !== "current" && state !== "person") diagnostics.push(diagnostic(at(unit), `generated/${state}`, say[state]!));
    else if (implementer.reading.sources.test(unit.path) && !(read(ws, plan, unit) ?? "").split("\n").slice(0, 2).includes(unit.header)) diagnostics.push(diagnostic(at(unit), "generated/header", `the file does not carry its header "${unit.header}"`));
  }

  // The records of code people write for this IR: none escalated, each signed.
  for (const p of handProblems(ws.root, target, ws.config, new Set([irId])).filter((p) => p.rule !== "hand/cap")) diagnostics.push(diagnostic(`${plan.root}/${p.path}`, p.rule, p.message));

  // Dependencies come from the allowlist of the pack only.
  const allowed = new Set(asArray<Obj>(plan.pack.manifest["dependencies"]).map((d) => d["name"] as string));
  // A library's consumer app depends on the library, staged: the one more name its units may give (M17).
  if (file.kind === "composition" && deliveryOf(ws, file, target) === "library") {
    const fill = { Library: libraryName(ws, file, target), slug: namesOf(irId).slug };
    const own = asArray<string>((((plan.pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["dependencies"]));
    for (const name of own) allowed.add(name.replace(/\{(\w+)\}/g, (whole, key: string) => (fill as Record<string, string>)[key] ?? whole));
  }
  const { dependency, dependencyFiles } = implementer.reading;
  for (const unit of dependency && dependencyFiles ? units.filter((u) => dependencyFiles.test(u.path)) : []) {
    for (const m of (read(ws, plan, unit) ?? "").matchAll(dependency!)) {
      const name = m.groups?.["name"] ?? "";
      if (!allowed.has(name)) diagnostics.push(diagnostic(at(unit), "deps/allowlist", `the dependency ${name} is not on the allowlist of the pack ${target}`));
    }
  }

  // The stored oracles are what the engine computes from the frozen IR, under its own oracle version.
  for (const p of oracleProblems(ws, file)) diagnostics.push(diagnostic(p.file, p.rule, p.message));

  // Every scenario maps to a test, and so does every walk of the feature.
  const tests = units.find((u) => u.kind === "scenarioTests");
  const scenarios = asArray<Obj>(file.data["scenarios"]).map((s) => s["id"] as string);
  const testText = tests ? (read(ws, plan, tests) ?? "") : "";
  for (const id of scenarios) {
    if (!tests || !new RegExp(`\\btest_${id}\\b`).test(testText)) diagnostics.push(diagnostic(tests ? at(tests) : file.path, "trace/scenario", `the scenario ${id} has no test`));
  }
  const walkSeed = walksFileOf(ws, file)?.["seed"] as string | undefined;
  const walks = walksOf(ws, file).map((w) => w["id"] as string);
  for (const id of walks) {
    if (!tests || !new RegExp(`\\btest_${id}\\b`).test(testText)) diagnostics.push(diagnostic(tests ? at(tests) : file.path, "trace/walk", `the walk ${id} has no test`));
  }

  // What the module people own, and the bodies of hooks, ask the platform for (M16, 0144): read before any tool runs.
  for (const p of deliveryProblems(ws, plan.pack, file, target, implementer.reading.sources)) diagnostics.push(diagnostic(p.file, p.rule, p.message, p.line));

  // The bodies of the feature's neutral hooks, read before any tool runs (M14, 0101).
  const bodies = hookBodies(ws.root, plan.pack, file).map((b) => b.path);
  for (const p of hookProblems(ws.root, plan.pack, file, implementer.reading)) diagnostics.push(diagnostic(p.file, p.rule, p.message, p.line));

  let passed: string[] = [];
  let contract: Obj | undefined;
  let views: Obj | undefined;
  let hooks: Obj | undefined;
  let app: Obj | undefined;
  if (diagnostics.length === 0) {
    const check = await implementer.check(irId);
    passed = check.tests.filter((t) => t.passed).map((t) => t.name);
    if (!check.ok) diagnostics.push(...fromProblems(plan.root, check.stage!, check.problems));
    for (const id of scenarios) if (check.ok && !passed.includes(`test_${id}`)) diagnostics.push(diagnostic(at(tests!), "trace/scenario", `the test of the scenario ${id} did not run`));
    for (const id of walks) if (check.ok && !passed.includes(`test_${id}`)) diagnostics.push(diagnostic(at(tests!), "trace/walk", `the test of the walk ${id} did not run`));

    // The view tests (M14, 0100): the accessibility tree each step showed, against the tree the engine computed.
    const viewData = units.find((u) => u.kind === "viewVectors");
    const viewTests = units.find((u) => u.kind === "viewTests");
    // Hosted (0109): the view tests run in the test host of the app that holds the feature, not among the package's tests.
    const hosted = viewData !== undefined && viewTestsHosted(plan.pack);
    const host = hosted ? viewHostOf(ws, file, target) : undefined;
    const hostNames = host ? { ...namesOf(irId), module: moduleOf(irId), Product: appFacts(ws, host, target).Product } : undefined;
    let viewOutput = check.output ?? "";
    if (check.ok && hosted && !hostNames) {
      diagnostics.push(diagnostic(at(viewTests ?? viewData!), "view/host", `the pack ${target} runs view tests hosted in an app, and no frozen composition delivers an app with ${irId} on ${target}`));
    } else if (check.ok && hostNames) {
      const ran = await implementer.adapter.run("viewTests", hostNames);
      viewOutput = ran.output;
      if (ran.code !== 0 && linesWith(ran.output, "SHERPA-VIEW ").length === 0) diagnostics.push(diagnostic(at(viewTests ?? viewData!), "view/host", `the hosted view tests did not run: ${ran.output.trim().slice(-1200) || `exit ${ran.code}`}`));
    }
    if (check.ok && viewData && !(hosted && !hostNames)) {
      const expected = JSON.parse(read(ws, plan, viewData) ?? "{}") as ViewVectors;
      const problems = viewObservationProblems(expected, viewOutput, file.id);
      for (const p of problems) diagnostics.push(diagnostic(at(viewTests ?? viewData), p.rule, p.message));
      const steps = expected.scenarios.reduce((n, s) => n + s.steps.length, 0);
      views = { steps, compared: steps - problems.filter((p) => p.rule === "view/unobserved").length };
    }

    // Neutral hooks with a body: the same tests again with the bodies in place; every observation must be the same (M14, 0101).
    if (check.ok && bodies.length > 0) {
      if (!implementer.adapter.has("testHooks")) diagnostics.push(diagnostic(file.path, "hook/adapter", `the pack ${target} has no testHooks command, so the hooks' bodies cannot be shown to change nothing`));
      else {
        const ran = await implementer.adapter.run("testHooks", { ...namesOf(irId), module: moduleOf(irId) });
        // Hosted view tests (0109) run a second time with the bodies too, in the test host.
        const hostedRan = hostNames && implementer.adapter.has("viewTestsHooks") ? await implementer.adapter.run("viewTestsHooks", hostNames) : undefined;
        const withDefaults = hostNames ? `${check.output ?? ""}\n${viewOutput}` : (check.output ?? "");
        const withBodies = hostedRan ? `${ran.output}\n${hostedRan.output}` : ran.output;
        const differences = observationDifferences(observationsOf(withDefaults), observationsOf(withBodies));
        for (const d of differences.slice(0, 20)) diagnostics.push(diagnostic(bodies[0]!, "hook/observation", `a neutral hook changes what is observed: ${d}`));
        if (differences.length === 0 && ran.code !== 0) diagnostics.push(diagnostic(bodies[0]!, "hook/tests", `the tests with the hooks' bodies fail: ${ran.output.trim().slice(-600)}`));
        hooks = { bodies, observations: differences.length === 0 ? "identical" : `${differences.length} difference(s)` };
      }
    }

    // A composition a target delivers as an app: the app builds, in debug, with no device and no signing (M16, 0146).
    if (check.ok && file.kind === "composition" && deliveryOf(ws, file, target) === "app") {
      const built = await implementer.adapter.run("buildApp", { ...namesOf(irId), module: moduleOf(irId), Product: appFacts(ws, file, target).Product });
      app = { build: built.code === 0 ? "pass" : "fail" };
      if (built.code !== 0) {
        const problems = problemsOf(built.output, implementer.adapter.root, implementer.reading);
        diagnostics.push(...fromProblems(plan.root, "build-app", problems.length > 0 ? problems : [{ message: `the app does not build: ${built.output.trim().slice(-1200) || `exit ${built.code}`}` }]));
      }
    }

    // A composition a target delivers as a library (M17, study §3.3): the library builds as it is published, and what it declares
    // in public is its surface (api.json), no more and no less.
    if (check.ok && file.kind === "composition" && deliveryOf(ws, file, target) === "library") {
      implementer.adapter.form = "library";
      const built = await implementer.adapter.run("buildLibrary", { ...namesOf(irId), module: moduleOf(irId), Product: appFacts(ws, file, target).Product, Library: libraryName(ws, file, target) });
      if (built.code !== 0) {
        const problems = problemsOf(built.output, implementer.adapter.root, implementer.reading);
        diagnostics.push(...fromProblems(plan.root, "build-library", problems.length > 0 ? problems : [{ message: `the library does not build: ${built.output.trim().slice(-1200) || `exit ${built.code}`}` }]));
      }
      const surface = surfaceProblems(ws, file, target, exposedFiles(ws, file, target, plan.units, plan.root));
      for (const p of surface) diagnostics.push(diagnostic(p.file, p.rule, p.message, p.line));
      app = { library: built.code === 0 ? "pass" : "fail", surface: surface.length === 0 ? "pass" : `${surface.length} problem(s)` };
    }

    // A port: the module people own passes the contract on what it really does.
    const optionalDefault = file.kind === "port" && file.data["optional"] === true && !(file.data["implementations"] as Obj | undefined)?.[target];
    if (check.ok && optionalDefault) {
      // An optional port with no module on this target: the generated default stands in, and its answers hold the contract (M14, 0102).
      const cases = (JSON.parse(readFileSync(join(new Paths(ws.root).tests(file.id, file.version), "vectors.json"), "utf8")) as Obj)["cases"] as Obj[];
      let checked = 0;
      for (const item of cases) {
        for (const [index, call] of asArray<Obj>(item["calls"]).entries()) {
          const operation = asArray<Obj>(file.data["operations"]).find((o) => o["id"] === call["operation"])!;
          const problem = checkObservation(ws, file, defaultAnswer(ws, file, operation, call["args"] as Obj));
          if (problem) diagnostics.push(diagnostic(file.path, "contract/default", `case ${item["id"]}, call ${index} (${call["operation"]}): the default ${problem}`));
          else checked++;
        }
      }
      contract = { default: true, owner: file.data["owner"], calls: checked };
    } else if (check.ok && file.kind === "port") {
      const module = (file.data["implementations"] as Obj | undefined)?.[target]?.["module"] as string | undefined;
      // Absolute: the command runs inside the module, so a path relative to where the engine was started would point elsewhere.
      const dir = module ? resolve(ws.root, module) : undefined;
      if (!dir || !existsSync(dir)) diagnostics.push(diagnostic(file.path, "contract/module", `the port names ${module ?? "no module"} for ${target} and it does not exist; its owner ${file.data["owner"]} writes it against the generated interface`));
      else if (!implementer.adapter.has("contract")) diagnostics.push(diagnostic(file.path, "contract/adapter", `the pack ${target} has no contract command`));
      else {
        const ran = await implementer.adapter.run("contract", { native: dir, nativeScheme: module!.split("/").at(-1)! });
        const seen = linesWith(ran.output, "SHERPA-CONTRACT ").flatMap((line) => {
          try {
            return [JSON.parse(line) as Obj];
          } catch {
            return [];
          }
        });
        const cases = (JSON.parse(readFileSync(join(new Paths(ws.root).tests(file.id, file.version), "vectors.json"), "utf8")) as Obj)["cases"] as Obj[];
        let checked = 0;
        // Nothing observed and the command failed: the module did not build or its test did not start. One finding with the tool's words, not one per case.
        const silent = seen.length === 0 && ran.code !== 0;
        if (silent) diagnostics.push(diagnostic(module!, "contract/tests", `the contract test of the module did not run: ${ran.output.trim().slice(-600) || "the command gave no output"}`));
        for (const item of silent ? [] : cases) {
          for (const [index, call] of asArray<Obj>(item["calls"]).entries()) {
            const observation = seen.find((o) => o["case"] === item["id"] && o["call"] === index);
            const problem = !observation ? "the module gave no observation: its contract test did not run the case" : checkObservation(ws, file, observation);
            if (problem) diagnostics.push(diagnostic(module!, "contract/broken", `case ${item["id"]}, call ${index} (${call["operation"]}): ${problem}`));
            else checked++;
          }
        }
        if (ran.code !== 0 && diagnostics.length === 0) diagnostics.push(diagnostic(module!, "contract/tests", `the tests of the module fail: ${ran.output.slice(-600)}`));
        contract = { module, owner: file.data["owner"], hash: folderHash(dir), calls: checked };
      }
    }
  }

  const bodiesHash = hooksHash(ws.root, plan.pack, file);
  const codeHash = hashOf({ files: hashed(units, file).map((u) => [u.path, lock.files[u.path]?.content ?? ""]), ...(contract?.["hash"] ? { native: contract["hash"] } : {}), ...(bodiesHash ? { hooks: bodiesHash } : {}) });
  const layers: LayerResult[] = [{ layer: 1, name: "deterministic", status: diagnostics.length > 0 ? "fail" : "pass", diagnostics, findings: [] }];
  if (diagnostics.length > 0) return gateOf("G3", artifact, codeHash, layers);
  if (!ctx.runner) throw new Error("G3 needs a model for its verifier layer");

  // The verifier: one statement of the checklist against one file, per call.
  const flags = await verifySkills(ctx, implementer, irId, units.filter((u) => u.writer === "model"));
  const rounds = ((ws.config?.["limits"] as Obj | undefined)?.["findingRounds"] as number | undefined) ?? 2;
  // Only the verifier's own findings decide this layer: one of the risk-based review, accepted and fixed, must not
  // stop the gate before that review reads the code again.
  const findings = mergeFindings(ctx.root, "G3", artifact, codeHash, settle(flags), ["verifier"], rounds, ctx.now()).filter((f) => f.layer === "verifier");
  layers.push({ layer: 2, name: "verifier", status: statusOf(findings), diagnostics: [], findings });
  if (statusOf(findings) !== "pass") return gateOf("G3", artifact, codeHash, layers);

  // The risk-based review: the high-risk reviewer reads the code of an IR classified high risk, and for a port the module people wrote.
  const risk = file.data["risk"] as Obj;
  const high = risk["level"] === "high";
  let reviewed: Finding[] = [];
  if (high) {
    const native = (file.data["implementations"] as Obj | undefined)?.[target]?.["module"] as string | undefined;
    const sources = [
      { source: file.path, text: file.source.text },
      ...units.filter((u) => implementer.reading.sources.test(u.path)).map((u) => ({ source: at(u), text: read(ws, plan, u) ?? "" })),
      ...(native ? sourceFiles(resolve(ws.root, native), implementer.reading.sources).map((f) => ({ source: `${native}/${f.path}`, text: f.text })) : []),
    ];
    const flags = await riskReview(ctx, { gate: "G3", ir: irId, artifact, reasons: asArray<string>(risk["reasons"]), review: "review-risk-code", sources });
    reviewed = mergeFindings(ctx.root, "G3", artifact, codeHash, settle(flags), ["risk"], rounds, ctx.now()).filter((f) => f.layer === "risk");
  }
  layers.push({ layer: 3, name: "risk-based review", status: statusOf(reviewed), diagnostics: [], findings: reviewed, ...(high ? {} : { note: "not required: this IR is not high risk" }) });
  if (statusOf(reviewed) !== "pass") return gateOf("G3", artifact, codeHash, layers);

  // The traceability report: where each element of the IR is in the code, and which test covers each scenario.
  const trace = units
    .filter((u) => u.trace)
    .flatMap((u) => {
      const lines = (read(ws, plan, u) ?? "").split("\n");
      return u.trace!.map((id) => ({ element: id, unit: u.id, file: at(u), line: lines.findIndex((l) => new RegExp(`//\\s*sherpa:${id}(?![\\w-])`).test(l)) + 1 }));
    });
  const report = {
    ir: irId,
    version: file.version,
    target,
    code: codeHash,
    files: units.map((u) => ({ path: at(u), unit: u.id, writer: u.writer, ...(lock.files[u.path]?.model ? { model: lock.files[u.path]!.model } : {}) })),
    elements: trace,
    scenarios: scenarios.map((id) => ({ scenario: id, test: `${tests ? at(tests) : ""}#test_${id}`, passed: passed.includes(`test_${id}`) })),
    // The walks in one line: how many, from which seed, how many passed.
    ...(walks.length > 0 ? { walks: { count: walks.length, seed: walkSeed, passed: walks.filter((id) => passed.includes(`test_${id}`)).length } } : {}),
    tests: passed.filter((name) => !walks.includes(name.replace(/^test_/, ""))),
    ...(contract ? { contract } : {}),
    ...(views ? { views } : {}),
    ...(hooks ? { hooks } : {}),
    ...(app ? { app } : {}),
  };
  const reportPath = join(new Paths(ctx.root).dir, "reports", `trace-${irId}-${target}.yaml`);
  writeYaml(reportPath, JSON.parse(JSON.stringify(report)), "Where each element of the IR is in the generated code. Written by the engine at G3.");

  const packet: Obj = {
    ir: irId,
    version: file.version,
    target,
    code: codeHash,
    report: ws.rel(reportPath),
    files: { program: units.filter((u) => u.writer !== "model").length, model: units.filter((u) => u.writer === "model").map((u) => ({ path: at(u), model: lock.files[u.path]?.model })) },
    traced: { elements: trace.length, scenarios: scenarios.length, ...(walks.length > 0 ? { walks: walks.length } : {}), tests: passed.length },
    findings: advisory([...findings, ...reviewed]).map(summary),
    ...(contract ? { contract } : {}),
    ...(views ? { views } : {}),
    ...(hooks ? { hooks } : {}),
    ...(app ? { app } : {}),
    risk: { level: risk["level"], review: high ? `run by the high-risk reviewer: ${reviewed.length} finding(s), none blocking` : "not required" },
  };
  const approval = findApproval(ctx.root, "G3", artifact, codeHash, packet);
  layers.push({ layer: 4, name: "human", status: approval ? "pass" : "needs-human", diagnostics: [], findings: [], ...(approval ? {} : { note: 'a person reviews the code with the traceability report and the findings, and approves with "sherpa approve G3"' }) });
  const result = gateOf("G3", artifact, codeHash, layers, packet, approval?.id);
  // The policy's verdict, beside the person's approval of this code: in shadow, it decides nothing (D-12, 0075).
  if (approval) writeG3Verdict(ctx.root, g3Verdict(g3Inputs(ws, file, target, result), { approval: approval.id, at: ctx.now().toISOString() }));
  return result;
}

/** The G3 verifier on files a model wrote: one statement of the checklist (the pack's and the team's) against one file, per call. */
export async function verifySkills(ctx: GateContext, implementer: Implementer, irId: string, units: readonly Unit[]): Promise<Flag[]> {
  const { ws, plan } = implementer;
  const target = plan.target;
  const artifact = `${irId}@${target}`;
  const at = (unit: Unit): string => `${plan.root}/${unit.path}`;
  if (!ctx.runner) throw new Error("G3 needs a model for its verifier layer");
  const flags: Flag[] = [];
  const team = rulesFor(ws.rules, "code", irId, target).map((r) => ({ id: r.id, topic: r.topic, statement: r.statement, units: undefined as string[] | undefined }));
  for (const unit of units) {
    const content = read(ws, plan, unit) ?? "";
    for (const item of [...skillItems(plan.pack), ...team]) {
      if (item.units && !item.units.includes(unit.kind)) continue;
      const raised = await judged<{ holds: boolean; quote: string; reason: string }>(
        ctx.runner,
        {
          role: "verifier",
          label: `g3.skill:${artifact}:${unit.path}:${item.id}`,
          ir: irId,
          gate: "G3",
          system: [{ text: `${prompt("verify-skill")}\n\n${DATA_RULE}`, cache: true }, { text: `The file:\n\n${quoted(at(unit), content)}\n\nWhat it implements:\n\n${quoted(`ir ${irId}#${unit.element}`, sliceText(unit))}`, cache: true }],
          messages: [{ role: "user", content: `The statement ${item.id}:\n\n${quoted(`checklist ${item.id}`, item.statement)}` }],
          output: { schema: SKILL_SCHEMA },
        },
        (result) =>
          result.output.holds
            ? []
            : [
                {
                  id: `g3.skill:${item.id}:${unit.path}`,
                  check: "g3.skill",
                  layer: "verifier",
                  element: unit.id,
                  message: `${unit.path} does not satisfy ${item.id} (${item.statement}): ${result.output.reason}`,
                  evidence: { kind: "quote", quote: result.output.quote, source: at(unit) },
                  blocks: true,
                  verified: containsQuote(content, result.output.quote),
                },
              ],
      );
      flags.push(...raised.map((r) => r.flag));
    }
  }
  return flags;
}
