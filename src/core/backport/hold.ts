import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { restoreDrift, targetsOf } from "../generate/drift.js";
import { planTarget } from "../generate/plan.js";
import { loadHand, saveHand } from "../hand/record.js";
import { Refused } from "../refused.js";
import { writeText } from "../store.js";
import { sha256 } from "../util.js";
import { Workspace } from "../workspace.js";
import type { ChangeRecord } from "./change.js";

/**
 * The person's files of a code flow started in place, held from its start until its Result or its close (S1-05, C-2): each
 * model unit it edits is declared `in-change`, so `generate` and another flow's Result leave it alone; and the bytes it had at
 * the start are kept, so a step that reads the code stops when the edit changed since.
 */
const note = (id: string): string => `held by ${id}`;

function inPlace(change: ChangeRecord): boolean {
  return (change.mode ?? "code") === "code" && change.target !== "" && change.worktree === undefined && change.files.length > 0;
}

/** Holds the files of `change` in the project at `root`; gives the hash of each as it is now. */
export function holdFiles(root: string, change: ChangeRecord, now: Date): Record<string, string> {
  if (!inPlace(change)) return {};
  const plan = planTarget(Workspace.load(root), change.target);
  const hand = loadHand(root, change.target);
  const held: Record<string, string> = {};
  for (const path of change.files) {
    const file = join(root, plan.root, path);
    if (existsSync(file)) held[path] = sha256(readFileSync(file, "utf8"));
    // Only a unit the engine writes from a model is written again from the cache; the others are not the engine's to rewrite.
    if (plan.units.find((u) => u.path === path)?.writer === "model" && !hand.files[path]) hand.declared[path] = { at: now.toISOString(), note: note(change.id) };
  }
  saveHand(root, change.target, hand);
  return held;
}

/** Lets go of what `change` held: at its Result (in the copy the Result is made in), and when it closes. */
export function releaseFiles(root: string, change: ChangeRecord): void {
  if (!inPlace(change)) return;
  const hand = loadHand(root, change.target);
  const mine = Object.entries(hand.declared).filter(([, d]) => d.note === note(change.id));
  if (mine.length === 0) return;
  for (const [path] of mine) delete hand.declared[path];
  saveHand(root, change.target, hand);
}

/** The files of `change` whose bytes are no longer what they were when it started. */
export function heldChanged(root: string, change: ChangeRecord): string[] {
  if (!inPlace(change) || !change.held) return [];
  const plan = planTarget(Workspace.load(root), change.target);
  return Object.entries(change.held)
    .filter(([path, hash]) => {
      const file = join(root, plan.root, path);
      return !existsSync(file) || sha256(readFileSync(file, "utf8")) !== hash;
    })
    .map(([path]) => path);
}

export const EDIT_CHANGED = "edit/changed";

/** Why a step that reads the code does not run: the person's edit changed since the flow started. */
export function editChangedWhy(paths: string[]): string {
  return `your edit changed since the flow started (${paths.join(", ")}): start the flow again, or go on with the files as they are now (flow next with confirm)`;
}

/** Refuses a step that reads the code when the edit changed since the start (exit 5, rule `edit/changed`). */
export function refuseIfChanged(root: string, change: ChangeRecord): void {
  const changed = heldChanged(root, change);
  if (changed.length > 0) throw new Refused(EDIT_CHANGED, editChangedWhy(changed));
}

/** The hash of each held file as it is now: the person confirmed the edit as it stands is the flow's. */
export function rehold(root: string, change: ChangeRecord): Record<string, string> {
  if (!inPlace(change)) return {};
  const plan = planTarget(Workspace.load(root), change.target);
  const held: Record<string, string> = {};
  for (const path of change.files) {
    const file = join(root, plan.root, path);
    if (existsSync(file)) held[path] = sha256(readFileSync(file, "utf8"));
  }
  return held;
}

/**
 * In the copy a Result is made in: the work in progress that is not this flow's (another flow's held files, an edit declared
 * by hand, an edit not declared) is set aside, so the Result is judged on the engine's code and this flow's own. `putBack`
 * restores, in the copy, the bytes and declarations the project has, so the swap leaves that work as it is (S1-05, C-2b).
 */
export function setAside(copy: string, change: ChangeRecord): { putBack: (project: string) => void } {
  const ws = Workspace.load(copy);
  const lifted: Record<string, Record<string, { at: string; note?: string }>> = {};
  const restored: string[] = [];
  for (const target of targetsOf(ws)) {
    const own = (path: string): boolean => target === change.target && change.files.includes(path);
    const hand = loadHand(copy, target);
    const others = Object.entries(hand.declared).filter(([path]) => !own(path));
    if (others.length > 0) {
      lifted[target] = Object.fromEntries(others);
      for (const [path] of others) delete hand.declared[path];
      saveHand(copy, target, hand);
    }
    restored.push(...restoreDrift(copy, target, (path) => !own(path)).restored);
  }
  return {
    putBack(project: string): void {
      for (const path of restored) {
        const from = join(project, path);
        if (existsSync(from)) writeText(join(copy, path), readFileSync(from));
        else rmSync(join(copy, path), { force: true });
      }
      for (const [target, entries] of Object.entries(lifted)) {
        const hand = loadHand(copy, target);
        Object.assign(hand.declared, entries);
        saveHand(copy, target, hand);
      }
    },
  };
}
