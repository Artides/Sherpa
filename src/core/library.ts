import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { appFacts, deliveryOf, wiredPorts, type AppFacts } from "./app.js";
import { closureOf, moduleOf, namesOf } from "./generate/view.js";
import { snapshotOf } from "./ir/link.js";
import { bumped, levelBetween, type Level } from "./ir/version.js";
import type { ReleaseVersion } from "./release.js";
import { asArray, compareVersions, hashOf, type Obj, compareText } from "./util.js";
import type { IrFile, Pack, Workspace } from "./workspace.js";

/**
 * Library delivery (M17, study §3.2): the composition as a library for an app someone already has. The engine derives its public
 * surface from the composition, writes it as `api.json`, checks it against the code at G3 (library/surface), computes the least
 * semantic version of a release from the IR's own version levels (release/semver), and compares what a generated consumer app
 * declares with the app facts at G4 (library/undeclared, library/extra). Each pack says how its target spells the surface
 * (`deliver.library.surface`) and how it packages it (`deliver.library.forms`).
 */

/** The IR files whose elements make the surface: the composition, the ports it wires, and what those ports are built on. */
export function surfaceFiles(ws: Workspace, composition: IrFile): IrFile[] {
  const ports = wiredPorts(ws, composition).map((p) => p.file);
  const below = ports.flatMap((p) => closureOf(ws, p)).filter((f) => f.kind !== "feature" && f.kind !== "composition");
  const out: IrFile[] = [];
  for (const f of [composition, ...ports, ...below]) if (!out.some((o) => o.id === f.id)) out.push(f);
  return out;
}

export interface SurfaceElement {
  /** `<ir>#<element>`, or the IR's ID for the composition's own element. */
  key: string;
  ir: string;
  version: string;
  kind: string;
  hash: string;
  signature: Obj;
}

export interface SurfaceDeclaration {
  name: string;
  /** The IR the declaration comes from, or `library` for the wiring entry. */
  of: string;
}

export interface Surface {
  library: string;
  version: string;
  target: string;
  elements: SurfaceElement[];
  declarations: SurfaceDeclaration[];
  /** The generated modules the library exposes, and the modules people own that ship inside it. */
  modules: string[];
  owned: string[];
}

/** The neutral elements of the surface: each element a surface IR provides, with its interface snapshot, and the composition's wiring. */
export function surfaceElements(ws: Workspace, composition: IrFile): SurfaceElement[] {
  const out: SurfaceElement[] = [];
  for (const file of surfaceFiles(ws, composition)) {
    if (file.kind === "composition") {
      // The composition's own element: what the wiring entry takes (its ports) and gives (its features and where the app starts).
      const signature = { wiring: asArray<Obj>(file.data["wiring"]).map((w) => ({ port: w["port"], scope: w["scope"] ?? null })), features: asArray<Obj>(file.data["features"]).map((f) => f["feature"]), entry: file.data["entry"]?.["to"] ?? null };
      out.push({ key: file.id, ir: file.id, version: file.version, kind: "composition", hash: hashOf(signature), signature });
      continue;
    }
    const provided = asArray<Obj>(file.data["provides"]).map((p) => p["element"] as string);
    const snapshot = snapshotOf(file, provided)["elements"] as Obj[];
    for (const e of snapshot) out.push({ key: `${file.id}#${e["id"]}`, ir: file.id, version: file.version, kind: e["kind"] as string, hash: hashOf(e["signature"]), signature: e["signature"] as Obj });
  }
  return out.sort((a, b) => compareText(a.key, b.key));
}

type Entry = string | { name: string; when: "optional" | "invariants" };

function surfaceTable(pack: Pack): Record<string, Entry[]> {
  return (((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["surface"] ?? {}) as Record<string, Entry[]>;
}

function fillName(pattern: string, values: Record<string, string>): string {
  return pattern.replace(/\{(\w+)\}/g, (whole, key: string) => values[key] ?? whole);
}

/** The names each target declares in public for the surface, from the pack's patterns (`deliver.library.surface`). */
export function surfaceDeclarations(ws: Workspace, pack: Pack, composition: IrFile): SurfaceDeclaration[] {
  const table = surfaceTable(pack);
  const App = moduleOf(composition.id);
  const out: SurfaceDeclaration[] = [];
  const add = (kind: string, of: string, values: Record<string, string>, holds: (when: string) => boolean) => {
    for (const entry of table[kind] ?? []) {
      const pattern = typeof entry === "string" ? entry : holds(entry.when) ? entry.name : undefined;
      if (pattern) out.push({ name: fillName(pattern, { App, ...values }), of });
    }
  };
  add("library", "library", {}, () => false);
  for (const file of surfaceFiles(ws, composition)) {
    const names = namesOf(file.id);
    if (file.kind === "composition") add("composition", file.id, names, () => false);
    if (file.kind === "port") {
      add("port", file.id, names, (w) => w === "optional" && file.data["optional"] === true);
      const module = ((file.data["implementations"] as Obj | undefined)?.[pack.target] as Obj | undefined)?.["module"];
      if (module) add("module", file.id, names, () => false);
    }
    const typeName = (id: string): string => id[0]!.toUpperCase() + id.slice(1);
    for (const t of asArray<Obj>(file.data["types"])) add("type", file.id, { ...names, Type: typeName(t["id"]) }, (w) => w === "invariants" && asArray(t["invariants"]).length > 0);
    // A port's errors are cases of its {Port}Error, which the port's own entries name; a domain's are types of their own.
    if (file.kind !== "port") for (const e of asArray<Obj>(file.data["errors"])) add("error", file.id, { ...names, Type: typeName(e["id"]) }, () => false);
    for (const m of asArray<Obj>(file.data["stateMachines"])) add("stateMachine", file.id, { ...names, Type: typeName(m["id"]) }, () => false);
  }
  const seen = new Set<string>();
  return out.filter((d) => (seen.has(d.name) ? false : (seen.add(d.name), true))).sort((a, b) => compareText(a.name, b.name));
}

/** The whole surface of a library on one target: what `api.json` holds. */
export function librarySurface(ws: Workspace, composition: IrFile, target: string): Surface {
  const pack = ws.packs.get(target)!;
  const facts = appFacts(ws, composition, target);
  return {
    library: composition.id,
    version: composition.version,
    target,
    elements: surfaceElements(ws, composition),
    declarations: surfaceDeclarations(ws, pack, composition),
    modules: surfaceFiles(ws, composition).map((f) => moduleOf(f.id)),
    owned: facts.ports.flatMap((p) => (p.module ? [p.module] : [])),
  };
}

/** The library's name in code: the app's product name, unless a module of it, generated or owned, has that name already. */
export function libraryName(ws: Workspace, composition: IrFile, target: string): string {
  const facts = appFacts(ws, composition, target);
  const taken = new Set([...[composition, ...closureOf(ws, composition)].map((f) => moduleOf(f.id)), ...facts.ports.flatMap((p) => (p.moduleName ? [p.moduleName] : []))]);
  return taken.has(facts.Product) ? `${facts.Product}Kit` : facts.Product;
}

/** api.json: the surface as a data unit, its key its bytes. */
export function apiJson(surface: Surface): string {
  return `${JSON.stringify({ library: surface.library, version: surface.version, target: surface.target, elements: surface.elements.map(({ signature: _s, ...e }) => e), declarations: surface.declarations, modules: surface.modules, owned: surface.owned }, null, 2)}\n`;
}

// ---------------------------------------------------------------------------------------------------------------------------
// G3: the public declarations of the library's code against the surface (library/surface).

export interface SurfaceProblem {
  rule: "library/extra-public" | "library/missing-public";
  file: string;
  message: string;
  line?: number;
}

/** The public declarations at the top of a source file (not members), by the pack's `read.public`: their names and lines. */
export function topLevelPublic(text: string, pattern: RegExp): { name: string; kind: string; line: number }[] {
  const out: { name: string; kind: string; line: number }[] = [];
  const lines = text.split("\n");
  // A pattern that reads one line at a time, from its start: a member is indented, a top-level declaration is not.
  const one = new RegExp(pattern.source.replace(/^\^/, "^"), pattern.flags.replace("g", "").replace("m", ""));
  lines.forEach((line, i) => {
    if (/^\s/.test(line)) return;
    // An attribute on the line before (@MainActor, @Composable) joins it, as a declaration continues on the next line.
    const joined = /^@[\w.]+(\([^)]*\))?\s*$/.test(line) ? undefined : line;
    if (joined === undefined) return;
    const m = one.exec(joined);
    if (!m) return;
    const name = (m.groups?.["name"] ?? "").replace(/`/g, "");
    const kind = m.groups?.["kind"] ?? "";
    if (!name || kind === "extension" || kind === "init" || kind === "case") return;
    out.push({ name, kind, line: i + 1 });
  });
  return out;
}

function sourcesUnder(dir: string, sources: RegExp, skip: (path: string) => boolean): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  const visit = (d: string): void => {
    for (const name of readdirSync(d).sort()) {
      const full = join(d, name);
      if (skip(full)) continue;
      if (statSync(full).isDirectory()) {
        if (/^(\.build|build|\.gradle|\.swiftpm|test|Tests|androidTest)$/.test(name)) continue;
        visit(full);
      } else if (sources.test(name)) out.push(full);
    }
  };
  visit(dir);
  return out;
}

/**
 * library/surface (study §3.3): every public declaration at the top of the code the library exposes (the modules of its surface
 * IRs, its own units, the modules people own that ship inside it) is a name of the surface, and every name of the surface is
 * declared. A public declaration outside it is library/extra-public; a name of it nobody declares is library/missing-public.
 */
export function surfaceProblems(ws: Workspace, composition: IrFile, target: string, files: { path: string; text: string }[]): SurfaceProblem[] {
  const pack = ws.packs.get(target)!;
  const read = (pack.manifest["read"] ?? {}) as Obj;
  if (!read["public"]) return [{ rule: "library/missing-public", file: `pack ${target}`, message: `the pack ${target} has no read.public, so the library's public declarations cannot be read` }];
  const pattern = new RegExp(read["public"] as string);
  const expected = new Map(surfaceDeclarations(ws, pack, composition).map((d) => [d.name, d]));
  const found = new Map<string, { file: string; line: number }>();
  const out: SurfaceProblem[] = [];
  for (const f of files) {
    for (const d of topLevelPublic(f.text, pattern)) {
      if (!found.has(d.name)) found.set(d.name, { file: f.path, line: d.line });
      if (!expected.has(d.name)) out.push({ rule: "library/extra-public", file: f.path, line: d.line, message: `${d.name} is public and not part of the library's surface (api.json): an app that uses the library could come to depend on it. Make it internal, or, if it belongs to the contract, it comes from the IR` });
    }
  }
  for (const [name, d] of expected) if (!found.has(name)) out.push({ rule: "library/missing-public", file: d.of === "library" ? "the library's entry" : d.of, message: `${name} is part of the library's surface (from ${d.of}) and nothing the library exposes declares it in public` });
  return out;
}

/** The code the library exposes on a target, as files: the units of its surface IRs and its own, and the modules people own. */
export function exposedFiles(ws: Workspace, composition: IrFile, target: string, units: { ir?: string; path: string; project?: boolean; writer: string; data?: string }[], root: string): { path: string; text: string }[] {
  const pack = ws.packs.get(target)!;
  const sources = new RegExp(((pack.manifest["read"] as Obj | undefined)?.["sources"] as string | undefined) ?? "$^");
  const ignore = asArray<string>(((pack.manifest["deliver"] as Obj | undefined)?.["library"] as Obj | undefined)?.["ignore"]).map((g) => new RegExp(g));
  const surface = new Set(surfaceFiles(ws, composition).map((f) => f.id));
  const out: { path: string; text: string }[] = [];
  const consider = (path: string, full: string) => {
    if (!sources.test(path) || ignore.some((r) => r.test(path))) return;
    if (existsSync(full)) out.push({ path, text: readFileSync(full, "utf8") });
  };
  for (const u of units) {
    if (!u.ir || !surface.has(u.ir) || u.data !== undefined) continue;
    if (/(^|\/)(Tests?|test|androidTest)\//.test(u.path)) continue;
    // The consumer app is never part of the library.
    if (/(^|\/)(Consumer|consumer)\//.test(u.path)) continue;
    // Of the composition, the units the library delivers, not the app project's.
    consider(`${root}/${u.path}`, join(ws.root, root, u.path));
  }
  for (const module of appFacts(ws, composition, target).ports.flatMap((p) => (p.module ? [p.module] : []))) {
    const dir = join(ws.root, module);
    for (const full of sourcesUnder(dir, sources, (p) => ignore.some((r) => r.test(relative(ws.root, p))))) consider(relative(ws.root, full), full);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------------------------------------
// The semantic version (release/semver).

export interface SemverMinimum {
  /** The least level of the next release, since the last one the record published; none for a first release. */
  level?: Level;
  /** The least version the next cut may take. */
  minimum: string;
  /** Why, one line each. */
  reasons: string[];
  /** What this release publishes, for the record. */
  surface: { closure: Record<string, string>; elements: Record<string, string> };
}

const RANK: Record<Level, number> = { patch: 0, minor: 1, major: 2 };

/** What a release of a library publishes now: the closure's versions and the surface's element hashes. */
export function publishedState(ws: Workspace, composition: IrFile): { closure: Record<string, string>; elements: Record<string, string> } {
  const closure = Object.fromEntries([composition, ...closureOf(ws, composition)].map((f) => [f.id, f.version]).sort(([a], [b]) => compareText(String(a), String(b))));
  const elements = Object.fromEntries(surfaceElements(ws, composition).map((e) => [e.key, e.hash]));
  return { closure, elements };
}

/**
 * The least semantic version of the next release of a library (study §3.2): the highest of the IR levels between what the last
 * release published and what the closure is now, and of the surface's own difference (an element removed or changed is major, one
 * added is minor). Nothing changed is a patch. A first release may take any version.
 */
export function semverMinimum(ws: Workspace, composition: IrFile, head: Pick<ReleaseVersion, "release"> | undefined): SemverMinimum {
  const now = publishedState(ws, composition);
  const before = head?.release?.surface as SemverMinimum["surface"] | undefined;
  const previous = head?.release?.version;
  if (!previous) return { minimum: "0.1.0", reasons: ["the first release of the library"], surface: now };
  if (!before) return { level: "patch", minimum: bumped(previous, "patch"), reasons: [`the release ${previous} recorded no surface, so only a newer version is asked`], surface: now };
  let level: Level = "patch";
  const reasons: string[] = [];
  const raise = (to: Level, why: string) => {
    reasons.push(`${to}: ${why}`);
    if (RANK[to] > RANK[level]) level = to;
  };
  for (const [ir, version] of Object.entries(now.closure)) {
    const was = before.closure[ir];
    if (!was) raise("minor", `${ir} ${version} is new in the library`);
    else if (was !== version) {
      const l = compareVersions(version, was) < 0 ? "major" : levelBetween(was, version);
      if (l !== "patch") raise(l, `${ir} went from ${was} to ${version}`);
      else reasons.push(`patch: ${ir} went from ${was} to ${version}`);
    }
  }
  for (const ir of Object.keys(before.closure)) if (!now.closure[ir]) raise("major", `${ir} is no longer part of the library`);
  for (const [key, hash] of Object.entries(before.elements)) {
    if (!now.elements[key]) raise("major", `${key} was part of the surface and is gone`);
    else if (now.elements[key] !== hash) raise("major", `${key} changed`);
  }
  for (const key of Object.keys(now.elements)) if (!before.elements[key]) raise("minor", `${key} is new in the surface`);
  if (reasons.length === 0) reasons.push("patch: nothing in the surface or the closure changed");
  return { level, minimum: bumped(previous, level), reasons, surface: now };
}

/** release/semver: a version below the least one, with why. */
export function semverProblem(min: SemverMinimum, version: string): string | undefined {
  if (compareVersions(version, min.minimum) >= 0) return undefined;
  return `the library's next release is at least ${min.minimum} (${min.level ?? "first"}): ${min.reasons.filter((r) => !min.level || r.startsWith(min.level)).join("; ")}`;
}

/** Whether a composition is a library on any of its targets. */
export function deliversLibrary(ws: Workspace, composition: IrFile): boolean {
  return asArray<string>(composition.data["app"]?.["targets"]).some((t) => deliveryOf(ws, composition, t) === "library");
}

/** Whether a composition is an app on any of its targets: then a release has a build number. */
export function deliversApp(ws: Workspace, composition: IrFile): boolean {
  return asArray<string>(composition.data["app"]?.["targets"]).some((t) => deliveryOf(ws, composition, t) === "app");
}

export type { AppFacts };
