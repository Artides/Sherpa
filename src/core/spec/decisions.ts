import { existsSync } from "node:fs";
import { basename } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { Paths, listFiles, readYaml, writeYaml, type Loaded } from "../store.js";
import { stringify } from "yaml";
import { asArray, hashOf, type Obj } from "../util.js";

export interface DecisionLog {
  log: string;
  brief?: string;
  entries: Obj[];
  loaded: Loaded;
  diagnostics: Diagnostic[];
}

const HEADER = "Decision log. Append-only: an entry is never edited, only superseded by a later one.";

export function loadLog(root: string, log: string): DecisionLog | undefined {
  const loaded = readYaml(root, new Paths(root).decisions(log), "decisions.schema.json");
  if (!loaded) return undefined;
  const diagnostics = [...loaded.diagnostics];
  const entries = diagnostics.length > 0 ? [] : asArray<Obj>(loaded.data["entries"]);
  const seen = new Set<string>();
  entries.forEach((entry, index) => {
    if (seen.has(entry["id"])) diagnostics.push(loaded.source.finding(["entries", index, "id"], "decisions/ids", `the entry ${entry["id"]} appears twice`));
    seen.add(entry["id"]);
    if (entry["supersedes"] && !entries.slice(0, index).some((e) => e["id"] === entry["supersedes"])) {
      diagnostics.push(loaded.source.finding(["entries", index, "supersedes"], "decisions/supersedes", `${entry["id"]} supersedes ${entry["supersedes"]}, which is not an earlier entry`));
    }
  });
  if (diagnostics.length === 0 && loaded.data["log"] !== log) diagnostics.push(loaded.source.finding(["log"], "decisions/name", `the log is named ${loaded.data["log"]} and its file ${log}`));
  return { log, ...(loaded.data["brief"] ? { brief: loaded.data["brief"] } : {}), entries, loaded, diagnostics };
}

export function loadLogs(root: string): DecisionLog[] {
  return listFiles(`${new Paths(root).dir}/decisions`, ".yaml").map((path) => loadLog(root, basename(path, ".yaml"))!);
}

/** The entries in force: the ones no later entry supersedes. */
export function inForce(log: DecisionLog): Obj[] {
  const superseded = new Set(log.entries.map((e) => e["supersedes"]).filter(Boolean));
  return log.entries.filter((e) => !superseded.has(e["id"]));
}

/**
 * The entries the authors of the IR read (the writer, the reviser, from M7 the scenario writer): the spec side, and the code
 * side only where an entry says which elements it touches. A code entry with no `touches` is a platform's own choice.
 */
export function authorsEntries(log: DecisionLog): Obj[] {
  return log.entries.filter((e) => !codeSide(e) || asArray(e["touches"]).length > 0).map(withoutIdentity);
}

/** Who gave an act, as git names them (`author`: a name and an email), and where a key came from, never reach a prompt (0179). */
function withoutIdentity(entry: Obj): Obj {
  if (entry["author"] === undefined && entry["keySource"] === undefined) return entry;
  const { author: _author, keySource: _keySource, ...rest } = entry;
  return rest;
}

/** A code entry: said so, or the decision on a finding of G3, which is about code even when it was written before sides existed. */
export function codeSide(entry: Obj): boolean {
  return entry["side"] === "code" || /^g3\./.test(String(entry["closes"] ?? ""));
}

/** The log as the authors read it, as YAML text. */
export function authorsText(log: DecisionLog): string {
  return stringify({ log: log.log, ...(log.brief ? { brief: log.brief } : {}), entries: authorsEntries(log) }, { lineWidth: 0 });
}

/** What an approval remembers of a log, to notice later that an old entry was edited. */
export function logMark(log: DecisionLog): { log: string; count: number; hash: string } {
  return { log: log.log, count: log.entries.length, hash: hashOf(log.entries) };
}

/** Whether the first `mark.count` entries are still the ones the mark saw. */
export function logKept(log: DecisionLog, mark: { count: number; hash: string }): boolean {
  return log.entries.length >= mark.count && hashOf(log.entries.slice(0, mark.count)) === mark.hash;
}

/** Appends an entry and returns its ID. The only way the engine changes a log. */
export function appendDecision(root: string, logName: string, entry: Obj, now: Date, brief?: string): string {
  const path = new Paths(root).decisions(logName);
  const existing = existsSync(path) ? loadLog(root, logName) : undefined;
  if (existing && existing.diagnostics.length > 0) throw new Error(`the decision log ${logName} is not valid; fix it before adding to it`);
  const entries = existing?.entries ?? [];
  const next = entries.reduce((max, e) => Math.max(max, Number(String(e["id"]).slice(2))), 0) + 1;
  const id = `D-${String(next).padStart(3, "0")}`;
  const data: Obj = { log: logName, ...(existing?.brief ?? brief ? { brief: existing?.brief ?? brief } : {}), entries: [...entries, { id, date: now.toISOString().slice(0, 10), ...entry }] };
  writeYaml(path, data, HEADER);
  return id;
}
