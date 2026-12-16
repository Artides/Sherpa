import { cpSync, rmSync } from "node:fs";
import { tempFolder } from "../random.js";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { bumpIr, writeViews } from "../gates/freeze.js";
import { applyAndRecord } from "../ir/operations.js";
import { RenameRefused, refsOf, renameElement, topLevelIds, type Renamed } from "../ir/rename.js";
import { writeLinks } from "../ir/link-write.js";
import { snapshotOf } from "../ir/link.js";
import { writeText } from "../store.js";
import { swapIn } from "../swap.js";
import { asArray, satisfies, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { changePath, loadChange, saveChange } from "../backport/change.js";
import { freezeOrder } from "./change.js";

/**
 * A refactor is a spec flow (S1-18, T9): a person never edits the IR, they propose the change, and the engine makes it with no
 * model call as the flow's IR step; the gates and the one green light follow as for any spec flow. Today one kind: the rename
 * of a top-level element, with the derived names the person ticks.
 */
export interface Refactor {
  kind: "rename";
  /** The top-level element renamed, by ID. */
  element: string;
  to: string;
  /** Other top-level elements whose names come from it, renamed with it: the ones the person ticked of the preview's `derived`. */
  derived?: { element: string; to: string }[];
}

export interface RefactorPreview {
  ir: string;
  /** The new versions the flow would open: the IR, and each frozen file that names a renamed element. */
  versions: { ir: string; from: string; to: string }[];
  /** Every value the flow would change, by file and path, for the element and the derived names asked for. */
  changed: Renamed["changed"];
  /** Prose that names a renamed element: told, never changed. */
  prose: Renamed["prose"];
  /** The other top-level elements of the IR whose names come from the element, with the name each would take: to tick. */
  derived: { element: string; to: string }[];
}

const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);

/**
 * The names derived from an element's: the other top-level IDs of its file that hold its name as a whole part (`NoteEdit` in
 * `NoteEditModel` or `noteEditTapped`, not in `NoteEditing`), with the same part renamed and the case kept.
 */
export function derivedNames(ws: Workspace, ir: string, element: string, to: string): { element: string; to: string }[] {
  const file = ws.file(ir);
  if (!file) return [];
  const out: { element: string; to: string }[] = [];
  for (const id of topLevelIds(file)) {
    if (id === element) continue;
    // A whole part ends the name or is followed by a capital or a digit; it starts the name (in either case of its first
    // letter), or follows a lower case letter or a digit, with its own capital.
    const end = "(?=$|[A-Z0-9])";
    const start = new RegExp(`^(${element}|${lowerFirst(element)})${end}`).exec(id);
    const inner = start ? null : new RegExp(`(?<=[a-z0-9])${element}${end}`).exec(id);
    const found = start ?? inner;
    if (!found) continue;
    const into = found[0] === element ? to : lowerFirst(to);
    out.push({ element: id, to: id.slice(0, found.index) + into + id.slice(found.index + found[0].length) });
  }
  return out;
}

/**
 * Makes the refactor in `root`: a new minor version of the IR and of every frozen file that names a renamed element, the
 * requirements moved to the new version, then the renames by recorded operations, each tried first by `renameElement`.
 * Refuses all or nothing (`RenameRefused`). Gives the files it opened, in the order they freeze.
 */
function make(root: string, ir: string, refactor: Refactor, at: Date, allMajor = false): { irs: string[]; versions: RefactorPreview["versions"]; renamed: Renamed[] } {
  let ws = Workspace.load(root);
  const file = ws.file(ir);
  if (!file) throw new Error(`there is no IR ${ir}`);
  const renames = [{ element: refactor.element, to: refactor.to }, ...(refactor.derived ?? [])];
  const offered = new Set(derivedNames(ws, ir, refactor.element, refactor.to).map((d) => d.element));
  for (const d of refactor.derived ?? []) {
    if (!offered.has(d.element)) throw new RenameRefused("rename/not-derived", `${d.element} is not a name derived from ${refactor.element} in ${ir}: the preview lists the ones to tick`);
  }
  // Who must open a new version: the IR, and each frozen file that names one of the elements (prose is told, not changed).
  const named = new Set([ir]);
  for (const r of renames) for (const ref of refsOf(root, ir, r.element).references) if (ref.kind === "dependent") named.add(ref.ir);
  const versions: RefactorPreview["versions"] = [];
  for (const id of named) {
    const f = ws.file(id)!;
    if (f.data["status"] !== "frozen") throw new RenameRefused("rename/draft", `${id} ${f.version} is a draft already, of another change: a refactor starts from frozen files`);
    // What a file provides keeps its names in a minor version: a rename that reaches it is a major one.
    const alias = id === ir ? "" : String(asArray<Obj>(f.data["requires"]).find((r) => r["ir"] === ir)?.["as"] ?? "");
    const provided = JSON.stringify(snapshotOf(f, asArray<Obj>(f.data["provides"]).map((p) => p["element"] as string)));
    const reaches = renames.some((r) => new RegExp(`(?<![A-Za-z0-9_])${alias ? `${alias}\\.` : ""}${r.element}(?![A-Za-z0-9_])`).test(provided));
    const { version } = bumpIr(root, id, allMajor || reaches ? "major" : "minor");
    versions.push({ ir: id, from: f.version, to: version });
  }
  // A file that requires a new version names it in its requirement.
  ws = Workspace.load(root);
  const now = ws.file(ir)!.version;
  for (const id of named) {
    if (id === ir) continue;
    const dependent = ws.file(id)!;
    const index = asArray<Obj>(dependent.data["requires"]).findIndex((r) => r["ir"] === ir);
    const requirement = asArray<Obj>(dependent.data["requires"])[index];
    if (requirement && !satisfies(now, String(requirement["version"]))) {
      writeText(join(root, dependent.path), applyAndRecord(root, dependent.path, { kind: "set", by: "link", set: [{ path: ["requires", index, "version"], value: `^${now}` }] }, { at }));
    }
  }
  writeLinks(root);
  const renamed = renames.map((r) => renameElement(root, ir, r.element, r.to, at));
  writeViews(root);
  return { irs: freezeOrder(Workspace.load(root), [...named]), versions, renamed };
}

/** A copy of the project's `.sherpa` folder: what a refactor reads and writes. */
function copyOfSpec(root: string): string {
  const copy = tempFolder(join(tmpdir(), "sherpa-refactor-"));
  cpSync(join(root, ".sherpa"), join(copy, ".sherpa"), { recursive: true, filter: (src) => !/[/\\]\.sherpa[/\\](cache|runs)([/\\]|$)/.test(src) });
  return copy;
}

/**
 * Makes the refactor in a fresh copy of `.sherpa`, at the levels the files' provides call for; when the trial still finds a
 * minor version that no longer keeps what it provided, once more with every new version major.
 */
function madeInCopy(root: string, ir: string, refactor: Refactor, at: Date): { copy: string; made: ReturnType<typeof make> } {
  for (const allMajor of [false, true]) {
    const copy = copyOfSpec(root);
    try {
      return { copy, made: make(copy, ir, refactor, at, allMajor) };
    } catch (error) {
      rmSync(copy, { recursive: true, force: true });
      if (allMajor || !(error instanceof RenameRefused && error.rule === "rename/breaks" && /version\/minor/.test(error.message))) throw error;
    }
  }
  throw new Error("unreachable");
}

/** What a refactor would do, made in a copy: nothing is written to the project. Refuses as the refactor would. */
export function previewRefactor(root: string, ir: string, refactor: Refactor, at: Date): RefactorPreview {
  const derived = derivedNames(Workspace.load(root), ir, refactor.element, refactor.to);
  const { copy, made } = madeInCopy(root, ir, refactor, at);
  try {
    return { ir, versions: made.versions, changed: made.renamed.flatMap((r) => r.changed), prose: made.renamed.flatMap((r) => r.prose), derived };
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

/**
 * The flow's IR step for a refactor: made in a copy of `.sherpa`, then brought in by one journaled swap with the flow's record
 * first (S1-02's swap), so a stop anywhere leaves the project as it was or finishes the swap: the step is resumable (S1-00).
 */
export function applyRefactor(root: string, id: string, at: Date): RefactorPreview {
  const change = loadChange(root, id);
  if (!change.refactor) throw new Error(`${id} is not a refactor`);
  const { copy, made } = madeInCopy(root, change.ir, change.refactor, at);
  try {
    const latest = loadChange(copy, id);
    saveChange(copy, { ...latest, irs: made.irs, status: "revised" });
    swapIn(root, copy, id, [relative(root, changePath(root, id))], ".sherpa");
    return { ir: change.ir, versions: made.versions, changed: made.renamed.flatMap((r) => r.changed), prose: made.renamed.flatMap((r) => r.prose), derived: [] };
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}
