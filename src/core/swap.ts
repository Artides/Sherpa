import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { writeText } from "./store.js";

/**
 * A change made in a copy of the project, brought into the project in one recorded step (S1-02, P-A, P-B). The files that
 * differ are first copied beside the project, under `.sherpa/changes/<id>/apply/`, then a journal naming them is written
 * whole; only then is each file renamed into place. A process that dies before the journal leaves the project as it was
 * (the folder is removed by the next writer); one that dies after it leaves a swap the next writer finishes.
 */

/** What is never compared or carried: the repository, the machine's caches and logs, a write in progress, build products. */
const SKIP = /^(\.git|\.sherpa\/runs|\.sherpa\/cache|\.sherpa\/\.lock|\.sherpa\/changes\/[^/]+\/apply)(\/|$)|(^|\/)(\.swiftpm|\.build|build|\.gradle|DerivedData|node_modules)(\/|$)|\.sherpa-tmp$/;

interface Journal {
  /** Files written, in the order they are renamed into place. */
  write: string[];
  /** Files the copy no longer has. */
  remove: string[];
}

let fault: number | undefined;
/** For tests: the swap stops, as a process killed there would, after this many files were renamed into place. */
export function setSwapFault(after?: number): void {
  fault = after;
}

function hashes(root: string): Map<string, string> {
  const out = new Map<string, string>();
  const visit = (rel: string): void => {
    for (const name of readdirSync(join(root, rel))) {
      const path = rel ? `${rel}/${name}` : name;
      if (SKIP.test(path)) continue;
      const stat = statSync(join(root, path), { throwIfNoEntry: false });
      if (!stat) continue;
      if (stat.isDirectory()) visit(path);
      else if (stat.isFile()) out.set(path, createHash("sha256").update(readFileSync(join(root, path))).digest("hex"));
    }
  };
  visit("");
  return out;
}

/**
 * The files of `copy` that differ from the project's, and the project's files the copy no longer has. With `under`, only that
 * folder is compared: a copy of it alone is then a whole copy.
 */
export function differences(project: string, copy: string, first: readonly string[] = [], under?: string): Journal {
  const within = (map: Map<string, string>) => (under === undefined ? map : new Map([...map].filter(([path]) => path === under || path.startsWith(`${under}/`))));
  const before = within(hashes(project));
  const after = within(hashes(copy));
  const write = [...after].filter(([path, hash]) => before.get(path) !== hash).map(([path]) => path);
  // What must land first (the change record) goes first: a read between two renames sees the flow's own work as its own.
  const ordered = [...first.filter((p) => write.includes(p)), ...write.filter((p) => !first.includes(p)).sort()];
  return { write: ordered, remove: [...before.keys()].filter((path) => !after.has(path)).sort() };
}

const applyDir = (project: string, id: string): string => join(project, ".sherpa", "changes", id, "apply");

/** Brings the differences of `copy` into the project, journaled; gives the paths changed. */
export function swapIn(project: string, copy: string, id: string, first: readonly string[] = [], under?: string): string[] {
  const journal = differences(project, copy, first, under);
  const dir = applyDir(project, id);
  rmSync(dir, { recursive: true, force: true });
  for (const path of journal.write) {
    mkdirSync(dirname(join(dir, "files", path)), { recursive: true });
    copyFileSync(join(copy, path), join(dir, "files", path));
  }
  writeText(join(dir, "journal.json"), `${JSON.stringify(journal, null, 2)}\n`);
  finish(project, dir);
  return [...journal.write, ...journal.remove];
}

function finish(project: string, dir: string): void {
  const journal = JSON.parse(readFileSync(join(dir, "journal.json"), "utf8")) as Journal;
  let moved = 0;
  for (const path of journal.write) {
    const staged = join(dir, "files", path);
    // Renamed already by a swap that stopped after it.
    if (!existsSync(staged)) continue;
    if (fault !== undefined && moved >= fault) throw new Error(`the swap stopped after ${moved} file(s) (injected)`);
    mkdirSync(dirname(join(project, path)), { recursive: true });
    renameSync(staged, join(project, path));
    moved++;
  }
  for (const path of journal.remove) rmSync(join(project, path), { force: true });
  rmSync(dir, { recursive: true, force: true });
}

/**
 * Finishes every swap a process left part way, and takes away what one left before its journal was written. Run by a writer
 * when it takes the project's lock, before anything else reads the project to change it.
 */
export function finishSwaps(project: string): string[] {
  const changes = join(project, ".sherpa", "changes");
  if (!existsSync(changes)) return [];
  const done: string[] = [];
  for (const id of readdirSync(changes)) {
    const dir = join(changes, id, "apply");
    if (!existsSync(dir)) continue;
    if (existsSync(join(dir, "journal.json"))) {
      finish(project, dir);
      done.push(id);
    } else rmSync(dir, { recursive: true, force: true });
  }
  return done;
}
