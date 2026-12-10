import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { asArray, type Obj } from "../util.js";
import type { Pack, Workspace } from "../workspace.js";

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
  private readonly values: Record<string, string>;

  constructor(
    private readonly ws: Workspace,
    private readonly pack: Pack,
    private readonly exec: Exec = realExec,
  ) {
    const root = resolve(ws.root, pack.manifest["root"] as string);
    const work = resolve(ws.root, ".sherpa", "cache", "build", pack.target);
    const settings = ((ws.config?.["adapters"] as Obj | undefined)?.[pack.target] ?? {}) as Record<string, string>;
    this.values = { root, work, pack: resolve(pack.dir), ...settings };
  }

  has(name: string): boolean {
    return (this.pack.manifest["adapter"] as Obj)[name] !== undefined;
  }

  /** `{files}` alone as an argument becomes one argument per file. */
  async run(name: string, extra: Record<string, string> = {}, files: string[] = []): Promise<CommandResult> {
    const command = (this.pack.manifest["adapter"] as Obj)[name] as Obj | undefined;
    if (!command) throw new Error(`the pack ${this.pack.target} has no ${name} command`);
    const values = { ...this.values, ...extra };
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

/** What a compiler, a linter or a test run complained about, from its output. Lines that say the same are kept once. */
export function problemsOf(output: string, root: string): Problem[] {
  const seen = new Set<string>();
  const problems: Problem[] = [];
  const real = root.replace(/^\/private/, "");
  for (const line of output.split("\n")) {
    const m = /^(\/[^:\n]+):(\d+)(?::\d+)?: (?:error|warning: \[[A-Za-z]+\]|warning): (.*)$/.exec(line.trim());
    const failed = /^(?:xcodebuild: )?error: (.*)$/.exec(line.trim());
    let problem: Problem | undefined;
    if (m && !/: warning: (?!\[)/.test(line)) {
      const path = m[1]!.replace(/^\/private/, "");
      problem = { ...(path.startsWith(real) ? { file: path.slice(real.length + 1) } : { file: m[1]! }), line: Number(m[2]), message: m[3]! };
    } else if (failed) problem = { message: failed[1]! };
    if (!problem) continue;
    const key = `${problem.file}:${problem.line}:${problem.message}`;
    if (!seen.has(key)) problems.push(problem);
    seen.add(key);
  }
  return problems;
}

/** The names of the tests a run executed and whether each passed, from XCTest's lines. */
export function testsOf(output: string): { name: string; passed: boolean }[] {
  const tests = new Map<string, boolean>();
  for (const m of output.matchAll(/Test Case '-\[\S+ (\w+)\]' (passed|failed)/g)) tests.set(m[1]!, m[2] === "passed");
  return [...tests].map(([name, passed]) => ({ name, passed }));
}

export function linesWith(output: string, marker: string): string[] {
  return output.split("\n").flatMap((line) => {
    const at = line.indexOf(marker);
    return at >= 0 ? [line.slice(at + marker.length)] : [];
  });
}
