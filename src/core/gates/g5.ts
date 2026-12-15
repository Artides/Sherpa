import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { appFacts, deliveryOf } from "../app.js";
import { libraryName, librarySurface, semverMinimum, semverProblem } from "../library.js";
import { Adapter, linesWith, realExec } from "../generate/adapter.js";
import { planTarget } from "../generate/plan.js";
import { moduleOf, namesOf } from "../generate/view.js";
import { readLock, stateOf } from "../generate/write.js";
import { identityValue, loadRecord, recordValueProblems, type ReleaseVersion } from "../release.js";
import { resolveSetting, settingsOf, type Environment } from "../settings.js";
import { asArray, compareVersions, hashOf, type Obj } from "../util.js";
import { writeText } from "../store.js";
import { Workspace, type IrFile, type Pack } from "../workspace.js";
import { findApproval } from "./approvals.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";
import { runG4 } from "./g4.js";

/**
 * G5, the release of an app on one target (M16, 0147): everything that depends on a machine, a secret or the date, after a
 * reproducible G4. Its layers have generic names, so M17's library variant adds no renaming (study §3.9 item 6):
 *
 *   1 record    the chain holds, a person of the approvers file signed it, every required identity field is set and valid, the release units on
 *               disk carry exactly the head's values, the build only grows, the icon is not a placeholder. Pure.
 *   2 g4        G4 is complete for the composition.
 *   3 floors    the form's dated rules (the stores', for an app): a floor whose date has passed fails, one due within 90 days warns.
 *   4 local     the pack's release checks on this machine (keychain, profiles, keystore); bound to the machine's fingerprints.
 *   5 package   a signed package into {work}/dist, with the artifact's hash.
 *   6 online    only with --online, or when the config makes it required.
 *   7 approval  needs-human until a person approves the packet; the packet names the record's head, the fingerprints and the
 *               artifact, so an approval stops counting when any of them changes.
 */

export interface G5Options {
  env?: Environment;
  online?: boolean;
  /** "today", for the floors. */
  now?: Date;
}

function diagnostic(file: string, ruleId: string, message: string, severity: Diagnostic["severity"] = "error"): Diagnostic {
  const at = { line: 0, character: 0 };
  return { file, range: { start: at, end: at }, severity, ruleId, message };
}

function status(diagnostics: Diagnostic[], waits = false): LayerResult["status"] {
  return diagnostics.some((d) => d.severity === "error") ? "fail" : waits ? "needs-human" : "pass";
}

/** Layer 1: what the release record says, against the packs and the project on disk. Pure: it joins replay. */
export function recordLayer(ws: Workspace, app: string, target: string, env: Environment): { diagnostics: Diagnostic[]; waits: boolean; head?: Obj; headHash?: string; override: string[] } {
  const file = ws.file(app);
  // A library's record (M17) needs the library's identity fields, its coordinates and registry; an app's, the pack's own.
  const form = file ? (deliveryOf(ws, file, target) ?? "app") : "app";
  const out: Diagnostic[] = [];
  const at = `.sherpa/release/${app}`;
  const record = loadRecord(ws.root, app);
  for (const p of record.problems) out.push(diagnostic(p.file, p.rule, p.message));
  const pack = ws.packs.get(target);
  const override: string[] = [];
  if (!pack || !file) return { diagnostics: [diagnostic(at, "release/target", `there is no ${!file ? `IR ${app}` : `pack ${target}`}`)], waits: false, override };
  if (record.problems.length > 0) return { diagnostics: out, waits: false, override };
  if (!record.head) return { diagnostics: [diagnostic(at, "release/unlinked", `${app} has no release record yet: nobody's team is guessed. An owner links it with "sherpa target link ${target} --set <field>=<value>" and cuts a release with "sherpa release cut ${app} --version <x.y.z>"`, "warning")], waits: true, override };
  const head = record.head;
  for (const p of recordValueProblems(ws, head, `${at}/${String(head.version).padStart(4, "0")}.yaml`)) out.push(diagnostic(p.file, p.rule, p.message));
  // Every identity field a release needs, set; one the environment overrides is reported (SHERPA_IDENTITY_OVERRIDE=1).
  for (const def of settingsOf(pack).filter((d) => d.scope === "identity" && d.group === "release" && (form === "library" ? d.form === "library" : !d.form))) {
    const value = identityValue(head, target, def.field, def.perEnvironment ? env : undefined) ?? def.default;
    const resolved = resolveSetting(ws, pack, def, { env, app });
    if (resolved.override) override.push(`${def.field}${def.perEnvironment ? `@${env}` : ""} from ${resolved.source}`);
    if (value === undefined) out.push(diagnostic(at, "release/field", `${target}.${def.field}${def.perEnvironment ? `@${env}` : ""} is not in the record: an owner sets it with "sherpa target link ${target} --set ${def.field}${def.perEnvironment ? `@${env}` : ""}=<value>"`));
  }
  if (!head.release) out.push(diagnostic(at, "release/version", `the record of ${app} names no release: "sherpa release cut ${app} --version <x.y.z>"`));
  // The release units on disk carry exactly the head's values: generate writes them, and drift guards them.
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  for (const unit of plan.units.filter((u) => u.data === "release" && u.ir === app)) {
    const state = stateOf(ws, plan, lock, unit);
    if (state !== "current") out.push(diagnostic(`${plan.root}/${unit.path}`, "release/units", `the release unit is ${state}: it does not carry the record's version ${head.version}; run sherpa generate ${target}`));
  }
  if (form === "library") out.push(...semverLayer(ws, file, record.versions, at));
  else if (appFacts(ws, file, target).placeholderIcon) out.push(diagnostic(file.path, "release/icon", "the app has a placeholder icon: bind app.icon to a png asset (a new version of the composition), then generate"));
  return { diagnostics: out, waits: false, head: head as unknown as Obj, ...(record.headHash ? { headHash: record.headHash } : {}), override };
}

/**
 * A library's release (M17, study §3.2): the head's version is at least what the IR's levels and the surface's difference ask
 * since the release before it (release/semver), and the surface it recorded is the one the code has now (release/surface): a
 * library changed after its cut is cut again, so what is published is what was versioned.
 */
function semverLayer(ws: Workspace, file: IrFile, versions: ReleaseVersion[], at: string): Diagnostic[] {
  const head = versions.at(-1);
  if (!head?.release) return [];
  const before = [...versions].reverse().find((v) => v.release && v.release.version !== head.release!.version);
  const min = semverMinimum(ws, file, before);
  const out: Diagnostic[] = [];
  const problem = semverProblem(min, head.release.version);
  if (problem) out.push(diagnostic(at, "release/semver", `${head.release.version} is not enough: ${problem}`));
  const recorded = head.release.surface;
  if (!recorded) out.push(diagnostic(at, "release/surface", `the release ${head.release.version} recorded no surface: cut it again with "sherpa release cut ${file.id}"`));
  else if (hashOf(recorded) !== hashOf(min.surface)) out.push(diagnostic(at, "release/surface", `the library changed after the release ${head.release.version} was cut (its closure or its surface is not what the record says): cut a new release`));
  return out;
}

/** Layer 3: the dated rules of the pack's form: the stores' for an app, the registry's for a library (M17). */
export function floorsLayer(pack: Pack, now: Date, form: "app" | "library" = "app"): Diagnostic[] {
  const out: Diagnostic[] = [];
  const platform = (pack.manifest["platform"] ?? {}) as Obj;
  const today = now.toISOString().slice(0, 10);
  const soon = new Date(now.getTime() + 90 * 86_400_000).toISOString().slice(0, 10);
  const deliver = (pack.manifest["deliver"] ?? {}) as Obj;
  const floors = form === "library" ? asArray<Obj>((deliver["library"] as Obj | undefined)?.["floors"]) : asArray<Obj>(deliver["floors"]);
  for (const floor of floors) {
    const met = floor["platform"] ? platform[floor["platform"]] !== undefined && compareVersions(String(platform[floor["platform"]]), String(floor["atLeast"])) >= 0 : floor["unit"] ? asArray<Obj>((deliver[form] as Obj | undefined)?.["units"]).some((u) => u["id"] === floor["unit"]) : true;
    if (met) continue;
    const say = `${floor["description"]} (${floor["platform"] ? `${floor["platform"]} is ${platform[floor["platform"]] ?? "unset"}, at least ${floor["atLeast"]}` : `the unit ${floor["unit"]}`})`;
    if (floor["after"] <= today) out.push(diagnostic(`pack ${pack.target}`, `floors/${floor["id"]}`, `since ${floor["after"]}: ${say}; a pack that meets it is a new pack version`));
    else if (floor["after"] <= soon) out.push(diagnostic(`pack ${pack.target}`, `floors/${floor["id"]}`, `from ${floor["after"]}: ${say}`, "warning"));
  }
  return out;
}

/** Layer 4: the pack's checks on this machine. Each prints SHERPA-CHECK lines; the engine compares what a check says it must equal. */
export async function localLayer(ws: Workspace, adapter: Adapter, pack: Pack, head: Obj | undefined, env: Environment, exec = realExec, form: "app" | "library" = "app"): Promise<{ diagnostics: Diagnostic[]; fingerprints: Obj[]; expires?: string }> {
  const out: Diagnostic[] = [];
  const fingerprints: Obj[] = [];
  let expires: string | undefined;
  void exec;
  // A library's checks (M17) are the registry's: its credentials resolve, its signing key is there.
  const checks = form === "library" ? asArray<Obj>(((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["checks"]) : asArray<Obj>((pack.manifest["release"] as Obj | undefined)?.["checks"]);
  for (const check of checks) {
    const ran = await adapter.runCheck(check);
    const lines = linesWith(ran.output, "SHERPA-CHECK ").flatMap((l) => {
      try {
        return [JSON.parse(l) as Obj];
      } catch {
        return [];
      }
    });
    if (lines.length === 0) out.push(diagnostic(`pack ${pack.target}`, `local/${check["id"]}`, `the check ${check["id"]} said nothing: ${ran.output.trim().slice(-400) || `exit ${ran.code}`}`));
    for (const line of lines) {
      if (line["fingerprint"]) fingerprints.push({ check: check["id"], fingerprint: line["fingerprint"] });
      if (line["expires"] && (!expires || String(line["expires"]) < expires)) expires = String(line["expires"]);
      if (line["ok"] === false) out.push(diagnostic(`pack ${pack.target}`, `local/${check["id"]}`, String(line["message"] ?? `the check ${check["id"]} fails`)));
      if (check["equals"]) {
        const want = identityValue(head as never, pack.target, check["equals"], env);
        if (want !== undefined && line["value"] !== undefined && line["value"] !== want) out.push(diagnostic(`pack ${pack.target}`, `local/${check["id"]}`, `${check["id"]}: this machine has ${line["value"]}, and the record's ${check["equals"]} is ${want}: the key that would sign is not the one the store knows`));
      }
    }
  }
  return { diagnostics: out, fingerprints, ...(expires ? { expires } : {}) };
}

/** G5 on a frozen composition and one target. The artifact is written <composition>@<target>[:<env>]. */
export async function runG5(ctx: GateContext, artifact: string, options: G5Options = {}): Promise<GateResult> {
  const [appTarget, envGiven] = artifact.split(":");
  const [app, target] = appTarget!.split("@");
  const env: Environment = (options.env ?? (envGiven as Environment | undefined)) ?? "release";
  const ws = Workspace.load(ctx.root);
  const file = ws.file(app ?? "");
  const layers: LayerResult[] = [];
  const name = `${app}@${target}${env === "release" ? "" : `:${env}`}`;
  const refuse = (why: string): GateResult => gateOf("G5", name, "", [{ layer: 1, name: "record", status: "fail", diagnostics: [diagnostic(file?.path ?? ".sherpa/ir", "g5/composition", why)], findings: [] }]);
  if (!app || !target) return refuse(`G5 runs on a composition and a target, written <composition>@<target>; got ${artifact}`);
  if (!file || file.kind !== "composition") return refuse(`G5 runs on a composition IR, and ${app} is ${file ? `a ${file.kind}` : "not in the project"}`);
  if (file.data["status"] !== "frozen") return refuse(`${app} is not frozen; an app is released from frozen IR files only`);
  const form = deliveryOf(ws, file, target);
  if (!form) return refuse(`the pack ${target} delivers nothing from ${app} (it has no deliver.app, nor deliver.library for a library)`);
  const pack = ws.packs.get(target)!;

  // 1. The record.
  const record = recordLayer(ws, app, target, env);
  layers.push({ layer: 1, name: "record", status: status(record.diagnostics, record.waits), diagnostics: record.diagnostics, findings: [], ...(record.override.length > 0 ? { note: `identity overridden from the environment: ${record.override.join(", ")}` } : {}) });
  const base = hashOf({ head: record.headHash ?? null, env });
  if (layers.at(-1)!.status !== "pass") return gateOf("G5", name, base, layers);

  // 2. G4, complete.
  const g4 = await runG4(ctx, app);
  const complete = g4.status === "pass" && g4.packet?.["complete"] === true;
  layers.push({ layer: 2, name: "g4", status: complete ? "pass" : g4.status === "fail" ? "fail" : "needs-human", diagnostics: complete ? [] : [diagnostic(file.path, "g5/g4", `G4 of ${app} is ${g4.status}${g4.status === "pass" ? " and not complete" : ""}: ${g4.layers.at(-1)?.note ?? g4.layers.at(-1)?.name ?? ""}`, g4.status === "fail" ? "error" : "warning")], findings: [] });
  if (!complete) return gateOf("G5", name, base, layers);

  // 3. The floors, on today's date.
  const floors = floorsLayer(pack, options.now ?? ctx.now(), form);
  layers.push({ layer: 3, name: "floors", status: status(floors), diagnostics: floors, findings: [] });
  if (status(floors) === "fail") return gateOf("G5", name, base, layers);

  // 4. This machine.
  const adapter = new Adapter(ws, pack, ctx.exec);
  adapter.env = env;
  adapter.form = form;
  const local = await localLayer(ws, adapter, pack, record.head, env, realExec, form);
  layers.push({ layer: 4, name: "local", status: status(local.diagnostics), diagnostics: local.diagnostics, findings: [], ...(local.expires ? { note: `valid until ${local.expires}` } : {}) });
  if (status(local.diagnostics) === "fail") return gateOf("G5", name, base, layers);

  // 5. The signed package.
  const facts = appFacts(ws, file, target);
  let artifactHash: string | undefined;
  let artifactPath: string | undefined;
  // A signed package differs on every build (signatures carry times): it is made again only when what it is made from changed,
  // so an approval of it keeps counting while nothing changed (0147).
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  const inputs = hashOf({ head: record.headHash, env, fingerprints: local.fingerprints, lock: lock?.files ?? {} });
  const madeFile = join(ws.root, ".sherpa", "cache", "build", target, "dist", `sherpa-package-${app}-${env}${form === "library" ? "-library" : ""}.json`);
  const made = existsSync(madeFile) ? (JSON.parse(readFileSync(madeFile, "utf8")) as Obj) : undefined;
  if (made && made["inputs"] === inputs && existsSync(String(made["path"])) && `sha256:${createHash("sha256").update(readFileSync(String(made["path"]))).digest("hex")}` === made["hash"]) {
    artifactPath = String(made["path"]);
    artifactHash = String(made["hash"]);
    layers.push({ layer: 5, name: "package", status: "pass", diagnostics: [], findings: [], note: "the package made before from the same record, machine and code" });
  } else if (!adapter.has("package")) layers.push({ layer: 5, name: "package", status: "fail", diagnostics: [diagnostic(`pack ${target}`, "g5/package", `the pack ${target} has no package command`)], findings: [] });
  else {
    const ran = await adapter.run("package", { ...namesOf(app), module: moduleOf(app), Product: facts.Product, ...(form === "library" ? { Library: libraryName(ws, file, target) } : {}) });
    const said = linesWith(ran.output, "SHERPA-ARTIFACT ").flatMap((l) => {
      try {
        return [JSON.parse(l) as Obj];
      } catch {
        return [];
      }
    })[0];
    artifactPath = said?.["path"] as string | undefined;
    if (artifactPath && existsSync(artifactPath)) artifactHash = `sha256:${createHash("sha256").update(readFileSync(artifactPath)).digest("hex")}`;
    const problems = ran.code !== 0 || !artifactHash ? [diagnostic(`pack ${target}`, "g5/package", `the signed package was not made: ${ran.output.trim().slice(-800) || `exit ${ran.code}`}`)] : [];
    if (problems.length === 0) writeText(madeFile, `${JSON.stringify({ inputs, path: artifactPath, hash: artifactHash }, null, 2)}\n`);
    layers.push({ layer: 5, name: "package", status: status(problems), diagnostics: problems, findings: [] });
  }
  if (layers.at(-1)!.status !== "pass") return gateOf("G5", name, base, layers);

  // 6. Online, advisory unless the config makes it required (0140 q5).
  const required = (ws.config?.["release"] as Obj | undefined)?.["online"] === "required";
  if (options.online || required) {
    const online = adapter.has("online") ? await adapter.run("online", { ...namesOf(app), Product: facts.Product }) : undefined;
    const problems = !online ? [diagnostic(`pack ${target}`, "g5/online", `the pack ${target} has no online check yet`, required ? "error" : "warning")] : online.code !== 0 ? [diagnostic(`pack ${target}`, "g5/online", online.output.trim().slice(-600), required ? "error" : "warning")] : [];
    layers.push({ layer: 6, name: "online", status: status(problems), diagnostics: problems, findings: [] });
    if (layers.at(-1)!.status === "fail") return gateOf("G5", name, base, layers);
  }

  // 7. An owner approves what the store will see, or for a library what a consuming app gets and must declare.
  const head = record.head as Obj;
  const library: Obj | undefined =
    form === "library"
      ? {
          coordinates: identityValue(head as never, target, "coordinates") ?? null,
          registry: identityValue(head as never, target, "registry") ?? null,
          surface: librarySurface(ws, file, target).declarations.length,
          mustDeclare: facts.capabilities.map((c) => ({ capability: c.capability, declares: c.declares, purposes: c.purposes })),
          privacy: facts.data.filter((d) => d.leaves && d.category).map((d) => d.category),
        }
      : undefined;
  const packet: Obj = {
    ...(library ? { form, library } : {}),
    app,
    target,
    env,
    record: { version: head["version"], head: record.headHash, signedBy: head["signedBy"], key: "ssh" },
    release: head["release"],
    identity: head["targets"]?.[target] ?? {},
    ...(record.override.length > 0 ? { override: record.override } : {}),
    asks: facts.capabilities.map((c) => ({ capability: c.capability, required: c.required, purpose: c.purpose })),
    data: facts.data.map((d) => ({ kind: d.kind, leaves: d.leaves, linked: d.linked, tracking: d.tracking })),
    fingerprints: local.fingerprints,
    ...(local.expires ? { expires: local.expires } : {}),
    artifact: { path: artifactPath, hash: artifactHash },
  };
  const hash = hashOf({ head: record.headHash, env, artifact: artifactHash, fingerprints: local.fingerprints });
  const approval = findApproval(ctx.root, "G5", name, hash, packet);
  layers.push({ layer: 7, name: "approval", status: approval ? "pass" : "needs-human", diagnostics: [], findings: [], ...(approval ? {} : { note: 'an owner reads what the store will see and approves with "sherpa gate approve G5"' }) });
  return gateOf("G5", name, hash, layers, packet, approval?.id);
}
