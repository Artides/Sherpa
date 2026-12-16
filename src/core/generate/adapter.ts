import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import { logExec, scriptedAnswer } from "./scripted-tools.js";
import { engineCommand } from "../engine.js";
import { spawnText } from "../messages.js";
import { redactKnown } from "../model/redact.js";
import { howToSet, packSecretProblems, resolveSetting, settingOf, settingsOf, settingsProblems, type Environment, type SecretReader } from "../settings.js";
import { asArray, type Obj } from "../util.js";
import type { Pack, Workspace } from "../workspace.js";
import { ensureTool, toolsOf } from "./tools.js";

export interface CommandResult {
  command: string;
  code: number | null;
  output: string;
  timedOut: boolean;
}

/** Runs a program with its arguments, with no shell. Replaced in tests. */
export type Exec = (program: string, args: string[], options: { cwd: string; timeoutMs: number; env?: Record<string, string> }) => Promise<{ code: number | null; output: string; timedOut: boolean }>;

export const realExec: Exec = (program, args, options) => {
  const call = { program, args, cwd: options.cwd, timeoutMs: options.timeoutMs, ...(options.env ? { env: options.env } : {}) };
  logExec(call);
  // A test run answers every program from a file (S7-R0-02): nothing real runs.
  const tools = process.env["SHERPA_TOOLS"];
  if (tools) return Promise.resolve(scriptedAnswer(isAbsolute(tools) ? tools : resolve(tools), call));
  return spawned(program, args, options);
};

/**
 * The same runner, stopped by a signal (0196): a step that can be cancelled runs its programs here, so that a cancellable run
 * is answered from `SHERPA_TOOLS`, logged, given its command's `env`, and worded by the engine like any other. `cancelled`
 * makes the error a cancel fails with.
 */
export function stoppableExec(signal: AbortSignal, cancelled: (message: string) => Error): Exec {
  return (program, args, options) => {
    if (signal.aborted) return Promise.reject(cancelled(`cancelled before ${program} ran`));
    const call = { program, args, cwd: options.cwd, timeoutMs: options.timeoutMs, ...(options.env ? { env: options.env } : {}) };
    logExec(call);
    const tools = process.env["SHERPA_TOOLS"];
    if (tools) return Promise.resolve(scriptedAnswer(isAbsolute(tools) ? tools : resolve(tools), call));
    return new Promise((done, fail) => {
      let output = "";
      let timedOut = false;
      const child = spawn(program, args, { cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"], ...(options.env ? { env: { ...process.env, ...options.env } } : {}) });
      const stop = () => {
        child.kill("SIGTERM");
        fail(cancelled(`cancelled while ${program} ran`));
      };
      signal.addEventListener("abort", stop, { once: true });
      const timer = setTimeout(() => {
        timedOut = true;
        child.kill("SIGKILL");
      }, options.timeoutMs);
      child.stdout.on("data", (d) => (output += d));
      child.stderr.on("data", (d) => (output += d));
      child.on("error", (error) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", stop);
        done({ code: null, output: spawnText(program, error), timedOut });
      });
      child.on("close", (code) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", stop);
        done({ code, output, timedOut });
      });
    });
  };
}

const spawned: Exec = (program, args, options) =>
  new Promise((done) => {
    let output = "";
    let timedOut = false;
    const child = spawn(program, args, { cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"], ...(options.env ? { env: { ...process.env, ...options.env } } : {}) });
    const timer = setTimeout(() => {
      timedOut = true;
      child.kill("SIGKILL");
    }, options.timeoutMs);
    child.stdout.on("data", (d) => (output += d));
    child.stderr.on("data", (d) => (output += d));
    child.on("error", (error) => {
      clearTimeout(timer);
      done({ code: null, output: spawnText(program, error), timedOut });
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      done({ code, output, timedOut });
    });
  });

/**
 * The commands of a pack, with the places of this project filled in. A `{field}` is a setting the pack declares, resolved by
 * scope (M16, 0141): the environment, this machine's settings, the release record or the config, then the pack's default or its
 * pinned tool. A secret reaches a program only through the command's `env`, as `{secret:<field>}`, and never its arguments.
 */
export class Adapter {
  private readonly values: Record<string, string | undefined>;
  /** The environment the commands build for: debug, unless a release command asks for release. */
  env: Environment = "debug";
  secrets?: SecretReader;
  /** The delivery form whose commands come first when two forms name one the same (M17: `declared`, `package`). */
  form?: string;

  constructor(
    private readonly ws: Workspace,
    private readonly pack: Pack,
    private readonly exec: Exec = realExec,
  ) {
    const root = resolve(ws.root, pack.manifest["root"] as string);
    const work = resolve(ws.root, ".sherpa", "cache", "build", pack.target);
    // {node}: the program that runs the engine, for a pack's scripts that read what a tool made (M16).
    // {project}: the repository, for a library's staging, which copies the modules people own from where they are (M17).
    this.values = { root, work, pack: resolve(pack.dir), node: process.execPath, project: resolve(ws.root) };
  }

  /** A command of the pack: its own adapter's, or one of a delivery form's (`deliver.app.adapter`). */
  private command(name: string): Obj | undefined {
    const own = (this.pack.manifest["adapter"] as Obj | undefined)?.[name] as Obj | undefined;
    if (own) return own;
    const forms = (this.pack.manifest["deliver"] ?? {}) as Obj;
    const preferred = this.form ? (((forms[this.form] as Obj | undefined)?.["adapter"] as Obj | undefined)?.[name] as Obj | undefined) : undefined;
    if (preferred && Array.isArray(preferred["run"])) return preferred;
    for (const form of Object.values(forms)) {
      const found = ((form as Obj | undefined)?.["adapter"] as Obj | undefined)?.[name] as Obj | undefined;
      if (found && typeof found === "object" && Array.isArray(found["run"])) return found;
    }
    return undefined;
  }

  has(name: string): boolean {
    return this.command(name) !== undefined;
  }

  /** The value of a `{key}`: a place of the project, a value given, or a setting of the pack. Undefined when nobody set it. */
  private async valueOf(key: string, name: string): Promise<string | undefined> {
    if (this.values[key] !== undefined) return this.values[key];
    const def = settingOf(this.pack, key);
    if (def) {
      if (def.scope === "secret" || def.type === "secret") throw new Error(`the ${name} command of the pack ${this.pack.target} names the secret ${key} in its arguments; a secret reaches a program only through env (pack/secret-in-argv)`);
      const found = resolveSetting(this.ws, this.pack, def, { env: this.env });
      if (found.problem) throw new Error(`the ${name} command of the pack ${this.pack.target}: ${found.problem} (from ${found.source})`);
      if (found.value !== undefined) return found.value;
      if (def.provide === "tool") {
        const pin = toolsOf(this.pack)[key];
        if (!pin) throw new Error(`the setting ${key} of the pack ${this.pack.target} is provided by a tool the pack does not pin`);
        return (await ensureTool(key, pin, { exec: this.exec })).path;
      }
      return undefined;
    }
    // A value of the deprecated adapters block that the pack does not declare: read for one engine version (0141).
    const old = ((this.ws.config?.["adapters"] as Obj | undefined)?.[this.pack.target] as Obj | undefined)?.[key];
    if (typeof old === "string") return old.startsWith("~/") ? join(homedir(), old.slice(2)) : old;
    return undefined;
  }

  /** `{files}` alone as an argument becomes one argument per file. */
  async run(name: string, extra: Record<string, string> = {}, files: string[] = []): Promise<CommandResult> {
    const command = this.command(name);
    if (!command) throw new Error(`the pack ${this.pack.target} has no ${name} command`);
    return this.runCommand(name, command, extra, files);
  }

  /** One of the pack's release checks (G5's local layer, 0147). */
  async runCheck(check: Obj, extra: Record<string, string> = {}): Promise<CommandResult> {
    return this.runCommand(`check ${check["id"]}`, check, extra, []);
  }

  private async runCommand(name: string, command: Obj, extra: Record<string, string>, files: string[]): Promise<CommandResult> {
    // A value in a place its scope does not allow is refused before anything runs (0141).
    const refused = settingsProblems(this.ws).filter((p) => p.severity === "error" && (p.message.startsWith(`settings.${this.pack.target}.`) || p.message.startsWith(`adapters.${this.pack.target}.`) || p.message.startsWith(`${this.pack.target}.`)));
    if (refused.length > 0) throw new Error(refused.map((p) => `${p.rule}: ${p.message}`).join("; "));
    const secretsInArgs = packSecretProblems(this.pack);
    if (secretsInArgs.length > 0) throw new Error(secretsInArgs.map((m) => `pack/secret-in-argv: ${m}`).join("; "));
    // `{fileList}` is the files in one argument, separated by commas.
    const given: Record<string, string> = { ...extra, fileList: files.join(",") };
    const wanted = new Set([...JSON.stringify([command["run"], command["cwd"] ?? ""]).matchAll(/\{(\w+)\}/g)].map((m) => m[1]!));
    const values: Record<string, string> = { ...given };
    for (const key of wanted) {
      if (values[key] !== undefined) continue;
      const value = await this.valueOf(key, name);
      if (value !== undefined) values[key] = value;
    }
    const fill = (text: string): string =>
      text.replace(/\{(\w+)\}/g, (whole, key: string) => {
        if (values[key] === undefined) {
          const def = settingOf(this.pack, key);
          throw new Error(`the ${name} command of the pack ${this.pack.target} needs {${key}}; ${def ? `set it with ${howToSet(this.pack.target, def)}` : `the pack declares no setting ${key}`}`);
        }
        return values[key] ?? whole;
      });
    // `{files}` is the files, one argument each; `{sherpa}` is the running engine's command line (S7-R0-11).
    const [program, ...args] = asArray<string>(command["run"]).flatMap((arg) => (arg === "{files}" ? files : arg === "{sherpa}" ? engineCommand() : [fill(arg)]));
    const cwd = fill((command["cwd"] as string | undefined) ?? "{root}");
    // The command's environment: settings by name, and secrets, read now, only here.
    const env: Record<string, string> = {};
    for (const [variable, text] of Object.entries((command["env"] ?? {}) as Record<string, string>)) {
      let out = text;
      for (const m of text.matchAll(/\{secret:(\w+)\}/g)) {
        const def = settingOf(this.pack, m[1]!);
        if (!def) throw new Error(`the ${name} command of the pack ${this.pack.target} names the secret ${m[1]}, which the pack does not declare`);
        const found = resolveSetting(this.ws, this.pack, def, { env: this.env, reveal: true, ...(this.secrets ? { secrets: this.secrets } : {}) });
        if (found.value === undefined) throw new Error(`the ${name} command of the pack ${this.pack.target} needs the secret ${m[1]}: ${found.problem ?? `set where it is with ${howToSet(this.pack.target, def)}`}`);
        out = out.replace(m[0], found.value);
      }
      for (const m of out.matchAll(/\{(\w+)\}/g)) {
        const value = values[m[1]!] ?? (await this.valueOf(m[1]!, name));
        if (value === undefined) throw new Error(`the ${name} command of the pack ${this.pack.target} needs {${m[1]}} in its environment`);
        out = out.replace(m[0], value);
      }
      env[variable] = out;
    }
    mkdirSync(this.values["work"]!, { recursive: true });
    const result = await this.exec(program!, args, { cwd, timeoutMs: ((command["timeoutSeconds"] as number | undefined) ?? 900) * 1000, ...(Object.keys(env).length > 0 ? { env } : {}) });
    return { command: [program, ...args].join(" "), ...result, output: redactKnown(result.output) };
  }

  /** Every setting the pack declares, for show and check. */
  get settings() {
    return settingsOf(this.pack);
  }

  get root(): string {
    return this.values["root"]!;
  }

  path(...parts: string[]): string {
    return join(this.root, ...parts);
  }
}

export interface Problem {
  /** Under the root of the pack when the tool named a file there. */
  file?: string;
  line?: number;
  message: string;
}

export interface Reading {
  sources: RegExp;
  problems: RegExp[];
  test: RegExp;
  passed: string;
  public: RegExp;
  import: RegExp;
  dependency?: RegExp;
  dependencyFiles?: RegExp;
  moduleImport: string;
}

/** How a pack says its code and its tools' output are read. A pack without `read` cannot generate. */
export function readingOf(pack: Pack): Reading {
  const read = pack.manifest["read"] as Obj | undefined;
  if (!read) throw new Error(`the pack ${pack.target} does not say how its tools are read (read)`);
  return {
    sources: new RegExp(read["sources"]),
    problems: asArray<string>(read["problems"]).map((p) => new RegExp(p)),
    test: new RegExp(read["test"], "gm"),
    passed: (read["passed"] as string | undefined) ?? "passed",
    public: new RegExp(read["public"], "gm"),
    import: new RegExp(read["import"], "gm"),
    ...(read["dependency"] ? { dependency: new RegExp(read["dependency"], "g") } : {}),
    ...(read["dependencyFiles"] ? { dependencyFiles: new RegExp(read["dependencyFiles"]) } : {}),
    moduleImport: (read["moduleImport"] as string | undefined) ?? "{Module}",
  };
}

/** What a compiler, a linter or a test run complained about, from its output. Lines that say the same are kept once. */
export function problemsOf(output: string, root: string, reading: Reading): Problem[] {
  const seen = new Set<string>();
  const problems: Problem[] = [];
  const real = root.replace(/^\/private/, "");
  for (const line of output.split("\n")) {
    const m = reading.problems.map((p) => p.exec(line.trim())).find((x) => x !== null);
    if (!m?.groups?.["message"]) continue;
    const file = m.groups["file"]?.replace(/^file:\/\//, "").replace(/^\/private/, "");
    const problem: Problem = { ...(file ? { file: file.startsWith(`${real}/`) ? file.slice(real.length + 1) : file } : {}), ...(m.groups["line"] ? { line: Number(m.groups["line"]) } : {}), message: m.groups["message"] };
    const key = `${problem.file}:${problem.line}:${problem.message}`;
    if (!seen.has(key)) problems.push(problem);
    seen.add(key);
  }
  return problems;
}

/** The names of the tests a run executed and whether each passed. */
export function testsOf(output: string, reading: Reading): { name: string; passed: boolean }[] {
  const tests = new Map<string, boolean>();
  for (const m of output.matchAll(reading.test)) tests.set(m.groups!["name"]!, m.groups!["result"] === reading.passed);
  return [...tests].map(([name, passed]) => ({ name, passed }));
}

export function linesWith(output: string, marker: string): string[] {
  return output.split("\n").flatMap((line) => {
    const at = line.indexOf(marker);
    return at >= 0 ? [line.slice(at + marker.length)] : [];
  });
}
