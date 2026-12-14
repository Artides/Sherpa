import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Diagnostic } from "../diagnostics.js";
import { Paths, readYaml, type Loaded } from "../store.js";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import { answerRoles, signAnswer } from "../answers.js";
import { addConvention } from "./conventions.js";
import { appendDecision, loadLogs } from "./decisions.js";

export interface Statement {
  id: string;
  statement: string;
  turns: number[];
  section: "expectedResult" | "guardrails" | "outOfScope" | "nonFunctional";
  index: number;
  criterion?: Obj;
}

export interface Brief {
  id: string;
  data: Obj;
  loaded: Loaded;
  hash: string;
  turns: Obj[];
  diagnostics: Diagnostic[];
}

export const GATES = ["G1", "G2", "G3", "G4"] as const;
export type GateName = (typeof GATES)[number];

export function statements(brief: Obj): Statement[] {
  return (["expectedResult", "guardrails", "outOfScope", "nonFunctional"] as const).flatMap((section) =>
    asArray<Obj>(brief[section]).map((s, index) => ({ id: s["id"], statement: s["statement"], turns: asArray<number>(s["turns"]), section, index, ...(s["criterion"] ? { criterion: s["criterion"] } : {}) })),
  );
}

/**
 * Loads a brief and runs the deterministic checks of G1 on it: the template is complete (the schema),
 * IDs are unique, every statement names turns that exist, and the transcript is the one the brief was written from.
 */
export function loadBrief(root: string, id: string): Brief | undefined {
  const paths = new Paths(root);
  const loaded = readYaml(root, paths.brief(id), "brief.schema.json");
  if (!loaded) return undefined;
  const diagnostics = [...loaded.diagnostics];
  const data = loaded.data;
  const turns: Obj[] = [];
  if (diagnostics.length === 0) {
    const at = (path: (string | number)[], ruleId: string, message: string) => diagnostics.push(loaded.source.finding(path, ruleId, message));
    if (data["id"] !== id) at(["id"], "brief/id", `the brief is named ${data["id"]} and its file ${id}`);
    // The transcripts of the chain: the first, then each incremental interview's (0172). Their turns are numbered on.
    const chain: { path: string; hash: string; at: (string | number)[] }[] = [{ ...data["interview"], at: ["interview"] }, ...asArray<Obj>(data["interviews"]).map((t, i) => ({ path: t["path"], hash: t["hash"], at: ["interviews", i] }))];
    let transcript: Loaded | undefined;
    const byTranscript = new Map<string, Set<number>>();
    for (const link of chain) {
      const transcriptPath = join(root, link.path);
      const loadedT = readYaml(root, transcriptPath, "interview.schema.json");
      if (!loadedT) {
        at([...link.at, "path"], "brief/interview", `there is no transcript at ${link.path}`);
        continue;
      }
      transcript ??= loadedT;
      if (loadedT.diagnostics.length > 0) diagnostics.push(...loadedT.diagnostics);
      else {
        const own = asArray<Obj>(loadedT.data["turns"]);
        turns.push(...own);
        byTranscript.set(String(loadedT.data["id"]), new Set(own.map((t) => t["n"] as number)));
        if (sha256(readFileSync(transcriptPath)) !== link.hash) at([...link.at, "hash"], "brief/interview-hash", "the transcript has changed since the brief was written from it");
      }
    }
    const numbers = new Set(turns.map((t) => t["n"]));
    const all = statements(data);
    const seen = new Set<string>();
    const checkTurns = (path: (string | number)[], list: unknown, from?: unknown) => {
      // An entry of a later interview cites turns of that transcript only.
      const own = typeof from === "string" ? byTranscript.get(from) : undefined;
      if (typeof from === "string" && !own) at([...path, "interview"], "brief/interview", `${from} is not a transcript of the brief's chain`);
      asArray<number>(list).forEach((n, i) => {
        if (transcript && !numbers.has(n)) at([...path, "turns", i], "brief/turn", `the interview has no turn ${n}`);
        else if (own && !own.has(n)) at([...path, "turns", i], "brief/turn", `turn ${n} is not of the interview ${from}`);
      });
    };
    for (const s of all) {
      if (seen.has(s.id)) at([s.section, s.index, "id"], "brief/ids", `the ID ${s.id} appears twice`);
      seen.add(s.id);
      checkTurns([s.section, s.index], s.turns, asArray<Obj>(data[s.section])[s.index]?.["interview"]);
    }
    asArray<Obj>(data["domain"]["terms"]).forEach((t, i) => checkTurns(["domain", "terms", i], t["turns"], t["interview"]));
    const questions = new Set<string>();
    asArray<Obj>(data["openQuestions"]).forEach((q, i) => {
      if (questions.has(q["id"])) at(["openQuestions", i, "id"], "brief/ids", `the ID ${q["id"]} appears twice`);
      questions.add(q["id"]);
      checkTurns(["openQuestions", i], q["turns"], q["interview"]);
      asArray<string>(q["about"]).forEach((ref, j) => {
        if (!seen.has(ref)) at(["openQuestions", i, "about", j], "brief/about", `${q["id"]} is about ${ref}, which is not a statement of the brief`);
      });
    });
  }
  return { id, data, loaded, hash: hashOf(data), turns, diagnostics };
}

/** The decision that closed each question of a brief, by question ID. */
export function closedQuestions(root: string, briefId: string): Map<string, Obj> {
  const closed = new Map<string, Obj>();
  for (const log of loadLogs(root)) {
    if (log.brief !== briefId) continue;
    for (const entry of log.entries) if (typeof entry["closes"] === "string" && /^Q-/.test(entry["closes"])) closed.set(entry["closes"], entry);
  }
  return closed;
}

export function openQuestions(root: string, brief: Brief): Obj[] {
  const closed = closedQuestions(root, brief.id);
  return asArray<Obj>(brief.data["openQuestions"]).filter((q) => !closed.has(q["id"]));
}

/**
 * The status check every gate runs: a question still open at the gate where it had to close fails the gate.
 * Nothing falls back to a default on its own.
 */
export function overdueQuestions(root: string, brief: Brief, gate: GateName): Diagnostic[] {
  const reached = GATES.indexOf(gate);
  const all = asArray<Obj>(brief.data["openQuestions"]);
  return openQuestions(root, brief)
    .filter((q) => GATES.indexOf(q["closesAt"]) <= reached)
    .map((q) =>
      brief.loaded.source.finding(
        ["openQuestions", all.indexOf(q)],
        "question/overdue",
        `${q["id"]} had to be closed by ${q["closesAt"]} and is still open; its owner is ${q["owner"]}${q["highRisk"] ? " and, being high risk, it cannot take its default" : ""}`,
      ),
    );
}

/** Closes a question with an answer or with its default, as a decision. A high-risk question never takes its default. */
export function closeQuestion(root: string, briefId: string, questionId: string, how: { answer?: string; key: string; convention?: string }, now: Date): { decision: string; convention?: string } {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  const question = openQuestions(root, brief).find((q) => q["id"] === questionId);
  if (!question) throw new Error(`${questionId} is not an open question of the brief ${briefId}`);
  if (how.answer === undefined && question["highRisk"]) throw new Error(`${questionId} is high risk and cannot be closed with its default; give an answer`);
  const text = how.answer ?? question["default"];
  // The person's answer is signed with their key: an owner closes a question of the brief (0052).
  const entry = signAnswer(root, { decision: `${question["question"]} ${how.answer === undefined ? "The default is taken" : "Answer"}: ${text}`, source: "gate", closes: questionId }, how.key, answerRoles(), now);
  const decision = appendDecision(root, briefId, entry, now, briefId);
  // A convention is born only here, from a signed answer, and names it.
  const convention = how.convention !== undefined ? addConvention(root, how.convention, `${briefId}#${decision}`, now) : undefined;
  return { decision, ...(convention ? { convention } : {}) };
}

export function transcriptText(turns: readonly Obj[], numbers?: readonly number[]): string {
  return turns
    .filter((t) => !numbers || numbers.includes(t["n"]))
    // A read-back is marked, and an answer that picked an option says which (0081).
    .map((t) => `[${t["n"]}] ${t["by"]}${t["kind"] === "readback" ? " (read-back)" : ""}: ${t["text"]}${t["chose"] ? ` (chose: ${t["chose"]})` : ""}`)
    .join("\n");
}

export function briefExists(root: string, id: string): boolean {
  return existsSync(new Paths(root).brief(id));
}
