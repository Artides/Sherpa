import { existsSync, readFileSync } from "node:fs";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Paths, readYaml, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { loadBrief, transcriptText, type Brief } from "./brief.js";
import { Workspace } from "../workspace.js";

const TURN_SCHEMA = {
  type: "object",
  required: ["done", "question"],
  properties: {
    done: { type: "boolean", description: "True when the transcript settles everything a brief needs." },
    question: { type: "string", description: "The next question for the developer. Empty when done." },
    // Optional, so that a turn of an earlier interview stays valid (0081).
    options: { type: "array", maxItems: 4, items: { type: "string" }, description: "Up to four short answers the developer may pick by number. Empty when the question has no sensible choices." },
    default: { type: "string", description: "The option you propose when the developer has no preference: one of the options, word for word, or empty." },
  },
  additionalProperties: false,
};

/** A read-back: what the interviewer understood, each point citing the developer's turns it rests on (0081). */
const READBACK_SCHEMA = {
  type: "object",
  required: ["points"],
  properties: {
    points: {
      type: "array",
      minItems: 1,
      items: {
        type: "object",
        required: ["statement", "turns"],
        properties: { statement: { type: "string" }, turns: { type: "array", items: { type: "integer" } } },
        additionalProperties: false,
      },
    },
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
export const BRIEF_WIRE_SCHEMA = {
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
    // How each target's code is delivered (M17): only when the developer settled it; left out, every target is an app.
    delivery: {
      type: "array",
      items: {
        type: "object",
        required: ["target", "form", "turns"],
        properties: { target: { type: "string" }, form: { type: "string", enum: ["app", "library"] }, turns: TURNS },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

export interface Transcript {
  id: string;
  turns: Obj[];
  /** The first turn's number: 1, or where an incremental interview goes on from (0172). */
  from?: number;
}

export function loadTranscript(root: string, id: string): Transcript | undefined {
  const loaded = readYaml(root, new Paths(root).interview(id), "interview.schema.json");
  if (!loaded) return undefined;
  if (loaded.diagnostics.length > 0) throw new Error(`${loaded.source.file} is not valid: ${loaded.diagnostics[0]!.message}`);
  return { id, turns: asArray<Obj>(loaded.data["turns"]), ...(typeof loaded.data["from"] === "number" ? { from: loaded.data["from"] } : {}) };
}

/** Appends a turn to the transcript. The transcript is append-only and is the only memory of the interview. */
export function addTurn(root: string, id: string, by: "interviewer" | "developer", text: string, more: Obj = {}): Transcript {
  if (text.trim() === "") throw new Error("a turn has text");
  const loaded = loadTranscript(root, id);
  const turns = loaded?.turns ?? [];
  // An incremental interview numbers its turns on from the chain's last (0172).
  const from = loaded?.from ?? 1;
  turns.push({ n: from + turns.length, by, text: text.trim(), ...more });
  writeYaml(new Paths(root).interview(id), { sherpa: "0.1", kind: "interview", id, ...(from !== 1 ? { from } : {}), turns }, from !== 1 ? "Interview transcript of an incremental interview (0172). Append-only." : "Interview transcript. Append-only.");
  return { id, turns };
}

export interface Turn {
  done: boolean;
  question: string;
  options?: string[];
  default?: string;
}

/** Asks the interviewer for the next question, with its options and default when it has them. `done` when it has none. */
export async function nextQuestion(runner: ModelRunner, transcript: Transcript): Promise<Turn> {
  const result = await runner.call<Turn>({
    role: "interviewer",
    label: `interview.turn:${transcript.id}:${transcript.turns.length + 1}`,
    system: [{ text: `${prompt("interviewer")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `The transcript so far:\n\n${quoted(`interview ${transcript.id}`, transcriptText(transcript.turns))}` }],
    output: { schema: TURN_SCHEMA },
  });
  if (result.output.done || result.output.question.trim() === "") return { done: true, question: "" };
  const options = asArray<string>(result.output.options).map((o) => o.trim()).filter((o) => o !== "");
  // A default that is not one of the options is no default: the developer could not pick it.
  const proposed = (result.output.default ?? "").trim();
  return { done: false, question: result.output.question.trim(), ...(options.length > 0 ? { options } : {}), ...(options.includes(proposed) ? { default: proposed } : {}) };
}

/** The text a person reads for a question: the question, its numbered options and which is the default. */
export function questionText(turn: Turn): string {
  if (!turn.options || turn.options.length === 0) return turn.question;
  const lines = turn.options.map((o, i) => `${i + 1}. ${o}${o === turn.default ? " (default)" : ""}`);
  return `${turn.question}\n${lines.join("\n")}\nAnswer in your own words, with a number, or with "default".`;
}

/** The option an answer picks: its number, or "default" for the proposed one. Nothing for an answer in words. */
export function choiceOf(answer: string, turn: Obj): string | undefined {
  const options = asArray<string>(turn["options"]);
  if (options.length === 0) return undefined;
  const text = answer.trim().replace(/[.!]$/, "").toLowerCase();
  if (/^\d+$/.test(text)) return options[Number(text) - 1];
  if (["default", "the default", "take your default", "take the default"].includes(text)) return typeof turn["default"] === "string" ? turn["default"] : undefined;
  return undefined;
}

/** The developer's answers to questions since the last read-back: the turns the next read-back must cite. */
export function answersSinceReadBack(turns: readonly Obj[]): number[] {
  const out: number[] = [];
  for (const [i, t] of turns.entries()) {
    if (t["by"] === "interviewer" && t["kind"] === "readback") out.length = 0;
    else if (t["by"] === "developer" && i > 0 && turns[i - 1]!["by"] === "interviewer" && turns[i - 1]!["kind"] !== "readback") out.push(t["n"] as number);
  }
  return out;
}

/**
 * Asks the interviewer to read back what it understood since the last read-back. A point must cite turns of the developer; a
 * read-back with a point that cites another turn, or none, is refused and asked once more with the reason. What still cites no
 * turn of the developer after that is left out.
 */
export async function readBack(runner: ModelRunner, transcript: Transcript): Promise<{ text: string; points: Obj[] } | undefined> {
  const developer = new Set(transcript.turns.filter((t) => t["by"] === "developer").map((t) => t["n"] as number));
  const since = answersSinceReadBack(transcript.turns);
  let feedback = "";
  let points: Obj[] = [];
  for (let attempt = 1; attempt <= 2; attempt++) {
    const result = await runner.call<{ points: Obj[] }>({
      role: "interviewer",
      label: `interview.readback:${transcript.id}:${transcript.turns.length + 1}${attempt > 1 ? `:${attempt}` : ""}`,
      system: [{ text: `${prompt("interviewer")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `The transcript so far:\n\n${quoted(`interview ${transcript.id}`, transcriptText(transcript.turns))}\n\nRead back now what you understood from the developer's answers in turns ${since.join(", ")}: points the developer can confirm or correct, each citing the developer's turns it rests on.${feedback}` }],
      output: { schema: READBACK_SCHEMA },
    });
    points = asArray<Obj>(result.output.points).map((p) => ({ statement: String(p["statement"] ?? "").trim(), turns: asArray<number>(p["turns"]) }));
    const wrong = points.filter((p) => p["statement"] === "" || asArray<number>(p["turns"]).length === 0 || asArray<number>(p["turns"]).some((n) => !developer.has(n)));
    if (wrong.length === 0) break;
    if (attempt === 2) points = points.filter((p) => !wrong.includes(p));
    feedback = `\n\nThe engine refused your earlier read-back. A point cites only turns of the developer (${[...developer].join(", ")}): ${wrong.map((p) => `"${p["statement"]}" cites ${asArray<number>(p["turns"]).join(", ") || "no turn"}`).join("; ")}.`;
  }
  if (points.length === 0) return undefined;
  const lines = points.map((p, i) => `${i + 1}. ${p["statement"]} (turns ${asArray<number>(p["turns"]).join(", ")})`);
  return { text: `Here is what I understood so far. Say whether it is right, and correct what is not.\n${lines.join("\n")}`, points };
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
    ...(asArray(wire["delivery"]).length > 0 ? { delivery: wire["delivery"] } : {}),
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
 * the question; called again with the answer it continues from the transcript on disk. With `readBack` (else
 * `limits.interviewReadBack` of the config) the interviewer reads back what it understood after that many answers (0081).
 */
export async function interview(
  runner: ModelRunner,
  root: string,
  id: string,
  input: { request?: string; answers?: string[]; ask?: (question: string, turn: Obj) => Promise<string> },
  limits: { questions: number; attempts: number; readBack?: number },
): Promise<InterviewResult> {
  let transcript = loadTranscript(root, id);
  if (!transcript) {
    if (!input.request) throw new Error("a new interview starts from what the developer asks for");
    transcript = addTurn(root, id, "developer", input.request);
  }
  const every = limits.readBack ?? (((Workspace.load(root).config?.["limits"] as Obj | undefined)?.["interviewReadBack"] as number | undefined) ?? 0);
  const answers = [...(input.answers ?? [])];
  for (;;) {
    const last = transcript.turns.at(-1)!;
    if (last["by"] === "interviewer") {
      const answer = answers.shift() ?? (input.ask ? await input.ask(last["text"], last) : undefined);
      if (answer === undefined) return { transcript, question: last["text"] };
      const chose = last["kind"] === "readback" ? undefined : choiceOf(answer, last);
      transcript = addTurn(root, id, "developer", answer, chose ? { chose } : {});
      continue;
    }
    if (every >= 2 && answersSinceReadBack(transcript.turns).length >= every) {
      const back = await readBack(runner, transcript);
      if (back) {
        transcript = addTurn(root, id, "interviewer", back.text, { kind: "readback", points: back.points });
        continue;
      }
    }
    const asked = transcript.turns.filter((t) => t["by"] === "interviewer" && t["kind"] !== "readback").length;
    const next = asked >= limits.questions ? { done: true, question: "" } : await nextQuestion(runner, transcript);
    if (next.done) break;
    transcript = addTurn(root, id, "interviewer", questionText(next), { ...(next.options ? { options: next.options } : {}), ...(next.default ? { default: next.default } : {}) });
  }
  if (answers.length > 0) throw new Error(`the interview ended with ${answers.length} answer(s) unused`);
  return { transcript, brief: await writeBrief(runner, root, id, limits.attempts) };
}

export function interviewExists(root: string, id: string): boolean {
  return existsSync(new Paths(root).interview(id));
}
