import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative } from "node:path";
import { parse, stringify } from "yaml";
import { canonicalJson } from "../util.js";

/**
 * Tool recordings for an engine run as a process (S7-R0-02, 0190). With `SHERPA_TOOLS=<file>`, every program the engine
 * would run (Xcode, Gradle, a pack's script) is answered from the file instead, so a spawned `sherpa` or `sherpa serve`
 * reaches G3, G4 and G5 with no platform tool. A program with no answer fails (exit 127): nothing real runs and nothing is
 * made up. With `SHERPA_EXEC_LOG=<file>`, every program the engine runs, scripted or real, is one canonical-JSON line.
 *
 * In both files, the project's root is written `{root}` and this Node `{node}`, so that a recording made in one copy of a
 * project answers in another, and two engines' logs compare.
 */
export interface ToolAnswer {
  /** The program, as the engine names it (`xcodebuild`, `/usr/bin/env`, `{node}`). */
  program: string;
  /** The arguments, exactly; or `argsMatch`, a regular expression over the arguments joined by spaces. */
  args?: string[];
  argsMatch?: string;
  /** The folder it runs in, relative to the root; any folder when absent. */
  cwd?: string;
  exit: number | null;
  output?: string;
  /** Files the program writes, relative to the root, with their text. */
  files?: Record<string, string>;
  timedOut?: boolean;
}

export interface ToolsFile {
  answers: ToolAnswer[];
}

export interface ExecCall {
  program: string;
  args: string[];
  cwd: string;
  timeoutMs: number;
  env?: Record<string, string>;
}

let root: string | undefined;
let loaded: { file: string; answers: ToolAnswer[]; used: Set<number> } | undefined;

/** The project the scripted tools and the exec log write paths relative to. Set by the CLI from `--root`. */
export function setToolsRoot(path: string): void {
  root = path;
}

/** Why `SHERPA_TOOLS` is refused on this run, or nothing: it is a test facility, accepted only with a recording, like `--now`. */
export function toolsRefusal(env: NodeJS.ProcessEnv = process.env): string | undefined {
  if (env["SHERPA_TOOLS"] && !env["SHERPA_RECORDING"]) return "SHERPA_TOOLS is a test facility: it is accepted only with SHERPA_RECORDING set (the models answered from a recording)";
  return undefined;
}

const toRoot = (text: string): string => {
  let out = text.split(process.execPath).join("{node}");
  if (root) out = out.split(root).join("{root}");
  return out;
};
const fromRoot = (text: string): string => (root ? text.split("{root}").join(root) : text).split("{node}").join(process.execPath);

/** A call as the files write it: the root and Node named, the folder relative to the root. */
export function portable(call: ExecCall): ExecCall {
  const cwd = root && isAbsolute(call.cwd) ? relative(root, call.cwd) || "." : call.cwd;
  return { program: toRoot(call.program), args: call.args.map(toRoot), cwd: toRoot(cwd), timeoutMs: call.timeoutMs, ...(call.env ? { env: Object.fromEntries(Object.entries(call.env).map(([k, v]) => [k, toRoot(v)])) } : {}) };
}

/** Appends the call to `SHERPA_EXEC_LOG`, when it is set. */
export function logExec(call: ExecCall): void {
  const file = process.env["SHERPA_EXEC_LOG"];
  if (!file) return;
  appendFileSync(file, `${canonicalJson(portable(call))}\n`);
}

function answersOf(file: string): { answers: ToolAnswer[]; used: Set<number> } {
  if (loaded?.file !== file) {
    const data = parse(readFileSync(file, "utf8")) as ToolsFile | null;
    loaded = { file, answers: data?.answers ?? [], used: new Set() };
  }
  return loaded;
}

/**
 * The answer of the tools file to a call. Answers are taken in order: the first one that matches and was not used yet, or,
 * when every match was used, the last match again (a check that runs the same build twice gets the same answer).
 */
export function scriptedAnswer(file: string, call: ExecCall): { code: number | null; output: string; timedOut: boolean } {
  const { answers, used } = answersOf(file);
  const p = portable(call);
  const matches = answers
    .map((a, i) => [a, i] as const)
    .filter(([a]) => a.program === p.program && (a.cwd === undefined || a.cwd === p.cwd) && (a.args ? canonicalJson(a.args) === canonicalJson(p.args) : a.argsMatch ? new RegExp(a.argsMatch).test(p.args.join(" ")) : true));
  const pick = matches.find(([, i]) => !used.has(i)) ?? matches.at(-1);
  if (!pick) return { code: 127, output: `SHERPA_TOOLS has no answer for ${p.program} ${p.args.join(" ")} in ${p.cwd}`, timedOut: false };
  const [answer, index] = pick;
  used.add(index);
  for (const [path, text] of Object.entries(answer.files ?? {})) {
    const at = fromRoot(isAbsolute(path) || path.startsWith("{root}") ? path : join("{root}", path));
    mkdirSync(dirname(at), { recursive: true });
    writeFileSync(at, fromRoot(text));
  }
  return { code: answer.exit, output: fromRoot(answer.output ?? ""), timedOut: answer.timedOut ?? false };
}

/**
 * The export of what in-process stand-ins served (S7-R0-03): with `SHERPA_RECORD_SERVED=<folder>`, the tool stand-ins of a
 * test append each answer to `<folder>/tools.yaml`, and the scripted provider its answers to `<folder>/recording.yaml`, so
 * that a test's answers, even those it computes, replay through the CLI on either engine. A test device, deleted at cutover.
 */
export function recordServedTool(call: ExecCall, result: { code: number | null; output: string; timedOut: boolean }, files: Record<string, string> = {}): void {
  const dir = process.env["SHERPA_RECORD_SERVED"];
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  const path = join(dir, "tools.yaml");
  const data = (existsSync(path) ? (parse(readFileSync(path, "utf8")) as ToolsFile) : undefined) ?? { answers: [] };
  const p = portable(call);
  data.answers.push({ program: p.program, args: p.args, cwd: p.cwd, exit: result.code, output: toRoot(result.output), ...(Object.keys(files).length > 0 ? { files: Object.fromEntries(Object.entries(files).map(([k, v]) => [toRoot(k), toRoot(v)])) } : {}), ...(result.timedOut ? { timedOut: true } : {}) });
  writeFileSync(path, stringify(data, { lineWidth: 0 }));
}

/** Forgets the loaded tools file (for tests). */
export function resetScriptedTools(): void {
  loaded = undefined;
  root = undefined;
}
