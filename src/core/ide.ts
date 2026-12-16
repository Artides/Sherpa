import { existsSync, lstatSync, readFileSync, readdirSync, realpathSync, statSync } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";
import { changesDir } from "./backport/change.js";
import { Paths, listFiles, readLines } from "./store.js";
import { sha256, type Obj, compareText } from "./util.js";
import { Workspace } from "./workspace.js";
import { floorsLayer } from "./gates/g5.js";
import { loadApprovals } from "./gates/approvals.js";

/**
 * What an IDE reads from the engine (M15): versions of artifacts, files of the project, and the stamps by which the server tells
 * a client that something changed. Nothing here writes.
 */

/** Larger files are not sent over the server: the IDE opens them from the disk. */
export const MAX_READ = 4 * 1024 * 1024;

/** `sha256:` of a file's bytes, or null when it is absent. */
export function versionOfFile(root: string, rel: string): string | null {
  const path = join(root, rel);
  return existsSync(path) && statSync(path).isFile() ? sha256(readFileSync(path)) : null;
}

/**
 * The file that holds an artifact, relative to the root: an IR (by ID, or `<IR>@<target>` for its code at G3), a brief, a change.
 * Undefined when nothing holds it.
 */
export function artifactFile(root: string, artifact: string, ws: Workspace = Workspace.load(root)): string | undefined {
  if (/^CH-\d+$/.test(artifact)) return relative(root, join(changesDir(root), `${artifact}.yaml`));
  const ir = ws.file(artifact.split("@")[0]!);
  if (ir) return ir.path;
  const brief = new Paths(root).brief(artifact);
  return existsSync(brief) ? relative(root, brief) : undefined;
}

/** The version of an artifact: the version of the file that holds it, or null. */
export function artifactVersion(root: string, artifact: string): string | null {
  const file = artifactFile(root, artifact);
  return file ? versionOfFile(root, file) : null;
}

/** Why a path may not be read over the server, or nothing. Relative paths are of the root. */
function refusedPath(root: string, given: string): { path: string; rel: string } {
  const path = isAbsolute(given) ? given : resolve(root, given);
  const rel = relative(root, path);
  if (rel === "" || rel.startsWith("..") || isAbsolute(rel)) throw new Error(`${given} is not under the project's root`);
  const parts = rel.split(sep);
  if (parts[0] === ".git") throw new Error(`${given} is in .git: the server does not read the repository's own store`);
  if (parts[0] === ".sherpa" && parts[1] === "cache") throw new Error(`${given} is in the engine's cache, which is per machine`);
  if (!existsSync(path)) throw new Error(`there is no file ${rel}`);
  // A link may point anywhere: what it points at must be under the root too.
  const real = realpathSync(path);
  const realRel = relative(realpathSync(root), real);
  if (realRel.startsWith("..") || isAbsolute(realRel)) throw new Error(`${rel} is a link to a file outside the project's root`);
  if (lstatSync(path).isDirectory() || !statSync(path).isFile()) throw new Error(`${rel} is not a file`);
  return { path, rel };
}

/** A file of the project, as an IDE shows it: its text (or base64 when it is not text), its version and its size. */
export function readProjectFile(root: string, given: string): { path: string; version: string; size: number; encoding: "utf8" | "base64"; text: string } {
  const { path, rel } = refusedPath(root, given);
  const size = statSync(path).size;
  if (size > MAX_READ) throw new Error(`${rel} has ${size} bytes, more than the ${MAX_READ} the server sends; open it from the disk`);
  const bytes = readFileSync(path);
  const binary = bytes.includes(0);
  return { path: rel, version: sha256(bytes), size, encoding: binary ? "base64" : "utf8", text: binary ? bytes.toString("base64") : bytes.toString("utf8") };
}

/** The folders of `.sherpa/` the server does not watch: per machine, or written at every model call. */
const UNWATCHED = new Set(["cache", "runs", ".lock"]);

/** A cheap stamp of every file the server watches (`.sherpa/` but its caches and run logs), by path relative to the root. */
export function stampsOf(root: string): Map<string, string> {
  const out = new Map<string, string>();
  const dir = join(root, ".sherpa");
  const visit = (abs: string, depth: number): void => {
    if (!existsSync(abs)) return;
    for (const name of readdirSync(abs)) {
      if ((depth === 0 && UNWATCHED.has(name)) || name.endsWith(".sherpa-tmp")) continue;
      const child = join(abs, name);
      const stat = statSync(child, { throwIfNoEntry: false });
      if (!stat) continue;
      if (stat.isDirectory()) visit(child, depth + 1);
      else if (stat.isFile()) out.set(relative(root, child), `${stat.mtimeMs}:${stat.size}`);
    }
  };
  visit(dir, 0);
  return out;
}

/** The paths whose stamp changed, appeared or went away. */
export function changedStamps(before: Map<string, string>, after: Map<string, string>): string[] {
  const out: string[] = [];
  for (const [path, stamp] of after) if (before.get(path) !== stamp) out.push(path);
  for (const path of before.keys()) if (!after.has(path)) out.push(path);
  return out.sort();
}

/** The last run of each gate on each artifact, from the run logs. */
export function lastGates(root: string): Obj[] {
  const last = new Map<string, Obj>();
  for (const entry of listFiles(join(root, ".sherpa", "runs"), ".jsonl").flatMap(readLines)) {
    if (entry["event"] !== "gate") continue;
    const key = `${entry["gate"]} ${entry["artifact"]}`;
    const seen = last.get(key);
    if (!seen || String(seen["at"]) <= String(entry["at"])) last.set(key, entry);
  }
  return [...last.values()]
    .map((e) => ({ gate: e["gate"], artifact: e["artifact"], status: e["status"], at: e["at"], run: e["run"] }))
    .sort((a, b) => compareText(`${a.gate} ${a.artifact}`, `${b.gate} ${b.artifact}`));
}

/** Every findings file of the project: gate, artifact and its findings. */
export function allFindings(root: string): { gate: string; artifact: string; path: string; findings: Obj[] }[] {
  const dir = join(root, ".sherpa", "findings");
  return listFiles(dir, ".yaml").map((path) => {
    const name = path.slice(dir.length + 1, -".yaml".length);
    const dash = name.indexOf("-");
    return { gate: name.slice(0, dash), artifact: name.slice(dash + 1), path: relative(root, path), findings: [] as Obj[] };
  });
}

/**
 * The deadlines of an app's release, for the periodic check of `serve` (M16's event `release`): store floors that are past or
 * within 90 days, and signing material (certificates, profiles) that G5's last approval says expires within 30 days. Pure: no
 * tool runs, nothing is fetched.
 */
export function releaseDeadlines(root: string, now: Date): Obj[] {
  const ws = Workspace.load(root);
  const out: Obj[] = [];
  for (const pack of ws.packs.values()) {
    if (!(pack.manifest["deliver"] as Obj | undefined)?.["app"]) continue;
    for (const d of floorsLayer(pack, now)) out.push({ kind: "floor", target: pack.target, rule: d.ruleId, severity: d.severity, message: d.message });
  }
  const soon = new Date(now.getTime() + 30 * 86_400_000).toISOString().slice(0, 10);
  for (const a of loadApprovals(root).filter((x) => x.gate === "G5")) {
    const expires = a.packet?.["expires"];
    if (typeof expires === "string" && expires.slice(0, 10) <= soon) out.push({ kind: "signing", artifact: a.artifact, approval: a.id, expires, message: `the signing material G5 approved for ${a.artifact} is valid until ${expires}` });
  }
  return out;
}
