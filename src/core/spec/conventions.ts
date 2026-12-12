import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { answerProblem } from "../answers.js";
import { loadApprovers } from "../approvers.js";
import { readYaml, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { loadLog } from "./decisions.js";

const FILE = (root: string) => join(root, ".sherpa", "conventions.yaml");
const HEADER = "Conventions: the team's permanent intent, each from a person's signed answer. Append-only. Written by the engine.";

/** The hash of the conventions as they are: an input of the writer and the reviser, recorded in the operation log. */
export function conventionsHash(root: string): string {
  return existsSync(FILE(root)) ? sha256(readFileSync(FILE(root), "utf8")) : "none";
}

export function loadConventions(root: string): { entries: Obj[]; problems: string[] } {
  const loaded = readYaml(root, FILE(root), "conventions.schema.json");
  if (!loaded) return { entries: [], problems: [] };
  if (loaded.diagnostics.length > 0) return { entries: [], problems: loaded.diagnostics.map((d) => d.message) };
  return { entries: asArray<Obj>(loaded.data["entries"]), problems: [] };
}

/** The text the authors of the IR read: the conventions in force, or nothing. */
export function conventionsText(root: string): string | undefined {
  return existsSync(FILE(root)) ? readFileSync(FILE(root), "utf8") : undefined;
}

/** Adds a convention born from a signed answer, and gives its ID. */
export function addConvention(root: string, text: string, from: string, now: Date): string {
  const { entries, problems } = loadConventions(root);
  if (problems.length > 0) throw new Error(`the conventions file is not valid: ${problems[0]}`);
  const next = entries.reduce((max, e) => Math.max(max, Number(String(e["id"]).slice(2))), 0) + 1;
  const id = `C-${String(next).padStart(3, "0")}`;
  writeYaml(FILE(root), { entries: [...entries, { id, text, from, at: now.toISOString() }] }, HEADER);
  return id;
}

/** Each convention must name a signed answer, in a decision log, that closes a question and holds. */
export function conventionProblems(root: string): { id: string; message: string }[] {
  const { entries, problems } = loadConventions(root);
  if (problems.length > 0) return problems.map((message) => ({ id: "file", message }));
  const approvers = loadApprovers(root);
  return entries.flatMap((c) => {
    const [log, decision] = String(c["from"]).split("#");
    const entry = loadLog(root, log!)?.entries.find((e) => e["id"] === decision);
    if (!entry) return [{ id: c["id"], message: `${c["id"]} comes from ${c["from"]}, which is not in the decision logs` }];
    if (!entry["closes"]) return [{ id: c["id"], message: `${c["id"]} comes from ${c["from"]}, which answers no question` }];
    const problem = answerProblem(entry, approvers);
    return problem ? [{ id: c["id"], message: `${c["id"]} comes from ${c["from"]}, and that answer does not count: ${problem}` }] : [];
  });
}
