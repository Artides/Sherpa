/**
 * The clarifications of report-m9 §8.2, as recorded engine operations on a copy of the sample (never on examples/notes).
 *
 *   tsx docs/m9/proposal/clarify.ts <copy> <notes.domain|notes.note-store|notes.feature|notes.app>
 *
 * Opens the next patch version of the frozen file ("ir bump"), sets the texts below by recorded operations, then writes the
 * interface snapshots again ("ir link"). Run it on one file at a time, in the order above: G2 and the freeze of a file come
 * before the next one, because a file is frozen after what it requires. The words are a person's answers to the probe's
 * questions (A1, A2, A3; B1 and B3's wording); only texts change, so the vectors stay those of the frozen versions.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseDocument } from "yaml";
import * as api from "../../../src/core/api.js";
import { apply, record, type Path } from "../../../src/core/ir/operations.js";
import { Workspace } from "../../../src/core/workspace.js";

const [root, id] = process.argv.slice(2);
if (!root || !id) throw new Error("usage: tsx docs/m9/proposal/clarify.ts <copy> <IR>");

/** A text to set, by the IDs on its path: `["errors", "InvalidNote", "fields", "invariant", "description"]`. */
type Text = { at: string[]; text: string };

const TEXTS: Record<string, Text[]> = {
  "notes.domain": [
    // A1: which invariant the error names when two break.
    { at: ["errors", "InvalidNote", "fields", "invariant", "description"], text: "The ID of the first invariant of the note's type, in the order written, that does not hold." },
    // The same on the error itself: the Markdown view, the probe's second reading, shows an error's description but not its fields'.
    { at: ["errors", "InvalidNote", "description"], text: "A note breaks an invariant. Its field invariant holds the ID of the first invariant of the note's type, in the order written, that does not hold." },
    // B1's wording: an ignored pair of a domain machine still ends the step with its error.
    { at: ["stateMachines", "NoteLifecycle", "ignored", "0", "rationale"], text: "A draft was never stored, so there is nothing to archive: archiving a draft ends the use case with the error its step names." },
  ],
  "notes.note-store": [
    // A2: a note's place in the list.
    { at: ["operations", "list", "description"], text: "Gives every stored note, saved and archived, most recently saved first: a note's place is the time of its last save that returned, so a note that is replaced moves to the front." },
    // A3 and B3's wording: a save that returns is kept across a kill; a new ID no stored note has. (A description holds 240 characters.)
    { at: ["operations", "save", "description"], text: "Stores a note. A note with an empty ID is new and gets one; otherwise it replaces the stored note with that ID, or is stored under that ID when no stored note has it. A save that returns is kept when the app is closed or killed." },
    // Asked by every call of the probe on the clarified port (run 3, 4 of 4), and by the reviewer in run 2 (B5): a new note's ID is new.
    { at: ["operations", "save", "postconditions", "hasId", "description"], text: "The stored note has an ID. The ID a new note gets differs from the ID of every note already stored." },
    // Asked by every call of the probe once the above was written (run 3): a save cut short before it returns. Answered: all or nothing, and no later effect (the reviewer's concurrency finding on the first wording).
    { at: ["operations", "save", "postconditions", "sameContent", "description"], text: "Title, body and status are stored as given. A save cut short before it returns, because the caller cancels it or the app is closed or killed, has stored the whole note or nothing, and has no later effect." },
    // A3: a save that ends with Unavailable, by a failure or by the timeout, changed nothing and has no later effect.
    { at: ["errors", "Unavailable", "description"], text: "The store could not read or write, or took longer than the timeout. An operation that ends with it changed nothing and has no later effect: the stored notes are as they were before the call." },
  ],
  "notes.feature": [
    // B1's wording in the use cases: no transition, so the step ends with its error.
    { at: ["useCases", "editNote", "steps", "markSavedAgain", "description"], text: "Sends save to the lifecycle of the note; an archived note has no transition on save, so the step ends with the error it names." },
    { at: ["useCases", "archiveNote", "steps", "markArchived", "description"], text: "Sends archive to the lifecycle of the note; a draft or an archived note has no transition on archive, so the step ends with the error it names." },
  ],
  "notes.app": [],
};

/** The YAML path of a text: each ID becomes the index of the item with that ID in its list. */
function pathOf(data: unknown, at: string[]): Path {
  const out: Path = [];
  let node = data as Record<string, unknown> | unknown[];
  for (const part of at) {
    if (Array.isArray(node)) {
      const index = /^\d+$/.test(part) ? Number(part) : node.findIndex((item) => (item as { id?: string })?.id === part);
      if (index < 0 || index >= node.length) throw new Error(`no item ${part} at ${out.join(".")}`);
      out.push(index);
      node = node[index] as never;
    } else {
      if (!(part in node)) throw new Error(`no key ${part} at ${out.join(".")}`);
      out.push(part);
      node = (node as Record<string, unknown>)[part] as never;
    }
  }
  return out;
}

const texts = TEXTS[id];
if (!texts) throw new Error(`no clarification for ${id}`);
api.irBump(root, id, "patch");
const file = Workspace.load(root).file(id)!;
const full = join(root, file.path);
for (const t of texts) {
  const before = readFileSync(full, "utf8");
  const op = { kind: "set" as const, by: "revise" as const, set: [{ path: pathOf(parseDocument(before).toJS(), t.at), value: t.text }] };
  const after = apply(before, op)!;
  record(root, file.path, before, after, op, { role: "person", run: "m9-proposal" });
  writeFileSync(full, after);
}
const linked = api.irLink(root);
console.log(JSON.stringify({ ir: id, version: Workspace.load(root).file(id)!.version, texts: texts.length, linked: linked.changed }, null, 2));
