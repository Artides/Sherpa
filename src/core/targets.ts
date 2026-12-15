import { RunStop } from "./model/types.js";
import { Adapter } from "./generate/adapter.js";
import { ensureTools } from "./generate/tools.js";
import { floorsLayer, localLayer, recordLayer } from "./gates/g5.js";
import { loadRecord, signRecord, type ReleaseVersion } from "./release.js";
import {
  defaultApp,
  howToSet,
  referenceProblem,
  resolveAll,
  settingOf,
  settingsOf,
  settingsProblems,
  storeSecretByPrompt,
  writeLocalSetting,
  writeProjectSetting,
  type Environment,
  type Resolved,
  type SettingProblem,
} from "./settings.js";
import { signingKey } from "./signing.js";
import { asArray, compareVersions, type Obj } from "./util.js";
import { deliveryChoice, deliveryOf } from "./app.js";
import { deliversApp, deliversLibrary, semverMinimum, semverProblem, type SemverMinimum } from "./library.js";
import { Workspace, type Pack } from "./workspace.js";
import type { Diagnostic } from "./diagnostics.js";
import { clockNow } from "./clock.js";

/**
 * The `target` and `release` commands (M16, 0141 and 0142): one family for every pack-declared setting, and the app's version.
 * A secret never crosses these functions as a value: `target secret` takes a reference, and `target show` shows references.
 */

/** A refusal the command line shows with exit 5. */
function refused(message: string): never {
  throw new RunStop("capability", message);
}

/** An unknown field: exit 2 at the command line. */
export class UnknownField extends Error {}

function packOf(ws: Workspace, target: string): Pack {
  const pack = ws.packs.get(target);
  if (!pack) throw new UnknownField(`there is no pack for the target ${target} in .sherpa/packs`);
  return pack;
}

function appOf(ws: Workspace, app?: string): string {
  const found = defaultApp(ws, app);
  if (!found) throw new UnknownField(app ? `there is no composition ${app}` : `the project has ${ws.files.filter((f) => f.kind === "composition").length} compositions: name one with --app`);
  if (app && !ws.file(app)) throw new UnknownField(`there is no composition ${app}`);
  return found;
}

/** How a target delivers the app's composition, and where that comes from (M17): brief, config or default. */
export function deliveryShown(ws: Workspace, app: string | undefined, target: string): { delivery?: { form: string; source: string; offered: boolean } } {
  const file = app ? ws.file(app) : undefined;
  if (!file || file.kind !== "composition" || !asArray<string>(file.data["app"]?.["targets"]).includes(target)) return {};
  const choice = deliveryChoice(ws, file, target);
  return { delivery: { form: choice.form, source: choice.source, offered: deliveryOf(ws, file, target) !== undefined } };
}

/** A shown setting: a value, or for a secret only its reference. */
function shown(r: Resolved): Obj {
  const { value, ...rest } = r;
  return r.scope === "secret" ? rest : { ...rest, ...(value !== undefined ? { value } : {}) };
}

/** Every setting of every target, or one: value or reference, scope, where it came from. Changes nothing. */
export function targetShow(root: string, target?: string, options: { app?: string; env?: Environment; group?: string } = {}): { targets: { target: string; settings: Obj[] }[]; problems: SettingProblem[] } {
  const ws = Workspace.load(root);
  const targets = target ? [packOf(ws, target)] : [...ws.packs.values()].filter((p) => settingsOf(p).length > 0);
  const app = defaultApp(ws, options.app);
  return {
    targets: targets.map((pack) => ({ target: pack.target, ...deliveryShown(ws, app, pack.target), settings: resolveAll(ws, pack, { ...(app ? { app } : {}), ...(options.env ? { env: options.env } : {}), ...(options.group ? { group: options.group } : {}) }).map(shown) })),
    problems: settingsProblems(ws),
  };
}

/** field[@env]=value */
function parseSet(text: string): { field: string; env?: Environment; value: string } {
  const m = /^([a-zA-Z][A-Za-z0-9]*)(?:@(debug|release))?=(.*)$/s.exec(text);
  if (!m) throw new UnknownField(`--set takes <field>[@debug|@release]=<value>; got ${text}`);
  return { field: m[1]!, ...(m[2] ? { env: m[2] as Environment } : {}), value: m[3]! };
}

/**
 * Sets settings of a target. Identity fields write one new version of the app's release record, signed with an owner's key;
 * project fields go to the config; machine and person fields to this person's settings. A secret is refused here: `target
 * secret` takes its reference.
 */
export function targetLink(root: string, target: string, sets: string[], options: { app?: string; key?: string; perProject?: boolean } = {}): { written: Obj[]; record?: { version: number; path: string } } {
  const ws = Workspace.load(root);
  const pack = packOf(ws, target);
  const parsed = sets.map(parseSet);
  const written: Obj[] = [];
  const identity: typeof parsed = [];
  for (const set of parsed) {
    const def = settingOf(pack, set.field);
    if (!def) throw new UnknownField(`the pack ${target} declares no setting ${set.field} (it declares ${settingsOf(pack).map((d) => d.field).join(", ")})`);
    if (def.perEnvironment && !set.env) throw new UnknownField(`${set.field} has one value per environment: --set ${set.field}@debug=… or ${set.field}@release=…`);
    if (!def.perEnvironment && set.env) throw new UnknownField(`${set.field} has one value for every environment: --set ${set.field}=…`);
    if (def.scope === "secret" || def.type === "secret") refused(`${set.field} is a secret: Sherpa stores only where it is, with "sherpa target secret ${target} ${set.field} --ref <keychain:|env:|file:>"`);
    if (def.pattern && !new RegExp(`^(?:${def.pattern})$`).test(set.value)) throw new UnknownField(`${set.field} "${set.value}" does not match ${def.pattern}`);
    if (def.type === "enum" && def.values && !def.values.includes(set.value)) throw new UnknownField(`${set.field} is one of ${def.values.join(", ")}`);
    if (def.scope === "identity") identity.push(set);
    else if (def.scope === "project") written.push({ field: set.field, ...(set.env ? { env: set.env } : {}), scope: def.scope, path: ws.rel(writeProjectSetting(root, target, set.field, set.value, set.env)) });
    else written.push({ field: set.field, ...(set.env ? { env: set.env } : {}), scope: def.scope, path: writeLocalSetting(root, target, def, set.value, set.env, options.perProject) });
  }
  if (identity.length === 0) return { written };
  const app = appOf(ws, options.app);
  let signed: { path: string; version: number };
  try {
    signed = signRecord(
      ws,
      app,
      (head) => {
        const fields = { ...(head.targets[target] ?? {}) };
        for (const set of identity) fields[set.field] = set.env ? { ...((typeof fields[set.field] === "object" ? fields[set.field] : {}) as Obj), [set.env]: set.value } : set.value;
        return { ...head, targets: { ...head.targets, [target]: fields } };
      },
      signingKey(options.key),
    );
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (/signs a version of the release record/.test(message)) refused(message);
    throw error;
  }
  for (const set of identity) written.push({ field: set.field, ...(set.env ? { env: set.env } : {}), scope: "identity", path: ws.rel(signed.path) });
  return { written, record: { version: signed.version, path: ws.rel(signed.path) } };
}

/** Takes settings away: identity fields through a new signed version of the record, the others from where they are. */
export function targetUnlink(root: string, target: string, fields: string[], options: { app?: string; key?: string; perProject?: boolean } = {}): { removed: Obj[]; record?: { version: number; path: string } } {
  const ws = Workspace.load(root);
  const pack = packOf(ws, target);
  const removed: Obj[] = [];
  const identity: { field: string; env?: Environment }[] = [];
  for (const text of fields) {
    const [field, env] = text.split("@") as [string, Environment | undefined];
    const def = settingOf(pack, field);
    if (!def) throw new UnknownField(`the pack ${target} declares no setting ${field}`);
    if (def.scope === "identity") identity.push({ field, ...(env ? { env } : {}) });
    else if (def.scope === "project") removed.push({ field, scope: def.scope, path: ws.rel(writeProjectSetting(root, target, field, undefined, env)) });
    else removed.push({ field, scope: def.scope, path: writeLocalSetting(root, target, def, undefined, env, options.perProject || def.scope === "secret") });
  }
  if (identity.length === 0) return { removed };
  const app = appOf(ws, options.app);
  let signed: { path: string; version: number };
  try {
    signed = signRecord(
      ws,
      app,
      (head) => {
        const own = { ...(head.targets[target] ?? {}) };
        for (const { field, env } of identity) {
          if (env && own[field] && typeof own[field] === "object") {
            const rest = { ...(own[field] as Obj) };
            delete rest[env];
            own[field] = rest;
          } else delete own[field];
        }
        return { ...head, targets: { ...head.targets, [target]: own } };
      },
      signingKey(options.key),
    );
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (/signs a version of the release record/.test(message)) refused(message);
    throw error;
  }
  for (const { field } of identity) removed.push({ field, scope: "identity", path: ws.rel(signed.path) });
  return { removed, record: { version: signed.version, path: ws.rel(signed.path) } };
}

/**
 * Says where a secret is: a reference (keychain:, env:, file:), never its value. With `prompt` (the command line only), the
 * person types it into the OS's store, which keeps it with an empty list of trusted programs, and the reference is recorded.
 */
export function targetSecret(root: string, target: string, field: string, how: { ref?: string; prompt?: boolean }): { field: string; reference: string; path: string } {
  const ws = Workspace.load(root);
  const pack = packOf(ws, target);
  const def = settingOf(pack, field);
  if (!def) throw new UnknownField(`the pack ${target} declares no setting ${field}`);
  if (def.scope !== "secret" && def.type !== "secret") throw new UnknownField(`${field} is a ${def.scope} value, not a secret: "sherpa target link ${target} --set ${field}=…"`);
  const reference = how.prompt ? storeSecretByPrompt(root, target, field) : how.ref;
  if (!reference) throw new UnknownField("target secret takes --ref <reference> or --prompt");
  const problem = referenceProblem(reference);
  if (problem) refused(problem);
  return { field, reference, path: writeLocalSetting(root, target, def, reference, undefined, true) };
}

/** What G5's record, floors and local layers would say for a target, without building or signing anything. */
export async function targetCheck(root: string, target?: string, options: { app?: string; env?: Environment; online?: boolean; now?: Date; exec?: import("./generate/adapter.js").Exec } = {}): Promise<{ status: "pass" | "fail" | "needs-human"; targets: { target: string; status: string; diagnostics: Diagnostic[]; missing: string[] }[] }> {
  const ws = Workspace.load(root);
  const app = appOf(ws, options.app);
  const env = options.env ?? "release";
  const file = ws.file(app);
  const targets = target ? [packOf(ws, target)] : [...ws.packs.values()].filter((p) => (file ? deliveryOf(ws, file, p.target) : (p.manifest["deliver"] as Obj | undefined)?.["app"] ? "app" : undefined) !== undefined);
  const out: { target: string; status: string; diagnostics: Diagnostic[]; missing: string[] }[] = [];
  for (const pack of targets) {
    const record = recordLayer(ws, app, pack.target, env);
    const form = (file && deliveryOf(ws, file, pack.target)) || "app";
    const floors = floorsLayer(pack, options.now ?? clockNow(), form);
    const missing = resolveAll(ws, pack, { app, env, group: "build" })
      .filter((r) => r.value === undefined && r.reference === undefined && r.source !== "tool")
      .map((r) => `${r.field}: ${howToSet(pack.target, settingOf(pack, r.field)!)}`);
    const settings = settingsProblems(ws)
      .filter((p) => p.message.includes(`${pack.target}.`))
      .map((p): Diagnostic => ({ file: p.file, range: { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } }, severity: p.severity, ruleId: p.rule, message: p.message }));
    const local = record.head ? (await localLayer(ws, Object.assign(new Adapter(ws, pack, options.exec), { env, form }), pack, record.head, env, undefined, form)).diagnostics : [];
    const diagnostics = [...settings, ...record.diagnostics, ...floors, ...local];
    const status = diagnostics.some((d) => d.severity === "error") ? "fail" : record.waits || missing.length > 0 ? "needs-human" : "pass";
    out.push({ target: pack.target, status, diagnostics, missing });
  }
  const status = out.some((t) => t.status === "fail") ? "fail" : out.some((t) => t.status === "needs-human") ? "needs-human" : "pass";
  return { status, targets: out };
}

/** A new version of the app's record with a new version and the next build number, the same on every target. */
export function releaseCut(root: string, app: string, version: string, key?: string): { app: string; version: string; build: number; record: { version: number; path: string }; semver?: SemverMinimum } {
  const ws = Workspace.load(root);
  const name = appOf(ws, app);
  if (!/^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.test(version)) throw new UnknownField(`the version is x.y.z (release cut <app> <version>); got ${version}`);
  const file = ws.file(name)!;
  // A library (M17): the version is at least what the IR's levels and the surface's difference ask (release/semver), and the
  // release records what it publishes, for the next cut. An app keeps its build number; a library alone has none.
  const library = deliversLibrary(ws, file);
  const app_ = deliversApp(ws, file) || !library;
  let build = 0;
  let min: SemverMinimum | undefined;
  let signed: { path: string; version: number; head: ReleaseVersion };
  try {
    signed = signRecord(
      ws,
      name,
      (head) => {
        if (head.release && compareVersions(version, head.release.version) < 0) throw new Error(`release/monotonic: ${version} is below the current release ${head.release.version}`);
        if (library) {
          min = semverMinimum(ws, file, head);
          const problem = semverProblem(min, version);
          if (problem) throw new Error(`release/semver: ${problem}`);
        }
        build = (head.release?.build ?? 0) + 1;
        return { ...head, release: { version, ...(app_ ? { build } : {}), ...(library && min ? { surface: min.surface } : {}) } };
      },
      signingKey(key),
    );
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (/signs a version of the release record/.test(message)) refused(message);
    if (/^release\/semver: /.test(message)) refused(message);
    throw error;
  }
  return { app: name, version, build: app_ ? build : 0, record: { version: signed.version, path: ws.rel(signed.path) }, ...(min ? { semver: min } : {}) };
}

/**
 * What the next release of a library must at least be (M17): `release cut` with no version shows it and cuts nothing. An app's
 * next version is the owner's to choose; for it the answer says so.
 */
export function releasePropose(root: string, app?: string): { app: string; library: boolean; current?: string; minimum?: string; level?: string; reasons: string[] } {
  const ws = Workspace.load(root);
  const name = appOf(ws, app);
  const file = ws.file(name)!;
  const head = loadRecord(root, name).head;
  if (!deliversLibrary(ws, file)) return { app: name, library: false, ...(head?.release ? { current: head.release.version } : {}), reasons: ["an app's next version is the owner's choice: sherpa release cut <app> <x.y.z>"] };
  const min = semverMinimum(ws, file, head);
  return { app: name, library: true, ...(head?.release ? { current: head.release.version } : {}), minimum: min.minimum, ...(min.level ? { level: min.level } : {}), reasons: min.reasons };
}

/** The record's head and history, and why it does not hold, if it does not. */
export function releaseShow(root: string, app?: string): { app: string; head?: Obj; history: Obj[]; problems: Obj[] } {
  const ws = Workspace.load(root);
  const name = appOf(ws, app);
  const record = loadRecord(root, name);
  const strip = (v: ReleaseVersion): Obj => ({ version: v.version, release: v.release, targets: v.targets, signedBy: v.signedBy });
  return { app: name, ...(record.head ? { head: { ...strip(record.head), hash: record.headHash } } : {}), history: record.versions.map(strip), problems: record.problems as unknown as Obj[] };
}

/** Fetches the tools the packs pin into the user's cache, each checked against its pinned hash. Replaces `tools gradle`. */
export async function toolsEnsure(root: string, target?: string, tool?: string): Promise<{ tools: { target: string; name: string; path: string; version: string; downloaded: boolean }[] }> {
  const ws = Workspace.load(root);
  const packs = target ? [packOf(ws, target)] : [...ws.packs.values()];
  const tools = [];
  for (const pack of packs) {
    if (tool && !(pack.manifest["tools"] as Obj | undefined)?.[tool]) continue;
    for (const t of await ensureTools(pack, tool)) tools.push({ target: pack.target, ...t });
  }
  if (tool && tools.length === 0) throw new UnknownField(`no pack pins a tool ${tool}`);
  return { tools };
}
