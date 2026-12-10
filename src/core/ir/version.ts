import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { buildVectors, vectorOutputs } from "../interpreter/vectors.js";
import { Paths } from "../store.js";
import { asArray, compareVersions, hashOf, satisfies, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { irHash, snapshotOf } from "./link.js";

export type Level = "patch" | "minor" | "major";

export function parts(version: string): [number, number, number] {
  return version.split(".").map(Number) as [number, number, number];
}

export function bumped(version: string, level: Level): string {
  const [major, minor, patch] = parts(version);
  return level === "major" ? `${major + 1}.0.0` : level === "minor" ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`;
}

export function levelBetween(from: string, to: string): Level {
  const [a, b] = [parts(from), parts(to)];
  return a[0] !== b[0] ? "major" : a[1] !== b[1] ? "minor" : "patch";
}

/**
 * What a new version must keep, by its level, against the frozen version before it.
 * Patch: no behavior changes, proved by identical vectors and an identical interface.
 * Minor: additive, so everything the old version provided is still provided unchanged.
 */
export function checkVersion(ws: Workspace, file: IrFile): Diagnostic[] {
  const out: Diagnostic[] = [];
  const add = (rule: string, message: string) => out.push(file.source.finding(["version"], rule, message));
  const copies = ws.frozen.get(file.id) ?? [];
  const same = copies.find((c) => c.version === file.version);
  if (same) {
    if (irHash(same.data) !== irHash(file.data)) add("version/frozen", `${file.id} ${file.version} is frozen and this content differs from it; a change needs a new version ("sherpa ir bump")`);
    return out;
  }
  const newer = copies.find((c) => compareVersions(c.version, file.version) > 0);
  if (newer) add("version/order", `${file.id} ${newer.version} is already frozen; a new version comes after it`);
  const previous = ws.previousFrozen(file.id, file.version);
  if (!previous) return out;
  const level = levelBetween(previous.version, file.version);
  if (level === "major") return out;

  const provided = asArray<Obj>(previous.data["provides"]).map((p) => p["element"] as string);
  const before = snapshotOf(previous, provided)["elements"] as Obj[];
  const after = snapshotOf(file, provided)["elements"] as Obj[];
  const broken = before.filter((b, i) => hashOf(b) !== hashOf(after[i])).map((b) => b["id"]);
  if (broken.length > 0) add(`version/${level}`, `a ${level} version keeps what ${previous.version} provided, and ${broken.join(", ")} changed or went away; this is a major version`);
  if (level === "minor" || broken.length > 0) return out;

  const stored = join(new Paths(ws.root).tests(file.id, previous.version), "vectors.json");
  if (!existsSync(stored)) return void add("version/patch", `the vectors of ${previous.version} are missing, so the patch cannot be proved to change no behavior`), out;
  let now: Obj;
  try {
    now = vectorOutputs(buildVectors(ws, file));
  } catch (error) {
    return void add("version/patch", `the vectors of this version cannot be computed: ${error instanceof Error ? error.message : String(error)}`), out;
  }
  const then = JSON.parse(readFileSync(stored, "utf8")) as Obj;
  if (hashOf(now) !== hashOf({ scenarios: then["scenarios"], machines: then["machines"] })) {
    add("version/patch", `a patch version changes no behavior, and the vectors differ from those of ${previous.version}; this is a minor or a major version`);
  }
  return out;
}

export interface Impact {
  ir: string;
  from: string;
  to: string;
  level: Level;
  /** Every IR that requires this one, directly or through another. */
  dependents: { ir: string; version: string; status: string; requires: string; inRange: boolean; action: string }[];
  /** The generated code to make again, per target. */
  implementations: { target: string; path: string; exists: boolean }[];
  /** The frozen tests to run again. */
  tests: string[];
}

/** What a new version of an IR touches: the IRs that depend on it, their implementations and their tests. */
export function impactOf(ws: Workspace, id: string, from: string, to: string): Impact {
  const level = levelBetween(from, to);
  const seen = new Map<string, { file: IrFile; range: string }>();
  // The direct dependents first, with the range they ask for; then what depends on them.
  for (const dependent of ws.dependents(id)) {
    const requirement = asArray<Obj>(dependent.data["requires"]).find((r) => r["ir"] === id)!;
    seen.set(dependent.id, { file: dependent, range: requirement["version"] });
  }
  const visit = (target: string): void => {
    for (const dependent of ws.dependents(target)) {
      if (seen.has(dependent.id) || dependent.id === id) continue;
      seen.set(dependent.id, { file: dependent, range: "(through another IR)" });
      visit(dependent.id);
    }
  };
  for (const direct of [...seen.keys()]) visit(direct);
  const paths = new Paths(ws.root);
  const dependents = [...seen.values()].map(({ file, range }) => {
    const inRange = range.startsWith("(") || satisfies(to, range);
    return {
      ir: file.id,
      version: file.version,
      status: file.data["status"] as string,
      requires: range,
      inRange,
      action: level === "major" || !inRange ? "back to G2: bump it, require the new version and pass G2 again" : "link again and re-run its checks",
    };
  });
  const targets = asArray<string>(ws.config?.["targets"]);
  return {
    ir: id,
    from,
    to,
    level,
    dependents,
    implementations: targets.map((target) => ({ target, path: `generated/${target}`, exists: existsSync(join(ws.root, "generated", target)) })),
    tests: [id, ...dependents.map((d) => d.ir)].map((ir) => paths.tests(ir, ir === id ? from : seen.get(ir)!.file.version).slice(ws.root.length + 1)),
  };
}
