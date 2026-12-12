import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { asArray, type Obj } from "../util.js";
import type { Pack, Workspace } from "../workspace.js";
import { ensureGradle } from "./gradle.js";

export interface CommandResult {
  command: string;
  code: number | null;
  output: string;
  timedOut: boolean;
}

/** Runs a program with its arguments, with no shell. Replaced in tests. */
export type Exec = (program: string, args: string[], options: { cwd: string; timeoutMs: number }) => Promise<{ code: number | null; output: string; timedOut: boolean }>;

export const realExec: Exec = (program, args, options) =>
  new Promise((done) => {
    let output = "";
    let timedOut = false;
    const child = spawn(program, args, { cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"] });
    const timer = setTimeout(() => {
      timedOut = true;
      child.kill("SIGKILL");
    }, options.timeoutMs);
    child.stdout.on("data", (d) => (output += d));
    child.stderr.on("data", (d) => (output += d));
    child.on("error", (error) => {
      clearTimeout(timer);
      done({ code: null, output: `${program} could not start: ${error.message}`, timedOut });
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      done({ code, output, timedOut });
    });
  });

/** The build, test, lint and format commands of a pack, with the places of this project filled in. */
export class Adapter {
  private readonly values: Record<string, string | undefined>;

  constructor(
    private readonly ws: Workspace,
    private readonly pack: Pack,
    private readonly exec: Exec = realExec,
  ) {
    const root = resolve(ws.root, pack.manifest["root"] as string);
    const work = resolve(ws.root, ".sherpa", "cache", "build", pack.target);
    // A setting that starts with ~/ is under the home folder of whoever runs the engine, so a project's configuration can name a tool there.
    const settings = Object.fromEntries(Object.entries(((ws.config?.["adapters"] as Obj | undefined)?.[pack.target] ?? {}) as Record<string, string>).map(([key, value]) => [key, typeof value === "string" && value.startsWith("~/") ? join(homedir(), value.slice(2)) : String(value)]));
    this.values = { root, work, pack: resolve(pack.dir), ...settings };
  }

  has(name: string): boolean {
    return (this.pack.manifest["adapter"] as Obj)[name] !== undefined;
  }

  /** `{files}` alone as an argument becomes one argument per file. */
  async run(name: string, extra: Record<string, string> = {}, files: string[] = []): Promise<CommandResult> {
    const command = (this.pack.manifest["adapter"] as Obj)[name] as Obj | undefined;
    if (!command) throw new Error(`the pack ${this.pack.target} has no ${name} command`);
    // `{gradle}` that the config does not set is the Gradle the pack pins, downloaded by the engine into the user's cache (0082).
    const pinned = ((this.pack.manifest["platform"] as Obj | undefined)?.["gradle"]) as string | undefined;
    if (this.values["gradle"] === undefined && pinned && JSON.stringify(command).includes("{gradle}")) this.values["gradle"] = (await ensureGradle(pinned, { exec: this.exec })).path;
    // `{fileList}` is the files in one argument, separated by commas.
    const values: Record<string, string> = { ...this.values, ...extra, fileList: files.join(",") };
    const fill = (text: string): string =>
      text.replace(/\{(\w+)\}/g, (whole, key: string) => {
        if (values[key] === undefined) throw new Error(`the ${name} command of the pack ${this.pack.target} needs {${key}}; set adapters.${this.pack.target}.${key} in .sherpa/config.yaml`);
        return values[key] ?? whole;
      });
    const [program, ...args] = asArray<string>(command["run"]).flatMap((arg) => (arg === "{files}" ? files : [fill(arg)]));
    const cwd = fill((command["cwd"] as string | undefined) ?? "{root}");
    mkdirSync(values["work"]!, { recursive: true });
    const result = await this.exec(program!, args, { cwd, timeoutMs: ((command["timeoutSeconds"] as number | undefined) ?? 900) * 1000 });
    return { command: [program, ...args].join(" "), ...result };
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
