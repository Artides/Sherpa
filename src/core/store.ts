import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { stringify } from "yaml";
import type { Diagnostic } from "./diagnostics.js";
import { SourceDocument } from "./ir/document.js";
import { validateAgainst } from "./ir/validate.js";
import type { Obj } from "./util.js";

/** Where the engine keeps each thing under `.sherpa/`. All state is in these files. */
export class Paths {
  constructor(readonly root: string) {}
  get dir(): string {
    return join(this.root, ".sherpa");
  }
  brief(id: string): string {
    return join(this.dir, "briefs", `${id}.brief.yaml`);
  }
  interview(id: string): string {
    return join(this.dir, "briefs", `${id}.interview.yaml`);
  }
  decisions(log: string): string {
    return join(this.dir, "decisions", `${log}.yaml`);
  }
  findings(gate: string, artifact: string): string {
    return join(this.dir, "findings", `${gate}-${artifact}.yaml`);
  }
  approvals(): string {
    return join(this.dir, "approvals");
  }
  run(runId: string): string {
    return join(this.dir, "runs", `${runId}.jsonl`);
  }
  callCache(key: string): string {
    return join(this.dir, "cache", "calls", `${key}.json`);
  }
  frozen(id: string, version: string): string {
    return join(this.dir, "ir", "frozen", id, `${version}.yaml`);
  }
  frozenDir(id: string): string {
    return join(this.dir, "ir", "frozen", id);
  }
  tests(id: string, version: string): string {
    return join(this.dir, "tests", id, version);
  }
  view(fileName: string): string {
    return join(this.dir, "views", fileName.replace(/\.yaml$/, ".md"));
  }
  sources(): string {
    return join(this.dir, "sources");
  }
}

export function ensureDir(path: string): void {
  mkdirSync(path, { recursive: true });
}

/** A hook between a file's temporary write and its rename, for tests that make a write fail there (S1-04). */
let beforeRename: ((path: string) => void) | undefined;
export function setBeforeRename(hook?: (path: string) => void): void {
  beforeRename = hook;
}

/**
 * Writes a file whole or not at all (S1-04): the bytes go to a temporary file beside it, which is then renamed over it. A
 * process that dies part way leaves the old file, never a truncated one.
 */
export function writeText(path: string, text: string | Uint8Array): void {
  ensureDir(dirname(path));
  const temp = join(dirname(path), `.${basename(path)}.${process.pid}.sherpa-tmp`);
  writeFileSync(temp, text);
  try {
    beforeRename?.(path);
    renameSync(temp, path);
  } catch (error) {
    rmSync(temp, { force: true });
    throw error;
  }
}

export function writeYaml(path: string, data: unknown, comment?: string): void {
  writeText(path, (comment ? `# ${comment}\n` : "") + stringify(data, { lineWidth: 0, flowCollectionPadding: false }));
}

export function appendLine(path: string, record: unknown): void {
  ensureDir(dirname(path));
  appendFileSync(path, JSON.stringify(record) + "\n");
}

export function readLines(path: string): Obj[] {
  if (!existsSync(path)) return [];
  return readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line) as Obj);
}

export interface Loaded {
  source: SourceDocument;
  data: Obj;
  diagnostics: Diagnostic[];
}

/** A YAML file of the store, checked against its schema. Undefined when the file is not there. */
export function readYaml(root: string, path: string, schema: string): Loaded | undefined {
  if (!existsSync(path)) return undefined;
  const rel = path.startsWith(root) ? path.slice(root.length).replace(/^\//, "") : path;
  const source = new SourceDocument(rel, readFileSync(path, "utf8"));
  return { source, data: source.data ?? {}, diagnostics: validateAgainst(source, schema) };
}

export function listFiles(dir: string, suffix: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => name.endsWith(suffix))
    .sort()
    .map((name) => join(dir, name));
}
