import { existsSync, mkdirSync, readFileSync, readdirSync } from "node:fs";
import { appendText, jsonLines, writeText } from "../store.js";
import { basename, join } from "node:path";
import { parseDocument } from "yaml";
import { sha256 } from "../util.js";
import { clockNow } from "../clock.js";

/**
 * The operation log (the provenance register of the brief): for each IR file, every operation that wrote it, in order. A draft
 * is valid only as the end of a chain of recorded operations that a program can apply again, with no model, to get the same
 * bytes. A model's output is recorded as it was returned; a program operation by what it set.
 *
 * The limit, as the brief states it: an agent with access to the disk can forge a coherent chain. The log makes every change
 * reproducible and stops shortcuts; it is not a cryptographic proof of who wrote what.
 */

export type Path = (string | number)[];

export type Operation =
  /** A whole file, as a role (the writer) returned it, or as a person's tooling created it. */
  | { kind: "write"; text: string }
  /** What a program set and removed in the YAML: links, asset hashes, a new version, a freeze. */
  | { kind: "set"; by: "link" | "asset-hash" | "bump" | "freeze" | "revise" | "scenario" | "rename" | "edit"; set: { path: Path; value: unknown }[]; remove?: Path[]; patch?: unknown }
  /** The file was taken away (a writer's earlier attempt). */
  | { kind: "remove" };

export interface Line {
  from: string | null;
  to: string | null;
  op: Operation;
  role?: string;
  model?: string;
  run?: string;
  /** For an author's operation: the hash of the conventions it was written under. */
  conventions?: string;
  at: string;
}

const YAML_OUT = { lineWidth: 0, flowCollectionPadding: false } as const;

const dirOf = (root: string) => join(root, ".sherpa", "ir", "operations");
/** The log of `.sherpa/ir/notes.domain.yaml` is `.sherpa/ir/operations/notes.domain.jsonl`. */
export const logPath = (root: string, file: string) => join(dirOf(root), `${basename(file, ".yaml")}.jsonl`);

export function readLog(root: string, file: string): Line[] {
  const path = logPath(root, file);
  if (!existsSync(path)) return [];
  return jsonLines<Line>(readFileSync(path, "utf8"));
}

/** Applies one operation to the bytes of a file. Pure: the replay and the engine apply the same function. */
export function apply(text: string | null, op: Operation): string | null {
  if (op.kind === "write") return op.text;
  if (op.kind === "remove") return null;
  if (text === null) throw new Error(`a ${op.by} on a file that does not exist`);
  const doc = parseDocument(text);
  for (const path of op.remove ?? []) doc.deleteIn(path);
  for (const { path, value } of op.set) doc.setIn(path, doc.createNode(value));
  return doc.toString(YAML_OUT);
}

/** Records an operation that took the file from `before` to `after` (its bytes, or null when absent). */
export function record(root: string, file: string, before: string | null, after: string | null, op: Operation, who: { role?: string; model?: string; run?: string; at?: Date; conventions?: string } = {}): void {
  mkdirSync(dirOf(root), { recursive: true });
  const line: Line = {
    from: before === null ? null : sha256(before),
    to: after === null ? null : sha256(after),
    op,
    ...(who.role ? { role: who.role } : {}),
    ...(who.model ? { model: who.model } : {}),
    ...(who.run ? { run: who.run } : {}),
    ...(who.conventions ? { conventions: who.conventions } : {}),
    at: (who.at ?? clockNow()).toISOString(),
  };
  // An operation that changes no byte is not a step of the chain: an act given again after a stop records nothing twice (S1-00).
  if (line.from !== null && line.from === line.to) return;
  // A last line that starts from these bytes but does not end at them was recorded and never written: a process stopped
  // between the two (S1-00). It is dropped, so the chain ends at the file as it is and the step that runs again records once.
  const path = logPath(root, file);
  const lines = readLog(root, file);
  const last = lines.at(-1);
  if (last && last.from === line.from && last.to !== line.from) writeText(path, lines.slice(0, -1).map((l) => `${JSON.stringify(l)}\n`).join(""));
  appendText(path, `${JSON.stringify(line)}\n`);
}

/** Applies a program operation to a file on disk and records it. Gives the new bytes. */
export function applyAndRecord(root: string, file: string, op: Extract<Operation, { kind: "set" }>, who: { run?: string; at?: Date } = {}): string {
  const path = join(root, file);
  const before = readFileSync(path, "utf8");
  const after = apply(before, op)!;
  // The caller writes; this function only says what the bytes are and records how they came.
  record(root, file, before, after, op, who);
  return after;
}

/** The lines of the chain that ends at the file as it is: everything after the last freeze. */
function currentChain(lines: Line[]): Line[] {
  const last = lines.map(isFreeze).lastIndexOf(true);
  return lines.slice(last + 1);
}

function isFreeze(l: Line): boolean {
  return l.op.kind === "set" && l.op.by === "freeze";
}

/** The chain a replay checks: the operations since the last freeze or, when the file is frozen and none followed, those that led to its freeze, the freeze included (0059 §20). */
function chainToCheck(lines: Line[]): Line[] {
  const current = currentChain(lines);
  if (current.length > 0 || lines.length === 0) return current;
  const before = lines.slice(0, -1).map(isFreeze).lastIndexOf(true);
  return lines.slice(before + 1);
}

/** The frozen copies of the project, by the hash of their bytes: where the chain of a new version starts. */
function frozenByHash(root: string): Map<string, string> {
  const out = new Map<string, string>();
  const dir = join(root, ".sherpa", "ir", "frozen");
  if (!existsSync(dir)) return out;
  for (const id of readdirSync(dir)) {
    const sub = join(dir, id);
    for (const name of existsSync(sub) ? readdirSync(sub).filter((n) => n.endsWith(".yaml")) : []) {
      const text = readFileSync(join(sub, name), "utf8");
      out.set(sha256(text), text);
    }
  }
  return out;
}

/** Why a draft is not the end of its recorded chain, or nothing when it is. Reads hashes only; `replay` applies the operations. */
export function handEdited(root: string, file: string, text: string): string | undefined {
  const lines = readLog(root, file);
  if (lines.length === 0) return `${file} has no operation log: only engine operations write an IR draft`;
  const last = lines.at(-1)!;
  if (last.to !== sha256(text)) return `${file} is not what its last recorded operation wrote: it was edited outside the engine`;
  return undefined;
}

export interface Replayed {
  file: string;
  ok: boolean;
  operations: number;
  problem?: string;
}

/**
 * Applies the recorded operations of the current chain of a draft (or, for a frozen file, of the chain that ended in its freeze) again, from its start, and compares the bytes at each step
 * and at the end with the file. Calls no model and writes nothing.
 */
export function replay(root: string, file: string): Replayed {
  const lines = chainToCheck(readLog(root, file));
  const path = join(root, file);
  const disk = existsSync(path) ? readFileSync(path, "utf8") : null;
  if (lines.length === 0) return { file, ok: false, operations: 0, problem: "no operation is recorded for this file" };
  let text: string | null;
  const start = lines[0]!.from;
  if (start === null) text = null;
  else {
    const frozen = frozenByHash(root).get(start);
    if (frozen === undefined) return { file, ok: false, operations: 0, problem: `the chain starts at ${start}, which is no frozen copy` };
    text = frozen;
  }
  for (const [i, line] of lines.entries()) {
    const at = text === null ? null : sha256(text);
    if (line.from !== at) return { file, ok: false, operations: i, problem: `operation ${i + 1} starts from ${line.from}, and the bytes before it are ${at}` };
    try {
      text = apply(text, line.op);
    } catch (e) {
      return { file, ok: false, operations: i, problem: `operation ${i + 1} cannot be applied: ${(e as Error).message}` };
    }
    const now = text === null ? null : sha256(text);
    if (now !== line.to) return { file, ok: false, operations: i + 1, problem: `operation ${i + 1} gives ${now}, and the log says ${line.to}` };
  }
  if (text !== disk) return { file, ok: false, operations: lines.length, problem: "the operations give other bytes than the file" };
  return { file, ok: true, operations: lines.length };
}

/** The drafts of the project: every IR file whose status is not frozen. */
export function drafts(root: string): string[] {
  const dir = join(root, ".sherpa", "ir");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((n) => n.endsWith(".yaml"))
    .sort()
    .filter((n) => {
      try {
        return parseDocument(readFileSync(join(dir, n), "utf8")).get("status") !== "frozen";
      } catch {
        return true;
      }
    })
    .map((n) => join(".sherpa", "ir", n));
}
