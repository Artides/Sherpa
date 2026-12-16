import { writeText } from "../store.js";
import { tempFolder } from "../random.js";
import { cpSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { checkWorkspace } from "./checks.js";
import { writeLinks } from "./link-write.js";
import { applyAndRecord, type Path } from "./operations.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile } from "../workspace.js";
import { Workspace } from "../workspace.js";
import { clockNow } from "../clock.js";

/**
 * Where an element of an IR is named, and its rename (M15, `ir.refs` and `ir.rename`). Only a top-level element: one of the
 * items of a file's collections. The names of fields, states and nodes recur at every level (`draft` is a state, an enum value
 * and a CEL string), so a rename by word would be wrong for them.
 */

/** Keys whose values are prose: a mention there is told, never changed. */
const PROSE = new Set(["title", "description", "rationale", "statement", "reason", "question", "text", "summary"]);
/** Keys whose values are not the file's own: origins and annotations, and the snapshot a dependent copies from its provider. */
const SKIP = new Set(["origin", "annotations", "snapshot"]);
/** The top-level collections whose items are elements. */
const COLLECTIONS: Path[] = [["types"], ["errors"], ["events"], ["stateMachines"], ["operations"], ["useCases"], ["screens"], ["hooks"], ["navigation", "entries"], ["navigation", "exits"]];
const LOCAL_ID = /^[A-Za-z][A-Za-z0-9]*$/;

export class RenameRefused extends Error {
  constructor(
    readonly rule: string,
    message: string,
  ) {
    super(`${rule}: ${message}`);
  }
}

export interface Reference {
  /** Path of the file, relative to the root. */
  file: string;
  ir: string;
  /** Where in the YAML. */
  path: Path;
  /** 1-based, as an editor shows it. */
  line: number;
  kind: "declaration" | "reference" | "dependent" | "prose";
  /** Whether the file is frozen: a reference there cannot change. */
  frozen: boolean;
  text: string;
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** A name as a whole word: not part of a longer name, not a member after a dot. */
const word = (name: string) => new RegExp(`(?<![A-Za-z0-9_.])${escape(name)}(?![A-Za-z0-9_])`, "g");

function walk(value: unknown, path: Path, visit: (text: string, path: Path, prose: boolean) => void, prose = false): void {
  if (typeof value === "string") return visit(value, path, prose);
  if (Array.isArray(value)) return value.forEach((v, i) => walk(v, [...path, i], visit, prose));
  if (value !== null && typeof value === "object") {
    for (const [key, item] of Object.entries(value as Obj)) {
      if (SKIP.has(key)) continue;
      walk(item, [...path, key], visit, prose || PROSE.has(key));
    }
  }
}

function getIn(data: unknown, path: Path): unknown {
  return path.reduce<unknown>((v, k) => (v === null || v === undefined ? undefined : (v as Record<string | number, unknown>)[k]), data);
}

/** The path of the element's declaration, when it is a top-level element of the file. */
function declarationOf(file: IrFile, element: string): Path | undefined {
  for (const collection of COLLECTIONS) {
    const items = asArray<Obj>(getIn(file.data, collection));
    const i = items.findIndex((e) => e && e["id"] === element);
    if (i >= 0) return [...collection, i];
  }
  if ((file.data["stateMachine"] as Obj | undefined)?.["id"] === element) return ["stateMachine"];
  return undefined;
}

/**
 * A value as renames would leave it: each name replaced as a whole word in the values a rename changes, never in prose or in
 * what a rename skips. `names` are pairs as written in the value: `Note` in its own file, `domain.Note` in one that requires it.
 */
export function renamedValue(value: unknown, names: readonly [string, string][], prose = false): unknown {
  if (typeof value === "string") return prose ? value : names.reduce((text, [from, to]) => text.replace(word(from), to), value);
  if (Array.isArray(value)) return value.map((v) => renamedValue(v, names, prose));
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(Object.entries(value as Obj).map(([k, item]) => [k, SKIP.has(k) ? item : renamedValue(item, names, prose || PROSE.has(k))]));
  }
  return value;
}

/** The IDs of a file's top-level elements: what a rename can rename. */
export function topLevelIds(file: IrFile): string[] {
  const ids = COLLECTIONS.flatMap((collection) => asArray<Obj>(getIn(file.data, collection)).map((e) => e?.["id"]).filter((id): id is string => typeof id === "string"));
  const machine = (file.data["stateMachine"] as Obj | undefined)?.["id"];
  return typeof machine === "string" ? [...ids, machine] : ids;
}

/** The drafts and frozen files that require this IR, with the alias they name it by. */
function dependentsOf(ws: Workspace, id: string): { file: IrFile; alias: string; index: number }[] {
  return ws.files.flatMap((f) =>
    asArray<Obj>(f.data["requires"]).flatMap((r, index) => (r["ir"] === id && f.id !== id ? [{ file: f, alias: String(r["as"] ?? ""), index }] : [])),
  );
}

const lineOf = (file: IrFile, path: Path) => file.source.rangeAt(path).start.line + 1;
const isFrozen = (file: IrFile) => file.data["status"] === "frozen";

/** Every place an element is named: its declaration, the references in its file and in the files that require it, and the prose. */
export function refsOf(root: string, id: string, element: string): { ir: string; element: string; declaration: Reference | null; references: Reference[] } {
  const ws = Workspace.load(root);
  const file = ws.file(id);
  if (!file) throw new Error(`there is no IR ${id}`);
  const declared = declarationOf(file, element);
  const references: Reference[] = [];
  const at = (f: IrFile, path: Path, kind: Reference["kind"], text: string): Reference => ({ file: f.path, ir: f.id, path, line: lineOf(f, path), kind, frozen: isFrozen(f), text });
  walk(file.data, [], (text, path, prose) => {
    if (declared && path.length === declared.length + 1 && path.at(-1) === "id" && declared.every((k, i) => path[i] === k)) return;
    if (word(element).test(text)) references.push(at(file, path, prose ? "prose" : "reference", text));
  });
  for (const { file: dependent, alias, index } of dependentsOf(ws, id)) {
    asArray<string>((asArray<Obj>(dependent.data["requires"])[index] ?? {})["uses"]).forEach((u, j) => {
      if (u === element) references.push(at(dependent, ["requires", index, "uses", j], "dependent", u));
    });
    walk(dependent.data, [], (text, path, prose) => {
      if (path[0] === "requires") return;
      if (word(`${alias}.${element}`).test(text) || (prose && word(element).test(text))) references.push(at(dependent, path, prose ? "prose" : "dependent", text));
    });
  }
  return { ir: id, element, declaration: declared ? at(file, [...declared, "id"], "declaration", element) : null, references };
}

export interface Renamed {
  ir: string;
  from: string;
  to: string;
  /** The files written, relative to the root. */
  files: string[];
  /** The values changed, by file and path. */
  changed: { file: string; path: Path; before: string; after: string }[];
  /** Prose that names the element: told, not changed. */
  prose: Reference[];
  /** Drafts whose snapshot of the renamed element was written again. */
  linked: string[];
}

/** The set operations of a rename, by file; nothing is written. Refuses what a rename cannot do safely. */
function planRename(ws: Workspace, id: string, from: string, to: string): { sets: Map<string, { path: Path; value: string; before: string }[]>; prose: Reference[] } {
  const file = ws.file(id);
  if (!file) throw new Error(`there is no IR ${id}`);
  if (isFrozen(file)) throw new RenameRefused("rename/frozen", `${id} ${file.version} is frozen: a frozen file never changes; "sherpa ir bump ${id} <level>" opens a new version to rename in`);
  if (!LOCAL_ID.test(to)) throw new RenameRefused("rename/name", `${to} is not an element ID: a letter, then letters and digits`);
  if (from === to) throw new RenameRefused("rename/name", `${from} is already its name`);
  const declared = declarationOf(file, from);
  if (!declared) throw new RenameRefused("rename/not-element", `${from} is not a top-level element of ${id} (a type, an error, an event, a state machine, an operation, a use case, a screen, a hook, an entry or an exit)`);
  // A name used anywhere already: the rename would make two things answer to one name.
  const taken: string[] = [];
  walk(file.data, [], (text, path, prose) => {
    if (!prose && word(to).test(text)) taken.push(path.join("/"));
  });
  // The same name declared below the top level is another thing with that name: its references could not be told apart.
  const nested: string[] = [];
  walk(file.data, [], (text, path) => {
    if (path.at(-1) === "id" && text === from && path.length !== declared.length + 1) nested.push(path.join("/"));
  });
  if (taken.length > 0) throw new RenameRefused("rename/collision", `${to} is already a name in ${id} (at ${taken.slice(0, 3).join(", ")})`);
  if (nested.length > 0) throw new RenameRefused("rename/ambiguous", `${from} also names something below the top level of ${id} (at ${nested.slice(0, 3).join(", ")}): its references cannot be told apart`);
  const sets = new Map<string, { path: Path; value: string; before: string }[]>();
  const add = (f: IrFile, path: Path, before: string, value: string) => {
    if (!sets.has(f.path)) sets.set(f.path, []);
    sets.get(f.path)!.push({ path, value, before });
  };
  const prose: Reference[] = [];
  walk(file.data, [], (text, path, isProse) => {
    if (!word(from).test(text)) return;
    if (isProse) prose.push({ file: file.path, ir: file.id, path, line: lineOf(file, path), kind: "prose", frozen: false, text });
    else add(file, path, text, text.replace(word(from), to));
  });
  for (const { file: dependent, alias, index } of dependentsOf(ws, id)) {
    const edits: { path: Path; before: string; value: string }[] = [];
    asArray<string>((asArray<Obj>(dependent.data["requires"])[index] ?? {})["uses"]).forEach((u, j) => {
      if (u === from) edits.push({ path: ["requires", index, "uses", j], before: u, value: to });
    });
    walk(dependent.data, [], (text, path, isProse) => {
      if (path[0] === "requires") return;
      if (isProse) {
        if (word(from).test(text)) prose.push({ file: dependent.path, ir: dependent.id, path, line: lineOf(dependent, path), kind: "prose", frozen: isFrozen(dependent), text });
        return;
      }
      if (word(`${alias}.${to}`).test(text)) throw new RenameRefused("rename/collision", `${alias}.${to} is already a name in ${dependent.id}`);
      if (word(`${alias}.${from}`).test(text)) edits.push({ path, before: text, value: text.replace(word(`${alias}.${from}`), `${alias}.${to}`) });
    });
    if (edits.length === 0) continue;
    if (isFrozen(dependent)) throw new RenameRefused("rename/frozen-dependent", `${dependent.id} ${dependent.version} is frozen and uses ${from} of ${id}: it would no longer match its provider`);
    for (const e of edits) add(dependent, e.path, e.before, e.value);
  }
  return { sets, prose };
}

function applyRename(root: string, sets: Map<string, { path: Path; value: string }[]>, at: Date): string[] {
  const written: string[] = [];
  for (const [path, set] of sets) {
    writeText(join(root, path), applyAndRecord(root, path, { kind: "set", by: "rename", set: set.map(({ path: p, value }) => ({ path: p, value })) }, { at }));
    written.push(path);
  }
  return written;
}

const errorsOf = (root: string) => new Set(checkWorkspace(Workspace.load(root)).filter((d) => d.severity === "error").map((d) => `${d.file} ${d.ruleId}`));

/**
 * Renames a top-level element of a draft, in its file and in the drafts that require it, by recorded operations (0047): the
 * snapshots of the dependents are linked again. Tried first on a copy: a rename after which a check of layer 1 fails that passed
 * before is refused, and nothing is written.
 */
export function renameElement(root: string, id: string, from: string, to: string, at: Date = clockNow()): Renamed {
  const ws = Workspace.load(root);
  const { sets, prose } = planRename(ws, id, from, to);
  const before = errorsOf(root);
  const trial = tempFolder(join(tmpdir(), "sherpa-rename-"));
  try {
    cpSync(join(root, ".sherpa"), join(trial, ".sherpa"), { recursive: true, filter: (src) => !/[/\\]\.sherpa[/\\](cache|runs)([/\\]|$)/.test(src) });
    applyRename(trial, sets, at);
    writeLinks(trial);
    const fresh = [...errorsOf(trial)].filter((e) => !before.has(e));
    if (fresh.length > 0) throw new RenameRefused("rename/breaks", `renaming ${from} to ${to} would fail ${fresh.slice(0, 5).join("; ")}; nothing was written`);
  } finally {
    rmSync(trial, { recursive: true, force: true });
  }
  const files = applyRename(root, sets, at);
  const linked = writeLinks(root);
  return {
    ir: id,
    from,
    to,
    files: [...new Set([...files, ...linked])],
    changed: [...sets].flatMap(([file, set]) => set.map((s) => ({ file, path: s.path, before: (s as { before: string }).before, after: s.value }))),
    prose,
    linked,
  };
}
