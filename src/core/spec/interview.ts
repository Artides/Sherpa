import { existsSync, readFileSync } from "node:fs";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Paths, readYaml, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { loadBrief, transcriptText, type Brief } from "./brief.js";

const TURN_SCHEMA = {
  type: "object",
  required: ["done", "question"],
  properties: {
    done: { type: "boolean", description: "True when the transcript settles everything a brief needs." },
    question: { type: "string", description: "The next question for the developer. Empty when done." },
  },
  additionalProperties: false,
};

const TURNS = { type: "array", items: { type: "integer" } };
const STATEMENT = { type: "object", required: ["id", "statement", "turns"], properties: { id: { type: "string" }, statement: { type: "string" }, turns: TURNS }, additionalProperties: false };
const MEASURED = {
  type: "object",
  required: ["id", "statement", "criterion", "turns"],
  properties: {
    id: { type: "string" },
    statement: { type: "string" },
    criterion: {
      type: "object",
      required: ["metric", "operator", "value", "unit"],
      properties: { metric: { type: "string" }, operator: { type: "string", enum: ["<", "<=", "==", ">=", ">"] }, value: { type: "number" }, unit: { type: "string" } },
      additionalProperties: false,
    },
    turns: TURNS,
  },
  additionalProperties: false,
};

/** The brief as a model returns it: the same content as the brief schema, inside the subset structured output supports. */
const BRIEF_WIRE_SCHEMA = {
  type: "object",
  required: ["title", "domain", "expectedResult", "guardrails", "outOfScope", "nonFunctional", "openQuestions"],
  properties: {
    title: { type: "string" },
    domain: {
      type: "object",
      required: ["summary", "terms"],
      properties: {
        summary: { type: "string" },
        terms: { type: "array", items: { type: "object", required: ["term", "definition", "turns"], properties: { term: { type: "string" }, definition: { type: "string" }, turns: TURNS }, additionalProperties: false } },
      },
      additionalProperties: false,
    },
    expectedResult: { type: "array", items: STATEMENT },
    guardrails: { type: "array", items: MEASURED },
    outOfScope: { type: "array", items: STATEMENT },
    nonFunctional: { type: "array", items: MEASURED },
    openQuestions: {
      type: "array",
      items: {
        type: "object",
        required: ["id", "question", "owner", "closesAt", "default", "highRisk", "about", "turns"],
        properties: {
          id: { type: "string" },
          question: { type: "string" },
          owner: { type: "string" },
          closesAt: { type: "string", enum: ["G1", "G2", "G3", "G4"] },
          default: { type: "string" },
          highRisk: { type: "boolean" },
          about: { type: "array", items: { type: "string" } },
          turns: TURNS,
        },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

export interface Transcript {
  id: string;
  turns: Obj[];
}

export function loadTranscript(root: string, id: string): Transcript | undefined {
  const loaded = readYaml(root, new Paths(root).interview(id), "interview.schema.json");
  if (!loaded) return undefined;
  if (loaded.diagnostics.length > 0) throw new Error(`${loaded.source.file} is not valid: ${loaded.diagnostics[0]!.message}`);
  return { id, turns: asArray<Obj>(loaded.data["turns"]) };
}

/** Appends a turn to the transcript. The transcript is append-only and is the only memory of the interview. */
export function addTurn(root: string, id: string, by: "interviewer" | "developer", text: string): Transcript {
  if (text.trim() === "") throw new Error("a turn has text");
  const turns = loadTranscript(root, id)?.turns ?? [];
  turns.push({ n: turns.length + 1, by, text: text.trim() });
  writeYaml(new Paths(root).interview(id), { sherpa: "0.1", kind: "interview", id, turns }, "Interview transcript. Append-only.");
  return { id, turns };
}

/** Asks the interviewer for the next question. `done` when it has none. */
export async function nextQuestion(runner: ModelRunner, transcript: Transcript): Promise<{ done: boolean; question: string }> {
  const result = await runner.call<{ done: boolean; question: string }>({
    role: "interviewer",
    label: `interview.turn:${transcript.id}:${transcript.turns.length + 1}`,
    system: [{ text: `${prompt("interviewer")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `The transcript so far:\n\n${quoted(`interview ${transcript.id}`, transcriptText(transcript.turns))}` }],
    output: { schema: TURN_SCHEMA },
  });
  return result.output.done || result.output.question.trim() === "" ? { done: true, question: "" } : result.output;
}

function tidy(wire: Obj, id: string, interviewPath: string, interviewHash: string): Obj {
  return {
    sherpa: "0.1",
    kind: "brief",
    id,
    title: wire["title"],
    interview: { path: interviewPath, hash: interviewHash },
    domain: wire["domain"],
    expectedResult: wire["expectedResult"],
    guardrails: wire["guardrails"],
    outOfScope: wire["outOfScope"],
    nonFunctional: wire["nonFunctional"],
    openQuestions: asArray<Obj>(wire["openQuestions"]).map(({ highRisk, about, ...q }) => ({ ...q, ...(highRisk ? { highRisk: true } : {}), ...(asArray(about).length > 0 ? { about } : {}) })),
  };
}

/**
 * Writes the brief from the transcript and checks it. A draft the deterministic checks refuse goes back
 * to the writer with their findings, up to `attempts` times; the brief on disk is the last draft either way.
 */
export async function writeBrief(runner: ModelRunner, root: string, id: string, attempts: number): Promise<Brief> {
  const paths = new Paths(root);
  const transcript = loadTranscript(root, id);
  if (!transcript || transcript.turns.length === 0) throw new Error(`there is no interview ${id}`);
  const interviewPath = paths.interview(id).slice(root.length + 1);
  const interviewHash = sha256(readFileSync(paths.interview(id)));
  let feedback = "";
  let brief: Brief | undefined;
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const result = await runner.call<Obj>({
      role: "interviewer",
      label: `interview.brief:${id}:${attempt}`,
      system: [{ text: `${prompt("brief-writer")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `The transcript:\n\n${quoted(`interview ${id}`, transcriptText(transcript.turns))}${feedback}` }],
      output: { schema: BRIEF_WIRE_SCHEMA },
    });
    writeYaml(paths.brief(id), tidy(result.output, id, interviewPath, interviewHash), "Brief. Written by the engine from the interview; approved at G1.");
    brief = loadBrief(root, id)!;
    if (brief.diagnostics.length === 0) return brief;
    feedback = `\n\nThe checks refused your earlier draft:\n\n${quoted("checks", brief.diagnostics.map((d) => `${d.ruleId}: ${d.message}`).join("\n"))}`;
  }
  return brief!;
}

export interface InterviewResult {
  transcript: Transcript;
  brief?: Brief;
  /** A question waits for the developer. */
  question?: string;
}

/**
 * Runs the interview as far as the answers at hand allow. With no answer left and a question open it returns
 * the question; called again with the answer it continues from the transcript on disk.
 */
export async function interview(runner: ModelRunner, root: string, id: string, input: { request?: string; answers?: string[]; ask?: (question: string) => Promise<string> }, limits: { questions: number; attempts: number }): Promise<InterviewResult> {
  let transcript = loadTranscript(root, id);
  if (!transcript) {
    if (!input.request) throw new Error("a new interview starts from what the developer asks for");
    transcript = addTurn(root, id, "developer", input.request);
  }
  const answers = [...(input.answers ?? [])];
  for (;;) {
    const last = transcript.turns.at(-1)!;
    if (last["by"] === "interviewer") {
      const answer = answers.shift() ?? (input.ask ? await input.ask(last["text"]) : undefined);
      if (answer === undefined) return { transcript, question: last["text"] };
      transcript = addTurn(root, id, "developer", answer);
      continue;
    }
    const asked = transcript.turns.filter((t) => t["by"] === "interviewer").length;
    const next = asked >= limits.questions ? { done: true, question: "" } : await nextQuestion(runner, transcript);
    if (next.done) break;
    transcript = addTurn(root, id, "interviewer", next.question);
  }
  if (answers.length > 0) throw new Error(`the interview ended with ${answers.length} answer(s) unused`);
  return { transcript, brief: await writeBrief(runner, root, id, limits.attempts) };
}

export function interviewExists(root: string, id: string): boolean {
  return existsSync(new Paths(root).interview(id));
}
