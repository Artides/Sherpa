import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { parse, parseDocument, stringify } from "yaml";
import { registerSecret } from "./model/redact.js";
import { recordHead } from "./release.js";
import { settingsDir } from "./signing.js";
import { writeText } from "./store.js";
import { asArray, sha256, type Obj } from "./util.js";
import type { Pack, Workspace } from "./workspace.js";

/**
 * Pack-declared settings with scopes (M16, 0141). Every value a command or a template of a pack needs is a field the pack
 * declares with one of five scopes; the engine knows the scopes and the types, never the fields. One resolver reads them all,
 * so the simulator, the SDK, the team and the keystore are one kind of thing.
 *
 *   identity  who the app belongs to: the owner-signed release record (.sherpa/release/<app>/)
 *   project   a value of the project: .sherpa/config.yaml, settings.<target>.<field>
 *   machine   a value of one machine: <settings>/machine.yaml, or <settings>/projects/<root-hash>.yaml for one project
 *   person    a value of one person: <settings>/settings.yaml, targets.<target>.<field>
 *   secret    a reference only: keychain:<service>[/<account>], env:<NAME>, file:<path>
 *
 * The order: SHERPA_<TARGET>_<FIELD>[_<ENV>], then the per-project file, then machine.yaml, then the committed source of the
 * field's scope, then the pack's default, `from` or pinned tool. An identity value comes only from the record, or from the
 * environment with SHERPA_IDENTITY_OVERRIDE=1, which `target show` and G5's packet report.
 */

export const SCOPES = ["identity", "project", "machine", "person", "secret"] as const;
export type Scope = (typeof SCOPES)[number];
export type Environment = "debug" | "release";

export interface SettingDef {
  field: string;
  scope: Scope;
  type: "string" | "enum" | "path" | "secret" | "file";
  description: string;
  pattern?: string;
  values?: string[];
  perEnvironment?: boolean;
  group?: "build" | "release" | "publish";
  default?: string;
  from?: string[];
  provide?: "tool";
  flag?: string;
  unique?: boolean;
  /** A setting of one delivery form only (M17: `deliver.library.settings`); absent, a setting of the pack, which an app needs. */
  form?: "library";
}

export interface Resolved {
  target: string;
  field: string;
  scope: Scope;
  env?: Environment;
  /** The value. For a secret: absent unless asked to read it; the reference is in `reference`. */
  value?: string;
  reference?: string;
  /** Where the value came from, in words a person can find: an environment variable, a file, the record, the pack. */
  source?: string;
  /** The value came from the environment over the record (SHERPA_IDENTITY_OVERRIDE=1). */
  override?: boolean;
  problem?: string;
}

export interface SettingProblem {
  rule: string;
  file: string;
  message: string;
  severity: "error" | "warning";
}

export function settingsOf(pack: Pack): SettingDef[] {
  const own = Object.entries((pack.manifest["settings"] ?? {}) as Record<string, Obj>).map(([field, def]) => ({ field, ...(def as Omit<SettingDef, "field">) }));
  // The library form's own settings (M17): coordinates, registry, its credentials. One resolver reads them all.
  const library = ((((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["settings"] ?? {}) as Record<string, Obj>);
  return [...own, ...Object.entries(library).filter(([field]) => !own.some((d) => d.field === field)).map(([field, def]) => ({ field, ...(def as Omit<SettingDef, "field">), form: "library" as const }))];
}

export function settingOf(pack: Pack, field: string): SettingDef | undefined {
  return settingsOf(pack).find((s) => s.field === field);
}

/** SHERPA_IOS_APP_ID, SHERPA_IOS_APP_ID_RELEASE: camelCase becomes UPPER_SNAKE. */
export function envName(target: string, field: string, env?: Environment): string {
  const snake = (s: string): string => s.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/[^A-Za-z0-9]+/g, "_").toUpperCase();
  return `SHERPA_${snake(target)}_${snake(field)}${env ? `_${snake(env)}` : ""}`;
}

/** The hash that names a project in a person's settings: of its root folder, never its name. */
export function rootHash(root: string): string {
  return sha256(root).slice(7, 23);
}

export function machinePath(): string {
  return join(settingsDir(), "machine.yaml");
}

export function projectMachinePath(root: string): string {
  return join(settingsDir(), "projects", `${rootHash(root)}.yaml`);
}

function readMap(path: string): Obj {
  if (!existsSync(path)) return {};
  return (parse(readFileSync(path, "utf8")) ?? {}) as Obj;
}

/** A value written per environment as {debug, release}, or one string for both. */
function pick(value: unknown, env: Environment | undefined): string | undefined {
  if (typeof value === "string") return value;
  if (value && typeof value === "object" && env) {
    const v = (value as Obj)[env];
    return typeof v === "string" ? v : undefined;
  }
  return undefined;
}

function expandHome(value: string): string {
  return value.startsWith("~/") ? join(homedir(), value.slice(2)) : value;
}

export interface ResolveOptions {
  env?: Environment;
  /** The composition whose release record holds identity values. Default: the only one. */
  app?: string;
  /** Read a secret's value, for a command that needs it. Never for show. */
  reveal?: boolean;
  /** Reads a secret behind a reference. Replaced in tests: the default asks the OS (security on macOS). */
  secrets?: SecretReader;
}

/** The only composition of a workspace, the default of --app. */
export function defaultApp(ws: Workspace, app?: string): string | undefined {
  if (app) return app;
  const apps = ws.files.filter((f) => f.kind === "composition").map((f) => f.id);
  return apps.length === 1 ? apps[0] : undefined;
}

/**
 * Whether this run takes project-scope values from the environment (OD-19, S0-10): only with `--allow-env`. A project value is
 * a generation input, so a variable left in a shell would otherwise rewrite the generated code on one machine and not another.
 */
let allowEnv = false;
export function setAllowEnv(allowed: boolean): void {
  allowEnv = allowed;
}

/** Where a field's value is, in order, for one target. Gives the first found. */
export function resolveSetting(ws: Workspace, pack: Pack, def: SettingDef, options: ResolveOptions = {}): Resolved {
  const target = pack.target;
  const env = def.perEnvironment ? (options.env ?? "release") : undefined;
  const base: Resolved = { target, field: def.field, scope: def.scope, ...(env ? { env } : {}) };
  const found = (value: string, source: string, extra: Partial<Resolved> = {}): Resolved => {
    if (def.scope === "secret" || def.type === "secret") {
      const out: Resolved = { ...base, reference: value, source, ...extra };
      const problem = referenceProblem(value);
      if (problem) return { ...out, problem };
      if (options.reveal) {
        const read = (options.secrets ?? osSecrets)(value);
        if (read.problem) return { ...out, problem: read.problem };
        registerSecret(read.value!);
        return { ...out, value: read.value! };
      }
      return out;
    }
    const v = def.type === "path" ? expandHome(value) : value;
    if (def.pattern && !new RegExp(`^(?:${def.pattern})$`).test(v)) return { ...base, value: v, source, ...extra, problem: `${def.field} is "${v}", which does not match ${def.pattern}` };
    if (def.type === "enum" && def.values && !def.values.includes(v)) return { ...base, value: v, source, ...extra, problem: `${def.field} is "${v}", not one of ${def.values.join(", ")}` };
    return { ...base, value: v, source, ...extra };
  };

  // 1. The environment of the process: for an identity field only with the override, for a project field only with --allow-env.
  for (const name of [...(env ? [envName(target, def.field, env)] : []), envName(target, def.field)]) {
    const value = process.env[name];
    if (value === undefined || value === "") continue;
    if (def.scope === "identity" && process.env["SHERPA_IDENTITY_OVERRIDE"] !== "1") continue;
    if (def.scope === "project" && !allowEnv) continue;
    return found(value, `env ${name}`, def.scope === "identity" || def.scope === "project" ? { override: true } : {});
  }
  // 2. and 3. This person's machine: the project's own file, then machine.yaml. Never an identity value.
  if (def.scope !== "identity" && def.scope !== "project") {
    for (const [path, label] of [
      [projectMachinePath(ws.root), `${projectMachinePath(ws.root)}`],
      [machinePath(), machinePath()],
    ] as const) {
      const value = pick((readMap(path)[target] as Obj | undefined)?.[def.field], env);
      if (value !== undefined) return found(value, label);
    }
  }
  // 4. The committed source of the field's scope.
  if (def.scope === "identity") {
    const app = defaultApp(ws, options.app);
    const head = app ? recordHead(ws.root, app) : undefined;
    const value = pick((head?.targets?.[target] as Obj | undefined)?.[def.field], env);
    if (value !== undefined) return found(value, `release record of ${app}, version ${head!.version}`);
  }
  if (def.scope === "project") {
    const value = pick(((ws.config?.["settings"] as Obj | undefined)?.[target] as Obj | undefined)?.[def.field], env);
    if (value !== undefined) return found(value, `.sherpa/config.yaml settings.${target}.${def.field}`);
    const old = (((ws.config?.["adapters"] as Obj | undefined)?.[target] as Obj | undefined) ?? {})[def.field];
    if (typeof old === "string") return found(old, `.sherpa/config.yaml adapters.${target}.${def.field} (deprecated)`);
  }
  if (def.scope === "person") {
    const value = pick(((readMap(join(settingsDir(), "settings.yaml"))["targets"] as Obj | undefined)?.[target] as Obj | undefined)?.[def.field], env);
    if (value !== undefined) return found(value, join(settingsDir(), "settings.yaml"));
  }
  // 5. What the pack says when nobody set it.
  for (const from of def.from ?? []) {
    if (from.startsWith("env:")) {
      const value = process.env[from.slice(4)];
      if (value) return found(value, `env ${from.slice(4)} (the pack's default source)`);
    } else if (existsSync(expandHome(from))) return found(from, `${from} (the pack's default source)`);
  }
  if (def.provide === "tool") return { ...base, source: "tool" };
  if (def.default !== undefined) return found(def.default, "the pack's default");
  return base;
}

/** Every setting of a pack, resolved; optionally only one group. */
export function resolveAll(ws: Workspace, pack: Pack, options: ResolveOptions & { group?: string } = {}): Resolved[] {
  return settingsOf(pack)
    .filter((d) => !options.group || d.group === options.group)
    .flatMap((d) => (d.perEnvironment && !options.env ? (["debug", "release"] as const).map((env) => resolveSetting(ws, pack, d, { ...options, env })) : [resolveSetting(ws, pack, d, options)]));
}

/** What `sherpa target link` says to set a field that is missing, by scope. */
export function howToSet(target: string, def: SettingDef): string {
  const at = def.perEnvironment ? `${def.field}@<env>` : def.field;
  return `sherpa target ${def.scope === "secret" ? `secret ${target} ${def.field} --ref <keychain:|env:|file:>` : `link ${target} --set ${at}=<value>`} or ${envName(target, def.field)}`;
}

// ---------------------------------------------------------------------------------------------------------------------
// Refusals: a value in a place its scope does not allow.

/**
 * settings/out-of-scope: a machine, person or secret field in the repository (the config or the release record), or an identity
 * field in a person's machine files. config/adapters-deprecated: the old block, still read for one engine version.
 */
export function settingsProblems(ws: Workspace): SettingProblem[] {
  const out: SettingProblem[] = [];
  const config = ".sherpa/config.yaml";
  const scopeOf = (target: string, field: string): Scope | undefined => {
    const pack = ws.packs.get(target);
    return pack ? settingOf(pack, field)?.scope : undefined;
  };
  for (const [target, fields] of Object.entries((ws.config?.["settings"] ?? {}) as Record<string, Obj>)) {
    for (const field of Object.keys(fields ?? {})) {
      const scope = scopeOf(target, field);
      if (!ws.packs.get(target)) continue;
      if (scope === undefined) out.push({ rule: "settings/unknown", file: config, message: `settings.${target}.${field}: the pack ${target} declares no setting ${field}`, severity: "error" });
      else if (scope !== "project") out.push({ rule: "settings/out-of-scope", file: config, message: `settings.${target}.${field} is a ${scope} value, and the repository holds only project values: ${scope === "identity" ? "who the app belongs to is in the signed release record (sherpa target link)" : `it lives on your machine (sherpa target ${scope === "secret" ? "secret" : "link"} ${target} …)`}`, severity: "error" });
    }
  }
  const adapters = (ws.config?.["adapters"] ?? {}) as Record<string, Obj>;
  if (Object.keys(adapters).length > 0) out.push({ rule: "config/adapters-deprecated", file: config, message: "adapters is deprecated: a pack's values are settings with scopes (sherpa target show); project values move to settings.<target>, machine values to your machine settings", severity: "warning" });
  for (const [target, fields] of Object.entries(adapters)) {
    for (const field of Object.keys(fields ?? {})) {
      const scope = scopeOf(target, field);
      if (scope && scope !== "project") out.push({ rule: "settings/out-of-scope", file: config, message: `adapters.${target}.${field} is a ${scope} value, and the repository holds only project values: set it with "sherpa target link ${target} --set ${field}=…" or ${envName(target, field)}`, severity: "error" });
    }
  }
  for (const path of [machinePath(), projectMachinePath(ws.root)]) {
    for (const [target, fields] of Object.entries(readMap(path) as Record<string, Obj>)) {
      for (const field of Object.keys(fields ?? {})) {
        if (scopeOf(target, field) === "identity") out.push({ rule: "settings/out-of-scope", file: path, message: `${target}.${field} is an identity value: it is in the owner-signed release record, never in machine settings (SHERPA_IDENTITY_OVERRIDE=1 with ${envName(target, field)} overrides it for one run)`, severity: "error" });
      }
    }
  }
  return out;
}

/** pack/secret-in-argv: a command that names a secret in its arguments or its folder, where any program on the machine can read it. */
export function packSecretProblems(pack: Pack): string[] {
  const secrets = settingsOf(pack).filter((d) => d.scope === "secret" || d.type === "secret").map((d) => d.field);
  const out: string[] = [];
  const commands: [string, Obj][] = [
    ...Object.entries((pack.manifest["adapter"] ?? {}) as Record<string, Obj>),
    ...Object.entries((((pack.manifest["deliver"] as Obj | undefined)?.["app"] as Obj | undefined)?.["adapter"] ?? {}) as Record<string, Obj>),
    ...Object.entries((((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["adapter"] ?? {}) as Record<string, Obj>),
    ...asArray<Obj>(((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["checks"]).map((c) => [`check ${c["id"]}`, c] as [string, Obj]),
    ...asArray<Obj>((pack.manifest["release"] as Obj | undefined)?.["checks"]).map((c) => [`check ${c["id"]}`, c] as [string, Obj]),
  ];
  for (const [name, command] of commands) {
    const visible = JSON.stringify([command["run"], command["cwd"] ?? ""]);
    for (const m of visible.matchAll(/\{secret:(\w+)\}/g)) out.push(`the ${name} command of the pack ${pack.target} names the secret ${m[1]} in its arguments; a secret reaches a program only through env`);
    for (const field of secrets) if (new RegExp(`\\{${field}\\}`).test(visible)) out.push(`the ${name} command of the pack ${pack.target} puts the secret ${field} in its arguments; a secret reaches a program only through env, as {secret:${field}}`);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------------------------------
// Secrets, by reference.

export type SecretReader = (reference: string) => { value?: string; problem?: string };

/** Why a reference cannot be read, before trying. */
export function referenceProblem(reference: string): string | undefined {
  if (!/^(keychain|env|file|secret-service):/.test(reference)) return `"${reference.slice(0, 12)}…" is not a reference: Sherpa stores no secret, only where it is (keychain:, env:, file:)`;
  if (reference.startsWith("secret-service:")) return "secret-service: references are not read yet on this platform";
  return undefined;
}

/** The OS's readers: the macOS keychain through `security`, the environment, a file only its owner can read. */
export const osSecrets: SecretReader = (reference) => {
  const problem = referenceProblem(reference);
  if (problem) return { problem };
  const [kind, ...rest] = reference.split(":");
  const what = rest.join(":");
  if (kind === "env") {
    const value = process.env[what];
    return value ? { value } : { problem: `the environment has no ${what}` };
  }
  if (kind === "file") {
    const path = expandHome(what);
    if (!existsSync(path)) return { problem: `there is no file ${path}` };
    if ((statSync(path).mode & 0o077) !== 0) return { problem: `${path} can be read by others than its owner: chmod 600 it, or use the keychain` };
    return { value: readFileSync(path, "utf8").replace(/\r?\n$/, "") };
  }
  const [service, account] = what.split("/");
  const program = process.env["SHERPA_SECURITY"] ?? "security";
  const run = spawnSync(program, ["find-generic-password", "-s", service!, ...(account ? ["-a", account] : []), "-w"], { encoding: "utf8" });
  if (run.error) return { problem: `${program} could not start: ${run.error.message}` };
  if (run.status !== 0) return { problem: `the keychain has no item ${service}${account ? ` for ${account}` : ""}, or you did not allow the read` };
  return { value: run.stdout.replace(/\r?\n$/, "") };
};

/**
 * Stores a secret the person types into the OS's store, and gives its reference. The value never passes through Sherpa: the
 * keychain asks for it itself, and the item has an empty list of trusted programs, so every read asks the person (0140 q6).
 */
export function storeSecretByPrompt(root: string, target: string, field: string): string {
  const service = `sherpa.${target}.${field}`;
  const account = rootHash(root);
  const program = process.env["SHERPA_SECURITY"] ?? "security";
  const run = spawnSync(program, ["add-generic-password", "-U", "-s", service, "-a", account, "-T", "", "-w"], { stdio: "inherit" });
  if (run.error || run.status !== 0) throw new Error(`the keychain did not store ${field}: ${run.error?.message ?? `exit ${run.status}`}`);
  return `keychain:${service}/${account}`;
}

// ---------------------------------------------------------------------------------------------------------------------
// Writing settings that are not identity: project values in the config, the others in this person's files.

/** Writes a project value into .sherpa/config.yaml, keeping its comments. */
export function writeProjectSetting(root: string, target: string, field: string, value: string | undefined, env?: Environment): string {
  const path = join(root, ".sherpa", "config.yaml");
  const doc = parseDocument(readFileSync(path, "utf8"));
  const at = env ? ["settings", target, field, env] : ["settings", target, field];
  if (value === undefined) doc.deleteIn(at);
  else doc.setIn(at, value);
  writeText(path, doc.toString({ lineWidth: 0 }));
  return path;
}

/** Writes a machine, person or secret-reference value into this person's settings, outside the repository. */
export function writeLocalSetting(root: string, target: string, def: SettingDef, value: string | undefined, env?: Environment, perProject = false): string {
  const path = def.scope === "person" ? join(settingsDir(), "settings.yaml") : perProject || def.scope === "secret" ? projectMachinePath(root) : machinePath();
  const data = readMap(path);
  const holder = def.scope === "person" ? ((data["targets"] ??= {}) as Obj) : data;
  const fields = (holder[target] ??= {}) as Obj;
  if (value === undefined) {
    if (env && fields[def.field] && typeof fields[def.field] === "object") delete (fields[def.field] as Obj)[env];
    else delete fields[def.field];
  } else if (env) fields[def.field] = { ...(typeof fields[def.field] === "object" ? (fields[def.field] as Obj) : {}), [env]: value };
  else fields[def.field] = value;
  writeText(path, `# sherpa: this machine's settings. Never in a repository.\n${stringify(data)}`);
  return path;
}
