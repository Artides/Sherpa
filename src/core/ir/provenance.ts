import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { containsQuote } from "../model/quote.js";
import { loadLog, type DecisionLog } from "../spec/decisions.js";
import { asArray, sha256, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

type Path = (string | number)[];

export interface Sourced {
  /** The element's ID; for the file itself, the ID of the file. */
  id: string;
  path: Path;
  element: Obj;
  origin: Obj;
}

/** Every element of a file that states its own origin, the file first. */
export function sourcedElements(file: IrFile): Sourced[] {
  const out: Sourced[] = [];
  const visit = (value: unknown, path: Path): void => {
    if (Array.isArray(value)) return value.forEach((item, i) => visit(item, [...path, i]));
    if (value === null || typeof value !== "object") return;
    const record = value as Obj;
    if (record["origin"] && typeof record["id"] === "string") out.push({ id: record["id"], path, element: record, origin: record["origin"] });
    for (const [key, item] of Object.entries(record)) if (key !== "requires" && key !== "origin") visit(item, [...path, key]);
  };
  visit(file.data, []);
  return out;
}

/** Every ID an element of the file carries. */
export function elementIds(file: IrFile): Set<string> {
  const ids = new Set<string>();
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) return value.forEach(visit);
    if (value === null || typeof value !== "object") return;
    const record = value as Obj;
    if (typeof record["id"] === "string") ids.add(record["id"]);
    for (const [key, item] of Object.entries(record)) if (key !== "requires") visit(item);
  };
  visit({ ...file.data, id: undefined });
  return ids;
}

/** The text an origin stands on: the decision, the rule, the excerpt, or the premises of an inference. */
export function originText(ws: Workspace, file: IrFile, log: DecisionLog | undefined, origin: Obj): string | undefined {
  const one = (ref: string): string | undefined =>
    log?.entries.find((e) => e["id"] === ref)?.["decision"] ??
    ws.rules.find((r) => r.id === ref)?.statement ??
    asArray<Obj>(file.data["citations"]).find((c) => c["id"] === ref)?.["excerpt"] ??
    asArray<Obj>(file.data["assumptions"]).find((a) => a["id"] === ref)?.["statement"];
  if (origin["type"] === "inference") {
    const texts = asArray<string>(origin["premises"]).map(one).filter((t): t is string => t !== undefined);
    return texts.length > 0 ? texts.join("\n") : undefined;
  }
  return one(origin["ref"]);
}

/**
 * Provenance: every origin resolves to something that exists. A decision is in the file's decision log
 * and in force, a rule is a team rule, a documented fact cites an excerpt that is in a stored snapshot.
 */
export function checkProvenance(ws: Workspace, file: IrFile): Diagnostic[] {
  const out: Diagnostic[] = [];
  const add = (path: Path, rule: string, message: string) => out.push(file.source.finding(path, rule, message));
  const logName = file.data["log"] as string | undefined;
  const log = logName ? loadLog(ws.root, logName) : undefined;
  if (logName && !log) add(["log"], "origin/log", `there is no decision log ${logName}`);
  if (log) out.push(...log.diagnostics);
  const superseded = new Map<string, string>();
  for (const entry of log?.entries ?? []) if (entry["supersedes"]) superseded.set(entry["supersedes"], entry["id"]);
  const citations = asArray<Obj>(file.data["citations"]);
  const assumptions = asArray<Obj>(file.data["assumptions"]);
  const ids = elementIds(file);

  const decision = (ref: string, path: Path): void => {
    if (!logName) return void add(path, "origin/log", `the origin names the decision ${ref} and the file names no decision log; add "log" to its header`);
    if (!log) return;
    if (!log.entries.some((e) => e["id"] === ref)) return void add(path, "origin/unresolved", `the decision log ${logName} has no entry ${ref}`);
    if (superseded.has(ref)) add(path, "origin/superseded", `the decision ${ref} was superseded by ${superseded.get(ref)}`);
  };

  for (const { origin, path } of sourcedElements(file)) {
    const at = [...path, "origin"];
    const ref = origin["ref"] as string;
    switch (origin["type"]) {
      case "decision":
        decision(ref, [...at, "ref"]);
        break;
      case "rule":
        if (!ws.rules.some((r) => r.id === ref)) add([...at, "ref"], "origin/unresolved", `there is no team rule ${ref}`);
        break;
      case "documentation":
        if (!citations.some((c) => c["id"] === ref)) add([...at, "ref"], "origin/unresolved", `the file has no citation ${ref}`);
        break;
      case "assumption":
        if (!assumptions.some((a) => a["id"] === ref)) add([...at, "ref"], "origin/unresolved", `the file has no assumption ${ref}`);
        break;
      case "inference":
        asArray<string>(origin["premises"]).forEach((premise, i) => {
          const known = log?.entries.some((e) => e["id"] === premise) || ws.rules.some((r) => r.id === premise) || citations.some((c) => c["id"] === premise) || ids.has(premise);
          if (!known) add([...at, "premises", i], "origin/premise", `the premise ${premise} is not a decision, a rule, a citation or an element of the file`);
        });
        break;
    }
  }

  asArray<Obj>(file.data["ladder"]).forEach((entry, i) => decision(entry["decision"], ["ladder", i, "decision"]));

  citations.forEach((citation, i) => {
    const snapshot = citation["snapshot"] as Obj | undefined;
    if (!snapshot) return void add(["citations", i], "citation/snapshot", `the citation ${citation["id"]} has no stored snapshot; a verifier reads only stored snapshots`);
    const path = join(ws.root, snapshot["path"]);
    if (!existsSync(path)) return void add(["citations", i, "snapshot", "path"], "citation/snapshot", `there is no snapshot at ${snapshot["path"]}`);
    const text = readFileSync(path, "utf8");
    if (sha256(text) !== snapshot["hash"]) return void add(["citations", i, "snapshot", "hash"], "citation/snapshot", `the snapshot at ${snapshot["path"]} is not the one the citation was taken from`);
    if (!containsQuote(text, citation["excerpt"])) add(["citations", i, "excerpt"], "citation/excerpt", `the excerpt of ${citation["id"]} is not in its snapshot`);
  });
  return out;
}
